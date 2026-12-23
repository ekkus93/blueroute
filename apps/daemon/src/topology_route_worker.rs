//! A single owner for a local network's isolated routing namespace and control sockets.

use std::net::{SocketAddrV4, TcpStream};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use blueroute_core::{CoreError, ErrorKind, Ipv4AddressPool, NetworkId, SegmentId};
use blueroute_linux::{
    IsolatedIpv4Routes, LocalSegmentAttachment, PanCarrier, with_isolated_ipv4_routes,
};

use crate::{CONTROL_TCP_PORT, ObservedControlListener, TopologyExchange};

const ROUTE_TICK: Duration = Duration::from_secs(5);
const START_TIMEOUT: Duration = Duration::from_secs(5);
const QUEUE_CAPACITY: usize = 4;

type Command = Box<dyn FnOnce(&mut IsolatedIpv4Routes) + Send>;

/// Control handle for one namespace. The namespace thread owns the attachment and route ledgers
/// and periodically reconciles the verified topology. Stopping it waits for withdrawal and
/// detachment before reporting success.
pub struct TopologyRouteWorker {
    network: NetworkId,
    state: Mutex<WorkerState>,
}

struct WorkerState {
    commands: Option<SyncSender<Command>>,
    thread: Option<JoinHandle<Result<(), CoreError>>>,
    exit: Option<Result<(), CoreError>>,
}

impl TopologyRouteWorker {
    pub fn start(
        network: NetworkId,
        pool: Ipv4AddressPool,
        exchange: Arc<TopologyExchange>,
    ) -> Result<Self, CoreError> {
        pool.validate()?;
        let (commands, inbox) = sync_channel(QUEUE_CAPACITY);
        let (ready, startup) = sync_channel(1);
        let thread = thread::Builder::new()
            .name("blueroute-route-owner".to_owned())
            .spawn(move || {
                let result = with_isolated_ipv4_routes(network, |domain| {
                    if ready.try_send(Ok(())).is_ok() {
                        run(domain, pool, &exchange, inbox);
                    }
                    Ok(())
                });
                if let Err(error) = &result {
                    let _ = ready.try_send(Err(error.clone()));
                }
                result
            })
            .map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::NetworkBackendUnavailable,
                    "could not start BlueRoute route owner",
                    error.to_string(),
                )
            })?;
        startup.recv_timeout(START_TIMEOUT).map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::NetworkBackendUnavailable,
                "isolated routing did not start",
                error.to_string(),
            )
        })??;
        Ok(Self {
            network,
            state: Mutex::new(WorkerState {
                commands: Some(commands),
                thread: Some(thread),
                exit: None,
            }),
        })
    }

    pub const fn network(&self) -> NetworkId {
        self.network
    }

    pub fn attach(
        &self,
        carrier: PanCarrier,
        attachment: LocalSegmentAttachment,
    ) -> Result<(), CoreError> {
        self.call(move |domain| domain.attach_pan(carrier, attachment))
    }

    pub fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
        self.call(|domain| domain.pan_attachments())
    }

    pub fn observed_control_endpoint(
        &self,
        segment: SegmentId,
    ) -> Result<Option<SocketAddrV4>, CoreError> {
        self.call(move |domain| owned_endpoint(domain, segment))
    }

    /// Observe and bind under one worker command, so a detach cannot intervene between them.
    pub fn bind_guarded_control_listener(
        &self,
        segment: SegmentId,
    ) -> Result<Option<ObservedControlListener>, CoreError> {
        self.call(move |domain| {
            let Some(address) = domain.pan_control_binding_address(segment)? else {
                return Ok(None);
            };
            let endpoint = SocketAddrV4::new(address, CONTROL_TCP_PORT);
            let listener = domain.bind_pan_control(segment, CONTROL_TCP_PORT)?;
            ObservedControlListener::new(domain.network(), endpoint, listener).map(Some)
        })
    }

    /// Run `operation` on the worker's thread, inside its namespace, for tests that need a
    /// socket there (a listener, or a connection that must leave through the namespace's routes).
    #[cfg(test)]
    pub(crate) fn in_namespace<T: Send + 'static>(
        &self,
        operation: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, CoreError> {
        self.call(move |_| Ok(operation()))
    }

    pub fn dial_control(
        &self,
        segment: SegmentId,
        endpoint: SocketAddrV4,
        deadline: Instant,
    ) -> Result<TcpStream, CoreError> {
        let pending =
            self.call(move |domain| domain.start_pan_control(segment, endpoint, deadline))?;
        pending.finish().map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "could not connect isolated PAN control socket",
                error.to_string(),
            )
        })
    }

    pub fn detach(&self, segment: SegmentId) -> Result<(), CoreError> {
        self.call(move |domain| domain.detach_pan(segment))
    }

    /// Close the command queue and wait for the worker's exact teardown result. Concurrent
    /// callers observe the same result and can issue no mutations after shutdown.
    pub fn stop(&self) -> Result<(), CoreError> {
        let mut state = self.state.lock().map_err(|_| owner_unavailable())?;
        drop(state.commands.take());
        if let Some(thread) = state.thread.take() {
            state.exit = Some(thread.join().unwrap_or_else(|_| Err(owner_unavailable())));
        }
        state
            .exit
            .clone()
            .unwrap_or_else(|| Err(owner_unavailable()))
    }

    fn call<T: Send + 'static>(
        &self,
        operation: impl FnOnce(&mut IsolatedIpv4Routes) -> Result<T, CoreError> + Send + 'static,
    ) -> Result<T, CoreError> {
        let (reply, result) = sync_channel(1);
        {
            let state = self.state.lock().map_err(|_| owner_unavailable())?;
            let sender = state.commands.as_ref().ok_or_else(owner_unavailable)?;
            sender
                .try_send(Box::new(move |domain| {
                    let _ = reply.send(operation(domain));
                }))
                .map_err(|error| {
                    CoreError::with_diagnostic(
                        ErrorKind::NetworkBackendUnavailable,
                        "isolated routing command could not be queued",
                        error.to_string(),
                    )
                })?;
        }
        // Wait for an accepted mutation's outcome so a caller cannot time out and release its
        // carrier while the worker is still about to configure it.
        result.recv().map_err(|_| owner_unavailable())?
    }
}

