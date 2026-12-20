//! Routes mode as the daemon builds it (P9-004 T7c, slice 4b).
//!
//! One route owner serves both ends of a node: the host runtime's address handling and the
//! client runtimes' uplink handling. Both reach the worker only through the owner's current
//! worker, so with no worker running every operation fails and none falls back to the host
//! namespace, and both start and stop it through the owner, so neither depends on the 5 second
//! tick. The mode is chosen once, when the daemon starts.

use std::sync::Arc;

use blueroute_core::NodeId;

use crate::{
    HostAddressing, HostAttachments, HostAttachmentsSource, IsolatedClient, IsolatedControl,
    IsolatedControlSource, RouteOwner, RouteWorkerHandle, RouteWorkers,
};

/// The two ends of routes mode, built from one owner.
#[derive(Clone)]
pub struct RoutesMode {
    /// For the host runtime.
    pub host: HostAddressing,
    /// For the join and client runtimes.
    pub client: IsolatedClient,
}

impl RoutesMode {
    pub fn new<W>(owner: Arc<RouteOwner<W>>, node: NodeId) -> Self
    where
        W: RouteWorkerHandle + HostAttachments + IsolatedControl,
    {
        let workers: Arc<dyn RouteWorkers> = owner.clone();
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
        }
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
}
