//! Where a hosting node's planned address lives (P9-004 T7c, slice 1).
//!
//! By default the address sits on the owned NetworkManager bridge profile. In routes mode the
//! bridge stays a layer 2 carrier and the address belongs to a MACVLAN the route worker creates
//! in its private namespace (see `docs/P9-004-T7C-ATTACHMENT-DESIGN.md`). The mode is chosen
//! once, when the runtime is built, and never mixed: with routes mode on and no worker running,
//! every operation fails instead of falling back to the host namespace.

use std::net::SocketAddrV4;
use std::sync::Arc;

use blueroute_core::{CoreError, ErrorKind, NetworkId, NodeId, SegmentId};
use blueroute_linux::{
    BackendFuture, InterfaceAddress, IpNetworkBackend, LocalSegmentAttachment,
    NetworkInterfaceHandle, NetworkManagerBackend,
};

use crate::topology_exchange::segment_id;
use crate::{ObservedControlListener, RouteWorkers};

/// The NetworkManager operations the default mode needs, so tests can prove the isolated mode
/// never calls them.
pub trait HostAddressBackend: Sync {
    fn addresses(&self) -> BackendFuture<'_, Vec<InterfaceAddress>>;
    fn ensure_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()>;
    fn remove_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()>;
    fn address_is_live<'a>(&'a self, address: &'a InterfaceAddress) -> BackendFuture<'a, bool>;
}

impl HostAddressBackend for NetworkManagerBackend {
    fn addresses(&self) -> BackendFuture<'_, Vec<InterfaceAddress>> {
        IpNetworkBackend::addresses(self)
    }

    fn ensure_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()> {
        IpNetworkBackend::ensure_address(self, address)
    }

    fn remove_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()> {
        IpNetworkBackend::remove_address(self, address)
    }

    fn address_is_live<'a>(&'a self, address: &'a InterfaceAddress) -> BackendFuture<'a, bool> {
        Box::pin(NetworkManagerBackend::address_is_live(self, address))
    }
}

/// What a running route worker offers the host runtime. The real implementation is the worker;
/// tests use a fake, since observing a bridge and creating a MACVLAN need the kernel.
pub trait HostAttachments: Send + Sync {
    /// Observe `bridge` as a carrier now and give it `attachment`'s address in the namespace.
    fn attach_bridge(
        &self,
        bridge: &NetworkInterfaceHandle,
        attachment: LocalSegmentAttachment,
    ) -> Result<(), CoreError>;
    /// The attachments that exist in the namespace and are still live.
    fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError>;
    fn detach(&self, segment: SegmentId) -> Result<(), CoreError>;
    /// The segment's control endpoint when its attachment is live.
    fn endpoint(&self, segment: SegmentId) -> Result<Option<SocketAddrV4>, CoreError>;
    /// Observe the segment's address and bind the control listener to it in one step.
    fn bind_listener(
        &self,
        segment: SegmentId,
    ) -> Result<Option<ObservedControlListener>, CoreError>;
}

/// The route worker and the segment this node hosts, for observing and binding.
pub struct IsolatedHost {
    worker: Arc<dyn HostAttachments>,
    segment: SegmentId,
}

impl IsolatedHost {
    pub fn endpoint(&self) -> Result<Option<SocketAddrV4>, CoreError> {
        self.worker.endpoint(self.segment)
    }

    pub fn bind_listener(&self) -> Result<Option<ObservedControlListener>, CoreError> {
        self.worker.bind_listener(self.segment)
    }
}

/// The current worker, or `None` when none is running.
pub type HostAttachmentsSource = Arc<dyn Fn() -> Option<Arc<dyn HostAttachments>> + Send + Sync>;

#[derive(Clone, Default)]
pub enum HostAddressing {
    /// The address is on the owned NetworkManager bridge profile.
    #[default]
    NetworkManager,
    /// The address is on a MACVLAN in the route worker's namespace.
    Isolated {
        node: NodeId,
        source: HostAttachmentsSource,
        /// Starts the worker before anything mutates and stops it when the network is left.
        workers: Arc<dyn RouteWorkers>,
    },
}

impl HostAddressing {
    pub fn isolated(
        node: NodeId,
        source: HostAttachmentsSource,
        workers: Arc<dyn RouteWorkers>,
    ) -> Self {
        Self::Isolated {
            node,
            source,
            workers,
        }
    }

    /// The route worker for `network`, started now if need be, before the host mutates anything
    /// (design rule 5). The default mode has none to wait for.
    pub fn require_worker(&self, network: NetworkId) -> Result<(), CoreError> {
        match self {
            Self::NetworkManager => Ok(()),
            Self::Isolated { workers, .. } => workers.ensure(network),
        }
    }

