//! C-02 (CLOSE-07): the host leave transaction and its client consumer, exercised together.
//!
//! The real service dispatch (`DaemonService::execute`), the real `SingleStarNetworkOperations`
//! over a fake host runtime with injectable faults, the real membership store, the real control
//! worker with mutual TLS over loopback, and a real pinned client session feeding a real
//! `ClientReconnector`. Nothing here needs Bluetooth hardware.

use std::net::SocketAddrV4;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blueroute_core::{
    CapabilitySource, CoreError, DaemonConfig, DisplayName, ErrorKind, HealthLevel,
    Ipv4AddressPool, MembershipRegistry, MembershipRole, MembershipState, NetworkId,
    NetworkMembership, NodeCapabilities, NodeId, Sourced,
};
use blueroute_linux::{
    BackendFuture, InterfaceAddress, NetworkInterfaceHandle, NetworkMembershipStore, PeerHandle,
};
use blueroute_protocol::control::ControlMessage;
use blueroute_protocol::session::ControlSessionRegistry;
use blueroute_protocol::{ApiVersion, ClientLinkState, Command, DaemonStatus};

use crate::control_tls::ControlSessionRead;
use crate::{
    AuthenticatedControlPeers, ClientHost, ClientReconnector, ClientRecordStore, ClientRuntime,
    ControlSupervisors, DaemonControlWorker, DaemonService, DurablePeerTrustOperations,
    Established, JoinIpLease, JoinPanLink, LocalControlTlsIdentity, NetworkIdGenerator,
    NetworkOperationFuture, NetworkOperations, ObservedClient, ObservedControlListener,
    PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer, ReconnectPolicy, RequestError,
    SingleStarNetworkOperations, StarHostRuntime, current_network,
    spawn_daemon_control_worker_with_peers,
};

pub(crate) const NETWORK: [u8; 16] = [7; 16];

fn network() -> NetworkId {
    NetworkId::from_bytes(NETWORK)
}

/// The fake host runtime's observable state and injectable faults.
#[derive(Default)]
pub(crate) struct RuntimeState {
    pub(crate) active: AtomicBool,
    pub(crate) starts: AtomicUsize,
    pub(crate) stops: AtomicUsize,
    pub(crate) reasserts: AtomicUsize,
    /// Every `stop_host` fails with this error while set.
    pub(crate) fail_stop: Mutex<Option<CoreError>>,
    /// Every `start_host` fails while set.
    pub(crate) fail_start: AtomicBool,
    /// Run once after a successful `stop_host` (used to break the membership save).
    pub(crate) after_stop: Mutex<Option<Box<dyn Fn() + Send>>>,
    endpoint: Mutex<Option<SocketAddrV4>>,
}

#[derive(Clone, Default)]
pub(crate) struct FakeRuntime(pub(crate) Arc<RuntimeState>);

impl StarHostRuntime for FakeRuntime {
    fn start_host(
        &self,
        _network: NetworkId,
        _bridge: NetworkInterfaceHandle,
        _address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            self.0.starts.fetch_add(1, Ordering::SeqCst);
            if self.0.fail_start.load(Ordering::SeqCst) {
                return Err(CoreError::new(ErrorKind::PanFailure, "fake NAP failure"));
            }
            self.0.active.store(true, Ordering::SeqCst);
            Ok(())
        })
    }

    fn stop_host(
        &self,
        _network: NetworkId,
        _bridge: NetworkInterfaceHandle,
        _address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            self.0.stops.fetch_add(1, Ordering::SeqCst);
            if let Some(error) = self.0.fail_stop.lock().unwrap().clone() {
                return Err(error);
            }
            self.0.active.store(false, Ordering::SeqCst);
            if let Some(hook) = self.0.after_stop.lock().unwrap().as_ref() {
                hook();
            }
            Ok(())
        })
    }

    fn reassert_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, bool> {
        Box::pin(async move {
            self.0.reasserts.fetch_add(1, Ordering::SeqCst);
            self.start_host(network, bridge, address)
                .await
                .map(|()| false)
        })
    }
}

