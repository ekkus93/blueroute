//! A client's address in the route worker's namespace (P9-004 T7c, slice 3b).
//!
//! In routes mode the PANU link stays in the daemon's namespace as a layer 2 carrier and the
//! client's planned address belongs to one MACVLAN the route worker creates for it. This module
//! holds the decisions that do not need the kernel: the MACVLAN's name, attaching and detaching
//! the uplink, how the attachment is reported to the reconciler (as an address on the link it
//! rides on), and the lease that records the carrier. The runtimes call it; tests use a fake
//! worker. With no worker running every operation fails and none falls back to the host
//! namespace; removing an uplink from a stopped worker succeeds, since its namespace is gone.

use std::sync::Arc;

use blueroute_core::{CoreError, ErrorKind, IpPrefix, NetworkId, NodeId};
use blueroute_linux::{InterfaceAddress, LocalSegmentAttachment, NetworkInterfaceHandle};

use crate::topology_exchange::segment_id;
use crate::{
    ControlTransport, IsolatedControl, IsolatedControlSource, IsolatedTransport, JoinIpLease,
    RouteWorkers,
};

/// A client's uplink handling for one daemon in routes mode.
#[derive(Clone)]
pub struct IsolatedClient {
    source: IsolatedControlSource,
    /// Starts the worker before anything mutates and stops it when the network is left.
    workers: Arc<dyn RouteWorkers>,
}

impl IsolatedClient {
    pub fn new(source: IsolatedControlSource, workers: Arc<dyn RouteWorkers>) -> Self {
        Self { source, workers }
    }

    /// The route worker for `network`, started now if need be, before the client mutates
    /// anything (design rule 5).
    pub fn ensure_worker(&self, network: NetworkId) -> Result<(), CoreError> {
        self.workers.ensure(network)
    }

    /// Stop `network`'s worker and wait for its teardown, but only once `cleanup` (the uplink,
    /// the carrier profile and the sessions going) has succeeded: a failed cleanup keeps the
    /// worker for the retry and is the error returned (design rule 6). A failed teardown is
    /// returned too, so the leave stays retryable.
    pub fn release_worker_after(
        &self,
        network: NetworkId,
        cleanup: Result<(), CoreError>,
    ) -> Result<(), CoreError> {
        cleanup?;
        self.workers.release(network)
    }

    fn worker(&self) -> Result<Arc<dyn IsolatedControl>, CoreError> {
        (self.source)().ok_or_else(|| {
            CoreError::new(
                ErrorKind::InvalidState,
                "isolated routing is on but no route owner is running for this network",
            )
        })
    }

    /// The name of `network`'s uplink MACVLAN: one per network, since a client has one uplink.
    pub fn macvlan_name(network: NetworkId) -> Result<NetworkInterfaceHandle, CoreError> {
        NetworkInterfaceHandle::new(format!("brc-{}", &network.to_string()[..8]))
    }

    /// The uplink attachment in the namespace, if it is live: any other network's attachment, or
    /// another interface's, is not this client's.
    fn uplink(
        worker: &dyn IsolatedControl,
        network: NetworkId,
    ) -> Result<Option<LocalSegmentAttachment>, CoreError> {
        let name = Self::macvlan_name(network)?;
        Ok(worker
            .attachments()?
            .into_iter()
            .find(|attachment| attachment.network == network && attachment.interface == name))
    }

    /// The uplink's address reported as an address on `carrier`, the link it rides on, which is
    /// how the reconciler matches an address to a link. Empty when there is no live uplink.
    pub fn observed(
        &self,
        network: NetworkId,
        carrier: Option<&NetworkInterfaceHandle>,
    ) -> Result<Vec<InterfaceAddress>, CoreError> {
        let worker = self.worker()?;
        let Some(uplink) = Self::uplink(&*worker, network)? else {
            return Ok(Vec::new());
        };
        // An uplink with no known carrier is reported on its own name, which matches no link.
        let interface = match carrier {
            Some(carrier) => carrier.clone(),
            None => uplink.interface,
        };
        Ok(vec![InterfaceAddress {
            owner: network,
            interface,
            prefix: uplink.address,
        }])
    }