    /// Stop `network`'s worker and wait for its teardown, but only once `cleanup` (the host's
    /// address, bridge and sessions going) has succeeded: a failed cleanup keeps the worker for
    /// the retry and is the error returned (design rule 6). A failed teardown is returned too,
    /// so the leave stays unresolved and retryable.
    pub fn release_worker_after(
        &self,
        network: NetworkId,
        cleanup: Result<(), CoreError>,
    ) -> Result<(), CoreError> {
        cleanup?;
        match self {
            Self::NetworkManager => Ok(()),
            Self::Isolated { workers, .. } => workers.release(network),
        }
    }

    pub const fn is_isolated(&self) -> bool {
        matches!(self, Self::Isolated { .. })
    }

    fn worker(source: &HostAttachmentsSource) -> Result<Arc<dyn HostAttachments>, CoreError> {
        source().ok_or_else(|| {
            CoreError::new(
                ErrorKind::InvalidState,
                "isolated routing is on but no route owner is running for this network",
            )
        })
    }

    /// The attachment `address` stands for: this node's own segment, on a MACVLAN named from the
    /// bridge. The namespace has its own interface names, so the name need not differ, but a
    /// distinct one keeps logs and the carrier unambiguous.
    fn attachment(
        node: NodeId,
        bridge: &NetworkInterfaceHandle,
        address: &InterfaceAddress,
    ) -> Result<LocalSegmentAttachment, CoreError> {
        let rest = bridge
            .as_str()
            .strip_prefix("brb-")
            .unwrap_or(bridge.as_str());
        let name: String = format!("brm-{rest}").chars().take(15).collect();
        Ok(LocalSegmentAttachment {
            network: address.owner,
            segment: segment_id(address.owner, node),
            interface: NetworkInterfaceHandle::new(name)?,
            address: address.prefix,
        })
    }

    /// Put `address` where this mode keeps it. Idempotent: the same address already there is
    /// success, and a different address on this node's segment is refused, never replaced.
    pub async fn ensure(
        &self,
        network_manager: &impl HostAddressBackend,
        bridge: &NetworkInterfaceHandle,
        address: &InterfaceAddress,
    ) -> Result<(), CoreError> {
        match self {
            Self::NetworkManager => network_manager.ensure_address(address.clone()).await,
            Self::Isolated { node, source, .. } => {
                let worker = Self::worker(source)?;
                let wanted = Self::attachment(*node, bridge, address)?;
                if let Some(existing) = Self::find(&*worker, &wanted)? {
                    return if existing.address == wanted.address {
                        Ok(())
                    } else {
                        Err(CoreError::new(
                            ErrorKind::InvalidState,
                            "this segment already has a different isolated address",
                        ))
                    };
                }
                worker.attach_bridge(bridge, wanted)
            }
        }
    }

    /// Whether `address` is in place and live now.
    pub async fn is_live(
        &self,
        network_manager: &impl HostAddressBackend,
        bridge: &NetworkInterfaceHandle,
        address: &InterfaceAddress,
    ) -> Result<bool, CoreError> {
        match self {
            Self::NetworkManager => Ok(network_manager.addresses().await?.contains(address)
                && network_manager.address_is_live(address).await?),
            Self::Isolated { node, source, .. } => {
                let worker = Self::worker(source)?;
                let wanted = Self::attachment(*node, bridge, address)?;
                Ok(Self::find(&*worker, &wanted)?
                    .is_some_and(|existing| existing.address == wanted.address))
            }
        }
    }

    /// The owned addresses seen now, for diagnostics.
    pub async fn observed(
        &self,
        network_manager: &impl HostAddressBackend,
        network: NetworkId,
    ) -> Result<Vec<InterfaceAddress>, CoreError> {
        match self {
            Self::NetworkManager => network_manager.addresses().await,
            Self::Isolated { source, .. } => Ok(Self::worker(source)?
                .attachments()?
                .into_iter()
                .filter(|attachment| attachment.network == network)
                .map(|attachment| InterfaceAddress {
                    owner: network,
                    interface: attachment.interface,
                    prefix: attachment.address,
                })
                .collect()),
        }
    }

