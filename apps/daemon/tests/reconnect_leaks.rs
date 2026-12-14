//! P7-004 acceptance: repeated reconnects do not leak sessions or tasks.
//!
//! Each cycle runs what the joined client's link-loss recovery does (`client_link`): start a
//! supervised worker that dials the host over loopback, authenticates with pinned mutual TLS 1.3
//! and the exporter-bound Hello, and reads the host's frames; the host then drops the session
//! (as on link loss), the worker ends, and the supervisor entry is stopped and joined before the
//! next start. After every cycle both peer registries must be empty, no supervisor may remain,
//! and the process's thread and open file counts must be back at their baseline.
//!
//! This file holds a single test so the process-wide counts are not disturbed by other tests
//! running in parallel. It is deterministic and needs no Bluetooth hardware; the radio side of
//! reconnecting is hardware evidence (P6-010).

use std::fs;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use blueroute_core::{
    CoreError, DisplayName, ErrorKind, MembershipRegistry, MembershipState, NetworkId,
    NetworkMembership, NodeCapabilities, NodeId,
};
use blueroute_daemon::{
    ApprovedControlSetup, ControlSupervisors, DurablePeerTrustOperations, LocalControlTlsIdentity,
    PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer, SupervisedState,
    accept_registered_control_session, connect_registered_control_session,
};
use blueroute_linux::NetworkMembershipStore;
use blueroute_protocol::control::HelloFacts;
use blueroute_protocol::peer_pin::{PeerKeyPins, SpkiSha256};
use blueroute_protocol::session::{ConnectionDeadline, ConnectionStage, ControlSessionRegistry};

/// Cycles run before the baseline is taken, so lazily created runtime state (thread-local
/// buffers, the TLS provider) is already in place.
const WARM_UP_CYCLES: usize = 3;
const MEASURED_CYCLES: usize = 50;

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "blueroute-reconnect-leaks-{}-{name}",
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

fn trust_for(path: &Path, remote: NodeId, fingerprint: SpkiSha256) -> DurablePeerTrustOperations {
    let membership_store = NetworkMembershipStore::new(path.join("memberships"));
    let mut membership =
        NetworkMembership::new(network(), DisplayName::new("Test network").unwrap());
    membership.state = MembershipState::Member;
    let mut registry = MembershipRegistry::default();
    registry.remember_network(membership);
    membership_store.save(&registry).unwrap();
    let pin_store = PeerPinStore::new(path.join("peer-pins"));
    let mut pins = PeerKeyPins::new();
    pins.enroll_verified(network(), remote, fingerprint)
        .unwrap();
    pin_store.save(&pins).unwrap();
    let trust = DurablePeerTrustOperations::with_peer_pin_store(membership_store, pin_store);
    futures_lite::future::block_on(trust.trust_peer(remote)).unwrap();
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
            software_version: "reconnect-leaks-test".to_owned(),
            capabilities: NodeCapabilities::default(),
            segment: None,
            direct_neighbors: Vec::new(),
        },
        handshake_deadline: Instant::now() + Duration::from_secs(5),
        active_deadline,
    }
}

fn count_entries(directory: &str) -> usize {
    fs::read_dir(directory).unwrap().count()
}

/// Threads and open file descriptors of this process.
fn resources() -> (usize, usize) {
    (
        count_entries("/proc/self/task"),
        count_entries("/proc/self/fd"),
    )
}

fn until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// What the host thread does with each accepted session.
enum HostCommand {
    /// Drop the current session, closing its TCP connection like a lost link.
    Lose,
    Finish,
}

