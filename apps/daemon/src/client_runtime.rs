//! The production [`ClientRuntime`] for restart reconciliation (P6-009 S5).
//!
//! It observes through BlueZ and NetworkManager ownership metadata and reuses the join path's
//! building blocks (peer locator, deterministic lease plan, supervised pinned control session),
//! so a reconnect dials exactly as a join does. Every mutating call is behind the same closed
//! gate as join: while `hardware_verified` is false nothing here touches Bluetooth or addresses.

use std::sync::Arc;

use blueroute_core::{
    CoreError, ErrorKind, Ipv4AddressPool, NetworkId, ensure_ipv4_segment_available,
};
use blueroute_linux::{
    BackendFuture, BluetoothBackend, BluezBackend, InterfaceAddress, IpNetworkBackend,
    IpNetworkObservationBackend, NetworkManagerBackend, NetworkStateBackend, PeerHandle,
};

use crate::join_network::{
    RetainedLinks, connect_managed_carrier, connect_managed_panu, managed_panu_lease,
    require_hardware_verified, start_supervised_control,
};
use crate::{
    ClientHost, ClientRuntime, ControlSupervisors, ControlTransport, IsolatedClient,
    JoinControlConfig, JoinIpLease, JoinPanLink, ObservedClient, PeerLocator, PinnedControlTlsPeer,
};

pub struct SystemClientRuntime {
    pool: Ipv4AddressPool,
    locator: Arc<dyn PeerLocator>,
    control: JoinControlConfig,
    supervisors: Arc<ControlSupervisors>,
    retained: RetainedLinks,
    hardware_verified: bool,
    /// Routes mode (P9-004 T7c): the link is a bare carrier and the address lives on a MACVLAN
    /// in the route worker's namespace. Chosen once, when the runtime is built.
    routes: Option<IsolatedClient>,
}

impl SystemClientRuntime {
    pub(crate) fn new(
        pool: Ipv4AddressPool,
        locator: Arc<dyn PeerLocator>,
        control: JoinControlConfig,
        supervisors: Arc<ControlSupervisors>,
        retained: RetainedLinks,
        hardware_verified: bool,
    ) -> Self {
        Self {
            pool,
            locator,
            control,
            supervisors,
            retained,
            hardware_verified,
            routes: None,
        }
    }

    /// Run in routes mode: carriers without addresses, and the address in the namespace.
    pub(crate) fn with_routes(mut self, routes: IsolatedClient) -> Self {
        self.routes = Some(routes);
        self
    }

    /// The client's address in the namespace on the segment `hub` hosts. Idempotent; another
    /// hub or address on the uplink is refused (the client detaches first).
    fn attach_uplink(
        &self,
        network: NetworkId,
        hub: blueroute_core::NodeId,
        link: &JoinPanLink,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> Result<JoinIpLease, CoreError> {
        let routes = self
            .routes
            .as_ref()
            .ok_or_else(|| CoreError::new(ErrorKind::InvalidState, "isolated routing is not on"))?;
        let star =
            blueroute_core::star_addresses(network, self.pool, segment, self.control.local.node())?;
        routes.attach(network, hub, link.interface(), star.client)
    }

    /// The addresses `observe` reports: NetworkManager's live ones, or in routes mode the
    /// namespace's uplink reported on the carrier it rides on.
    fn routes_owned_addresses(
        &self,
        network: NetworkId,
        carrier: Option<&blueroute_linux::NetworkInterfaceHandle>,
    ) -> Option<Result<Vec<InterfaceAddress>, CoreError>> {
        self.routes
            .as_ref()
            .map(|routes| routes.observed(network, carrier))
    }

    /// The control transport: the route worker's in routes mode, else the host namespace's.
    fn transport_for(
        &self,
        network: NetworkId,
        hub: blueroute_core::NodeId,
    ) -> Arc<dyn ControlTransport> {
        match &self.routes {
            Some(routes) => routes.transport(network, hub),
            None => Arc::new(crate::HostNamespaceTransport),
        }
    }

    fn require_open(&self) -> Result<(), CoreError> {
        require_hardware_verified(self.hardware_verified)
    }

    /// Connect `host`: an addressed PANU link, or in routes mode a bare carrier.
    async fn connect(
        &self,
        network: NetworkId,
        node: blueroute_core::NodeId,
        segment: Option<blueroute_core::IpPrefix>,
        host: PeerHandle,
    ) -> Result<JoinPanLink, CoreError> {
        if let Some(routes) = &self.routes {
            // The worker exists before the carrier comes up (design rule 5).
            routes.ensure_worker(network)?;
            connect_managed_carrier(self.pool, network, node, segment, host).await
        } else {
            connect_managed_panu(self.pool, network, node, segment, host).await
        }
    }
}

impl ClientRuntime for SystemClientRuntime {
    fn local_node(&self) -> blueroute_core::NodeId {
        self.control.local.node()
    }