    /// The lease for the uplink on `carrier`: the address is on the MACVLAN, which rides on it.
    pub fn lease(
        network: NetworkId,
        carrier: &NetworkInterfaceHandle,
        prefix: IpPrefix,
    ) -> Result<JoinIpLease, CoreError> {
        Ok(JoinIpLease::on_carrier(
            InterfaceAddress {
                owner: network,
                interface: Self::macvlan_name(network)?,
                prefix,
            },
            carrier.clone(),
        ))
    }

    /// Give `carrier` the client's address in the namespace, on the segment `hub` hosts.
    /// Idempotent for the same address on the same segment; anything else on the uplink is
    /// refused, never replaced, so a client detaches from one hub before it attaches to another.
    pub fn attach(
        &self,
        network: NetworkId,
        hub: NodeId,
        carrier: &NetworkInterfaceHandle,
        prefix: IpPrefix,
    ) -> Result<JoinIpLease, CoreError> {
        let worker = self.worker()?;
        let wanted = LocalSegmentAttachment {
            network,
            segment: segment_id(network, hub),
            interface: Self::macvlan_name(network)?,
            address: prefix,
        };
        match Self::uplink(&*worker, network)? {
            Some(existing) if existing == wanted => {}
            Some(_) => {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "this client's uplink is already attached to another segment or address",
                ));
            }
            None => worker.attach_carrier(carrier, wanted)?,
        }
        Self::lease(network, carrier, prefix)
    }

    /// Take the uplink away. Idempotent: nothing there, or no worker, is success. A failed
    /// detach is an error, so a leave or a move that depends on it is retried.
    pub fn detach(&self, network: NetworkId) -> Result<(), CoreError> {
        let Some(worker) = (self.source)() else {
            return Ok(());
        };
        match Self::uplink(&*worker, network)? {
            Some(uplink) => worker.detach(uplink.segment),
            None => Ok(()),
        }
    }

    /// The control transport for the uplink toward `hub`.
    pub fn transport(&self, network: NetworkId, hub: NodeId) -> Arc<dyn ControlTransport> {
        Arc::new(IsolatedTransport::new(
            Arc::clone(&self.source),
            segment_id(network, hub),
        ))
    }
}

/// A fake route worker for the tests of this module and of the runtimes that use it.
#[cfg(test)]
pub(crate) mod test_support {
    use std::net::{SocketAddrV4, TcpStream};
    use std::sync::Mutex;
    use std::time::Instant;

    use blueroute_core::SegmentId;

    use super::*;
    pub(crate) use crate::topology_route_owner::test_support::FakeWorkers;

    #[derive(Default)]
    pub(crate) struct FakeWorker {
        pub(crate) attached: Mutex<Vec<LocalSegmentAttachment>>,
        pub(crate) attaches: Mutex<usize>,
        pub(crate) refuse_attach: Mutex<bool>,
        pub(crate) refuse_detach: Mutex<bool>,
        pub(crate) dials: Mutex<usize>,
    }

    impl IsolatedControl for FakeWorker {
        fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
            Ok(self.attached.lock().unwrap().clone())
        }

        fn attach_carrier(
            &self,
            _carrier: &NetworkInterfaceHandle,
            attachment: LocalSegmentAttachment,
        ) -> Result<(), CoreError> {
            *self.attaches.lock().unwrap() += 1;
            if *self.refuse_attach.lock().unwrap() {
                return Err(CoreError::new(ErrorKind::PanFailure, "attach refused"));
            }
            self.attached.lock().unwrap().push(attachment);
            Ok(())
        }