#[test]
fn repeated_reconnects_leak_no_sessions_threads_or_files() {
    let joiner = Arc::new(LocalControlTlsIdentity::generate(node(1)).unwrap());
    let host = LocalControlTlsIdentity::generate(node(2)).unwrap();
    let joiner_pin =
        PinnedControlTlsPeer::new(network(), joiner.node(), joiner.fingerprint()).unwrap();
    let host_pin = PinnedControlTlsPeer::new(network(), host.node(), host.fingerprint()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();

    // One long-lived host thread, like the host daemon's control worker.
    let host_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
    let (commands, host_commands) = mpsc::channel::<HostCommand>();
    let (accepted, wait_for_accept) = mpsc::channel::<()>();
    let host_thread = {
        let registry = Arc::clone(&host_registry);
        thread::spawn(move || {
            let dir = TestDirectory::new("host");
            let trust = trust_for(&dir.0, joiner_pin.node(), joiner_pin.fingerprint());
            loop {
                let (socket, _) = listener.accept().unwrap();
                let mut session = accept_registered_control_session(
                    socket,
                    &host,
                    &[joiner_pin],
                    &trust,
                    setup(),
                    Arc::clone(&registry),
                )
                .unwrap();
                accepted.send(()).unwrap();
                let command = host_commands.recv().unwrap();
                session.cancel();
                drop(session);
                if matches!(command, HostCommand::Finish) {
                    return;
                }
            }
        })
    };

    let joiner_dir = TestDirectory::new("joiner");
    let joiner_trust = Arc::new(trust_for(
        &joiner_dir.0,
        host_pin.node(),
        host_pin.fingerprint(),
    ));
    let joiner_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
    let supervisors = ControlSupervisors::new();
    let mut baseline = None;

    for cycle in 0..WARM_UP_CYCLES + MEASURED_CYCLES {
        let local = Arc::clone(&joiner);
        let trust = Arc::clone(&joiner_trust);
        let registry = Arc::clone(&joiner_registry);
        futures_lite::future::block_on(supervisors.start(network(), move |stop, established| {
            let socket = TcpStream::connect(address).map_err(|error| {
                CoreError::with_diagnostic(ErrorKind::PanFailure, "dial failed", error.to_string())
            })?;
            let mut session = connect_registered_control_session(
                socket,
                &local,
                host_pin,
                &trust,
                setup(),
                registry,
            )
            .map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::AuthenticationFailed,
                    "control session failed",
                    error.to_string(),
                )
            })?;
            established.report(Ok(()));
            // Read the host's frames, as the joiner's supervision loop does, until the session
            // ends or a stop is requested.
            let admitted = Instant::now();
            while !stop.load(Ordering::Acquire) {
                let now_ms = 10 + u64::try_from(admitted.elapsed().as_millis()).unwrap();
                let read = session.receive_next_with_budget_at(now_ms, Duration::from_millis(20));
                if read.is_err() || session.is_terminal() {
                    return Err(CoreError::new(
                        ErrorKind::PanFailure,
                        "the control session to the host ended",
                    ));
                }
            }
            Ok(())
        }))
        .unwrap_or_else(|error| panic!("cycle {cycle}: session not established: {error}"));
        wait_for_accept.recv().unwrap();
        assert_eq!(joiner_registry.lock().unwrap().len(), 1, "cycle {cycle}");
        assert_eq!(host_registry.lock().unwrap().len(), 1, "cycle {cycle}");

        // The host loses the session; the joiner's worker ends on its own and, as in
        // `client_link`, the ended entry is stopped (joined) before the next start.
        commands.send(HostCommand::Lose).unwrap();
        until("the worker to report the loss", || {
            matches!(
                supervisors.state(network()),
                Some(SupervisedState::Ended(Some(_)))
            )
        });
        supervisors.stop(network()).unwrap();
        assert!(
            !supervisors.is_supervised(network()).unwrap(),
            "cycle {cycle}"
        );
        until("both registries to empty", || {
            joiner_registry.lock().unwrap().is_empty() && host_registry.lock().unwrap().is_empty()
        });

        if cycle + 1 == WARM_UP_CYCLES {
            baseline = Some(resources());
        } else if let Some(expected) = baseline {
            // Closed sockets can take a moment to leave the descriptor table on another thread.
            until("threads and files to return to the baseline", || {
                resources() == expected
            });
        }
    }

    // A final session, ended by a stop request rather than a loss, also leaves nothing.
    let local = Arc::clone(&joiner);
    let trust = Arc::clone(&joiner_trust);
    let registry = Arc::clone(&joiner_registry);
    futures_lite::future::block_on(supervisors.start(network(), move |stop, established| {
        let socket = TcpStream::connect(address).unwrap();
        let mut session =
            connect_registered_control_session(socket, &local, host_pin, &trust, setup(), registry)
                .unwrap();
        established.report(Ok(()));
        while !stop.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(5));
        }
        session.cancel();
        Ok(())
    }))
    .unwrap();
    wait_for_accept.recv().unwrap();
    supervisors.stop(network()).unwrap();
    commands.send(HostCommand::Finish).unwrap();
    host_thread.join().unwrap();
    assert!(joiner_registry.lock().unwrap().is_empty());
    assert!(host_registry.lock().unwrap().is_empty());
    assert!(!supervisors.is_supervised(network()).unwrap());
    let (threads, files) = baseline.unwrap();
    // The host thread has ended and its listener is closed.
    until("the host thread and listener to be released", || {
        resources() == (threads - 1, files - 1)
    });
}