    /// Take `address` away. Idempotent: nothing there is success. A failed detach is an error,
    /// so a leave that depends on it stays unresolved and is retried.
    pub async fn remove(
        &self,
        network_manager: &impl HostAddressBackend,
        bridge: &NetworkInterfaceHandle,
        address: &InterfaceAddress,
    ) -> Result<(), CoreError> {
        match self {
            Self::NetworkManager => network_manager.remove_address(address.clone()).await,
            Self::Isolated { node, source, .. } => {
                let Some(worker) = source() else {
                    // No worker means no namespace, so nothing of ours is left to take away.
                    return Ok(());
                };
                let wanted = Self::attachment(*node, bridge, address)?;
                match Self::find(&*worker, &wanted)? {
                    Some(_) => worker.detach(wanted.segment),
                    None => Ok(()),
                }
            }
        }
    }

    /// The worker and this node's segment when the mode is isolated; `None` in the default mode,
    /// where the caller observes and binds in the host namespace itself. With no worker running
    /// this fails, so the caller never falls back to the host namespace.
    pub fn route_worker(&self, network: NetworkId) -> Result<Option<IsolatedHost>, CoreError> {
        match self {
            Self::NetworkManager => Ok(None),
            Self::Isolated { node, source, .. } => Ok(Some(IsolatedHost {
                worker: Self::worker(source)?,
                segment: segment_id(network, *node),
            })),
        }
    }

