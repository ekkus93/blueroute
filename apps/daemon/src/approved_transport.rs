//! Composed authenticated control transport for already-enrolled peers.
//!
//! Accepts an owned TCP socket only after checking durable (NetworkId, NodeId,
//! SPKI) authorization, proving possession via mutual TLS 1.3, and binding
//! Hello/HelloAck to the TLS exporter. The active ingress rechecks durable
//! authorization. This is a reusable daemon transport seam, not a PAN socket
//! listener, key-enrollment ceremony, or production JoinNetwork activation.

use std::fmt;
use std::net::{Shutdown, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use blueroute_core::{CoreError, ErrorKind, NetworkId};
use blueroute_protocol::control::HelloFacts;
use blueroute_protocol::session::{ConnectionDeadline, ControlSessionRegistry};

use crate::{
    ActiveControlSession, ControlSessionError, DurablePeerTrustOperations, LocalControlTlsIdentity,
    PinnedControlTlsPeer, PinnedIngressError, RegisteredControlSession, SessionAdmissionError,
    accept_pinned_control_tls, connect_pinned_control_tls,
};

/// Caller-controlled stage deadlines and authenticated local capabilities.
/// `active_deadline` must already be in the protocol's Active stage.
pub struct ApprovedControlSetup {
    pub network: NetworkId,
    pub facts: HelloFacts,
    pub handshake_deadline: Instant,
    pub active_deadline: ConnectionDeadline,
}

fn deny(socket: &TcpStream, error: blueroute_core::CoreError) -> ControlSessionError {
    let _ = socket.shutdown(Shutdown::Both);
    ControlSessionError::Ingress(PinnedIngressError::Authorization(error))
}

/// Connect to one previously approved and enrolled peer. The candidate
/// preface is never treated as authorization: durable approval is checked
/// before the socket handshake and again on active session activation.
pub fn connect_approved_control_session<'a>(
    socket: TcpStream,
    local: &LocalControlTlsIdentity,
    expected: PinnedControlTlsPeer,
    trust: &'a DurablePeerTrustOperations,
    setup: ApprovedControlSetup,
) -> Result<ActiveControlSession<'a>, ControlSessionError> {
    if let Err(error) = trust.require_approved_pinned_tls_peer(
        setup.network,
        expected.node(),
        expected.fingerprint(),
    ) {
        return Err(deny(&socket, error));
    }
    let (mut stream, certificate) = connect_pinned_control_tls(
        socket,
        local,
        setup.network,
        expected,
        setup.handshake_deadline,
    )
    .map_err(ControlSessionError::Authentication)?;
    let authenticated = stream
        .exchange_authenticated_hello(
            setup.network,
            local,
            &certificate,
            setup.facts,
            setup.handshake_deadline,
        )
        .map_err(ControlSessionError::Authentication)?;
    stream.activate(authenticated, local, trust, setup.active_deadline)
}

/// Accept one inbound peer from a snapshot of independently enrolled pins.
/// Only pins still authorized on disk are passed to the TLS handshake.
/// Revoked entries in an older snapshot cannot prevent other approved peers
/// from connecting; durable-state/locking failures still reject the entire
/// attempt. Revocation is checked again on activation and each frame.
pub fn accept_approved_control_session<'a>(
    socket: TcpStream,
    local: &LocalControlTlsIdentity,
    allowed: &[PinnedControlTlsPeer],
    trust: &'a DurablePeerTrustOperations,
    setup: ApprovedControlSetup,
) -> Result<ActiveControlSession<'a>, ControlSessionError> {
    let mut approved = Vec::with_capacity(allowed.len());
    for peer in allowed {
        match trust.require_approved_pinned_tls_peer(setup.network, peer.node(), peer.fingerprint())
        {
            Ok(()) => approved.push(*peer),
            // A stale revoked pin must not deny service to unrelated peers.
            Err(error) if error.kind() == ErrorKind::AuthenticationFailed => {}
            // Never ignore malformed durable state, wrong-network ownership,
            // poisoned locks or cross-process lock contention.
            Err(error) => return Err(deny(&socket, error)),
        }
    }
    if approved.is_empty() {
        return Err(deny(
            &socket,
            CoreError::new(
                ErrorKind::AuthenticationFailed,
                "no currently approved control TLS peer is available",
            ),
        ));
    }
    let (mut stream, certificate) = accept_pinned_control_tls(
        socket,
        local,
        setup.network,
        &approved,
        setup.handshake_deadline,
    )
    .map_err(ControlSessionError::Authentication)?;
    let authenticated = stream
        .exchange_authenticated_hello(
            setup.network,
            local,
            &certificate,
            setup.facts,
            setup.handshake_deadline,
        )
        .map_err(ControlSessionError::Authentication)?;
    stream.activate(authenticated, local, trust, setup.active_deadline)
}

/// Distinguish a TLS/pin failure from registry admission rejection without
/// treating either one as a usable transport or network membership.
#[derive(Debug)]
pub enum RegisteredControlSetupError {
    Control(ControlSessionError),
    Admission(SessionAdmissionError),
}