struct FixedId(NetworkId);

impl NetworkIdGenerator for FixedId {
    fn generate(&self) -> Result<NetworkId, CoreError> {
        Ok(self.0)
    }
}

type HostOperations = SingleStarNetworkOperations<FakeRuntime, FixedId>;

/// What the control worker sees. The real operations compare an observed endpoint with the
/// planned NAP address, which a loopback socket cannot have, so the worker gets its listener
/// and endpoint from the fake runtime directly; the durable-membership rules and every closure
/// rule still come from the real operations.
struct WorkerView {
    store: NetworkMembershipStore,
    runtime: Arc<RuntimeState>,
    real: Arc<HostOperations>,
}

impl NetworkOperations for WorkerView {
    fn bind_guarded_control_listener(
        &self,
    ) -> NetworkOperationFuture<'_, Option<ObservedControlListener>> {
        Box::pin(async move {
            let Some(network) = current_network(&self.store.load()?)? else {
                return Ok(None);
            };
            if !self.runtime.active.load(Ordering::SeqCst) {
                return Ok(None);
            }
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let std::net::SocketAddr::V4(endpoint) = listener.local_addr().unwrap() else {
                unreachable!("loopback IPv4");
            };
            *self.runtime.endpoint.lock().unwrap() = Some(endpoint);
            Ok(Some(ObservedControlListener::new(
                network, endpoint, listener,
            )?))
        })
    }

    fn observed_owned_control_endpoint(&self) -> NetworkOperationFuture<'_, Option<SocketAddrV4>> {
        Box::pin(async move {
            if self.runtime.active.load(Ordering::SeqCst) {
                Ok(*self.runtime.endpoint.lock().unwrap())
            } else {
                Ok(None)
            }
        })
    }

    fn create_network(&self, _: DisplayName) -> NetworkOperationFuture<'_, NetworkId> {
        Box::pin(async { unreachable!("the worker never creates networks") })
    }
    fn leave_network(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { unreachable!("the worker never leaves networks") })
    }
    fn list_networks(&self) -> NetworkOperationFuture<'_, Vec<blueroute_protocol::NetworkSummary>> {
        Box::pin(async { unreachable!("the worker never lists networks") })
    }
    fn start_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { unreachable!("the worker never discovers") })
    }
    fn stop_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { unreachable!("the worker never discovers") })
    }
}

/// A client runtime that never reaches the host: a lost session is retried and keeps failing,
/// which is what "reconnecting" looks like without a radio.
struct NoLinkRuntime {
    attempts: AtomicUsize,
}