    /// The live attachment on `wanted`'s segment, only when it is this network's.
    fn find(
        worker: &dyn HostAttachments,
        wanted: &LocalSegmentAttachment,
    ) -> Result<Option<LocalSegmentAttachment>, CoreError> {
        Ok(worker.attachments()?.into_iter().find(|attachment| {
            attachment.segment == wanted.segment && attachment.network == wanted.network
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use std::sync::Mutex;

    use blueroute_core::IpPrefix;

    use super::*;

    #[derive(Default)]
    struct FakeWorker {
        attached: Mutex<Vec<LocalSegmentAttachment>>,
        refuse_attach: Mutex<bool>,
        refuse_detach: Mutex<bool>,
        calls: Mutex<Vec<&'static str>>,
    }

    impl HostAttachments for FakeWorker {
        fn attach_bridge(
            &self,
            _bridge: &NetworkInterfaceHandle,
            attachment: LocalSegmentAttachment,
        ) -> Result<(), CoreError> {
            self.calls.lock().unwrap().push("attach");
            if *self.refuse_attach.lock().unwrap() {
                return Err(CoreError::new(ErrorKind::PanFailure, "attach refused"));
            }
            self.attached.lock().unwrap().push(attachment);
            Ok(())
        }

        fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
            Ok(self.attached.lock().unwrap().clone())
        }

        fn detach(&self, segment: SegmentId) -> Result<(), CoreError> {
            self.calls.lock().unwrap().push("detach");
            if *self.refuse_detach.lock().unwrap() {
                return Err(CoreError::new(ErrorKind::PanFailure, "detach refused"));
            }
            self.attached
                .lock()
                .unwrap()
                .retain(|attachment| attachment.segment != segment);
            Ok(())
        }

        fn endpoint(&self, segment: SegmentId) -> Result<Option<SocketAddrV4>, CoreError> {
            Ok(self
                .attached
                .lock()
                .unwrap()
                .iter()
                .find(|attachment| attachment.segment == segment)
                .map(|_| SocketAddrV4::new(Ipv4Addr::new(10, 201, 9, 1), 4747)))
        }

        fn bind_listener(
            &self,
            _segment: SegmentId,
        ) -> Result<Option<ObservedControlListener>, CoreError> {
            Ok(None)
        }
    }

    fn network() -> NetworkId {
        NetworkId::from_bytes([7; 16])
    }

    fn node() -> NodeId {
        NodeId::from_bytes([3; 16])
    }

    fn bridge() -> NetworkInterfaceHandle {
        NetworkInterfaceHandle::new("brb-07070707").unwrap()
    }

    fn address(last: u8) -> InterfaceAddress {
        InterfaceAddress {
            owner: network(),
            interface: bridge(),
            prefix: IpPrefix::new(format!("10.201.9.{last}").parse().unwrap(), 24).unwrap(),
        }
    }

    use crate::topology_route_owner::test_support::FakeWorkers;

    fn running(worker: &Arc<FakeWorker>) -> HostAddressing {
        running_with(worker, &Arc::new(FakeWorkers::default()))
    }

    fn running_with(worker: &Arc<FakeWorker>, workers: &Arc<FakeWorkers>) -> HostAddressing {
        let worker = Arc::clone(worker);
        HostAddressing::isolated(
            node(),
            Arc::new(move || Some(Arc::clone(&worker) as Arc<dyn HostAttachments>)),
            Arc::clone(workers) as Arc<dyn RouteWorkers>,
        )
    }

    fn stopped() -> HostAddressing {
        HostAddressing::isolated(node(), Arc::new(|| None), Arc::new(FakeWorkers::default()))
    }

    /// Fails the test if the isolated mode ever asks NetworkManager for anything.
    #[derive(Default)]
    struct Untouchable {
        calls: Mutex<Vec<&'static str>>,
        listed: Vec<InterfaceAddress>,
    }

    impl HostAddressBackend for Untouchable {
        fn addresses(&self) -> BackendFuture<'_, Vec<InterfaceAddress>> {
            self.calls.lock().unwrap().push("addresses");
            let listed = self.listed.clone();
            Box::pin(async move { Ok(listed) })
        }

        fn ensure_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
            self.calls.lock().unwrap().push("ensure");
            Box::pin(async { Ok(()) })
        }

        fn remove_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
            self.calls.lock().unwrap().push("remove");
            Box::pin(async { Ok(()) })
        }

        fn address_is_live<'a>(
            &'a self,
            _address: &'a InterfaceAddress,
        ) -> BackendFuture<'a, bool> {
            self.calls.lock().unwrap().push("live");
            Box::pin(async { Ok(true) })
        }
    }

    fn block<T>(future: impl std::future::Future<Output = T>) -> T {
        futures_lite::future::block_on(future)
    }

    #[test]
    fn the_macvlan_is_named_from_the_bridge_and_fits_an_interface_name() {
        let attachment = HostAddressing::attachment(node(), &bridge(), &address(1)).unwrap();
        assert_eq!(attachment.interface.as_str(), "brm-07070707");
        assert!(attachment.interface.as_str().len() < 16);
        assert_eq!(attachment.segment, segment_id(network(), node()));
        assert_eq!(attachment.network, network());
    }

    #[test]
    fn the_default_mode_asks_networkmanager_and_never_a_worker() {
        let backend = Untouchable {
            listed: vec![address(1)],
            ..Untouchable::default()
        };
        let addressing = HostAddressing::NetworkManager;
        block(addressing.ensure(&backend, &bridge(), &address(1))).unwrap();
        assert!(block(addressing.is_live(&backend, &bridge(), &address(1))).unwrap());
        block(addressing.remove(&backend, &bridge(), &address(1))).unwrap();
        assert_eq!(
            *backend.calls.lock().unwrap(),
            ["ensure", "addresses", "live", "remove"]
        );
        assert!(!addressing.is_isolated());
        assert!(addressing.route_worker(network()).unwrap().is_none());
    }

    #[test]
    fn the_default_mode_has_no_worker_to_wait_for_and_passes_the_cleanup_result_through() {
        let addressing = HostAddressing::NetworkManager;
        addressing.require_worker(network()).unwrap();
        addressing.release_worker_after(network(), Ok(())).unwrap();
        let error = CoreError::new(ErrorKind::Internal, "cleanup failed");
        assert_eq!(
            addressing
                .release_worker_after(network(), Err(error.clone()))
                .unwrap_err(),
            error
        );
    }

    #[test]
    fn the_isolated_mode_asks_for_its_worker_first_and_stops_it_only_after_a_clean_leave() {
        let worker = Arc::new(FakeWorker::default());
        let workers = Arc::new(FakeWorkers::default());
        let addressing = running_with(&worker, &workers);
        addressing.require_worker(network()).unwrap();
        // A failed cleanup keeps the worker for the retry and is the error reported.
        let error = CoreError::new(ErrorKind::Internal, "cleanup failed");
        assert_eq!(
            addressing
                .release_worker_after(network(), Err(error.clone()))
                .unwrap_err(),
            error
        );
        assert_eq!(workers.calls().len(), 1);
        // A clean leave stops it, and a failed teardown is reported so the leave is retried.
        addressing.release_worker_after(network(), Ok(())).unwrap();
        *workers.fail_release.lock().unwrap() = true;
        let failed = addressing
            .release_worker_after(network(), Ok(()))
            .unwrap_err();
        assert_eq!(failed.kind(), ErrorKind::RouteFailure);
        let calls = workers.calls();
        assert!(calls[0].starts_with("ensure "));
        assert!(calls[1..].iter().all(|call| call.starts_with("release ")));
        assert_eq!(calls.len(), 3);
        // A worker that cannot start is refused before anything else.
        *workers.fail_ensure.lock().unwrap() = true;
        assert!(addressing.require_worker(network()).is_err());
    }

    #[test]
    fn the_isolated_mode_never_touches_networkmanager() {
        let worker = Arc::new(FakeWorker::default());
        let backend = Untouchable::default();
        let addressing = running(&worker);
        block(addressing.ensure(&backend, &bridge(), &address(1))).unwrap();
        assert!(block(addressing.is_live(&backend, &bridge(), &address(1))).unwrap());
        assert_eq!(
            block(addressing.observed(&backend, network()))
                .unwrap()
                .len(),
            1
        );
        block(addressing.remove(&backend, &bridge(), &address(1))).unwrap();
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn without_a_running_worker_nothing_is_added_and_nothing_falls_back() {
        let backend = Untouchable::default();
        let addressing = stopped();
        let error = block(addressing.ensure(&backend, &bridge(), &address(1))).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert!(block(addressing.is_live(&backend, &bridge(), &address(1))).is_err());
        assert!(addressing.route_worker(network()).is_err());
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn a_failed_attach_reports_the_failure_and_leaves_nothing_attached() {
        let worker = Arc::new(FakeWorker::default());
        *worker.refuse_attach.lock().unwrap() = true;
        let backend = Untouchable::default();
        let addressing = running(&worker);
        assert!(block(addressing.ensure(&backend, &bridge(), &address(1))).is_err());
        assert!(!block(addressing.is_live(&backend, &bridge(), &address(1))).unwrap());
    }

    #[test]
    fn ensuring_twice_attaches_once_and_a_different_address_is_refused_not_replaced() {
        let worker = Arc::new(FakeWorker::default());
        let backend = Untouchable::default();
        let addressing = running(&worker);
        block(addressing.ensure(&backend, &bridge(), &address(1))).unwrap();
        block(addressing.ensure(&backend, &bridge(), &address(1))).unwrap();
        assert_eq!(*worker.calls.lock().unwrap(), ["attach"]);
        let error = block(addressing.ensure(&backend, &bridge(), &address(2))).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert!(block(addressing.is_live(&backend, &bridge(), &address(1))).unwrap());
        assert!(!block(addressing.is_live(&backend, &bridge(), &address(2))).unwrap());
    }

    #[test]
    fn another_networks_attachment_on_the_segment_is_neither_live_nor_removed() {
        let worker = Arc::new(FakeWorker::default());
        let backend = Untouchable::default();
        let addressing = running(&worker);
        let mut foreign = HostAddressing::attachment(node(), &bridge(), &address(1)).unwrap();
        foreign.network = NetworkId::from_bytes([9; 16]);
        worker.attached.lock().unwrap().push(foreign);
        assert!(!block(addressing.is_live(&backend, &bridge(), &address(1))).unwrap());
        block(addressing.remove(&backend, &bridge(), &address(1))).unwrap();
        assert!(worker.calls.lock().unwrap().is_empty());
        assert!(
            block(addressing.observed(&backend, network()))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn remove_detaches_once_is_idempotent_and_reports_a_failed_detach() {
        let worker = Arc::new(FakeWorker::default());
        let backend = Untouchable::default();
        let addressing = running(&worker);
        block(addressing.ensure(&backend, &bridge(), &address(1))).unwrap();
        *worker.refuse_detach.lock().unwrap() = true;
        assert!(block(addressing.remove(&backend, &bridge(), &address(1))).is_err());
        assert!(block(addressing.is_live(&backend, &bridge(), &address(1))).unwrap());
        *worker.refuse_detach.lock().unwrap() = false;
        block(addressing.remove(&backend, &bridge(), &address(1))).unwrap();
        block(addressing.remove(&backend, &bridge(), &address(1))).unwrap();
        assert!(!block(addressing.is_live(&backend, &bridge(), &address(1))).unwrap());
    }

    #[test]
    fn removing_with_no_worker_succeeds_because_the_namespace_is_gone() {
        let backend = Untouchable::default();
        block(stopped().remove(&backend, &bridge(), &address(1))).unwrap();
        assert!(backend.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn the_isolated_endpoint_follows_the_live_attachment() {
        let worker = Arc::new(FakeWorker::default());
        let backend = Untouchable::default();
        let addressing = running(&worker);
        let host = addressing.route_worker(network()).unwrap().unwrap();
        assert_eq!(host.endpoint().unwrap(), None);
        block(addressing.ensure(&backend, &bridge(), &address(1))).unwrap();
        assert!(host.endpoint().unwrap().is_some());
        block(addressing.remove(&backend, &bridge(), &address(1))).unwrap();
        assert_eq!(host.endpoint().unwrap(), None);
    }
}