        fn detach(&self, segment: SegmentId) -> Result<(), CoreError> {
            if *self.refuse_detach.lock().unwrap() {
                return Err(CoreError::new(ErrorKind::PanFailure, "detach refused"));
            }
            self.attached
                .lock()
                .unwrap()
                .retain(|attachment| attachment.segment != segment);
            Ok(())
        }

        fn dial(
            &self,
            _segment: SegmentId,
            _endpoint: SocketAddrV4,
            _deadline: Instant,
        ) -> Result<TcpStream, CoreError> {
            *self.dials.lock().unwrap() += 1;
            Err(CoreError::new(ErrorKind::PanFailure, "not used here"))
        }
    }

    pub(crate) fn client(worker: &Arc<FakeWorker>) -> IsolatedClient {
        client_with(worker, &Arc::new(FakeWorkers::default()))
    }

    /// A client whose worker lifecycle calls land in `workers`.
    pub(crate) fn client_with(
        worker: &Arc<FakeWorker>,
        workers: &Arc<FakeWorkers>,
    ) -> IsolatedClient {
        let worker = Arc::clone(worker);
        IsolatedClient::new(
            Arc::new(move || Some(Arc::clone(&worker) as Arc<dyn IsolatedControl>)),
            Arc::clone(workers) as Arc<dyn RouteWorkers>,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{FakeWorker, FakeWorkers, client};
    use super::*;

    fn network() -> NetworkId {
        NetworkId::from_bytes([0x71; 16])
    }

    fn hub() -> NodeId {
        NodeId::from_bytes([0x72; 16])
    }

    fn carrier() -> NetworkInterfaceHandle {
        NetworkInterfaceHandle::new("bnep0").unwrap()
    }

    fn prefix(last: u8) -> IpPrefix {
        IpPrefix::new(format!("10.201.9.{last}").parse().unwrap(), 24).unwrap()
    }

    fn stopped() -> IsolatedClient {
        IsolatedClient::new(Arc::new(|| None), Arc::new(FakeWorkers::default()))
    }

    #[test]
    fn the_worker_is_asked_for_first_and_stopped_only_after_a_clean_leave() {
        let worker = Arc::new(FakeWorker::default());
        let workers = Arc::new(FakeWorkers::default());
        let client = test_support::client_with(&worker, &workers);
        client.ensure_worker(network()).unwrap();
        let error = CoreError::new(ErrorKind::Internal, "cleanup failed");
        assert_eq!(
            client
                .release_worker_after(network(), Err(error.clone()))
                .unwrap_err(),
            error
        );
        assert_eq!(
            workers.calls().len(),
            1,
            "a failed cleanup must keep the worker"
        );
        client.release_worker_after(network(), Ok(())).unwrap();
        *workers.fail_release.lock().unwrap() = true;
        assert!(client.release_worker_after(network(), Ok(())).is_err());
        assert_eq!(workers.calls().len(), 3);
        *workers.fail_ensure.lock().unwrap() = true;
        assert!(client.ensure_worker(network()).is_err());
    }

    #[test]
    fn the_uplink_macvlan_is_named_from_the_network_and_fits_an_interface_name() {
        let name = IsolatedClient::macvlan_name(network()).unwrap();
        assert_eq!(name.as_str(), "brc-71717171");
        assert!(name.as_str().len() < 16);
    }

    #[test]
    fn attach_gives_the_carrier_the_address_on_the_hubs_segment_and_a_carrier_lease() {
        let worker = Arc::new(FakeWorker::default());
        let lease = client(&worker)
            .attach(network(), hub(), &carrier(), prefix(2))
            .unwrap();
        assert_eq!(lease.carrier(), &carrier());
        assert_eq!(lease.interface().as_str(), "brc-71717171");
        assert_eq!(lease.address().prefix, prefix(2));
        let attached = worker.attached.lock().unwrap().clone();
        assert_eq!(attached.len(), 1);
        assert_eq!(attached[0].segment, segment_id(network(), hub()));
        assert_eq!(attached[0].address, prefix(2));
    }

    #[test]
    fn attaching_again_is_idempotent_and_another_hub_or_address_is_refused_not_replaced() {
        let worker = Arc::new(FakeWorker::default());
        let client = client(&worker);
        client
            .attach(network(), hub(), &carrier(), prefix(2))
            .unwrap();
        client
            .attach(network(), hub(), &carrier(), prefix(2))
            .unwrap();
        assert_eq!(*worker.attaches.lock().unwrap(), 1);
        let other_hub = NodeId::from_bytes([0x73; 16]);
        for (hub, address) in [(other_hub, prefix(2)), (hub(), prefix(3))] {
            let error = client
                .attach(network(), hub, &carrier(), address)
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidState);
        }
        assert_eq!(*worker.attaches.lock().unwrap(), 1);
    }

    #[test]
    fn a_failed_attach_leaves_nothing_and_without_a_worker_nothing_is_tried() {
        let worker = Arc::new(FakeWorker::default());
        *worker.refuse_attach.lock().unwrap() = true;
        assert!(
            client(&worker)
                .attach(network(), hub(), &carrier(), prefix(2))
                .is_err()
        );
        assert!(
            client(&worker)
                .observed(network(), Some(&carrier()))
                .unwrap()
                .is_empty()
        );
        let error = stopped()
            .attach(network(), hub(), &carrier(), prefix(2))
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert!(stopped().observed(network(), Some(&carrier())).is_err());
    }

    #[test]
    fn the_uplink_is_reported_as_an_address_on_the_link_it_rides_on() {
        let worker = Arc::new(FakeWorker::default());
        let client = client(&worker);
        client
            .attach(network(), hub(), &carrier(), prefix(2))
            .unwrap();
        let seen = client.observed(network(), Some(&carrier())).unwrap();
        assert_eq!(
            seen,
            vec![InterfaceAddress {
                owner: network(),
                interface: carrier(),
                prefix: prefix(2),
            }]
        );
        // With no link observed, it matches no link.
        let seen = client.observed(network(), None).unwrap();
        assert_eq!(seen[0].interface.as_str(), "brc-71717171");
    }

    #[test]
    fn another_networks_or_another_interfaces_attachment_is_not_this_clients_uplink() {
        let worker = Arc::new(FakeWorker::default());
        let client = client(&worker);
        let mut foreign = LocalSegmentAttachment {
            network: NetworkId::from_bytes([0x74; 16]),
            segment: segment_id(NetworkId::from_bytes([0x74; 16]), hub()),
            interface: IsolatedClient::macvlan_name(NetworkId::from_bytes([0x74; 16])).unwrap(),
            address: prefix(2),
        };
        let mut hosted = foreign.clone();
        hosted.network = network();
        hosted.interface = NetworkInterfaceHandle::new("brm-71717171").unwrap();
        foreign.network = NetworkId::from_bytes([0x74; 16]);
        *worker.attached.lock().unwrap() = vec![foreign, hosted];
        assert!(
            client
                .observed(network(), Some(&carrier()))
                .unwrap()
                .is_empty()
        );
        client.detach(network()).unwrap();
        assert_eq!(worker.attached.lock().unwrap().len(), 2);
    }

    #[test]
    fn detach_removes_the_uplink_once_is_idempotent_and_reports_a_failure() {
        let worker = Arc::new(FakeWorker::default());
        let client = client(&worker);
        client
            .attach(network(), hub(), &carrier(), prefix(2))
            .unwrap();
        *worker.refuse_detach.lock().unwrap() = true;
        assert!(client.detach(network()).is_err());
        assert_eq!(
            client.observed(network(), Some(&carrier())).unwrap().len(),
            1
        );
        *worker.refuse_detach.lock().unwrap() = false;
        client.detach(network()).unwrap();
        client.detach(network()).unwrap();
        assert!(
            client
                .observed(network(), Some(&carrier()))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn detaching_with_no_worker_succeeds_because_the_namespace_is_gone() {
        stopped().detach(network()).unwrap();
    }
}