impl fmt::Display for RegisteredControlSetupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Control(error) => write!(f, "authenticated control setup failed: {error}"),
            Self::Admission(error) => write!(f, "authenticated control admission failed: {error}"),
        }
    }
}

impl std::error::Error for RegisteredControlSetupError {}

/// Preferred outbound daemon-runtime entry point: ownership is published to
/// the peer registry only after mutual TLS, Hello/HelloAck and current durable
/// approval. An admission failure drops the verified TCP/TLS stream closed.
pub fn connect_registered_control_session<'a>(
    socket: TcpStream,
    local: &LocalControlTlsIdentity,
    expected: PinnedControlTlsPeer,
    trust: &'a DurablePeerTrustOperations,
    setup: ApprovedControlSetup,
    registry: Arc<Mutex<ControlSessionRegistry>>,
) -> Result<RegisteredControlSession<'a>, RegisteredControlSetupError> {
    let session = connect_approved_control_session(socket, local, expected, trust, setup)
        .map_err(RegisteredControlSetupError::Control)?;
    RegisteredControlSession::admit(session, registry)
        .map_err(RegisteredControlSetupError::Admission)
}

/// Preferred inbound daemon-runtime entry point. Every candidate must be
/// independently enrolled before TLS, and verified session admission is
/// indivisible from the returned transport's ownership.
pub fn accept_registered_control_session<'a>(
    socket: TcpStream,
    local: &LocalControlTlsIdentity,
    allowed: &[PinnedControlTlsPeer],
    trust: &'a DurablePeerTrustOperations,
    setup: ApprovedControlSetup,
    registry: Arc<Mutex<ControlSessionRegistry>>,
) -> Result<RegisteredControlSession<'a>, RegisteredControlSetupError> {
    let session = accept_approved_control_session(socket, local, allowed, trust, setup)
        .map_err(RegisteredControlSetupError::Control)?;
    RegisteredControlSession::admit(session, registry)
        .map_err(RegisteredControlSetupError::Admission)
}

