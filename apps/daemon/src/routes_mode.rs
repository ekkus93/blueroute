//! Routes mode as the daemon builds it (P9-004 T7c, slice 4b).
//!
//! One route owner serves both ends of a node: the host runtime's address handling and the
//! client runtimes' uplink handling. Both reach the worker only through the owner's current
//! worker, so with no worker running every operation fails and none falls back to the host
//! namespace, and both start and stop it through the owner, so neither depends on the 5 second
//! tick. The mode is chosen once, when the daemon starts.

//!
//! A network whose host address is still on its NetworkManager bridge from the default mode is
//! reported at start-up and refused here (design rule 2): the same address on the bridge and on
//! the MACVLAN riding on it would answer for one IP twice. Leave still works, because it removes
//! by observed ownership, never through the worker. A client's PANU profile needs no such
//! refusal: connecting it rewrites the profile in place in either mode.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use blueroute_core::{CoreError, ErrorKind, NetworkId, NodeId};
use blueroute_linux::{InterfaceAddress, NetworkManagerBackend};

use crate::single_star::bridge_name;
use crate::{
    HostAddressBackend, HostAddressing, HostAttachments, HostAttachmentsSource, IsolatedClient,
    IsolatedControl, IsolatedControlSource, RouteOwner, RouteWorkerHandle, RouteWorkers,
};

/// The networks routes mode refuses to start for, because their state is from the other mode.
#[derive(Default)]
pub struct ModeMismatches {
    networks: Mutex<Vec<NetworkId>>,
    /// The start-up observation failed, so nothing can be shown to be clean.
    unobserved: AtomicBool,
}

impl ModeMismatches {
    /// Whether routes mode must refuse to start for `network`.
    pub fn refuses(&self, network: NetworkId) -> bool {
        self.unobserved.load(Ordering::SeqCst)
            || self
                .networks
                .lock()
                .map(|networks| networks.contains(&network))
                // A poisoned record is not known to be clean.
                .unwrap_or(true)
    }

    fn record(&self, found: &[NetworkId]) {
        if let Ok(mut networks) = self.networks.lock() {
            for network in found {
                if !networks.contains(network) {
                    networks.push(*network);
                }
            }
        }
    }

    fn block_all(&self) {
        self.unobserved.store(true, Ordering::SeqCst);
    }
}

/// The networks whose host address is on their own bridge profile: left from the default mode.
/// A client's address is on a PANU link, which reconnecting rewrites, so it is not one.
fn host_addresses_on_bridges(owned: &[InterfaceAddress]) -> Vec<NetworkId> {
    let mut found = Vec::new();
    for address in owned {
        let on_own_bridge =
            bridge_name(address.owner).is_ok_and(|bridge| bridge == address.interface);
        if on_own_bridge && !found.contains(&address.owner) {
            found.push(address.owner);
        }
    }
    found
}

/// The owner's worker lifecycle with the mismatch refusal in front of starting. Stopping is
/// never refused, so a leave still finishes.
struct GuardedWorkers {
    inner: Arc<dyn RouteWorkers>,
    mismatches: Arc<ModeMismatches>,
}

impl RouteWorkers for GuardedWorkers {
    fn ensure(&self, network: NetworkId) -> Result<(), CoreError> {
        if self.mismatches.refuses(network) {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "this network's address is still on its NetworkManager bridge from the default \
                 mode; leave the network and set it up again with routing on",
            ));
        }
        self.inner.ensure(network)
    }

    fn release(&self, network: NetworkId) -> Result<(), CoreError> {
        self.inner.release(network)
    }
}

/// The two ends of routes mode, built from one owner.
#[derive(Clone)]
pub struct RoutesMode {
    /// For the host runtime.
    pub host: HostAddressing,
    /// For the join and client runtimes.
    pub client: IsolatedClient,
    /// What start-up found left from the default mode.
    pub mismatches: Arc<ModeMismatches>,
}

impl RoutesMode {
    pub fn new<W>(owner: Arc<RouteOwner<W>>, node: NodeId) -> Self
    where
        W: RouteWorkerHandle + HostAttachments + IsolatedControl,
    {
        let mismatches = Arc::new(ModeMismatches::default());
        let workers: Arc<dyn RouteWorkers> = Arc::new(GuardedWorkers {
            inner: owner.clone(),
            mismatches: mismatches.clone(),
        });
        let host_source: HostAttachmentsSource = {
            let owner = owner.clone();
            Arc::new(move || {
                owner
                    .current()
                    .map(|worker| worker as Arc<dyn HostAttachments>)
            })
        };
        let control_source: IsolatedControlSource = {
            let owner = owner.clone();
            Arc::new(move || {
                owner
                    .current()
                    .map(|worker| worker as Arc<dyn IsolatedControl>)
            })
        };
        Self {
            host: HostAddressing::isolated(node, host_source, workers.clone()),
            client: IsolatedClient::new(control_source, workers),
            mismatches,
        }
    }

