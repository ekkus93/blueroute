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
    RetainedLinks, connect_managed_panu, managed_panu_lease, require_hardware_verified,
    start_supervised_control,
};
use crate::{
    ClientHost, ClientRuntime, ControlSupervisors, JoinControlConfig, JoinIpLease, JoinPanLink,
    ObservedClient, PeerLocator, PinnedControlTlsPeer,
};

pub struct SystemClientRuntime {
    pool: Ipv4AddressPool,
    locator: Arc<dyn PeerLocator>,
    control: JoinControlConfig,
    supervisors: Arc<ControlSupervisors>,
    retained: RetainedLinks,
    hardware_verified: bool,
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
        }
    }

    fn require_open(&self) -> Result<(), CoreError> {
        require_hardware_verified(self.hardware_verified)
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
            for address in network_manager.addresses().await? {
                // A profile can still list an address removed from the interface by hand; only
                // a live one is this link's lease (RIG-24, as RIG-18 on a host).
                if address.owner == network && network_manager.address_is_live(&address).await? {
                    owned_addresses.push(address);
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
                return connect_managed_panu(self.pool, network, node, segment, hint).await;
            }
            if let Some(hint) = hint
                && let Ok(link) = connect_managed_panu(self.pool, network, node, None, hint).await
            {
                return Ok(link);
            }
            let host = self.locator.locate(network).await?;
            connect_managed_panu(self.pool, network, node, None, host).await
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
            start_supervised_control(
                &self.supervisors,
                self.control.clone(),
                self.pool,
                expected,
                link,
                lease,
                segment,
                Arc::new(crate::HostNamespaceTransport),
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
