//! The control dial of a client in routes mode (P9-004 T7c, slice 3).
//!
//! The client's planned address is on a MACVLAN in the route worker's private namespace, so the
//! socket is made by the worker and the lease is proven from the worker's live attachments, not
//! from NetworkManager. Everything else about the dial (approval, pin, BlueZ link, source
//! address, TLS) is the shared code in `outbound_control`. With no worker running every
//! operation fails: a client in routes mode never falls back to the host namespace.

use std::net::{SocketAddrV4, TcpStream};
use std::sync::Arc;
use std::time::Instant;

use blueroute_core::{CoreError, ErrorKind, SegmentId};
use blueroute_linux::{LocalSegmentAttachment, NetworkInterfaceHandle};

use crate::{ControlDial, ControlTransport, PanuControlRoute};

/// What a running route worker offers a client's control dial.
pub trait IsolatedControl: Send + Sync {
    /// The attachments that exist in the namespace and are still live.
    fn attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError>;
    /// Observe `carrier` (a PANU link in the daemon's namespace) now and give it
    /// `attachment`'s address in the namespace.
    fn attach_carrier(
        &self,
        carrier: &NetworkInterfaceHandle,
        attachment: LocalSegmentAttachment,
    ) -> Result<(), CoreError>;
    fn detach(&self, segment: SegmentId) -> Result<(), CoreError>;
    /// Dial `endpoint` from the segment's attachment, inside the namespace.
    fn dial(
        &self,
        segment: SegmentId,
        endpoint: SocketAddrV4,
        deadline: Instant,
    ) -> Result<TcpStream, CoreError>;
}

/// The current worker, or `None` when none is running.
pub type IsolatedControlSource = Arc<dyn Fn() -> Option<Arc<dyn IsolatedControl>> + Send + Sync>;

/// A control transport that dials and proves its lease through the route worker, for the
/// segment of the hub this client is attached to.
pub struct IsolatedTransport {
    source: IsolatedControlSource,
    segment: SegmentId,
}

impl IsolatedTransport {
    pub fn new(source: IsolatedControlSource, segment: SegmentId) -> Self {
        Self { source, segment }
    }

    fn worker(&self) -> Result<Arc<dyn IsolatedControl>, CoreError> {
        (self.source)().ok_or_else(|| {
            CoreError::new(
                ErrorKind::InvalidState,
                "isolated routing is on but no route owner is running for this network",
            )
        })
    }
}

impl ControlTransport for IsolatedTransport {
    fn connect(&self, dial: ControlDial<'_>) -> Result<TcpStream, CoreError> {
        self.worker()?
            .dial(self.segment, dial.endpoint, dial.deadline)
    }