    fn adapter_ready(&self) -> BackendFuture<'_, bool> {
        Box::pin(async {
            let bluez = BluezBackend::connect_system().await?;
            Ok(bluez
                .adapters()
                .await?
                .iter()
                .any(|adapter| adapter.powered))
        })
    }

    fn observe(
        &self,
        network: NetworkId,
        hint: Option<PeerHandle>,
    ) -> BackendFuture<'_, ObservedClient> {
        Box::pin(async move {
            let network_manager = NetworkManagerBackend::connect_system().await?;
            let mut owned_addresses: Vec<InterfaceAddress> = Vec::new();
            // A carrier has no address in NetworkManager, so routes mode looks in the
            // namespace instead, once the link is known (below).
            if self.routes.is_none() {
                for address in network_manager.addresses().await? {
                    // A profile can still list an address removed from the interface by hand;
                    // only a live one is this link's lease (RIG-24, as RIG-18 on a host).
                    if address.owner == network && network_manager.address_is_live(&address).await?
                    {
                        owned_addresses.push(address);
                    }
                }
            }
            let owned_profile = network_manager
                .network_connections()
                .await?
                .iter()
                .any(|connection| connection.owner == Some(network));
            // Without a recorded device there is nothing to look at; the locator takes over.
            let panu = match hint {
                Some(peer) => {
                    BluezBackend::connect_system()
                        .await?
                        .observe_panu(&peer)
                        .await?
                }
                None => None,
            };
            if let Some(addresses) = self.routes_owned_addresses(
                network,
                panu.as_ref().map(|attachment| &attachment.interface),
            ) {
                owned_addresses = addresses?;
            }
            Ok(ObservedClient {
                panu,
                owned_addresses,
                owned_profile,
            })
        })
    }

    fn lease_segment_free(
        &self,
        network: NetworkId,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, bool> {
        Box::pin(async move {
            let star = blueroute_core::star_addresses(
                network,
                self.pool,
                segment,
                self.control.local.node(),
            )?;
            let active = NetworkManagerBackend::connect_system()
                .await?
                .active_ipv4_prefixes()
                .await?;
            match ensure_ipv4_segment_available(star.segment, active) {
                Ok(()) => Ok(true),
                Err(error) if error.kind() == ErrorKind::AddressConflict => Ok(false),
                Err(error) => Err(error),
            }
        })
    }

    fn reestablish_panu(
        &self,
        network: NetworkId,
        hint: Option<PeerHandle>,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinPanLink> {
        Box::pin(async move {
            self.require_open()?;
            // The recorded device first: it is a hint, connecting to it proves nothing (the
            // pinned handshake does). A stale hint just fails over to the locator.
            let node = self.control.local.node();
            // A member hub (T6d3c3): its radio is the only way to it; the locator finds only
            // the network's first host.
            if segment.is_some() {
                let hint = hint.ok_or_else(|| {
                    CoreError::new(
                        ErrorKind::PanFailure,
                        "no device is known for the member hub's radio",
                    )
                })?;
                return self.connect(network, node, segment, hint).await;
            }
            if let Some(hint) = hint
                && let Ok(link) = self.connect(network, node, None, hint).await
            {
                return Ok(link);
            }
            let host = self.locator.locate(network).await?;
            self.connect(network, node, None, host).await
        })
    }

    fn apply_lease(
        &self,
        network: NetworkId,
        link: &JoinPanLink,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinIpLease> {
        let link = link.clone();
        Box::pin(async move {
            self.require_open()?;
            if self.routes.is_some() {
                // The address goes on a segment the hub hosts; only `apply_lease_for` knows it.
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "isolated routing needs the host to name the segment for the client's address",
                ));
            }
            // NetworkManager put the address up with the link (RIG-05); confirm it is there.
            managed_panu_lease(
                self.pool,
                network,
                self.control.local.node(),
                segment,
                &link,
            )
            .await
        })
    }

    fn apply_lease_for(
        &self,
        network: NetworkId,
        host: ClientHost,
        link: &JoinPanLink,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinIpLease> {
        let link = link.clone();
        Box::pin(async move {
            self.require_open()?;
            if self.routes.is_some() {
                return self.attach_uplink(network, host.node, &link, segment);
            }
            self.apply_lease(network, &link, segment).await
        })
    }

    fn adopt_lease(
        &self,
        network: NetworkId,
        link: &JoinPanLink,
        address: InterfaceAddress,
    ) -> JoinIpLease {
        if self.routes.is_some()
            && let Ok(lease) = IsolatedClient::lease(network, link.interface(), address.prefix)
        {
            return lease;
        }
        JoinIpLease::new(address)
    }

    fn start_supervisor(
        &self,
        network: NetworkId,
        host: ClientHost,
        link: JoinPanLink,
        lease: JoinIpLease,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            self.require_open()?;
            // The pin comes from the member stores, never from the connection or the hint.
            let expected = PinnedControlTlsPeer::new(network, host.node, host.fingerprint)
                .map_err(|error| {
                    CoreError::with_diagnostic(
                        ErrorKind::AuthenticationFailed,
                        "the approved host identity cannot be pinned",
                        error.to_string(),
                    )
                })?;
            let attachment = link.attachment().clone();
            let transport = self.transport_for(network, host.node);
            start_supervised_control(
                &self.supervisors,
                self.control.clone(),
                self.pool,
                expected,
                link,
                lease,
                segment,
                transport,
            )
            .await?;
            if let Ok(mut retained) = self.retained.lock() {
                retained.insert(network, attachment);
            }
            Ok(())
        })
    }

    fn radio_peer(&self, radio: [u8; 6]) -> BackendFuture<'_, Option<PeerHandle>> {
        Box::pin(async move {
            let bluez = BluezBackend::connect_system().await?;
            let adapter = blueroute_linux::select_hosting_adapter(&bluez.adapters().await?)?;
            let name = adapter.as_str().rsplit('/').next().unwrap_or_default();
            let device = blueroute_linux::BridgedClient {
                adapter: name.to_owned(),
                peer: radio,
            }
            .device()?;
            // Reading the device fails when BlueZ has no object for it: nothing to dial. The
            // connect itself refuses a device whose services lack the network host (RIG-21).
            bluez.offers_nap(&device).await?;
            Ok(Some(device))
        })
    }

    fn release_link(&self, network: NetworkId) -> BackendFuture<'_, ()> {
        Box::pin(async move {
            self.require_open()?;
            // A client detaches the uplink before it drops the carrier; a failed detach is
            // retried, never skipped.
            if let Some(routes) = &self.routes {
                routes.detach(network)?;
            }
            NetworkManagerBackend::connect_system()
                .await?
                .remove_owned_panu(network)
                .await?;
            if let Ok(mut retained) = self.retained.lock() {
                retained.remove(&network);
            }
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use blueroute_core::{NodeCapabilities, NodeId};
    use blueroute_linux::{NetworkInterfaceHandle, NetworkMembershipStore, PanAttachment, PanRole};
    use blueroute_protocol::peer_pin::SpkiSha256;
    use blueroute_protocol::session::ControlSessionRegistry;

    use super::*;
    use crate::client_isolated::test_support::{FakeWorker, client};
    use crate::topology_exchange::segment_id;
    use crate::{
        ControlTlsIdentityStore, DurablePeerTrustOperations, LinuxJoinRuntime, PeerPinStore,
    };

    /// The configuration plus the guard of its private temporary directory, which the caller
    /// keeps alive for the whole test so the directory is removed even if the test panics.
    fn control(label: &str) -> (tempfile::TempDir, JoinControlConfig) {
        let temp = tempfile::Builder::new()
            .prefix(&format!("blueroute-client-runtime-{label}-"))
            .tempdir()
            .unwrap();
        let root = temp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        let local = NodeId::from_bytes([0x71; 16]);
        let config = JoinControlConfig {
            local: Arc::new(
                ControlTlsIdentityStore::new(root.join("identity"))
                    .load_or_create(local)
                    .unwrap(),
            ),
            trust: Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
                NetworkMembershipStore::new(root.join("memberships")),
                PeerPinStore::new(root.join("pins")),
            )),
            registry: Arc::new(Mutex::new(ControlSessionRegistry::new())),
            capabilities: NodeCapabilities::default(),
            peers: crate::AuthenticatedControlPeers::default(),
        };
        (temp, config)
    }

    fn link() -> JoinPanLink {
        let peer = PeerHandle::new("/org/bluez/hci0/dev_AA_00_00_00_00_01").unwrap();
        JoinPanLink::new(
            peer.clone(),
            PanAttachment {
                role: PanRole::Panu,
                interface: NetworkInterfaceHandle::new("bnep0").unwrap(),
                peer: Some(peer),
            },
        )
        .unwrap()
    }

    fn routes_runtime(
        label: &str,
        worker: &Arc<FakeWorker>,
    ) -> (tempfile::TempDir, SystemClientRuntime) {
        let (temp, control) = control(label);
        let runtime = LinuxJoinRuntime::default()
            .with_control(control)
            .with_routes(client(worker))
            .client_runtime()
            .expect("control configured");
        (temp, runtime)
    }

    fn hub() -> NodeId {
        NodeId::from_bytes([0x75; 16])
    }

    #[test]
    fn in_routes_mode_the_address_goes_on_the_hubs_segment_with_a_carrier_lease() {
        let worker = Arc::new(FakeWorker::default());
        let (_temp, runtime) = routes_runtime("attach", &worker);
        let network = NetworkId::from_bytes([0x72; 16]);
        let lease = runtime
            .attach_uplink(network, hub(), &link(), None)
            .unwrap();
        let star = blueroute_core::star_addresses(
            network,
            runtime.pool,
            None,
            runtime.control.local.node(),
        )
        .unwrap();
        assert_eq!(lease.address().prefix, star.client);
        assert_eq!(lease.carrier().as_str(), "bnep0");
        assert_ne!(lease.interface().as_str(), "bnep0");
        let attached = worker.attached.lock().unwrap().clone();
        assert_eq!(attached.len(), 1);
        assert_eq!(attached[0].segment, segment_id(network, hub()));
        assert_eq!(attached[0].address, star.client);
    }

    #[test]
    fn without_routes_mode_there_is_no_uplink_to_attach_and_nothing_is_reported_from_a_namespace() {
        let (_temp, control) = control("default-mode");
        let runtime = LinuxJoinRuntime::default()
            .with_control(control)
            .client_runtime()
            .expect("control configured");
        let network = NetworkId::from_bytes([0x72; 16]);
        let error = runtime
            .attach_uplink(network, hub(), &link(), None)
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert!(runtime.routes_owned_addresses(network, None).is_none());
        // The default lease is the address as NetworkManager lists it, on the link itself.
        let address = InterfaceAddress {
            interface: NetworkInterfaceHandle::new("bnep0").unwrap(),
            prefix: blueroute_core::IpPrefix::new("192.168.77.2".parse().unwrap(), 24).unwrap(),
            owner: network,
        };
        let lease = runtime.adopt_lease(network, &link(), address.clone());
        assert_eq!(lease.address(), &address);
        assert_eq!(lease.carrier().as_str(), "bnep0");
    }

    #[test]
    fn the_namespace_uplink_is_reported_on_its_carrier_and_adopted_as_a_carrier_lease() {
        let worker = Arc::new(FakeWorker::default());
        let (_temp, runtime) = routes_runtime("observe", &worker);
        let network = NetworkId::from_bytes([0x72; 16]);
        runtime
            .attach_uplink(network, hub(), &link(), None)
            .unwrap();
        let carrier = NetworkInterfaceHandle::new("bnep0").unwrap();
        let reported = runtime
            .routes_owned_addresses(network, Some(&carrier))
            .expect("routes mode")
            .unwrap();
        assert_eq!(reported.len(), 1);
        assert_eq!(reported[0].interface, carrier);
        // Adopting what `observe` reported gives the lease the attach made.
        let adopted = runtime.adopt_lease(network, &link(), reported[0].clone());
        assert_eq!(adopted.carrier(), &carrier);
        assert_eq!(adopted.address().prefix, reported[0].prefix);
        assert_ne!(adopted.interface(), &carrier);
        // With no worker running, observing fails closed rather than reporting nothing.
        let stopped = LinuxJoinRuntime::default()
            .with_control(control("stopped").1)
            .with_routes(IsolatedClient::new(
                Arc::new(|| None),
                Arc::new(crate::topology_route_owner::test_support::FakeWorkers::default()),
            ))
            .client_runtime()
            .unwrap();
        assert!(
            stopped
                .routes_owned_addresses(network, Some(&carrier))
                .unwrap()
                .is_err()
        );
    }

    #[test]
    fn in_routes_mode_the_control_dial_goes_through_the_worker() {
        let worker = Arc::new(FakeWorker::default());
        let (_temp, runtime) = routes_runtime("transport", &worker);
        let network = NetworkId::from_bytes([0x72; 16]);
        let interface = NetworkInterfaceHandle::new("bnep0").unwrap();
        let dial = crate::ControlDial {
            source: "192.168.77.2".parse().unwrap(),
            endpoint: "192.168.77.1:1".parse().unwrap(),
            interface: &interface,
            deadline: std::time::Instant::now(),
        };
        let _ = runtime.transport_for(network, hub()).connect(dial);
        assert_eq!(*worker.dials.lock().unwrap(), 1);
    }

    #[test]
    fn a_closed_gate_leaves_the_uplink_alone_in_routes_mode_too() {
        let worker = Arc::new(FakeWorker::default());
        let (_temp, runtime) = routes_runtime("closed-routes", &worker);
        let network = NetworkId::from_bytes([0x72; 16]);
        runtime
            .attach_uplink(network, hub(), &link(), None)
            .unwrap();
        let host = ClientHost {
            node: hub(),
            fingerprint: SpkiSha256::from_verified_certificate_digest([0x74; 32]).unwrap(),
        };
        let error =
            futures_lite::future::block_on(runtime.apply_lease_for(network, host, &link(), None))
                .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::CapabilityUnavailable);
        let error = futures_lite::future::block_on(runtime.release_link(network)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::CapabilityUnavailable);
        assert_eq!(worker.attached.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_worker_that_cannot_start_fails_a_reconnect_before_the_carrier_is_touched() {
        let worker = Arc::new(FakeWorker::default());
        let workers = Arc::new(crate::topology_route_owner::test_support::FakeWorkers::default());
        *workers.fail_ensure.lock().unwrap() = true;
        let (_temp, control) = control("ensure-fails");
        let mut runtime = LinuxJoinRuntime::default()
            .with_control(control)
            .with_routes(crate::client_isolated::test_support::client_with(
                &worker, &workers,
            ))
            .client_runtime()
            .expect("control configured");
        runtime.hardware_verified = true;
        let network = NetworkId::from_bytes([0x72; 16]);
        let segment = blueroute_core::IpPrefix::new("10.201.9.0".parse().unwrap(), 24).unwrap();
        let hint = PeerHandle::new("/org/bluez/hci0/dev_AA_00_00_00_00_01").unwrap();
        let error = futures_lite::future::block_on(runtime.reestablish_panu(
            network,
            Some(hint),
            Some(segment),
        ))
        .map(|_| ())
        .unwrap_err();
        assert_eq!(error.message(), "no worker");
        assert_eq!(workers.calls().len(), 1);
    }

    #[test]
    fn without_a_control_configuration_there_is_no_client_runtime() {
        assert!(LinuxJoinRuntime::default().client_runtime().is_none());
    }

    #[test]
    fn every_mutating_call_is_refused_while_the_gate_is_closed_and_touches_nothing() {
        let (_temp, control) = control("closed");
        let runtime = LinuxJoinRuntime::default()
            .with_control(control)
            .client_runtime()
            .expect("control configured");
        let network = NetworkId::from_bytes([0x72; 16]);
        let host = ClientHost {
            node: NodeId::from_bytes([0x73; 16]),
            fingerprint: SpkiSha256::from_verified_certificate_digest([0x74; 32]).unwrap(),
        };
        let refusals = [
            futures_lite::future::block_on(runtime.reestablish_panu(network, None, None))
                .map(|_| ())
                .unwrap_err(),
            futures_lite::future::block_on(runtime.apply_lease(network, &link(), None))
                .map(|_| ())
                .unwrap_err(),
            futures_lite::future::block_on(runtime.start_supervisor(
                network,
                host,
                link(),
                JoinIpLease::new(InterfaceAddress {
                    interface: NetworkInterfaceHandle::new("bnep0").unwrap(),
                    prefix:
                        blueroute_core::IpPrefix::new("192.168.77.2".parse().unwrap(), 24).unwrap(),
                    owner: network,
                }),
                None,
            ))
            .unwrap_err(),
            futures_lite::future::block_on(runtime.release_link(network)).unwrap_err(),
        ];
        for error in refusals {
            assert_eq!(error.kind(), ErrorKind::CapabilityUnavailable);
        }
        assert!(runtime.supervisors.state(network).is_none());
    }
}