/// Inbound daemon handler with no caller-supplied trusted identities: it
/// derives the pin set atomically from current on-disk network approval and
/// enrollment. Both the TLS handshake and active channel recheck durable pins
/// after this snapshot is released.
pub fn accept_registered_from_durable_approval<'a>(
    socket: TcpStream,
    local: &LocalControlTlsIdentity,
    trust: &'a DurablePeerTrustOperations,
    setup: ApprovedControlSetup,
    registry: Arc<Mutex<ControlSessionRegistry>>,
) -> Result<RegisteredControlSession<'a>, RegisteredControlSetupError> {
    // With vouched admission (P9-004 T4b, `experimental-join` only) this also lists members
    // vouched for through a chain from this node's approvals; otherwise exactly the approvals.
    let allowed = match trust.admitted_control_pins(setup.network) {
        Ok(allowed) => allowed,
        Err(error) => {
            return Err(RegisteredControlSetupError::Control(deny(&socket, error)));
        }
    };
    accept_registered_control_session(socket, local, &allowed, trust, setup, registry)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    use blueroute_core::{
        DisplayName, MembershipRegistry, MembershipState, NetworkMembership, NodeId,
    };
    use blueroute_linux::NetworkMembershipStore;
    use blueroute_protocol::control::ControlMessage;
    use blueroute_protocol::peer_pin::SpkiSha256;
    use blueroute_protocol::session::{ConnectionStage, ControlSessionRegistry, PeerSessionKey};

    use super::*;
    use crate::control_tls::ControlSessionRead;
    use crate::{PeerPinStore, PeerTrustOperations, RegisteredControlSession};

    static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

    struct TestDirectory(PathBuf);
    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "blueroute-approved-transport-{}-{id}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn network() -> NetworkId {
        NetworkId::from_bytes([9; 16])
    }

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    fn trust_for(
        path: &Path,
        remote: NodeId,
        remote_fingerprint: SpkiSha256,
        enroll: bool,
    ) -> DurablePeerTrustOperations {
        let membership_store = NetworkMembershipStore::new(path.join("memberships"));
        let mut membership =
            NetworkMembership::new(network(), DisplayName::new("Test network").unwrap());
        membership.state = MembershipState::Member;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        membership_store.save(&registry).unwrap();
        let trust = DurablePeerTrustOperations::with_peer_pin_store(
            membership_store,
            PeerPinStore::new(path.join("peer-pins")),
        );
        futures_lite::future::block_on(trust.trust_peer(remote)).unwrap();
        if enroll {
            // Synthetic approval is permitted only in this test; production
            // enrollment requires an independently confirmed TLS identity.
            trust
                .enroll_verified_key(network(), remote, remote_fingerprint, remote_fingerprint)
                .unwrap();
        }
        trust
    }

    fn setup() -> ApprovedControlSetup {
        let mut active_deadline = ConnectionDeadline::new(0);
        active_deadline
            .advance(ConnectionStage::TlsHandshake, 1)
            .unwrap();
        active_deadline.advance(ConnectionStage::Hello, 2).unwrap();
        active_deadline.advance(ConnectionStage::Active, 3).unwrap();
        ApprovedControlSetup {
            network: network(),
            facts: HelloFacts {
                software_version: "approved-transport-test".to_owned(),
                capabilities: blueroute_core::NodeCapabilities::default(),
                segment: None,
                direct_neighbors: Vec::new(),
            },
            handshake_deadline: Instant::now() + Duration::from_secs(5),
            active_deadline,
        }
    }

    fn socket_pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        (client, server)
    }

    #[test]
    fn non_enrolled_peer_cannot_begin_control_tls() {
        let local = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let peer = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, peer.node(), peer.fingerprint(), false);
        let expected =
            PinnedControlTlsPeer::new(network(), peer.node(), peer.fingerprint()).unwrap();
        let (socket, mut remote) = socket_pair();
        assert!(matches!(
            connect_approved_control_session(socket, &local, expected, &trust, setup()),
            Err(ControlSessionError::Ingress(
                PinnedIngressError::Authorization(_)
            ))
        ));
        remote
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let mut byte = [0_u8; 1];
        assert_eq!(remote.read(&mut byte).unwrap(), 0);
    }

    #[test]
    fn inbound_only_stale_pins_close_socket_before_tls() {
        let local = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let remote_identity = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let dir = TestDirectory::new();
        let trust = trust_for(
            &dir.0,
            remote_identity.node(),
            remote_identity.fingerprint(),
            false,
        );
        let stale = PinnedControlTlsPeer::new(
            network(),
            remote_identity.node(),
            remote_identity.fingerprint(),
        )
        .unwrap();
        let (socket, mut remote) = socket_pair();
        assert!(matches!(
            accept_approved_control_session(socket, &local, &[stale], &trust, setup()),
            Err(ControlSessionError::Ingress(
                PinnedIngressError::Authorization(_)
            ))
        ));
        remote
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let mut byte = [0_u8; 1];
        assert_eq!(remote.read(&mut byte).unwrap(), 0);
    }

    #[test]
    fn derived_inbound_pins_refuse_trust_only_and_wrong_network_before_tls() {
        let local = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let remote = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, remote.node(), remote.fingerprint(), false);
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        assert!(trust.approved_control_pins(network()).unwrap().is_empty());

        let (socket, mut peer) = socket_pair();
        assert!(matches!(
            accept_registered_from_durable_approval(
                socket,
                &local,
                &trust,
                setup(),
                Arc::clone(&registry)
            ),
            Err(RegisteredControlSetupError::Control(
                ControlSessionError::Ingress(PinnedIngressError::Authorization(_))
            ))
        ));
        peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
        assert_eq!(peer.read(&mut [0_u8; 1]).unwrap(), 0);

        let (socket, mut peer) = socket_pair();
        let mut wrong_network = setup();
        wrong_network.network = NetworkId::from_bytes([8; 16]);
        assert!(matches!(
            accept_registered_from_durable_approval(
                socket,
                &local,
                &trust,
                wrong_network,
                Arc::clone(&registry)
            ),
            Err(RegisteredControlSetupError::Control(
                ControlSessionError::Ingress(PinnedIngressError::Authorization(_))
            ))
        ));
        peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();

        assert_eq!(peer.read(&mut [0_u8; 1]).unwrap(), 0);
        assert!(registry.lock().unwrap().is_empty());
    }

    #[test]
    fn corrupted_durable_peer_pins_fail_closed_before_tls_in_both_directions() {
        let local = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let remote = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, remote.node(), remote.fingerprint(), true);
        let pins_path = dir.0.join("peer-pins/peer-key-pins-v1");
        let corrupt_record = b"BLUEROUTE_PEER_PINS_V1\\ninvalid-record\\n";
        fs::write(&pins_path, corrupt_record).unwrap();
        let expected =
            PinnedControlTlsPeer::new(network(), remote.node(), remote.fingerprint()).unwrap();
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));

        for inbound in [true, false] {
            let (socket, mut peer) = socket_pair();
            let result = if inbound {
                accept_registered_from_durable_approval(
                    socket,
                    &local,
                    &trust,
                    setup(),
                    Arc::clone(&registry),
                )
            } else {
                connect_registered_control_session(
                    socket,
                    &local,
                    expected,
                    &trust,
                    setup(),
                    Arc::clone(&registry),
                )
            };
            assert!(matches!(
                result,
                Err(RegisteredControlSetupError::Control(
                    ControlSessionError::Ingress(PinnedIngressError::Authorization(error))
                )) if error.kind() == ErrorKind::PersistenceError
            ));
            // Neither side may start TLS or retain a registry owner when the
            // on-disk authorization source is corrupt, even if a pin was
            // previously approved and enrolled.
            peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
            assert_eq!(peer.read(&mut [0_u8; 1]).unwrap(), 0);
            assert!(registry.lock().unwrap().is_empty());
        }
        // An authentication attempt must not silently repair/replace the
        // corrupted durable trust state or reauthorize an earlier key.
        assert_eq!(fs::read(&pins_path).unwrap().as_slice(), corrupt_record);
    }

    #[test]
    fn second_live_mutual_tls_session_cannot_replace_active_registered_peer() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (first_client_socket, first_server_socket) = socket_pair();
        let (second_client_socket, second_server_socket) = socket_pair();
        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
            let first = accept_approved_control_session(
                first_server_socket,
                &server,
                &[client_pin],
                &trust,
                setup(),
            )
            .unwrap();
            let first = RegisteredControlSession::admit(first, Arc::clone(&registry)).unwrap();
            let key = PeerSessionKey {
                network: network(),
                peer: client_pin.node(),
            };
            let first_id = *first.session_id();
            assert_eq!(
                registry.lock().unwrap().get(key).unwrap().session_id,
                first_id
            );

            // A second independently authenticated TLS channel from the
            // same approved NodeId is not allowed to replace an active owner.
            let second = accept_approved_control_session(
                second_server_socket,
                &server,
                &[client_pin],
                &trust,
                setup(),
            )
            .unwrap();
            assert_ne!(second.session_id(), &first_id);
            assert!(matches!(
                RegisteredControlSession::admit(second, Arc::clone(&registry)),
                Err(crate::SessionAdmissionError::Registry(
                    blueroute_protocol::session::SessionRegistryError::DuplicateActiveSession
                ))
            ));
            assert_eq!(
                registry.lock().unwrap().get(key).unwrap().session_id,
                first_id
            );
            drop(first);
            assert!(registry.lock().unwrap().get(key).is_none());
        });
        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, server_pin.node(), server_pin.fingerprint(), true);
        let first = connect_approved_control_session(
            first_client_socket,
            &client,
            server_pin,
            &trust,
            setup(),
        )
        .unwrap();
        let second = connect_approved_control_session(
            second_client_socket,
            &client,
            server_pin,
            &trust,
            setup(),
        )
        .unwrap();
        assert_ne!(first.session_id(), second.session_id());
        server_thread.join().unwrap();
        drop(second);
        drop(first);
    }

    fn joiner_trust(
        path: &Path,
        host: &PinnedControlTlsPeer,
        recorded_key: SpkiSha256,
    ) -> DurablePeerTrustOperations {
        // A prospective joiner: no membership at all, only the operator-confirmed host record.
        let memberships = NetworkMembershipStore::new(path.join("joiner-memberships"));
        let pending = Arc::new(crate::PendingJoinOperations::new(
            NetworkMembershipStore::new(path.join("joiner-memberships")),
            crate::PendingJoinStore::new(path.join("joiner-pending")),
        ));
        pending
            .record_host(
                crate::PendingJoinHost::new(host.network(), host.node(), recorded_key).unwrap(),
            )
            .unwrap();
        DurablePeerTrustOperations::with_peer_pin_store(
            memberships,
            PeerPinStore::new(path.join("joiner-pins")),
        )
        .with_pending_join(pending)
    }

    #[test]
    fn a_non_member_joiner_authenticates_only_the_recorded_host_over_mutual_tls() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let server_fingerprint = server.fingerprint();
        let (client_socket, server_socket) = socket_pair();
        let server_thread = thread::spawn(move || {
            // The host is a member that has already approved and pinned the joiner.
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            accept_approved_control_session(server_socket, &server, &[client_pin], &trust, setup())
                .map(|session| *session.session_id())
        });
        let dir = TestDirectory::new();
        let trust = joiner_trust(&dir.0, &server_pin, server_fingerprint);
        let session =
            connect_approved_control_session(client_socket, &client, server_pin, &trust, setup())
                .unwrap();
        assert_eq!(
            &server_thread.join().unwrap().unwrap(),
            session.session_id()
        );
    }

    #[test]
    fn a_joiner_whose_recorded_key_differs_never_starts_tls() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let other = LocalControlTlsIdentity::generate(node(3)).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let dir = TestDirectory::new();
        // The operator confirmed a different key than the one the dial expects.
        let trust = joiner_trust(&dir.0, &server_pin, other.fingerprint());
        let (socket, mut remote) = socket_pair();
        assert!(matches!(
            connect_approved_control_session(socket, &client, server_pin, &trust, setup()),
            Err(ControlSessionError::Ingress(
                PinnedIngressError::Authorization(_)
            ))
        ));
        remote
            .set_read_timeout(Some(Duration::from_secs(1)))
            .unwrap();
        let mut byte = [0_u8; 1];
        assert_eq!(remote.read(&mut byte).unwrap(), 0);
    }

    #[test]
    fn stale_revoked_pin_cannot_deny_a_different_approved_tls_peer() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let revoked = LocalControlTlsIdentity::generate(node(3)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (client_socket, server_socket) = socket_pair();
        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            futures_lite::future::block_on(trust.trust_peer(revoked.node())).unwrap();
            trust
                .enroll_verified_key(
                    network(),
                    revoked.node(),
                    revoked.fingerprint(),
                    revoked.fingerprint(),
                )
                .unwrap();
            futures_lite::future::block_on(trust.forget_peer(revoked.node())).unwrap();
            let stale = PinnedControlTlsPeer::new(network(), revoked.node(), revoked.fingerprint())
                .unwrap();
            // The snapshot may predate a revocation. The connection from the
            // still-approved peer must succeed without restoring stale trust.
            let session = accept_approved_control_session(
                server_socket,
                &server,
                &[stale, client_pin],
                &trust,
                setup(),
            )
            .unwrap();
            assert!(!session.is_terminal());
            assert!(
                !trust
                    .approved_control_pins(network())
                    .unwrap()
                    .contains(&stale)
            );
        });
        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, server_pin.node(), server_pin.fingerprint(), true);
        let session =
            connect_approved_control_session(client_socket, &client, server_pin, &trust, setup())
                .unwrap();
        assert!(!session.is_terminal());
        server_thread.join().unwrap();
    }

    #[test]
    fn approved_peers_exchange_authenticated_frames_over_owned_tcp() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (client_socket, server_socket) = socket_pair();
        let (cancelled_tx, cancelled_rx) = std::sync::mpsc::channel();
        let (checked_tx, checked_rx) = std::sync::mpsc::channel();
        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            // The on-disk allowlist must exclude revoked pins while still
            // accepting independently approved and enrolled live peers.
            let revoked = LocalControlTlsIdentity::generate(node(3)).unwrap();
            let revoked_pin =
                PinnedControlTlsPeer::new(network(), revoked.node(), revoked.fingerprint())
                    .unwrap();
            futures_lite::future::block_on(trust.trust_peer(revoked.node())).unwrap();
            trust
                .enroll_verified_key(
                    network(),
                    revoked.node(),
                    revoked.fingerprint(),
                    revoked.fingerprint(),
                )
                .unwrap();
            futures_lite::future::block_on(trust.forget_peer(revoked.node())).unwrap();
            let allowed = trust.approved_control_pins(network()).unwrap();
            assert_eq!(allowed, vec![client_pin]);
            assert!(!allowed.contains(&revoked_pin));
            let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
            let mut session = accept_registered_from_durable_approval(
                server_socket,
                &server,
                &trust,
                setup(),
                Arc::clone(&registry),
            )
            .unwrap();
            assert_eq!(session.peer(), node(1));
            let key = PeerSessionKey {
                network: network(),
                peer: node(1),
            };
            assert_eq!(
                registry.lock().unwrap().get(key).unwrap().session_id,
                *session.session_id()
            );
            assert!(matches!(
                session.receive_next_at(10).unwrap(),
                ControlSessionRead::Frames(frames)
                    if frames.len() == 1 && frames[0].message == ControlMessage::Heartbeat
            ));
            // Simulate a daemon-requested PAN/link cancellation. The owner
            // stays alive until the peer observes socket closure, so this
            // cannot pass merely because Drop eventually tears it down.
            session.cancel();
            assert!(session.is_terminal());
            assert!(registry.lock().unwrap().get(key).is_none());
            session.cancel();
            cancelled_tx.send(()).unwrap();
            checked_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            drop(session);
            assert!(registry.lock().unwrap().get(key).is_none());
        });

        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, server_pin.node(), server_pin.fingerprint(), true);
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = connect_registered_control_session(
            client_socket,
            &client,
            server_pin,
            &trust,
            setup(),
            Arc::clone(&registry),
        )
        .unwrap();
        assert_eq!(session.peer(), node(2));
        let key = PeerSessionKey {
            network: network(),
            peer: node(2),
        };
        assert_eq!(
            registry.lock().unwrap().get(key).unwrap().session_id,
            *session.session_id()
        );
        session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(5))
            .unwrap();
        cancelled_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        // An unannounced TCP shutdown is not a protocol Goodbye.
        assert!(session.receive_next_at(11).is_err());
        checked_tx.send(()).unwrap();
        server_thread.join().unwrap();
        drop(session);
        assert!(registry.lock().unwrap().get(key).is_none());
    }

    #[test]
    fn revoked_registered_peer_closes_socket_and_slot_without_inbound_frames() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (client_socket, server_socket) = socket_pair();
        let (revoked_tx, revoked_rx) = std::sync::mpsc::channel();
        let (observed_tx, observed_rx) = std::sync::mpsc::channel();
        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
            let mut session = accept_registered_from_durable_approval(
                server_socket,
                &server,
                &trust,
                setup(),
                Arc::clone(&registry),
            )
            .unwrap();
            let key = PeerSessionKey {
                network: network(),
                peer: client_pin.node(),
            };
            assert!(registry.lock().unwrap().get(key).is_some());
            futures_lite::future::block_on(trust.forget_peer(client_pin.node())).unwrap();
            assert!(matches!(
                session.revalidate_approval(),
                Err(ControlSessionError::Ingress(
                    PinnedIngressError::Authorization(_)
                ))
            ));
            assert!(session.is_terminal());
            assert!(registry.lock().unwrap().get(key).is_none());
            revoked_tx.send(()).unwrap();
            observed_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(registry.lock().unwrap().get(key).is_none());
            drop(session);
        });
        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, server_pin.node(), server_pin.fingerprint(), true);
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = connect_registered_control_session(
            client_socket,
            &client,
            server_pin,
            &trust,
            setup(),
            Arc::clone(&registry),
        )
        .unwrap();
        revoked_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(session.receive_next_at(10).is_err());
        observed_tx.send(()).unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn obsolete_registered_owner_cannot_deliver_frames_after_generation_replacement() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (client_socket, server_socket) = socket_pair();
        let server_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let thread_registry = Arc::clone(&server_registry);
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            let mut session = accept_registered_control_session(
                server_socket,
                &server,
                &[client_pin],
                &trust,
                setup(),
                Arc::clone(&thread_registry),
            )
            .unwrap();
            ready_tx.send(*session.session_id()).unwrap();
            // A concurrent loss/replacement can happen before or during
            // the blocking TLS read. Neither ordering may deliver old frames.
            assert!(matches!(
                session.receive_next_at(10),
                Err(ControlSessionError::Ingress(PinnedIngressError::Terminal))
                    | Err(ControlSessionError::Transport(_))
            ));
            assert!(session.is_terminal());
            drop(session);
        });

        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, server_pin.node(), server_pin.fingerprint(), true);
        let client_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut client_session = connect_registered_control_session(
            client_socket,
            &client,
            server_pin,
            &trust,
            setup(),
            client_registry,
        )
        .unwrap();
        let old_id = ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let replacement_id = old_id.map(|byte| byte ^ 0xff);
        let key = PeerSessionKey {
            network: network(),
            peer: node(1),
        };
        {
            let mut registry = server_registry.lock().unwrap();
            assert!(registry.mark_lost(key, old_id));
            assert!(registry.mark_reconnecting(key, old_id));
            registry
                .activate_after_authentication(key, replacement_id)
                .unwrap();
        }
        // The socket is a real mutually authenticated TLS connection.
        // The registry replacement is deliberately synthetic: it tests the
        // ownership fence, not production reconnect or enrollment.
        let _ = client_session.send_heartbeat_until(Instant::now() + Duration::from_secs(5));
        drop(client_session);
        server_thread.join().unwrap();
        assert_eq!(
            server_registry.lock().unwrap().get(key).unwrap().session_id,
            replacement_id
        );
    }

    #[test]
    fn malformed_authenticated_frame_retires_registered_owner_without_dispatch() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (client_socket, server_socket) = socket_pair();
        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
            let mut session = accept_registered_from_durable_approval(
                server_socket,
                &server,
                &trust,
                setup(),
                Arc::clone(&registry),
            )
            .unwrap();
            let key = PeerSessionKey {
                network: network(),
                peer: client_pin.node(),
            };
            assert!(registry.lock().unwrap().get(key).is_some());
            // The malformed length is carried as TLS plaintext by a peer
            // that completed mutual certificate proof and Hello/HelloAck.
            // It must never reach application dispatch or leave a live slot.
            assert!(matches!(
                session.receive_next_at(10),
                Err(ControlSessionError::Ingress(_))
            ));
            assert!(session.is_terminal());
            assert!(registry.lock().unwrap().get(key).is_none());
            assert!(session.receive_next_at(11).is_err());
        });

        let (mut stream, certificate) = connect_pinned_control_tls(
            client_socket,
            &client,
            network(),
            server_pin,
            Instant::now() + Duration::from_secs(5),
        )
        .unwrap();
        let _authenticated = stream
            .exchange_authenticated_hello(
                network(),
                &client,
                &certificate,
                setup().facts,
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
        stream.write_all(&[0xff, 0xff, 0xff, 0xff]).unwrap();
        stream.flush().unwrap();
        server_thread.join().unwrap();
    }

    /// Frames a JSON tree as the wire does: a 4-byte big-endian length, then the bytes.
    fn raw_frame(payload: &[u8]) -> Vec<u8> {
        let mut framed = u32::try_from(payload.len()).unwrap().to_be_bytes().to_vec();
        framed.extend_from_slice(payload);
        framed
    }

    /// The joining side's reader over the real outbound entry point (P7-005, P14-004): after
    /// mutual TLS and the exporter-bound Hello the host sends one valid Heartbeat (sequence 3),
    /// waits until the joiner has read it, then sends `hostile(heartbeat)`. The joiner must reject
    /// it as ingress, end the session and free its registry slot, without panicking. A valid
    /// frame batched with a bad one is rejected whole, hence the wait.
    fn joiner_rejects_after_a_heartbeat(
        label: &str,
        hostile: fn(&blueroute_protocol::control::ControlEnvelope) -> Vec<u8>,
    ) {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let server_fingerprint = server.fingerprint();
        let (client_socket, server_socket) = socket_pair();
        let (heartbeat_read, wait_for_read) = std::sync::mpsc::channel::<()>();
        let host = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let (mut stream, certificate) = accept_pinned_control_tls(
                server_socket,
                &server,
                network(),
                &[client_pin],
                deadline,
            )
            .unwrap();
            let authenticated = stream
                .exchange_authenticated_hello(
                    network(),
                    &server,
                    &certificate,
                    setup().facts,
                    deadline,
                )
                .unwrap();
            let heartbeat = blueroute_protocol::control::ControlEnvelope {
                version: blueroute_protocol::control::CONTROL_VERSION,
                network: network(),
                sender: server.node(),
                session_id: *authenticated.session_id(),
                sequence: 3,
                message: ControlMessage::Heartbeat,
            };
            stream
                .write_all(&blueroute_protocol::control::encode_control_frame(&heartbeat).unwrap())
                .unwrap();
            stream.flush().unwrap();
            wait_for_read.recv().unwrap();
            stream.write_all(&hostile(&heartbeat)).unwrap();
            stream.flush().unwrap();
            stream
        });

        let dir = TestDirectory::new();
        let trust = joiner_trust(&dir.0, &server_pin, server_fingerprint);
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = connect_registered_control_session(
            client_socket,
            &client,
            server_pin,
            &trust,
            setup(),
            Arc::clone(&registry),
        )
        .unwrap();
        let key = PeerSessionKey {
            network: network(),
            peer: server_pin.node(),
        };
        let mut heartbeats = 0;
        let mut rejected = None;
        // Real elapsed time after the Active stage's start, as the joiner's supervision loop
        // uses: a read can wait up to its budget, so a synthetic counter could fall behind.
        let admitted = Instant::now();
        while admitted.elapsed() < Duration::from_secs(5) {
            let now_ms = 10 + u64::try_from(admitted.elapsed().as_millis()).unwrap();
            match session.receive_next_with_budget_at(now_ms, Duration::from_millis(20)) {
                Ok(ControlSessionRead::Idle) => {}
                Ok(ControlSessionRead::Frames(frames)) => {
                    assert!(
                        frames
                            .iter()
                            .all(|frame| matches!(frame.message, ControlMessage::Heartbeat)),
                        "{label}: only the valid Heartbeat may be dispatched"
                    );
                    // Signal once, when the Heartbeat has arrived; a read can return no frames.
                    if heartbeats == 0 && !frames.is_empty() {
                        heartbeat_read.send(()).unwrap();
                    }
                    heartbeats += frames.len();
                }
                Ok(ControlSessionRead::Closed) => panic!("{label}: closed instead of rejected"),
                Err(error) => {
                    rejected = Some(error);
                    break;
                }
            }
        }
        assert_eq!(heartbeats, 1, "{label}");
        assert!(
            matches!(rejected, Some(ControlSessionError::Ingress(_))),
            "{label}: {rejected:?}"
        );
        assert!(session.is_terminal(), "{label}");
        assert!(registry.lock().unwrap().get(key).is_none(), "{label}");
        assert!(session.receive_next_at(10_000).is_err(), "{label}");
        drop(host.join().unwrap());
    }

    /// A host that sends a message type outside the control message set (here `route_update`)
    /// ends the session; the joiner never dispatches it (P14-004).
    #[test]
    fn a_joiner_rejects_an_unsupported_message_from_the_authenticated_host() {
        joiner_rejects_after_a_heartbeat("route_update", |heartbeat| {
            let mut value = serde_json::to_value(heartbeat).unwrap();
            value["sequence"] = serde_json::json!(4);
            value["message"] = serde_json::json!({"type": "route_update"});
            raw_frame(&serde_json::to_vec(&value).unwrap())
        });
    }

    /// P7-005: the host-side hostile frames, sent by an authenticated host to a joiner. Each ends
    /// the joiner's session as rejected ingress; none panics or is dispatched.
    #[test]
    fn a_joiner_rejects_hostile_frames_from_the_authenticated_host() {
        use blueroute_protocol::control::{ControlEnvelope, encode_control_frame};
        fn next(heartbeat: &ControlEnvelope) -> ControlEnvelope {
            ControlEnvelope {
                sequence: 4,
                ..heartbeat.clone()
            }
        }
        fn json_with(heartbeat: &ControlEnvelope, key: &str, value: serde_json::Value) -> Vec<u8> {
            let mut tree = serde_json::to_value(next(heartbeat)).unwrap();
            tree[key] = value;
            raw_frame(&serde_json::to_vec(&tree).unwrap())
        }
        type Hostile = fn(&ControlEnvelope) -> Vec<u8>;
        let cases: [(&str, Hostile); 11] = [
            ("oversized length", |_| vec![0xff; 4]),
            ("zero length", |_| vec![0; 4]),
            ("invalid json", |_| raw_frame(b"{not json")),
            ("invalid utf-8", |_| raw_frame(&[0xff, 0xfe, 0xfd])),
            ("json array", |_| raw_frame(b"[1,2,3]")),
            ("wrong network", |heartbeat| {
                encode_control_frame(&ControlEnvelope {
                    network: NetworkId::from_bytes([0x5a; 16]),
                    ..next(heartbeat)
                })
                .unwrap()
            }),
            ("spoofed sender", |heartbeat| {
                encode_control_frame(&ControlEnvelope {
                    sender: node(9),
                    ..next(heartbeat)
                })
                .unwrap()
            }),
            ("replayed heartbeat", |heartbeat| {
                encode_control_frame(heartbeat).unwrap()
            }),
            ("second hello", |heartbeat| {
                encode_control_frame(&ControlEnvelope {
                    message: ControlMessage::Hello {
                        challenge: [9; 16],
                        facts: setup().facts,
                    },
                    ..next(heartbeat)
                })
                .unwrap()
            }),
            ("future control version", |heartbeat| {
                json_with(heartbeat, "version", serde_json::json!(2))
            }),
            ("trailing bytes inside the frame", |heartbeat| {
                let mut payload = serde_json::to_vec(&next(heartbeat)).unwrap();
                payload.extend_from_slice(b" garbage");
                raw_frame(&payload)
            }),
        ];
        for (label, hostile) in cases {
            joiner_rejects_after_a_heartbeat(label, hostile);
        }
    }

    #[test]
    fn replayed_heartbeat_over_mutual_tls_retires_registered_session() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (client_socket, server_socket) = socket_pair();
        let (first_frame_tx, first_frame_rx) = std::sync::mpsc::channel();

        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
            let mut session = accept_registered_from_durable_approval(
                server_socket,
                &server,
                &trust,
                setup(),
                Arc::clone(&registry),
            )
            .unwrap();
            let key = PeerSessionKey {
                network: network(),
                peer: client_pin.node(),
            };
            assert!(registry.lock().unwrap().get(key).is_some());
            assert!(matches!(
                session.receive_next_at(10).unwrap(),
                ControlSessionRead::Frames(frames)
                    if frames.len() == 1 && frames[0].message == ControlMessage::Heartbeat
            ));
            // Separate the reads so this proves an across-read replay,
            // not only the existing coalesced-batch atomicity guard.
            first_frame_tx.send(()).unwrap();
            assert!(matches!(
                session.receive_next_at(11),
                Err(ControlSessionError::Ingress(_))
            ));
            assert!(session.is_terminal());
            assert!(registry.lock().unwrap().get(key).is_none());
            assert!(session.receive_next_at(12).is_err());
        });

        let (mut stream, certificate) = connect_pinned_control_tls(
            client_socket,
            &client,
            network(),
            server_pin,
            Instant::now() + Duration::from_secs(5),
        )
        .unwrap();
        let authenticated = stream
            .exchange_authenticated_hello(
                network(),
                &client,
                &certificate,
                setup().facts,
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
        let mut writer =
            blueroute_protocol::session_writer::SessionControlWriter::after_verified_hello(
                network(),
                client.node(),
                server_pin.node(),
                *authenticated.session_id(),
            )
            .unwrap();
        let heartbeat = writer.heartbeat().unwrap();
        stream.write_all(&heartbeat).unwrap();
        stream.flush().unwrap();
        first_frame_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        // A malicious peer retransmits the exact authenticated frame rather
        // than advancing the sequence number. TLS alone cannot prevent it.
        stream.write_all(&heartbeat).unwrap();
        stream.flush().unwrap();
        server_thread.join().unwrap();
    }

    #[test]
    fn revoked_peer_cannot_send_a_new_heartbeat_on_authenticated_tls() {
        let client = LocalControlTlsIdentity::generate(node(1)).unwrap();
        let server = LocalControlTlsIdentity::generate(node(2)).unwrap();
        let client_pin =
            PinnedControlTlsPeer::new(network(), client.node(), client.fingerprint()).unwrap();
        let server_pin =
            PinnedControlTlsPeer::new(network(), server.node(), server.fingerprint()).unwrap();
        let (client_socket, server_socket) = socket_pair();
        let (revoked_tx, revoked_rx) = std::sync::mpsc::channel();

        let server_thread = thread::spawn(move || {
            let dir = TestDirectory::new();
            let trust = trust_for(&dir.0, client_pin.node(), client_pin.fingerprint(), true);
            let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
            let mut session = accept_registered_from_durable_approval(
                server_socket,
                &server,
                &trust,
                setup(),
                Arc::clone(&registry),
            )
            .unwrap();
            let key = PeerSessionKey {
                network: network(),
                peer: client_pin.node(),
            };
            assert!(registry.lock().unwrap().get(key).is_some());
            futures_lite::future::block_on(trust.forget_peer(client_pin.node())).unwrap();
            // Exercise the real registered outbound path. Calling an explicit
            // periodic revalidation method must not be required for safety.
            assert!(matches!(
                session.send_heartbeat_until(Instant::now() + Duration::from_secs(5)),
                Err(ControlSessionError::Ingress(
                    PinnedIngressError::Authorization(_)
                ))
            ));
            assert!(session.is_terminal());
            assert!(registry.lock().unwrap().get(key).is_none());
            revoked_tx.send(()).unwrap();
            assert!(
                session
                    .send_heartbeat_until(Instant::now() + Duration::from_secs(5))
                    .is_err()
            );
        });

        let dir = TestDirectory::new();
        let trust = trust_for(&dir.0, server_pin.node(), server_pin.fingerprint(), true);
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = connect_registered_control_session(
            client_socket,
            &client,
            server_pin,
            &trust,
            setup(),
            Arc::clone(&registry),
        )
        .unwrap();
        revoked_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(session.receive_next_at(10).is_err());
        assert!(session.is_terminal());
        server_thread.join().unwrap();
    }
}