impl ClientRuntime for NoLinkRuntime {
    fn observe(
        &self,
        _network: NetworkId,
        _hint: Option<PeerHandle>,
    ) -> BackendFuture<'_, ObservedClient> {
        Box::pin(async move {
            self.attempts.fetch_add(1, Ordering::SeqCst);
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
    fn lease_segment_free(&self, _network: NetworkId) -> BackendFuture<'_, bool> {
        Box::pin(async { Ok(true) })
    }
    fn reestablish_panu(
        &self,
        _network: NetworkId,
        _hint: Option<PeerHandle>,
    ) -> BackendFuture<'_, JoinPanLink> {
        Box::pin(async {
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
    fn apply_lease(
        &self,
        _network: NetworkId,
        _link: &JoinPanLink,
    ) -> BackendFuture<'_, JoinIpLease> {
        Box::pin(async {
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
    fn start_supervisor(
        &self,
        _network: NetworkId,
        _host: ClientHost,
        _link: JoinPanLink,
        _lease: JoinIpLease,
    ) -> BackendFuture<'_, ()> {
        Box::pin(async {
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
}

pub(crate) fn until(what: &str, seconds: u64, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !condition() {
        assert!(Instant::now() < deadline, "not reached in time: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// One host, one joined client, and everything between them.
pub(crate) struct Harness {
    _temp: tempfile::TempDir,
    pub(crate) host_dir: PathBuf,
    pub(crate) store: NetworkMembershipStore,
    pub(crate) runtime: FakeRuntime,
    pub(crate) operations: Arc<HostOperations>,
    pub(crate) service: DaemonService,
    pub(crate) peers: AuthenticatedControlPeers,
    pub(crate) reconnector: Arc<ClientReconnector>,
    pub(crate) client_runtime: Arc<NoLinkRuntime>,
    supervisors: Arc<ControlSupervisors>,
    worker: Option<DaemonControlWorker>,
    host_pin: Option<PinnedControlTlsPeer>,
    client_identity: Arc<LocalControlTlsIdentity>,
    client_trust: Arc<DurablePeerTrustOperations>,
}

impl Harness {
    /// A created host network and one authenticated, supervised client session.
    pub(crate) fn with_client() -> Self {
        let mut harness = Self::host_only();
        harness.connect_client();
        harness
    }

    /// A created host network with its control worker, and no client yet.
    pub(crate) fn host_only() -> Self {
        let temp = tempfile::Builder::new()
            .prefix("blueroute-c02-")
            .tempdir()
            .unwrap();
        let host_dir = temp.path().join("host");
        let client_dir = temp.path().join("client");
        std::fs::create_dir_all(&host_dir).unwrap();
        std::fs::create_dir_all(&client_dir).unwrap();
        let store = NetworkMembershipStore::new(host_dir.join("memberships-v1"));
        let runtime = FakeRuntime::default();
        let capabilities = NodeCapabilities {
            nap: Some(Sourced::new(true, CapabilitySource::Measured)),
            connection_policy_ceiling: Some(Sourced::new(32, CapabilitySource::Configured)),
            ..NodeCapabilities::default()
        };
        let operations = Arc::new(SingleStarNetworkOperations::with_runtime_and_generator(
            NetworkMembershipStore::new(host_dir.join("memberships-v1")),
            DaemonConfig::default(),
            capabilities.clone(),
            runtime.clone(),
            FixedId(network()),
        ));
        futures_lite::future::block_on(operations.create_network(DisplayName::new("Lab").unwrap()))
            .unwrap();

        let host_identity = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client_identity =
            Arc::new(LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap());
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_dir.join("memberships-v1")),
            PeerPinStore::new(host_dir.join("pins")),
        ));
        futures_lite::future::block_on(host_trust.trust_peer(client_identity.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network(),
                client_identity.node(),
                client_identity.fingerprint(),
                client_identity.fingerprint(),
            )
            .unwrap();

        // The client's own durable state: a joined client that pins the host.
        let client_store = NetworkMembershipStore::new(client_dir.join("memberships-v1"));
        let mut membership = NetworkMembership::new(network(), DisplayName::new("Lab").unwrap());
        membership.state = MembershipState::Member;
        membership.role = Some(MembershipRole::Client);
        membership.trust_peer(host_identity.node());
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        client_store.save(&registry).unwrap();
        let client_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_dir.join("memberships-v1")),
            PeerPinStore::new(client_dir.join("pins")),
        ));
        client_trust
            .enroll_verified_key(
                network(),
                host_identity.node(),
                host_identity.fingerprint(),
                host_identity.fingerprint(),
            )
            .unwrap();

        let host_pin =
            PinnedControlTlsPeer::new(network(), host_identity.node(), host_identity.fingerprint())
                .unwrap();
        let peers = AuthenticatedControlPeers::default();
        let view = Arc::new(WorkerView {
            store: NetworkMembershipStore::new(host_dir.join("memberships-v1")),
            runtime: runtime.0.clone(),
            real: operations.clone(),
        });
        let worker = spawn_daemon_control_worker_with_peers(
            NetworkMembershipStore::new(host_dir.join("memberships-v1")),
            view,
            host_trust,
            host_identity,
            capabilities.clone(),
            peers.clone(),
        )
        .unwrap();

        let status = DaemonStatus {
            api_version: ApiVersion::CURRENT,
            local_node: Some(NodeId::from_bytes([8; 16])),
            current_network: Some(network()),
            health: HealthLevel::Healthy,
            capabilities,
        };
        let service = DaemonService::with_network_operations(status, operations.clone())
            .with_control_peers(peers.clone());

        let supervisors = Arc::new(ControlSupervisors::new());
        let client_runtime = Arc::new(NoLinkRuntime {
            attempts: AtomicUsize::new(0),
        });
        let reconnector = ClientReconnector::new(
            NetworkMembershipStore::new(client_dir.join("memberships-v1")),
            PeerPinStore::new(client_dir.join("pins")),
            Arc::new(ClientRecordStore::new(client_dir.join("record"))),
            client_runtime.clone(),
            supervisors.clone(),
            Ipv4AddressPool::default(),
            ReconnectPolicy {
                max_attempts: 3,
                initial_delay: Duration::from_millis(200),
                max_delay: Duration::from_millis(200),
            },
        );
        Self {
            _temp: temp,
            host_dir,
            store,
            runtime,
            operations,
            service,
            peers,
            reconnector,
            client_runtime,
            supervisors,
            worker: Some(worker),
            host_pin: Some(host_pin),
            client_identity,
            client_trust,
        }
    }

    /// Wait for the worker's listener, dial it with the pinned client identity and supervise the
    /// session the way a joined client does: `NetworkClosed` ends it as `HostClosed`, anything
    /// else as an ordinary loss.
    pub(crate) fn connect_client(&mut self) {
        let endpoint = {
            let mut found = None;
            until("the NAP control listener binds", 6, || {
                found = *self.runtime.0.endpoint.lock().unwrap();
                found.is_some()
            });
            found.unwrap()
        };
        let pin = self.host_pin.unwrap();
        let identity = self.client_identity.clone();
        let trust = self.client_trust.clone();
        futures_lite::future::block_on(self.supervisors.start(
            network(),
            move |stop, established| {
                client_session(stop, established, endpoint, &identity, pin, &trust)
            },
        ))
        .unwrap();
        self.reconnector.joined(network()).unwrap();
        until("the host lists the client", 6, || {
            !self.peers.hosted().is_empty()
        });
    }

    pub(crate) fn leave(&self) -> Result<String, RequestError> {
        futures_lite::future::block_on(self.service.execute(Command::LeaveNetwork))
    }

    pub(crate) fn client_state(&self) -> Option<ClientLinkState> {
        self.reconnector.state()
    }

    /// The client received the host's final closure outcome and stopped redialing.
    pub(crate) fn client_is_terminal(&self) -> bool {
        matches!(
            self.client_state(),
            Some(ClientLinkState::NeedsAttention { reason })
                if reason == blueroute_protocol::HOST_CLOSED_NETWORK_REASON
        )
    }

    pub(crate) fn wait_client_terminal(&self, seconds: u64) -> bool {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < deadline {
            if self.client_is_terminal() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// Whether any restore path would host this network again: durable membership still names a
    /// host role for the current network.
    pub(crate) fn restorable_host(&self) -> bool {
        let registry = self.store.load().unwrap();
        current_network(&registry).unwrap().is_some_and(|network| {
            registry
                .network(&network)
                .is_some_and(|membership| membership.role == Some(MembershipRole::Host))
        })
    }

    pub(crate) fn hosting(&self) -> bool {
        self.runtime.0.active.load(Ordering::SeqCst)
    }

    /// Make the next membership save fail once the runtime has been torn down.
    pub(crate) fn break_membership_save_after_teardown(&self) {
        let dir = self.host_dir.clone();
        *self.runtime.0.after_stop.lock().unwrap() = Some(Box::new(move || {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        }));
    }

    pub(crate) fn repair_membership_save(&self) {
        std::fs::set_permissions(&self.host_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        *self.runtime.0.after_stop.lock().unwrap() = None;
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.host_dir, std::fs::Permissions::from_mode(0o700));
        self.reconnector.cancel();
        let _ = self.supervisors.stop(network());
        if let Some(worker) = self.worker.take() {
            let _ = worker.shutdown();
        }
    }
}

fn client_session(
    stop: &AtomicBool,
    established: &Established,
    endpoint: SocketAddrV4,
    identity: &LocalControlTlsIdentity,
    pin: PinnedControlTlsPeer,
    trust: &DurablePeerTrustOperations,
) -> Result<(), CoreError> {
    let socket = std::net::TcpStream::connect(endpoint).map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::PanFailure,
            "fixture dial failed",
            error.to_string(),
        )
    })?;
    let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
    let mut session = match crate::connect_registered_control_session(
        socket,
        identity,
        pin,
        trust,
        crate::control_worker::control_setup(network(), NodeCapabilities::default()),
        registry,
    ) {
        Ok(session) => session,
        Err(error) => {
            let error = CoreError::with_diagnostic(
                ErrorKind::AuthenticationFailed,
                "fixture session refused",
                error.to_string(),
            );
            established.report(Err(error.clone()));
            return Err(error);
        }
    };
    established.report(Ok(()));
    let started = Instant::now();
    while !stop.load(Ordering::Acquire) {
        let now_ms = 3 + u64::try_from(started.elapsed().as_millis()).unwrap();
        match session.receive_next_with_budget_at(now_ms, Duration::from_millis(40)) {
            Ok(ControlSessionRead::Frames(frames)) => {
                if frames
                    .iter()
                    .any(|frame| matches!(frame.message, ControlMessage::NetworkClosed))
                {
                    return Err(crate::control_supervisor::host_closed_network());
                }
                if frames
                    .iter()
                    .any(|frame| matches!(frame.message, ControlMessage::Goodbye))
                {
                    return Err(CoreError::new(ErrorKind::PanFailure, "host said goodbye"));
                }
            }
            Ok(ControlSessionRead::Idle) => {}
            Ok(ControlSessionRead::Closed) | Err(_) => {
                return Err(CoreError::new(ErrorKind::PanFailure, "host session lost"));
            }
        }
    }
    Ok(())
}

// VERIFY-01: the contradiction the review reported. After the host announced `NetworkClosed`,
// a failure later in the leave must never leave a client in the terminal closed state while the
// host keeps (or can restore) hosting that network.

#[test]
fn announced_then_ownership_refusal_must_not_strand_the_client() {
    let harness = Harness::with_client();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(CoreError::new(
        ErrorKind::InvalidState,
        "refusing to stop a BlueRoute star owned by another network",
    ));
    assert!(harness.leave().is_err());
    let terminal = harness.wait_client_terminal(5);
    assert!(
        !(terminal && harness.restorable_host()),
        "the client was told the network closed ({:?}) but the host still hosts it \
         (membership role host={}, runtime active={})",
        harness.client_state(),
        harness.restorable_host(),
        harness.hosting()
    );
}

#[test]
fn announced_then_save_failure_with_restored_hosting_must_not_strand_the_client() {
    let harness = Harness::with_client();
    harness.break_membership_save_after_teardown();
    assert!(harness.leave().is_err());
    let terminal = harness.wait_client_terminal(5);
    assert!(
        !(terminal && harness.restorable_host()),
        "the client was told the network closed ({:?}) but the host restored hosting \
         (membership role host={}, runtime active={})",
        harness.client_state(),
        harness.restorable_host(),
        harness.hosting()
    );
}

#[test]
fn announced_then_save_and_restore_failure_must_not_strand_the_client() {
    let harness = Harness::with_client();
    harness.break_membership_save_after_teardown();
    harness.runtime.0.fail_start.store(true, Ordering::SeqCst);
    assert!(harness.leave().is_err());
    let terminal = harness.wait_client_terminal(5);
    assert!(
        !(terminal && harness.restorable_host()),
        "the client was told the network closed ({:?}) while durable membership still names \
         this node as the host and records no committed closure (runtime active={})",
        harness.client_state(),
        harness.hosting()
    );
}