    fn prove_lease(&self, route: &PanuControlRoute<'_>) -> Option<Result<(), CoreError>> {
        Some(self.worker().and_then(|worker| {
            let lease = route.lease.address();
            let live = worker.attachments()?.into_iter().any(|attachment| {
                attachment.segment == self.segment
                    && attachment.network == lease.owner
                    && attachment.interface == lease.interface
                    && attachment.address == lease.prefix
            });
            if live {
                Ok(())
            } else {
                Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "the client's isolated address is not live in the route worker's namespace",
                ))
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::net::{Ipv4Addr, TcpListener};
    use std::sync::Mutex;
    use std::time::Duration;

    use blueroute_core::{IpPrefix, Ipv4AddressPool, NetworkId, NodeId};
    use blueroute_linux::{
        InterfaceAddress, NetworkInterfaceHandle, PanAttachment, PanRole, PeerHandle,
    };

    use super::*;
    use crate::{JoinIpLease, JoinPanLink};

    #[derive(Default)]
    struct FakeWorker {
        attached: Mutex<Vec<LocalSegmentAttachment>>,
        dials: Mutex<Vec<(SegmentId, SocketAddrV4, Instant)>>,
        fail_dial: Mutex<bool>,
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
            self.attached.lock().unwrap().push(attachment);
            Ok(())
        }

        fn detach(&self, segment: SegmentId) -> Result<(), CoreError> {
            self.attached
                .lock()
                .unwrap()
                .retain(|attachment| attachment.segment != segment);
            Ok(())
        }

        fn dial(
            &self,
            segment: SegmentId,
            endpoint: SocketAddrV4,
            deadline: Instant,
        ) -> Result<TcpStream, CoreError> {
            self.dials
                .lock()
                .unwrap()
                .push((segment, endpoint, deadline));
            if *self.fail_dial.lock().unwrap() {
                return Err(CoreError::new(ErrorKind::PanFailure, "dial refused"));
            }
            TcpStream::connect(endpoint)
                .map_err(|error| CoreError::new(ErrorKind::PanFailure, error.to_string()))
        }
    }

    fn network() -> NetworkId {
        NetworkId::from_bytes([0x61; 16])
    }

    fn segment() -> SegmentId {
        SegmentId::from_bytes([0x62; 16])
    }

    fn macvlan() -> NetworkInterfaceHandle {
        NetworkInterfaceHandle::new("brm-test").unwrap()
    }

    fn client_prefix() -> IpPrefix {
        IpPrefix::new("10.201.9.2".parse().unwrap(), 24).unwrap()
    }

    fn attachment() -> LocalSegmentAttachment {
        LocalSegmentAttachment {
            network: network(),
            segment: segment(),
            interface: macvlan(),
            address: client_prefix(),
        }
    }

    fn lease() -> JoinIpLease {
        JoinIpLease::on_carrier(
            InterfaceAddress {
                owner: network(),
                interface: macvlan(),
                prefix: client_prefix(),
            },
            NetworkInterfaceHandle::new("bnep0").unwrap(),
        )
    }

    fn link() -> JoinPanLink {
        let peer = PeerHandle::new("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF").unwrap();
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

    fn running(worker: &Arc<FakeWorker>) -> IsolatedTransport {
        let worker = Arc::clone(worker);
        IsolatedTransport::new(
            Arc::new(move || Some(Arc::clone(&worker) as Arc<dyn IsolatedControl>)),
            segment(),
        )
    }

    fn proof(transport: &IsolatedTransport, lease: &JoinIpLease) -> Result<(), CoreError> {
        let link = link();
        let route = PanuControlRoute {
            link: &link,
            lease,
            pool: Ipv4AddressPool::default(),
            node: NodeId::from_bytes([1; 16]),
            segment: None,
            transport,
        };
        transport
            .prove_lease(&route)
            .expect("this transport proves the lease itself")
    }

    #[test]
    fn a_live_matching_attachment_proves_the_lease() {
        let worker = Arc::new(FakeWorker::default());
        worker.attached.lock().unwrap().push(attachment());
        proof(&running(&worker), &lease()).unwrap();
    }

    #[test]
    fn a_missing_or_different_attachment_does_not() {
        let worker = Arc::new(FakeWorker::default());
        let transport = running(&worker);
        assert!(proof(&transport, &lease()).is_err());
        let mut other_address = attachment();
        other_address.address = IpPrefix::new("10.201.9.3".parse().unwrap(), 24).unwrap();
        let mut other_interface = attachment();
        other_interface.interface = NetworkInterfaceHandle::new("brm-other").unwrap();
        let mut other_network = attachment();
        other_network.network = NetworkId::from_bytes([0x63; 16]);
        let mut other_segment = attachment();
        other_segment.segment = SegmentId::from_bytes([0x64; 16]);
        for wrong in [other_address, other_interface, other_network, other_segment] {
            *worker.attached.lock().unwrap() = vec![wrong];
            assert_eq!(
                proof(&transport, &lease()).unwrap_err().kind(),
                ErrorKind::InvalidState
            );
        }
    }

    #[test]
    fn without_a_running_worker_the_proof_and_the_dial_fail_and_nothing_is_dialed() {
        let transport = IsolatedTransport::new(Arc::new(|| None), segment());
        assert_eq!(
            proof(&transport, &lease()).unwrap_err().kind(),
            ErrorKind::InvalidState
        );
        let interface = NetworkInterfaceHandle::new("bnep0").unwrap();
        let error = transport
            .connect(ControlDial {
                source: Ipv4Addr::LOCALHOST,
                endpoint: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9),
                interface: &interface,
                deadline: Instant::now() + Duration::from_secs(1),
            })
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
    }

    #[test]
    fn the_dial_goes_to_the_worker_with_the_segment_endpoint_and_deadline() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let std::net::SocketAddr::V4(endpoint) = listener.local_addr().unwrap() else {
            unreachable!("bound to an IPv4 address");
        };
        let worker = Arc::new(FakeWorker::default());
        let transport = running(&worker);
        let interface = NetworkInterfaceHandle::new("bnep0").unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        transport
            .connect(ControlDial {
                source: Ipv4Addr::LOCALHOST,
                endpoint,
                interface: &interface,
                deadline,
            })
            .unwrap();
        assert_eq!(
            *worker.dials.lock().unwrap(),
            vec![(segment(), endpoint, deadline)]
        );
        *worker.fail_dial.lock().unwrap() = true;
        let error = transport
            .connect(ControlDial {
                source: Ipv4Addr::LOCALHOST,
                endpoint,
                interface: &interface,
                deadline,
            })
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
    }
}