impl Drop for TopologyRouteWorker {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

fn run(
    domain: &mut IsolatedIpv4Routes,
    pool: Ipv4AddressPool,
    exchange: &TopologyExchange,
    inbox: Receiver<Command>,
) {
    let mut next_tick = Instant::now() + ROUTE_TICK;
    loop {
        if Instant::now() >= next_tick {
            if let Err(error) =
                exchange.reconcile_isolated_routing(domain, pool, crate::unix_time_ms())
            {
                eprintln!(
                    "BlueRoute isolated route reconciliation failed: {:?}",
                    error.kind()
                );
            }
            next_tick = Instant::now() + ROUTE_TICK;
        }
        match inbox.recv_timeout(next_tick.saturating_duration_since(Instant::now())) {
            Ok(command) => command(domain),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn owner_unavailable() -> CoreError {
    CoreError::new(
        ErrorKind::NetworkBackendUnavailable,
        "isolated route owner is unavailable",
    )
}

impl crate::HostAttachments for TopologyRouteWorker {
    fn attach_bridge(
        &self,
        bridge: &blueroute_linux::NetworkInterfaceHandle,
        attachment: LocalSegmentAttachment,
    ) -> Result<(), CoreError> {
        // The bridge is observed here, in the daemon's own namespace, immediately before the
        // worker uses the observation: the worker refuses a carrier that changed since.
        let carrier = PanCarrier::observe_bridge(bridge.clone())?;
        self.attach(carrier, attachment)
    }

    fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
        TopologyRouteWorker::attachments(self)
    }

    fn detach(&self, segment: SegmentId) -> Result<(), CoreError> {
        TopologyRouteWorker::detach(self, segment)
    }

    fn endpoint(&self, segment: SegmentId) -> Result<Option<SocketAddrV4>, CoreError> {
        self.observed_control_endpoint(segment)
    }

    fn bind_listener(
        &self,
        segment: SegmentId,
    ) -> Result<Option<crate::ObservedControlListener>, CoreError> {
        self.bind_guarded_control_listener(segment)
    }
}

impl crate::IsolatedControl for TopologyRouteWorker {
    fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
        TopologyRouteWorker::attachments(self)
    }

    fn attach_carrier(
        &self,
        carrier: &blueroute_linux::NetworkInterfaceHandle,
        attachment: LocalSegmentAttachment,
    ) -> Result<(), CoreError> {
        // Observed here, in the daemon's own namespace, immediately before the worker uses it.
        let carrier = PanCarrier::observe(carrier.clone())?;
        self.attach(carrier, attachment)
    }

    fn detach(&self, segment: SegmentId) -> Result<(), CoreError> {
        TopologyRouteWorker::detach(self, segment)
    }

    fn dial(
        &self,
        segment: SegmentId,
        endpoint: SocketAddrV4,
        deadline: Instant,
    ) -> Result<TcpStream, CoreError> {
        self.dial_control(segment, endpoint, deadline)
    }
}

fn owned_endpoint(
    domain: &IsolatedIpv4Routes,
    segment: SegmentId,
) -> Result<Option<SocketAddrV4>, CoreError> {
    Ok(domain
        .pan_control_address(segment)?
        .map(|address| SocketAddrV4::new(address, CONTROL_TCP_PORT)))
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::process::Command;

    use blueroute_core::IpPrefix;
    use blueroute_linux::NetworkInterfaceHandle;

    use super::*;

    fn ip(args: &[&str]) -> String {
        let output = Command::new("ip").args(args).output().unwrap();
        assert!(output.status.success(), "{args:?}: {:?}", output);
        String::from_utf8(output.stdout).unwrap()
    }

    #[test]
    #[ignore = "requires permission to create and administer a user and network namespace"]
    fn the_route_owner_serves_control_and_releases_attachments_on_stop() {
        // Test the worker and its carrier in a disposable outer namespace, even when invoked
        // from a test runner with privileges on the host.
        const CHILD: &str = "BLUEROUTE_ROUTE_OWNER_NAMESPACE_TEST";
        if std::env::var_os(CHILD).is_none() {
            let child = Command::new("unshare")
                .args(["--user", "--map-root-user", "--net"])
                .arg(std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    "topology_route_worker::tests::the_route_owner_serves_control_and_releases_attachments_on_stop",
                ])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let log = String::from_utf8_lossy(&child.stdout);
            assert!(
                child.status.success() && log.contains("1 passed"),
                "{log}\n{:?}",
                child.stderr
            );
            return;
        }
        ip(&[
            "link",
            "add",
            "test-route-pan",
            "type",
            "veth",
            "peer",
            "name",
            "test-route-peer",
        ]);
        ip(&["link", "set", "test-route-pan", "up"]);
        ip(&["link", "set", "test-route-peer", "up"]);
        ip(&[
            "-4",
            "addr",
            "add",
            "192.168.51.1/24",
            "dev",
            "test-route-peer",
        ]);
        let network = NetworkId::from_bytes([1; 16]);
        let segment = SegmentId::from_bytes([2; 16]);
        let worker = TopologyRouteWorker::start(
            network,
            Ipv4AddressPool::default(),
            Arc::new(TopologyExchange::default()),
        )
        .unwrap();
        let carrier =
            PanCarrier::observe(NetworkInterfaceHandle::new("test-route-pan").unwrap()).unwrap();
        let attachment = LocalSegmentAttachment {
            network,
            segment,
            interface: NetworkInterfaceHandle::new("test-route-ip").unwrap(),
            address: IpPrefix::new(Ipv4Addr::new(192, 168, 51, 2).into(), 24).unwrap(),
        };
        worker.attach(carrier, attachment.clone()).unwrap();
        assert_eq!(worker.attachments().unwrap(), [attachment]);
        let mut listener = worker
            .bind_guarded_control_listener(segment)
            .unwrap()
            .unwrap();
        let timeout = Duration::from_secs(2);
        let endpoint = listener.endpoint();
        let mut peer = TcpStream::connect_timeout(&endpoint.into(), timeout).unwrap();
        let deadline = Instant::now() + timeout;
        let mut accepted = loop {
            let current = worker.observed_control_endpoint(segment).unwrap();
            if let Some(socket) = listener.accept_if_current(Some(network), current).unwrap() {
                break socket;
            }
            assert!(
                Instant::now() < deadline,
                "isolated listener did not accept"
            );
            std::thread::sleep(Duration::from_millis(5));
        };
        accepted.set_read_timeout(Some(timeout)).unwrap();
        peer.write_all(b"PAN").unwrap();
        let mut data = [0_u8; 3];
        accepted.read_exact(&mut data).unwrap();
        assert_eq!(&data, b"PAN");

        let peer_address = Ipv4Addr::new(192, 168, 51, 1);
        let peer_listener = TcpListener::bind((peer_address, 0)).unwrap();
        let peer_endpoint =
            SocketAddrV4::new(peer_address, peer_listener.local_addr().unwrap().port());
        let outgoing = worker
            .dial_control(segment, peer_endpoint, Instant::now() + timeout)
            .unwrap();
        let (_, remote) = peer_listener.accept().unwrap();
        assert_eq!(remote.ip(), *endpoint.ip());
        drop(outgoing);

        ip(&["link", "add", "test-route-br", "type", "bridge"]);
        ip(&[
            "link",
            "add",
            "test-route-port",
            "type",
            "veth",
            "peer",
            "name",
            "test-route-nap2",
        ]);
        ip(&["link", "set", "test-route-port", "master", "test-route-br"]);
        ip(&["link", "set", "test-route-br", "up"]);
        let bridge = NetworkInterfaceHandle::new("test-route-br").unwrap();
        assert!(PanCarrier::observe(bridge.clone()).is_err());
        let host_segment = SegmentId::from_bytes([3; 16]);
        worker
            .attach(
                PanCarrier::observe_bridge(bridge).unwrap(),
                LocalSegmentAttachment {
                    network,
                    segment: host_segment,
                    interface: NetworkInterfaceHandle::new("test-route-nap").unwrap(),
                    address: IpPrefix::new(Ipv4Addr::new(192, 168, 52, 1).into(), 24).unwrap(),
                },
            )
            .unwrap();
        // The host's bridge has no port up yet, so no carrier. A host with no client is idle,
        // not lost, so its attachment is live and listed beside the PAN one.
        assert_eq!(worker.attachments().unwrap().len(), 2);
        let host_listener = worker
            .bind_guarded_control_listener(host_segment)
            .unwrap()
            .unwrap();
        assert_eq!(
            *host_listener.endpoint().ip(),
            Ipv4Addr::new(192, 168, 52, 1)
        );

        ip(&["link", "set", "test-route-port", "up"]);
        ip(&["link", "set", "test-route-nap2", "up"]);
        ip(&[
            "link",
            "set",
            "test-route-br",
            "address",
            "02:00:00:00:52:01",
        ]);
        assert_eq!(
            worker.observed_control_endpoint(host_segment).unwrap(),
            Some(host_listener.endpoint())
        );

        ip(&[
            "-4",
            "addr",
            "add",
            "192.168.53.1/24",
            "dev",
            "test-route-pan",
        ]);
        assert!(worker.observed_control_endpoint(segment).unwrap().is_none());
        assert!(listener.accept_if_current(Some(network), None).is_err());
        assert!(
            !worker
                .attachments()
                .unwrap()
                .iter()
                .any(|attachment| attachment.segment == segment)
        );
        ip(&[
            "-4",
            "addr",
            "del",
            "192.168.53.1/24",
            "dev",
            "test-route-pan",
        ]);

        worker.detach(host_segment).unwrap();
        assert!(
            worker
                .observed_control_endpoint(host_segment)
                .unwrap()
                .is_none()
        );
        assert_eq!(worker.attachments().unwrap().len(), 1);

        worker.stop().unwrap();
        worker.stop().unwrap();
        assert!(worker.bind_guarded_control_listener(segment).is_err());
        // This open descriptor still pins the worker namespace, but the carrier and its
        // attachments no longer deliver traffic to the old endpoint.
        assert!(TcpStream::connect_timeout(&endpoint.into(), timeout).is_err());
        assert!(listener.accept_if_current(None, None).is_err());
        assert!(ip(&["-4", "addr", "show", "dev", "test-route-pan"]).is_empty());
        assert!(ip(&["link", "show", "dev", "test-route-pan"]).contains("LOWER_UP"));
        ip(&["link", "del", "test-route-pan"]);
    }
}