    /// Look for host addresses left on bridges and refuse to start routing for those networks.
    /// Returns how many networks were found. Nothing is changed.
    pub async fn observe_startup(
        &self,
        network_manager: &impl HostAddressBackend,
    ) -> Result<usize, CoreError> {
        match network_manager.addresses().await {
            Ok(owned) => {
                let found = host_addresses_on_bridges(&owned);
                self.mismatches.record(&found);
                Ok(found.len())
            }
            Err(error) => {
                // Nothing can be shown to be clean, so nothing starts until the next start-up.
                self.mismatches.block_all();
                Err(error)
            }
        }
    }

    /// `observe_startup` against the real NetworkManager, reporting what it finds.
    pub async fn check_at_startup(&self) {
        let observed = match NetworkManagerBackend::connect_system().await {
            Ok(network_manager) => self.observe_startup(&network_manager).await,
            Err(error) => {
                self.mismatches.block_all();
                Err(error)
            }
        };
        let (outcome, count, class) = match observed {
            Ok(0) => return,
            Ok(count) => ("refused", count, None),
            Err(error) => ("failed", 0, Some(format!("{:?}", error.kind()))),
        };
        eprintln!(
            "{}",
            serde_json::json!({
                "component": "routes_mode",
                "event": "startup_mode_mismatch",
                "outcome": outcome,
                "networks": count,
                "failure_class": class,
            })
        );
    }
}

#[cfg(test)]
mod tests {
    use std::net::{SocketAddrV4, TcpStream};
    use std::time::Instant;

    use blueroute_core::{CoreError, ErrorKind, NetworkId, SegmentId};
    use blueroute_linux::{LocalSegmentAttachment, NetworkInterfaceHandle};

    use super::*;
    use crate::ObservedControlListener;

    /// A worker that does nothing, to show the sources follow the owner's current worker.
    struct Idle(NetworkId);

    impl RouteWorkerHandle for Idle {
        fn network(&self) -> NetworkId {
            self.0
        }

        fn stop(&self) -> Result<(), CoreError> {
            Ok(())
        }
    }

    impl HostAttachments for Idle {
        fn attach_bridge(
            &self,
            _bridge: &NetworkInterfaceHandle,
            _attachment: LocalSegmentAttachment,
        ) -> Result<(), CoreError> {
            Ok(())
        }

        fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
            Ok(Vec::new())
        }

        fn detach(&self, _segment: SegmentId) -> Result<(), CoreError> {
            Ok(())
        }

        fn endpoint(&self, _segment: SegmentId) -> Result<Option<SocketAddrV4>, CoreError> {
            Ok(None)
        }

        fn bind_listener(
            &self,
            _segment: SegmentId,
        ) -> Result<Option<ObservedControlListener>, CoreError> {
            Ok(None)
        }
    }

    impl IsolatedControl for Idle {
        fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
            Ok(Vec::new())
        }

        fn attach_carrier(
            &self,
            _carrier: &NetworkInterfaceHandle,
            _attachment: LocalSegmentAttachment,
        ) -> Result<(), CoreError> {
            Ok(())
        }

        fn detach(&self, _segment: SegmentId) -> Result<(), CoreError> {
            Ok(())
        }

        fn dial(
            &self,
            _segment: SegmentId,
            _endpoint: SocketAddrV4,
            _deadline: Instant,
        ) -> Result<TcpStream, CoreError> {
            Err(CoreError::new(ErrorKind::PanFailure, "idle"))
        }
    }

    fn network() -> NetworkId {
        NetworkId::from_bytes([0x91; 16])
    }

    #[test]
    fn both_ends_see_no_worker_until_the_owner_has_one_and_start_and_stop_it_through_it() {
        let owner = Arc::new(RouteOwner::new(|network| Ok(Idle(network))));
        let mode = RoutesMode::new(owner.clone(), NodeId::from_bytes([0x92; 16]));
        // No worker: both ends fail closed instead of falling back to the host namespace.
        assert!(mode.host.route_worker(network()).is_err());
        assert!(mode.client.observed(network(), None).is_err());
        // A create or join asks for the worker, from either end, and both then see it.
        mode.host.require_worker(network()).unwrap();
        assert!(owner.current().is_some());
        assert!(mode.host.route_worker(network()).unwrap().is_some());
        assert!(mode.client.observed(network(), None).unwrap().is_empty());
        mode.client.ensure_worker(network()).unwrap();
        // A leave stops it through the owner, and both ends see none again.
        mode.client.release_worker_after(network(), Ok(())).unwrap();
        assert!(owner.current().is_none());
        assert!(mode.host.route_worker(network()).is_err());
    }

    use blueroute_core::IpPrefix;
    use blueroute_linux::BackendFuture;

    /// NetworkManager as it lists owned addresses, or fails to.
    struct Listing(Result<Vec<InterfaceAddress>, CoreError>);

    impl HostAddressBackend for Listing {
        fn addresses(&self) -> BackendFuture<'_, Vec<InterfaceAddress>> {
            let listed = self.0.clone();
            Box::pin(async move { listed })
        }

        fn ensure_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn remove_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn address_is_live<'a>(
            &'a self,
            _address: &'a InterfaceAddress,
        ) -> BackendFuture<'a, bool> {
            Box::pin(async { Ok(true) })
        }
    }

    fn on(network: NetworkId, interface: &str) -> InterfaceAddress {
        InterfaceAddress {
            owner: network,
            interface: NetworkInterfaceHandle::new(interface).unwrap(),
            prefix: IpPrefix::new("10.201.9.1".parse().unwrap(), 24).unwrap(),
        }
    }

    fn other() -> NetworkId {
        NetworkId::from_bytes([0x93; 16])
    }

    fn block<T>(future: impl std::future::Future<Output = T>) -> T {
        futures_lite::future::block_on(future)
    }

    #[test]
    fn only_a_host_address_on_its_own_bridge_is_a_mismatch_not_a_client_address() {
        let bridge = bridge_name(network()).unwrap();
        let found = host_addresses_on_bridges(&[
            on(network(), bridge.as_str()),
            on(other(), "bnep0"),
            // Another network's bridge name on this network's address is not this network's.
            on(other(), bridge.as_str()),
        ]);
        assert_eq!(found, [network()]);
        assert!(host_addresses_on_bridges(&[]).is_empty());
    }

    #[test]
    fn a_network_left_from_the_default_mode_is_refused_and_leave_still_works() {
        let owner = Arc::new(RouteOwner::new(|network| Ok(Idle(network))));
        let mode = RoutesMode::new(owner.clone(), NodeId::from_bytes([0x92; 16]));
        let bridge = bridge_name(network()).unwrap();
        let listing = Listing(Ok(vec![on(network(), bridge.as_str())]));
        assert_eq!(block(mode.observe_startup(&listing)).unwrap(), 1);
        // Neither end starts a worker for it, and nothing was started behind their back.
        let host = mode.host.require_worker(network()).unwrap_err();
        assert_eq!(host.kind(), ErrorKind::InvalidState);
        let client = mode.client.ensure_worker(network()).unwrap_err();
        assert_eq!(client.kind(), ErrorKind::InvalidState);
        assert!(owner.current().is_none());
        // A leave is never refused: it stops by observed ownership, and the worker, if any.
        mode.host.release_worker_after(network(), Ok(())).unwrap();
        mode.client.release_worker_after(network(), Ok(())).unwrap();
        // Another network is not affected.
        mode.host.require_worker(other()).unwrap();
        assert_eq!(owner.current().unwrap().network(), other());
    }

    #[test]
    fn a_clean_start_up_refuses_nothing() {
        let owner = Arc::new(RouteOwner::new(|network| Ok(Idle(network))));
        let mode = RoutesMode::new(owner, NodeId::from_bytes([0x92; 16]));
        let listing = Listing(Ok(vec![on(network(), "bnep0")]));
        assert_eq!(block(mode.observe_startup(&listing)).unwrap(), 0);
        mode.host.require_worker(network()).unwrap();
    }

    #[test]
    fn when_start_up_cannot_look_nothing_is_shown_clean_and_nothing_starts() {
        let owner = Arc::new(RouteOwner::new(|network| Ok(Idle(network))));
        let mode = RoutesMode::new(owner.clone(), NodeId::from_bytes([0x92; 16]));
        let listing = Listing(Err(CoreError::new(
            ErrorKind::NetworkBackendUnavailable,
            "NetworkManager is not running",
        )));
        assert!(block(mode.observe_startup(&listing)).is_err());
        assert_eq!(
            mode.host.require_worker(network()).unwrap_err().kind(),
            ErrorKind::InvalidState
        );
        assert!(mode.client.ensure_worker(other()).is_err());
        assert!(owner.current().is_none());
        // Leaving is still allowed.
        mode.host.release_worker_after(network(), Ok(())).unwrap();
    }
}
