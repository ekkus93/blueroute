//! P7-004 daemon-owned inbound NAP/TLS listener (software-first).
//!
//! An independent worker keeps synchronous TLS I/O off the D-Bus executor.
//! Only durable enrolled pins can pass TLS and Hello. Active sessions poll
//! replay-checked Heartbeat/Goodbye under bounded per-peer read slices.
//! This does not enable production JoinNetwork or prove Bluetooth radio behavior.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use blueroute_core::{LinkState, NetworkId, NodeCapabilities, NodeId, Sourced};
use blueroute_linux::NetworkMembershipStore;
use blueroute_protocol::control::HelloFacts;
use blueroute_protocol::session::{ConnectionDeadline, ConnectionStage, ControlSessionRegistry};
use blueroute_protocol::{DiagnosticLinkTransition, ReportedFacts};
use futures_lite::future;

use crate::control_tls::ControlSessionRead;
use crate::{
    ApprovedControlSetup, DurablePeerTrustOperations, LocalControlTlsIdentity, NetworkOperations,
    ObservedControlListener, RegisteredControlSession, current_network,
};

const POLL_INTERVAL: Duration = Duration::from_millis(250);
/// How often live sessions and the listener are rechecked against durable membership and the
/// backend-observed NAP endpoint. Each recheck reads NetworkManager's profiles over D-Bus, so
/// doing it every tick cost about 8% CPU on an idle host (rig, 2026-12-11).
const SUPERVISE_INTERVAL: Duration = Duration::from_secs(1);
/// The same recheck with no session and no handshake in progress. It then only decides whether
/// to retire the listener, and every connection is still accepted only through fresh before and
/// after ownership observations and a fresh check when its handshake finishes, so a slower recheck
/// cannot admit anyone. Its NetworkManager query is what an idle host spends most of its CPU on.
/// A durable leave or network change is still seen on the next tick by a cheap read of the saved
/// membership, which starts the full recheck at once (RIG-29).
const IDLE_SUPERVISE_INTERVAL: Duration = Duration::from_secs(3);
const REBIND_INTERVAL: Duration = Duration::from_secs(2);
const MAX_OWNED_SESSIONS: usize = 32;
const SESSION_READ_SLICE: Duration = Duration::from_millis(10);
/// Matches the PANU side's budget: a loaded Bluetooth PAN can take seconds per round trip, and
/// TLS 1.3 plus the Hello exchange need about three (RIG-13).
const CONTROL_HANDSHAKE_BUDGET: Duration = Duration::from_secs(15);
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(5);
const HEARTBEAT_WRITE_BUDGET: Duration = Duration::from_millis(100);
const GOODBYE_WRITE_BUDGET: Duration = Duration::from_millis(100);
/// Per client: the host is about to close its network and nothing waits on this but the leave.
/// A loaded PAN round trip takes tens of milliseconds (rig, 2026-12-12).
const NETWORK_CLOSED_WRITE_BUDGET: Duration = Duration::from_millis(500);
/// Time for the worker to notice a close request, added to the per-session budget.
const NETWORK_CLOSED_PICKUP: Duration = Duration::from_millis(250);
/// A leave never waits longer than this for the announcement (C-02).
const NETWORK_CLOSED_CAP: Duration = Duration::from_secs(5);
const ACTIVE_CLOCK_BASE_MS: u64 = 3;

/// The peers that currently hold an authenticated control session with this computer: a host's
/// clients (P6-007 diagnostics; updated by the worker every tick, empty when no listener is
/// bound) and a joined client's host (while its supervised session is up).
///
/// It also carries the network's topology record exchange (P9-004 T5b), which both sides feed.
#[derive(Clone, Default)]
pub struct AuthenticatedControlPeers(
    Arc<Mutex<PeerBoard>>,
    Arc<crate::topology_exchange::TopologyExchange>,
);

/// Peers with a live mutually authenticated control session, with what each reported about
/// itself in its Hello (display only; nothing is decided from it).
#[derive(Debug, Default)]
struct PeerBoard {
    /// A host's clients, sorted and without duplicates.
    hosted: Vec<(NodeId, ReportedFacts)>,
    /// A joined client's host, while its supervised session is up.
    joined_host: Option<(NodeId, ReportedFacts, u64)>,
    /// The latest sessions starting and ending, oldest first (P11-005).
    transitions: VecDeque<DiagnosticLinkTransition>,
    next_generation: u64,
    /// The worker's current listener: its network and generation (C-02). A close request is
    /// scoped to one of these, so one for an earlier listener can never end a later one's
    /// sessions.
    listener: Option<(NetworkId, u64)>,
    worker: Option<thread::Thread>,
    close_next: u64,
    /// The request waiting for the worker, if it has not picked it up.
    close_pending: Option<CloseRequest>,
    /// The ticket a leave is still waiting on, and where the worker leaves the answer.
    close_waiting: Option<u64>,
    close_outcome: Option<CloseOutcome>,
    /// A committed closure refuses new admissions for this network (C-02).
    closing: Option<NetworkId>,
    /// The control sessions the host's topology actuator refuses, with the network it was built
    /// for (P9-004 T6d3d, decision 2026-12-15): clients its adopted plan attaches to another
    /// hub. Published by the worker only with acting on; `None` refuses nobody.
    plan_refusals: Option<(NetworkId, BTreeSet<NodeId>)>,
    /// The same for a member hub's actuator, published by its own thread. A client either set
    /// refuses is refused.
    member_plan_refusals: Option<(NetworkId, BTreeSet<NodeId>)>,
    /// Tests only: the per-session `NetworkClosed` write budget, to force the real write to fail.
    #[cfg(test)]
    write_budget_for_tests: Option<Duration>,
    /// Tests only: the last outcome the worker reported, kept after the leave takes it.
    #[cfg(test)]
    last_close_outcome_for_tests: Option<CloseOutcome>,
}

/// How many link transitions diagnostics keep (P11-005).
const LINK_TRANSITIONS_KEPT: usize = 16;

impl PeerBoard {
    fn record(&mut self, peer: NodeId, state: LinkState) {
        if self.transitions.len() == LINK_TRANSITIONS_KEPT {
            self.transitions.pop_front();
        }
        self.transitions.push_back(DiagnosticLinkTransition {
            timestamp_unix_ms: crate::unix_time_ms(),
            peer,
            state,
        });
    }

    /// Replace the host's client list, recording each session that ended, then each that began.
    fn replace_hosted(&mut self, peers: Vec<(NodeId, ReportedFacts)>) {
        let listed = |list: &[(NodeId, ReportedFacts)], peer: NodeId| {
            list.iter().any(|(known, _)| *known == peer)
        };
        let ended: Vec<NodeId> = self
            .hosted
            .iter()
            .map(|(peer, _)| *peer)
            .filter(|peer| !listed(&peers, *peer))
            .collect();
        let began: Vec<NodeId> = peers
            .iter()
            .map(|(peer, _)| *peer)
            .filter(|peer| !listed(&self.hosted, *peer))
            .collect();
        for peer in ended {
            self.record(peer, LinkState::Disconnected);
        }
        for peer in began {
            self.record(peer, LinkState::Active);
        }
        self.hosted = peers;
    }
}

/// One request to tell a listener's sessions that the network is closing (P7-006, C-02).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CloseRequest {
    ticket: u64,
    network: NetworkId,
    generation: u64,
}

/// What a network-closed announcement achieved. Informational only: the closure is committed
/// whatever it says (CLOSE-05).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CloseOutcome {
    /// Sessions that were sent `NetworkClosed`.
    pub notified: usize,
    /// Sessions whose write failed or timed out.
    pub failed: usize,
    /// The worker applied the request to its listener. `false` when there was nothing to tell,
    /// or the request no longer matched the listener.
    pub applied: bool,
    /// The leave stopped waiting before the worker answered.
    pub timed_out: bool,
}

/// How long a leave waits for the worker: 500 ms per session (the worker's write budget) plus a
/// little for the worker to notice, capped at five seconds.
pub(crate) fn network_closed_budget(sessions: usize) -> Duration {
    (NETWORK_CLOSED_WRITE_BUDGET * u32::try_from(sessions).unwrap_or(u32::MAX)
        + NETWORK_CLOSED_PICKUP)
        .min(NETWORK_CLOSED_CAP)
}

impl AuthenticatedControlPeers {
    /// The network's topology record exchange (P9-004 T5b).
    pub fn topology(&self) -> &crate::topology_exchange::TopologyExchange {
        &self.1
    }

    /// The exchange itself, shared (P9-004 T6d3b: the actuator's radio directory).
    pub fn topology_shared(&self) -> Arc<crate::topology_exchange::TopologyExchange> {
        self.1.clone()
    }

    /// The exchange as the vouched-member source for peer trust (P9-004 T4b).
    pub fn vouched_admissions(&self) -> Arc<dyn crate::VouchedAdmissions> {
        self.1.clone()
    }

    /// A host's authenticated clients, sorted and without duplicates. A poisoned lock reads as
    /// empty rather than stale.
    pub fn snapshot(&self) -> Vec<NodeId> {
        self.hosted().into_iter().map(|(peer, _)| peer).collect()
    }

    /// A host's authenticated clients with what each reported about itself.
    pub fn hosted(&self) -> Vec<(NodeId, ReportedFacts)> {
        self.0
            .lock()
            .map(|board| board.hosted.clone())
            .unwrap_or_default()
    }

    /// A joined client's host while its authenticated session is up, with what it reported.
    pub fn joined_host(&self) -> Option<(NodeId, ReportedFacts)> {
        self.0.lock().ok().and_then(|board| {
            board
                .joined_host
                .as_ref()
                .map(|(peer, facts, _)| (*peer, facts.clone()))
        })
    }

    /// The latest authenticated sessions starting and ending, oldest first (P11-005).
    pub fn recent_transitions(&self) -> Vec<DiagnosticLinkTransition> {
        self.0
            .lock()
            .map(|board| board.transitions.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Refuse new admissions for `network` from now on (C-02). Called when a closure commits.
    pub fn begin_closing(&self, network: NetworkId) {
        if let Ok(mut board) = self.0.lock() {
            board.closing = Some(network);
        }
    }

    /// The closure of `network` finished; later admissions are decided by membership alone.
    pub fn finish_closing(&self, network: NetworkId) {
        if let Ok(mut board) = self.0.lock()
            && board.closing == Some(network)
        {
            board.closing = None;
        }
    }

    /// Publish the sessions the host actuator refuses, or `None` (P9-004 T6d3d).
    pub(crate) fn publish_plan_refusals(&self, scope: Option<(NetworkId, BTreeSet<NodeId>)>) {
        if let Ok(mut board) = self.0.lock() {
            board.plan_refusals = scope;
        }
    }

    /// Publish the sessions a member hub actuator refuses, or `None` (T6d3d).
    pub(crate) fn publish_member_plan_refusals(
        &self,
        scope: Option<(NetworkId, BTreeSet<NodeId>)>,
    ) {
        if let Ok(mut board) = self.0.lock() {
            board.member_plan_refusals = scope;
        }
    }

    /// Whether no published refusal set refuses `client` a session for `network`. An
    /// unreadable board refuses.
    pub(crate) fn plan_admits(
        &self,
        network: NetworkId,
        client: NodeId,
    ) -> Result<(), &'static str> {
        let scopes = {
            let board = self
                .0
                .lock()
                .map_err(|_| "the control peer board is unreadable")?;
            [
                board.plan_refusals.clone(),
                board.member_plan_refusals.clone(),
            ]
        };
        for scope in &scopes {
            crate::topology_actuator::plan_admits(
                scope.as_ref().map(|(built_for, scope)| (*built_for, scope)),
                network,
                client,
            )?;
        }
        Ok(())
    }

    pub(crate) fn admission_closed(&self, network: NetworkId) -> bool {
        self.0
            .lock()
            .map(|board| board.closing == Some(network))
            .unwrap_or(true)
    }

    fn register_worker(&self, thread: thread::Thread) {
        if let Ok(mut board) = self.0.lock() {
            board.worker = Some(thread);
        }
    }

    pub(crate) fn publish_listener(&self, listener: Option<(NetworkId, u64)>) {
        if let Ok(mut board) = self.0.lock() {
            board.listener = listener;
        }
    }

    /// Ask the worker to send `NetworkClosed` to the sessions of its current listener for
    /// `network` and end them (P7-006). `None` when no listener serves that network. The request
    /// names that listener's generation, so it applies to it alone.
    fn request_network_closed(&self, network: NetworkId) -> Option<CloseRequest> {
        let mut board = self.0.lock().ok()?;
        let (listening, generation) = board.listener?;
        if listening != network {
            return None;
        }
        board.close_next += 1;
        let request = CloseRequest {
            ticket: board.close_next,
            network,
            generation,
        };
        board.close_pending = Some(request);
        board.close_waiting = Some(request.ticket);
        board.close_outcome = None;
        if let Some(worker) = &board.worker {
            worker.unpark();
        }
        Some(request)
    }

    /// The worker takes the waiting request exactly once.
    fn take_close_request(&self) -> Option<CloseRequest> {
        self.0.lock().ok()?.close_pending.take()
    }

    fn finish_close(&self, ticket: u64, outcome: CloseOutcome) {
        if let Ok(mut board) = self.0.lock() {
            #[cfg(test)]
            {
                board.last_close_outcome_for_tests = Some(outcome);
            }
            if board.close_waiting == Some(ticket) {
                board.close_outcome = Some(outcome);
            }
        }
    }

    /// The per-session budget for writing `NetworkClosed`.
    fn network_closed_write_budget(&self) -> Duration {
        #[cfg(test)]
        if let Some(budget) = self
            .0
            .lock()
            .ok()
            .and_then(|board| board.write_budget_for_tests)
        {
            return budget;
        }
        NETWORK_CLOSED_WRITE_BUDGET
    }

    fn withdraw_close(&self, ticket: u64) {
        if let Ok(mut board) = self.0.lock() {
            if board
                .close_pending
                .is_some_and(|pending| pending.ticket == ticket)
            {
                board.close_pending = None;
            }
            if board.close_waiting == Some(ticket) {
                board.close_waiting = None;
                board.close_outcome = None;
            }
        }
    }

    fn take_close_outcome(&self, ticket: u64) -> Option<CloseOutcome> {
        let mut board = self.0.lock().ok()?;
        if board.close_waiting != Some(ticket) {
            return None;
        }
        let outcome = board.close_outcome.take()?;
        board.close_waiting = None;
        Some(outcome)
    }

    /// Tell the sessions of this host's listener for `network` that it is closing and wait,
    /// bounded by [`network_closed_budget`], until the worker has sent it. Returns at once with
    /// nothing applied when no client is connected. A request still waiting at the deadline, or
    /// whose caller is dropped, is withdrawn: it can never end a later network's sessions.
    pub async fn announce_network_closed(&self, network: NetworkId) -> CloseOutcome {
        let sessions = self.hosted().len();
        if sessions == 0 {
            return CloseOutcome::default();
        }
        let Some(request) = self.request_network_closed(network) else {
            return CloseOutcome::default();
        };
        let _withdraw = WithdrawOnDrop {
            peers: self,
            ticket: request.ticket,
        };
        let deadline = Instant::now() + network_closed_budget(sessions);
        loop {
            if let Some(outcome) = self.take_close_outcome(request.ticket) {
                return outcome;
            }
            if Instant::now() >= deadline {
                return CloseOutcome {
                    timed_out: true,
                    ..CloseOutcome::default()
                };
            }
            async_io::Timer::after(Duration::from_millis(20)).await;
        }
    }

    /// Record a joined client's live session to its host until the returned guard is dropped.
    pub fn publish_joined_host(&self, peer: NodeId, facts: ReportedFacts) -> JoinedHostGuard {
        let generation = self.0.lock().map_or(0, |mut board| {
            board.next_generation += 1;
            let generation = board.next_generation;
            // A newer session to the same host replaces the old one without a gap.
            match board.joined_host.as_ref().map(|(known, _, _)| *known) {
                Some(known) if known == peer => {}
                Some(known) => {
                    board.record(known, LinkState::Disconnected);
                    board.record(peer, LinkState::Active);
                }
                None => board.record(peer, LinkState::Active),
            }
            board.joined_host = Some((peer, facts, generation));
            generation
        });
        JoinedHostGuard {
            peers: self.clone(),
            generation,
        }
    }

    /// Make every `NetworkClosed` write run out of time before its first byte.
    #[cfg(test)]
    pub(crate) fn fail_network_closed_writes_for_tests(&self) {
        if let Ok(mut board) = self.0.lock() {
            board.write_budget_for_tests = Some(Duration::ZERO);
        }
    }

    #[cfg(test)]
    pub(crate) fn last_close_outcome_for_tests(&self) -> Option<CloseOutcome> {
        self.0
            .lock()
            .ok()
            .and_then(|board| board.last_close_outcome_for_tests)
    }

    #[cfg(test)]
    pub(crate) fn close_pending_for_tests(&self) -> bool {
        self.0
            .lock()
            .is_ok_and(|board| board.close_pending.is_some())
    }

    #[cfg(test)]
    pub(crate) fn set_for_tests(&self, peers: Vec<NodeId>) {
        let facts = ReportedFacts {
            software_version: "0.1.0".to_owned(),
            capabilities: NodeCapabilities::default(),
        };
        if let Ok(mut board) = self.0.lock() {
            board.replace_hosted(
                peers
                    .into_iter()
                    .map(|peer| (peer, facts.clone()))
                    .collect(),
            );
        }
    }

    fn publish(&self, sessions: &[RegisteredControlSession<'_>]) {
        let mut peers: Vec<(NodeId, ReportedFacts)> = sessions
            .iter()
            .map(|session| (session.peer(), ReportedFacts::from(session.facts())))
            .collect();
        peers.sort_by_key(|(peer, _)| *peer.as_bytes());
        peers.dedup_by_key(|(peer, _)| *peer);
        if let Ok(mut board) = self.0.lock() {
            board.replace_hosted(peers);
        }
    }
}

impl crate::closing::ClosureAnnouncer for AuthenticatedControlPeers {
    fn begin(&self, network: NetworkId) {
        self.begin_closing(network);
    }

    fn announce(
        &self,
        network: NetworkId,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = CloseOutcome> + Send + '_>> {
        Box::pin(self.announce_network_closed(network))
    }

    fn finished(&self, network: NetworkId) {
        self.finish_closing(network);
    }
}

/// Withdraws a close request when its waiter ends for any reason, including being dropped.
struct WithdrawOnDrop<'a> {
    peers: &'a AuthenticatedControlPeers,
    ticket: u64,
}

impl Drop for WithdrawOnDrop<'_> {
    fn drop(&mut self) {
        self.peers.withdraw_close(self.ticket);
    }
}

/// Clears a joined client's host from [`AuthenticatedControlPeers`] when its session ends, unless
/// a newer session has replaced it meanwhile.
#[must_use = "the host is listed only while the guard lives"]
pub struct JoinedHostGuard {
    peers: AuthenticatedControlPeers,
    generation: u64,
}

impl Drop for JoinedHostGuard {
    fn drop(&mut self) {
        if let Ok(mut board) = self.peers.0.lock()
            && board
                .joined_host
                .as_ref()
                .is_some_and(|(_, _, generation)| *generation == self.generation)
            && let Some((peer, _, _)) = board.joined_host.take()
        {
            board.record(peer, LinkState::Disconnected);
        }
    }
}

/// A daemon-lifetime owner for the NAP control worker.
///
/// Drop requests cancellation and wakes the worker's idle park. Call
/// `shutdown` to also wait for the worker to close all owned TLS sessions.
/// An in-flight bounded handshake or backend observation may delay the join.
pub struct DaemonControlWorker {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    peers: AuthenticatedControlPeers,
}

impl DaemonControlWorker {
    /// A live view of the host's authenticated control peers, for diagnostics.
    pub fn authenticated_peers(&self) -> AuthenticatedControlPeers {
        self.peers.clone()
    }

    fn request_stop(&self) {
        self.stop.store(true, Ordering::Release);
        if let Some(handle) = &self.handle {
            handle.thread().unpark();
        }
    }

    /// Request orderly teardown and wait for the worker thread to finish.
    pub fn shutdown(mut self) -> thread::Result<()> {
        self.request_stop();
        self.handle.take().expect("worker handle").join()
    }
}

impl Drop for DaemonControlWorker {
    fn drop(&mut self) {
        // Do not block an async daemon executor on thread shutdown in Drop.
        self.request_stop();
    }
}

/// Retain this owner for the daemon lifetime. No active NAP means no
/// listener; a newly hosted NAP is discovered by a fresh guarded bind.
pub fn spawn_daemon_control_worker(
    membership: NetworkMembershipStore,
    operations: Arc<dyn NetworkOperations>,
    trust: Arc<DurablePeerTrustOperations>,
    local: LocalControlTlsIdentity,
    capabilities: NodeCapabilities,
) -> std::io::Result<DaemonControlWorker> {
    spawn_daemon_control_worker_with_peers(
        membership,
        operations,
        trust,
        local,
        capabilities,
        AuthenticatedControlPeers::default(),
    )
}

/// As `spawn_daemon_control_worker`, publishing into a handle created beforehand (so the D-Bus
/// service can hold it before the worker starts).
pub fn spawn_daemon_control_worker_with_peers(
    membership: NetworkMembershipStore,
    operations: Arc<dyn NetworkOperations>,
    trust: Arc<DurablePeerTrustOperations>,
    local: LocalControlTlsIdentity,
    capabilities: NodeCapabilities,
    peers: AuthenticatedControlPeers,
) -> std::io::Result<DaemonControlWorker> {
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = Arc::clone(&stop);
    let worker_peers = peers.clone();
    let handle = thread::Builder::new()
        .name("blueroute-control-tls".to_owned())
        .spawn(move || {
            run_worker(
                membership,
                operations,
                trust,
                local,
                capabilities,
                worker_stop,
                &worker_peers,
            );
            // Nothing is supervised any more once the worker has exited.
            worker_peers.publish(&[]);
        })?;
    Ok(DaemonControlWorker {
        stop,
        handle: Some(handle),
        peers,
    })
}

pub(crate) fn control_setup(
    network: NetworkId,
    capabilities: NodeCapabilities,
) -> ApprovedControlSetup {
    // This Active clock is advanced by the verified inbound frame reader.
    // Its 30-second idle expiry is never refreshed by an empty socket poll.
    let mut active_deadline = ConnectionDeadline::new(0);
    active_deadline
        .advance(ConnectionStage::TlsHandshake, 1)
        .expect("stage");
    active_deadline
        .advance(ConnectionStage::Hello, 2)
        .expect("stage");
    active_deadline
        .advance(ConnectionStage::Active, 3)
        .expect("stage");
    ApprovedControlSetup {
        network,
        facts: HelloFacts {
            software_version: env!("CARGO_PKG_VERSION").to_owned(),
            capabilities,
            segment: None,
            direct_neighbors: Vec::new(),
        },
        handshake_deadline: Instant::now() + CONTROL_HANDSHAKE_BUDGET,
        active_deadline,
    }
}

/// The segment prefix this host serves, if the listener's address is a hub address the
/// network's address plan allows: the bootstrap host's, or a member hub's `.1` of a pool
/// segment (T6e2c1). Otherwise none is reported (fail closed).
fn hosted_segment(
    network: NetworkId,
    endpoint: std::net::SocketAddrV4,
) -> Option<blueroute_core::IpPrefix> {
    let pool = blueroute_core::Ipv4AddressPool::default();
    let host = blueroute_core::IpPrefix::new(
        std::net::IpAddr::V4(*endpoint.ip()),
        pool.segment_prefix_len,
    )
    .ok()?;
    blueroute_core::hub_segment_of(network, pool, host).ok()
}

/// A member hub's record carries its uplink (T6e2c3a): the hub its outbound session holds, a
/// session peer and an approval of its own (the member pinned it when it joined).
fn with_noted_uplink(
    mut topology: crate::topology_exchange::LocalTopology,
    uplink: Option<(NodeId, blueroute_protocol::peer_pin::SpkiSha256)>,
) -> crate::topology_exchange::LocalTopology {
    if let Some((hub, key)) = uplink {
        topology.uplink = Some(hub);
        topology.peers.insert(hub, key);
        topology.approved.insert(hub, key);
    }
    topology
}

/// Whether the listener is on the network's first host's bootstrap address.
fn is_first_host_endpoint(network: NetworkId, endpoint: std::net::SocketAddrV4) -> bool {
    blueroute_core::Ipv4StarAddressPlan::for_network(
        network,
        blueroute_core::Ipv4AddressPool::default(),
    )
    .is_ok_and(|plan| plan.host.address == std::net::IpAddr::V4(*endpoint.ip()))
}

// Map each verified generation's admission Instant onto the Active
// ConnectionDeadline's logical clock. A regressed or overflowing clock
// cannot grant extra session lifetime.
fn session_clock_ms(admitted: Instant, now: Instant) -> Option<u64> {
    let elapsed = now.checked_duration_since(admitted)?;
    u64::try_from(elapsed.as_millis())
        .ok()?
        .checked_add(ACTIVE_CLOCK_BASE_MS)
}

/// P6-007: admit a newly authenticated peer only while the hosted star is below the local NAP
/// policy ceiling. A peer that already holds a session never counts twice, and an unknown or zero
/// ceiling refuses everyone (fail closed). Only the ceiling is read from the startup capability
/// snapshot: it is configuration, not an observation, and NAP ownership is observed separately.
fn within_policy_ceiling(
    ceiling: Option<&Sourced<u16>>,
    active: impl IntoIterator<Item = NodeId>,
    candidate: NodeId,
) -> Result<(), &'static str> {
    let ceiling = match ceiling {
        Some(ceiling) if ceiling.value > 0 => usize::from(ceiling.value),
        _ => return Err("the NAP client policy ceiling is unknown"),
    };
    let peers: std::collections::BTreeSet<[u8; 16]> =
        active.into_iter().map(|peer| *peer.as_bytes()).collect();
    if peers.contains(candidate.as_bytes()) || peers.len() < ceiling {
        Ok(())
    } else {
        Err("the NAP client policy ceiling is reached")
    }
}

/// P9-004 T6d3c2: admit a newly authenticated client only if no admitted session peer holds
/// its address in this hub's segment (each client's address comes from its NodeId alone); a
/// peer already admitted is not its own rival. This keeps two clients off one address; it
/// authorizes nobody. A production listener binds only at a hub address the plan allows
/// (SPEC invariant 20), so its segment is known; with none (a loopback test listener) there
/// is no address to compare and nothing is refused for it.
fn address_free(
    segment: Option<blueroute_core::IpPrefix>,
    active: impl IntoIterator<Item = NodeId>,
    candidate: NodeId,
) -> Result<(), &'static str> {
    let Some(segment) = segment else {
        return Ok(());
    };
    match blueroute_core::colliding_client(segment, candidate, active) {
        Ok(None) => Ok(()),
        Ok(Some(_)) => Err("another admitted client already has this client's address"),
        Err(_) => Err("this client's address cannot be computed in this hub's segment"),
    }
}

fn heartbeat_due(last_sent: Instant, now: Instant) -> bool {
    now.checked_duration_since(last_sent)
        .is_some_and(|elapsed| elapsed >= HEARTBEAT_INTERVAL)
}

/// At most this many inbound TLS and Hello exchanges run at once, each on its own helper thread
/// and each bounded by `CONTROL_HANDSHAKE_BUDGET`. Further connections wait in the listen backlog.
const MAX_PENDING_HANDSHAKES: usize = 4;

/// An inbound handshake running on a helper thread, with a handle to its socket so it can be cut
/// short when its listener is retired or the worker stops.
struct PendingHandshake {
    id: u64,
    socket: std::net::TcpStream,
}

/// A helper thread's result, tagged with the listener generation it was accepted on.
struct FinishedHandshake<'a> {
    id: u64,
    generation: u64,
    result: Result<RegisteredControlSession<'a>, String>,
}

/// Shut every pending handshake's socket down, so its helper thread fails at once.
fn cut_off(pending: &mut Vec<PendingHandshake>) {
    for candidate in pending.drain(..) {
        let _ = candidate.socket.shutdown(std::net::Shutdown::Both);
    }
}

/// Send each session the terminal `NetworkClosed`, each within its own budget, and end them all.
fn send_network_closed(
    sessions: &mut Vec<RegisteredControlSession<'_>>,
    budget: Duration,
) -> (usize, usize) {
    let (mut notified, mut failed) = (0, 0);
    for session in sessions.iter_mut() {
        let sent = Instant::now()
            .checked_add(budget)
            .is_some_and(|deadline| session.send_network_closed_until(deadline).is_ok());
        if sent {
            notified += 1;
        } else {
            failed += 1;
        }
    }
    sessions.clear();
    (notified, failed)
}

fn run_worker(
    membership: NetworkMembershipStore,
    operations: Arc<dyn NetworkOperations>,
    trust: Arc<DurablePeerTrustOperations>,
    local: LocalControlTlsIdentity,
    capabilities: NodeCapabilities,
    stop: Arc<AtomicBool>,
    peers: &AuthenticatedControlPeers,
) {
    peers.register_worker(thread::current());
    thread::scope(|scope| {
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut listener: Option<ObservedControlListener> = None;
        let mut sessions: Vec<RegisteredControlSession<'_>> = Vec::new();
        let mut registered_at: BTreeMap<[u8; 16], Instant> = BTreeMap::new();
        let mut heartbeat_sent_at: BTreeMap<[u8; 16], Instant> = BTreeMap::new();
        let mut records_offered_at: BTreeMap<[u8; 16], Option<Instant>> = BTreeMap::new();
        let mut supervised_at: Option<Instant> = None;
        let (finished_tx, finished) = mpsc::channel::<FinishedHandshake<'_>>();
        let mut pending: Vec<PendingHandshake> = Vec::new();
        let mut generation: u64 = 0;
        let mut next_id: u64 = 0;
        // P9-004 T6d3b: the host's topology actuator, only when acting is switched on.
        let acting = crate::acting_requested();
        let mut actuator: Option<crate::topology_actuator::HostActuator> = None;
        while !stop.load(Ordering::Acquire) {
            // P7-006: a host leave asked to tell every client first, while the PAN is still up.
            // Best effort: a client that cannot be reached is dropped like any other session.
            // C-02: the request names the listener it was made for. One for a listener that has
            // since been replaced, or another network, ends nothing.
            if let Some(request) = peers.take_close_request() {
                let applies = generation == request.generation
                    && listener
                        .as_ref()
                        .is_some_and(|owner| owner.network() == request.network);
                let mut outcome = CloseOutcome::default();
                if applies {
                    let (notified, failed) =
                        send_network_closed(&mut sessions, peers.network_closed_write_budget());
                    outcome = CloseOutcome {
                        notified,
                        failed,
                        applied: true,
                        timed_out: false,
                    };
                    registered_at.clear();
                    heartbeat_sent_at.clear();
                    peers.publish(&sessions);
                }
                peers.finish_close(request.ticket, outcome);
            }
            if listener.is_none() && !pending.is_empty() {
                // Their listener is gone: cut their handshakes short. Late results are dropped.
                cut_off(&mut pending);
            }
            if listener.is_none() {
                peers.publish_listener(None);
                peers.topology().clear_hosting();
                supervised_at = None;
                sessions.clear();
                registered_at.clear();
                heartbeat_sent_at.clear();
                peers.publish(&sessions);
                // A backend may still report a stale owned NAP after a local
                // leave or corrupted membership state. Never bind a TCP ingress
                // listener until durable local-host membership is valid.
                match membership.load().and_then(|saved| current_network(&saved)) {
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        thread::park_timeout(REBIND_INTERVAL);
                        continue;
                    }
                    Err(error) => {
                        eprintln!(
                            "BlueRoute NAP membership preflight denied: {:?}",
                            error.kind()
                        );
                        thread::park_timeout(REBIND_INTERVAL);
                        continue;
                    }
                }
                if stop.load(Ordering::Acquire) {
                    break;
                }
                let bound = future::block_on(operations.bind_guarded_control_listener());
                // Shutdown can race an awaited backend bind. Its newly owned TCP
                // listener must be dropped without further membership observations
                // or session admission once cancellation was requested.
                if stop.load(Ordering::Acquire) {
                    break;
                }
                match bound {
                    Ok(Some(bound)) => {
                        // A durable leave or network switch can race the backend
                        // bind. Drop the newly bound TCP socket before handing it
                        // to the supervisor unless its local network still agrees
                        // with a *fresh* durable membership read. The subsequent
                        // supervision tick also checks the observed NAP endpoint.
                        match membership.load().and_then(|saved| current_network(&saved)) {
                            Ok(Some(network)) if network == bound.network() => {
                                generation += 1;
                                listener = Some(bound);
                                peers.publish_listener(Some((network, generation)));
                            }
                            Ok(_) => {
                                eprintln!(
                                    "BlueRoute NAP listener bind raced durable network change"
                                )
                            }
                            Err(error) => eprintln!(
                                "BlueRoute NAP listener post-bind membership denied: {:?}",
                                error.kind()
                            ),
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!(
                            "BlueRoute NAP listener bind denied: {:?}: {error}",
                            error.kind()
                        )
                    }
                }
                if listener.is_none() {
                    thread::park_timeout(REBIND_INTERVAL);
                    continue;
                }
            }
            let owner = listener.as_mut().expect("checked bound listener");
            let interval = supervise_interval(sessions.len(), pending.len());
            let supervise_due = supervised_at.is_none_or(|last| last.elapsed() >= interval)
                || !matches!(
                    membership.load().and_then(|saved| current_network(&saved)),
                    Ok(Some(network)) if network == owner.network()
                );
            if supervise_due {
                supervised_at = Some(Instant::now());
            }
            if supervise_due
                && let Err(error) =
                    future::block_on(owner.supervise_registered_from_durable_network_operations(
                        &mut sessions,
                        &membership,
                        operations.as_ref(),
                    ))
            {
                eprintln!(
                    "BlueRoute NAP listener retired: {:?}: {error}",
                    error.kind()
                );
                sessions.clear();
                registered_at.clear();
                heartbeat_sent_at.clear();
                listener = None;
                peers.publish_listener(None);
                thread::park_timeout(REBIND_INTERVAL);
                continue;
            }
            if stop.load(Ordering::Acquire) {
                break;
            }
            // Revocation may have removed a session during the fresh durability
            // recheck. Release its matching provisional lease as well.
            registered_at.retain(|session_id, _| {
                sessions
                    .iter()
                    .any(|session| session.session_id() == session_id)
            });
            heartbeat_sent_at.retain(|session_id, _| {
                sessions
                    .iter()
                    .any(|session| session.session_id() == session_id)
            });
            records_offered_at.retain(|session_id, _| {
                sessions
                    .iter()
                    .any(|session| session.session_id() == session_id)
            });
            // P9-004 T5b: re-sign this host's records (and its vouches for its clients) when due.
            // Its own approvals, the roots of vouch chains, are read only when a refresh is due.
            let exchange = peers.topology();
            // T6e2c3a: while it holds a listener, this worker alone signs this node's record.
            exchange.note_hosting(crate::unix_time_ms());
            // A member hub with no clients yet still signs: its outbound session does not.
            let uplink = exchange.noted_uplink(crate::unix_time_ms());
            if (!sessions.is_empty() || uplink.is_some())
                && exchange.sending()
                && exchange.refresh_due(crate::unix_time_ms())
            {
                let network = owner.network();
                let approved = match trust.approved_control_pins(network) {
                    Ok(pins) => pins
                        .iter()
                        .map(|pin| (pin.node(), pin.fingerprint()))
                        .collect(),
                    Err(error) => {
                        eprintln!(
                            "BlueRoute topology approvals unreadable: {:?}",
                            error.kind()
                        );
                        BTreeMap::new()
                    }
                };
                let topology = crate::topology_exchange::LocalTopology {
                    network,
                    node: local.node(),
                    capabilities: capabilities.clone(),
                    hosted: hosted_segment(network, owner.endpoint()),
                    uplink: None,
                    peers: sessions
                        .iter()
                        .map(|session| (session.peer(), session.peer_key()))
                        .collect(),
                    approved,
                    routers: trust.router_approvals(network).unwrap_or_default(),
                    revoked: trust.revocations(network).unwrap_or_default(),
                    radio: None,
                };
                let topology = with_noted_uplink(topology, uplink);
                // T6d3b: with acting on, sign this host's adapter address in as a radio hint and
                // run its actuator after the refresh. Without it, the record carries no address.
                // The fixed-role actuator is the network's first host's alone (T6e2c3a): a member
                // hub's own actuator runs from its outbound session.
                let radio = acting
                    .then(|| operations.hosting_radio())
                    .flatten()
                    .filter(|radio| radio.network == network)
                    .filter(|_| is_first_host_endpoint(network, owner.endpoint()));
                let topology = crate::topology_exchange::LocalTopology {
                    radio: radio.as_ref().and_then(|radio| {
                        future::block_on(radio.bluez.adapter_address(&radio.adapter)).ok()
                    }),
                    ..topology
                };
                crate::topology_exchange::refresh_if_sending(peers.topology(), &topology, &local);
                if let Some(radio) = radio {
                    crate::topology_actuator::tick_host_actuator(
                        &mut actuator,
                        radio,
                        peers.topology_shared(),
                        local.node(),
                        crate::unix_time_ms(),
                    );
                } else {
                    actuator = None;
                }
                // T6d3d: admission reads the sessions the actuator refuses from the peer board. Only
                // with acting on: otherwise nothing restricts admission.
                if acting {
                    peers.publish_plan_refusals(actuator.as_ref().map(|host| {
                        let (network, refused) = host.refused_sessions();
                        (network, refused.clone())
                    }));
                }
            }
            // Validate durable NAP ownership before any authenticated peer I/O.
            // A retired listener must close its sessions before the worker can
            // consume or emit a Heartbeat on an obsolete network interface.
            // Read each authenticated generation for at most one short slice,
            // allowing other peers and fresh NAP observations to make progress.
            // The ingress layer enforces the full idle deadline, replay and pins.
            sessions.retain_mut(|session| {
                if stop.load(Ordering::Acquire) {
                    return false;
                }
                let id = *session.session_id();
                let Some(admitted) = registered_at.get(&id).copied() else {
                    return false;
                };
                let Some(now_ms) = session_clock_ms(admitted, Instant::now()) else {
                    return false;
                };
                match session.receive_next_with_budget_at(now_ms, SESSION_READ_SLICE) {
                    Ok(ControlSessionRead::Frames(frames)) => {
                        crate::topology_exchange::receive_frames(
                            peers.topology(),
                            &frames,
                            session.peer(),
                            session.peer_key(),
                        );
                        if frames.iter().any(|frame| frame.message.is_terminal()) {
                            // A peer-requested shutdown is terminal for this
                            // generation. Reply best-effort, then close and retire.
                            if let Some(deadline) = Instant::now().checked_add(GOODBYE_WRITE_BUDGET)
                            {
                                let _ = session.send_goodbye_until(deadline);
                            }
                            return false;
                        }
                    }
                    Ok(ControlSessionRead::Idle) => {}
                    Ok(ControlSessionRead::Closed) | Err(_) => return false,
                }
                let now = Instant::now();
                let Some(last_sent) = heartbeat_sent_at.get(&id).copied() else {
                    return false;
                };
                if heartbeat_due(last_sent, now) {
                    let Some(deadline) = now.checked_add(HEARTBEAT_WRITE_BUDGET) else {
                        return false;
                    };
                    if session.send_heartbeat_until(deadline).is_err() {
                        return false;
                    }
                    heartbeat_sent_at.insert(id, Instant::now());
                }
                let offered_at = records_offered_at.entry(id).or_default();
                crate::topology_exchange::offer_records_if_due(
                    peers.topology(),
                    session,
                    offered_at,
                    HEARTBEAT_WRITE_BUDGET,
                )
                .is_ok()
            });
            registered_at.retain(|session_id, _| {
                sessions
                    .iter()
                    .any(|session| session.session_id() == session_id)
            });
            heartbeat_sent_at.retain(|session_id, _| {
                sessions
                    .iter()
                    .any(|session| session.session_id() == session_id)
            });

            if stop.load(Ordering::Acquire) {
                break;
            }
            // Finished handshakes come back from their helper threads. Each is released through
            // the same post-TLS ownership gate as before, on this thread; a result for a listener
            // that has since been retired or replaced is dropped, closing its socket.
            let admission_closed = peers.admission_closed(owner.network());
            if admission_closed {
                cut_off(&mut pending);
            }
            while let Ok(done) = finished.try_recv() {
                pending.retain(|candidate| candidate.id != done.id);
                // C-02: a committed closure admits nobody new, however late its handshake ends.
                if admission_closed {
                    continue;
                }
                let registered = match done.result {
                    Ok(registered) if done.generation == generation => registered,
                    Ok(_) => continue,
                    Err(reason) => {
                        eprintln!("BlueRoute inbound TLS denied: {reason}");
                        continue;
                    }
                };
                match future::block_on(owner.release_registered_from_durable_network_operations(
                    registered,
                    &membership,
                    operations.as_ref(),
                )) {
                    Ok(mut registered) => {
                        let admissible = within_policy_ceiling(
                            capabilities.connection_policy_ceiling.as_ref(),
                            sessions.iter().map(RegisteredControlSession::peer),
                            registered.peer(),
                        )
                        .and_then(|()| {
                            address_free(
                                hosted_segment(owner.network(), owner.endpoint()),
                                sessions.iter().map(RegisteredControlSession::peer),
                                registered.peer(),
                            )
                        })
                        // T6d3d: with acting on, only the clients the adopted plan assigns.
                        .and_then(|()| peers.plan_admits(owner.network(), registered.peer()));
                        if let Err(reason) = admissible {
                            // Tell the peer, then drop the session: that closes the socket and
                            // retires its registry generation. Its PANU link is not touched.
                            eprintln!("BlueRoute refused an authenticated peer: {reason}");
                            if let Some(deadline) = Instant::now().checked_add(GOODBYE_WRITE_BUDGET)
                            {
                                let _ = registered.send_goodbye_until(deadline);
                            }
                            drop(registered);
                            continue;
                        }
                        let admitted = Instant::now();
                        registered_at.insert(*registered.session_id(), admitted);
                        heartbeat_sent_at.insert(*registered.session_id(), admitted);
                        sessions.push(registered);
                    }
                    Err(error) => eprintln!("BlueRoute inbound TLS denied: {:?}", error.kind()),
                }
            }
            // Nobody is connecting: skip the observations that guard an accept. A waiting
            // connection is accepted only through the full before/after ownership checks; its TLS
            // and Hello exchange (up to CONTROL_HANDSHAKE_BUDGET) runs on a helper thread, so a
            // stalled peer never holds up heartbeats, reads or revocation here (RV-05).
            if !admission_closed
                && sessions.len() + pending.len() < MAX_OWNED_SESSIONS
                && pending.len() < MAX_PENDING_HANDSHAKES
                && owner.has_pending_connection()
            {
                // Never take a peer-provided network as the expected identity.
                // Listener admission rechecks this durable value on each gate.
                let expected = membership.load().and_then(|saved| current_network(&saved));
                if let Ok(Some(network)) = expected {
                    let setup = control_setup(network, capabilities.clone());
                    match future::block_on(owner.poll_candidate_from_durable_network_operations(
                        &membership,
                        operations.as_ref(),
                        &setup,
                    )) {
                        Ok(Some(socket)) => match socket.try_clone() {
                            Ok(handle) => {
                                next_id += 1;
                                let id = next_id;
                                pending.push(PendingHandshake { id, socket: handle });
                                let finished = finished_tx.clone();
                                let registry = Arc::clone(&registry);
                                let worker = thread::current();
                                let (local, trust) = (&local, trust.as_ref());
                                let spawned = thread::Builder::new()
                                    .name("blueroute-control-handshake".to_owned())
                                    .spawn_scoped(scope, move || {
                                        let result =
                                            crate::accept_registered_from_durable_approval(
                                                socket, local, trust, setup, registry,
                                            )
                                            .map_err(|error| error.to_string());
                                        let _ = finished.send(FinishedHandshake {
                                            id,
                                            generation,
                                            result,
                                        });
                                        worker.unpark();
                                    });
                                if let Err(error) = spawned {
                                    pending.retain(|candidate| candidate.id != id);
                                    eprintln!("BlueRoute inbound handshake not started: {error}");
                                }
                            }
                            Err(error) => eprintln!("BlueRoute inbound socket not usable: {error}"),
                        },
                        Ok(None) => {}
                        Err(error) => eprintln!("BlueRoute inbound TLS denied: {:?}", error.kind()),
                    }
                } else {
                    sessions.clear();
                    registered_at.clear();
                    heartbeat_sent_at.clear();
                    listener = None;
                    peers.publish_listener(None);
                }
            }
            peers.publish(&sessions);
            thread::park_timeout(POLL_INTERVAL);
        }
        // Shutting down: end every handshake still running so the scope can join them.
        cut_off(&mut pending);
    });
}

/// Live sessions are rechecked every second, so a revoked key or a lost network ends them
/// within about a second; an idle listener is rechecked less often.
fn supervise_interval(sessions: usize, pending: usize) -> Duration {
    if sessions == 0 && pending == 0 {
        IDLE_SUPERVISE_INTERVAL
    } else {
        SUPERVISE_INTERVAL
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_an_idle_listener_is_rechecked_less_often() {
        assert_eq!(
            super::supervise_interval(0, 0),
            super::IDLE_SUPERVISE_INTERVAL
        );
        assert_eq!(super::supervise_interval(1, 0), super::SUPERVISE_INTERVAL);
        assert_eq!(super::supervise_interval(0, 1), super::SUPERVISE_INTERVAL);
        assert_eq!(super::SUPERVISE_INTERVAL, std::time::Duration::from_secs(1));
    }

    /// Test hosts carry an explicit policy ceiling; an unknown ceiling refuses every peer.
    fn worker_capabilities() -> NodeCapabilities {
        NodeCapabilities {
            connection_policy_ceiling: Some(blueroute_core::Sourced::new(
                32,
                blueroute_core::CapabilitySource::Configured,
            )),
            ..NodeCapabilities::default()
        }
    }
    use super::*;
    use blueroute_protocol::control::ControlMessage;

    fn save_host_membership(path: &std::path::Path) {
        use blueroute_core::{DisplayName, MembershipRegistry, MembershipState, NetworkMembership};
        let mut membership = NetworkMembership::new(
            NetworkId::from_bytes([7; 16]),
            DisplayName::new("Test host").unwrap(),
        );
        membership.state = MembershipState::Member;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        NetworkMembershipStore::new(path.to_path_buf())
            .save(&registry)
            .unwrap();
    }

    #[derive(Default)]
    struct NoNapOperations {
        bind_attempts: std::sync::atomic::AtomicUsize,
        fail_bind: AtomicBool,
    }

    impl NetworkOperations for NoNapOperations {
        fn bind_guarded_control_listener(
            &self,
        ) -> crate::NetworkOperationFuture<'_, Option<ObservedControlListener>> {
            Box::pin(async move {
                self.bind_attempts.fetch_add(1, Ordering::SeqCst);
                if self.fail_bind.load(Ordering::SeqCst) {
                    Err(blueroute_core::CoreError::new(
                        blueroute_core::ErrorKind::InvalidState,
                        "simulated transient NAP bind failure",
                    ))
                } else {
                    Ok(None)
                }
            })
        }

        fn create_network(
            &self,
            _: blueroute_core::DisplayName,
        ) -> crate::NetworkOperationFuture<'_, NetworkId> {
            Box::pin(async { unreachable!("idle worker must not create networks") })
        }

        fn leave_network(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("idle worker must not leave networks") })
        }

        fn list_networks(
            &self,
        ) -> crate::NetworkOperationFuture<'_, Vec<blueroute_protocol::NetworkSummary>> {
            Box::pin(async { unreachable!("idle worker must not list networks") })
        }

        fn start_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("idle worker must not discover peers") })
        }

        fn stop_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("idle worker must not stop discovery") })
        }
    }

    /// A real loopback socket models an already-owned NAP listener. It is
    /// never evidence of Bluetooth transport or peer enrollment.
    #[derive(Default)]
    struct HostedNapOperations {
        endpoint: Mutex<Option<std::net::SocketAddrV4>>,
        ownership_lost: AtomicBool,
        binds: std::sync::atomic::AtomicUsize,
        observed_endpoints: std::sync::atomic::AtomicUsize,
        bind_gate: Mutex<Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>>,
    }

    impl NetworkOperations for HostedNapOperations {
        fn bind_guarded_control_listener(
            &self,
        ) -> crate::NetworkOperationFuture<'_, Option<ObservedControlListener>> {
            Box::pin(async move {
                if self.ownership_lost.load(Ordering::Acquire) {
                    return Ok(None);
                }
                let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                let std::net::SocketAddr::V4(endpoint) = listener.local_addr().unwrap() else {
                    unreachable!("test binds IPv4 only");
                };
                *self.endpoint.lock().unwrap() = Some(endpoint);
                self.binds.fetch_add(1, Ordering::SeqCst);
                if let Some((entered, release)) = self.bind_gate.lock().unwrap().take() {
                    entered.send(()).unwrap();
                    release.recv_timeout(Duration::from_secs(5)).unwrap();
                }
                Ok(Some(ObservedControlListener::new(
                    NetworkId::from_bytes([7; 16]),
                    endpoint,
                    listener,
                )?))
            })
        }

        fn observed_owned_control_endpoint(
            &self,
        ) -> crate::NetworkOperationFuture<'_, Option<std::net::SocketAddrV4>> {
            Box::pin(async move {
                self.observed_endpoints.fetch_add(1, Ordering::SeqCst);
                if self.ownership_lost.load(Ordering::Acquire) {
                    Ok(None)
                } else {
                    Ok(*self.endpoint.lock().unwrap())
                }
            })
        }

        fn create_network(
            &self,
            _: blueroute_core::DisplayName,
        ) -> crate::NetworkOperationFuture<'_, NetworkId> {
            Box::pin(async { unreachable!("worker must not create networks") })
        }

        fn leave_network(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("worker must not leave networks") })
        }

        fn list_networks(
            &self,
        ) -> crate::NetworkOperationFuture<'_, Vec<blueroute_protocol::NetworkSummary>> {
            Box::pin(async { unreachable!("worker must not list networks") })
        }

        fn start_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("worker must not discover peers") })
        }

        fn stop_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("worker must not stop discovery") })
        }
    }

    /// T6e2c3a: a member hub's record, signed here, carries the uplink its outbound session
    /// noted, as a session peer and an approval. Without a note nothing changes. Only a listener
    /// on the bootstrap address runs the first host's fixed-role actuator.
    #[test]
    fn a_member_hubs_record_carries_its_uplink_and_only_the_first_host_acts_fixed() {
        let network = NetworkId::from_bytes([0x5a; 16]);
        let hub = NodeId::from_bytes([0x11; 16]);
        let key =
            blueroute_protocol::peer_pin::SpkiSha256::from_verified_certificate_digest([0x22; 32])
                .unwrap();
        let base = crate::topology_exchange::LocalTopology {
            network,
            node: NodeId::from_bytes([0x33; 16]),
            capabilities: NodeCapabilities::default(),
            hosted: None,
            uplink: None,
            peers: BTreeMap::new(),
            approved: BTreeMap::new(),
            routers: Default::default(),
            revoked: Default::default(),
            radio: None,
        };
        let unchanged = with_noted_uplink(base.clone(), None);
        assert_eq!(unchanged.uplink, None);
        assert!(unchanged.peers.is_empty() && unchanged.approved.is_empty());
        let merged = with_noted_uplink(base, Some((hub, key)));
        assert_eq!(merged.uplink, Some(hub));
        assert_eq!(merged.peers.get(&hub), Some(&key));
        assert_eq!(merged.approved.get(&hub), Some(&key));

        let plan = blueroute_core::Ipv4StarAddressPlan::for_network(
            network,
            blueroute_core::Ipv4AddressPool::default(),
        )
        .unwrap();
        let std::net::IpAddr::V4(host) = plan.host.address else {
            unreachable!()
        };
        let at = |ip: std::net::Ipv4Addr| std::net::SocketAddrV4::new(ip, 46071);
        assert!(is_first_host_endpoint(network, at(host)));
        assert!(!is_first_host_endpoint(
            network,
            at(std::net::Ipv4Addr::new(10, 201, 91, 1))
        ));
    }

    /// T6e2c1: a listener on the bootstrap host's address reports the bootstrap segment; one on
    /// a member hub's `.1` reports that hub's segment; a client address reports nothing.
    #[test]
    fn the_hosted_segment_follows_the_hubs_own_address() {
        let network = NetworkId::from_bytes([0x5a; 16]);
        let plan = blueroute_core::Ipv4StarAddressPlan::for_network(
            network,
            blueroute_core::Ipv4AddressPool::default(),
        )
        .unwrap();
        let std::net::IpAddr::V4(host) = plan.host.address else {
            unreachable!()
        };
        let at = |ip: std::net::Ipv4Addr| std::net::SocketAddrV4::new(ip, 46071);
        assert_eq!(hosted_segment(network, at(host)), Some(plan.segment));
        assert_eq!(
            hosted_segment(network, at(std::net::Ipv4Addr::from(u32::from(host) + 1))),
            None
        );
        let member = std::net::Ipv4Addr::new(10, 201, 91, 1);
        assert_eq!(
            hosted_segment(network, at(member)).map(|segment| segment.address),
            Some(std::net::IpAddr::V4(std::net::Ipv4Addr::new(
                10, 201, 91, 0
            )))
        );
        assert_eq!(
            hosted_segment(network, at(std::net::Ipv4Addr::new(10, 201, 91, 9))),
            None
        );
    }

    #[test]
    fn worker_does_not_bind_stale_nap_without_durable_host_membership() {
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-unowned-prebind-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        let operations = Arc::new(NoNapOperations::default());
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path.clone()),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(path.clone()),
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();

        thread::sleep(Duration::from_millis(100));
        assert_eq!(
            operations.bind_attempts.load(Ordering::SeqCst),
            0,
            "a stale backend NAP cannot open control ingress without durable membership"
        );

        // A valid hosted membership becomes eligible on the next bounded
        // rebind tick; the initial denial must not permanently poison startup.
        save_host_membership(&path);
        let deadline = Instant::now() + Duration::from_secs(4);
        while operations.bind_attempts.load(Ordering::SeqCst) == 0 {
            assert!(
                Instant::now() < deadline,
                "fresh durable membership should permit a guarded bind attempt"
            );
            thread::sleep(Duration::from_millis(10));
        }
        worker.shutdown().unwrap();
    }

    #[test]
    fn shutdown_releases_actual_guarded_listener_socket() {
        use blueroute_core::{
            DisplayName, MembershipRegistry, MembershipState, NetworkMembership, NodeId,
        };

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-hosted-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        let store = NetworkMembershipStore::new(path.clone());
        let network = NetworkId::from_bytes([7; 16]);
        let mut membership =
            NetworkMembership::new(network, DisplayName::new("Test host").unwrap());
        membership.state = MembershipState::Member;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        store.save(&registry).unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            store,
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();
        let wait_until = Instant::now() + Duration::from_secs(2);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < wait_until,
                "worker did not bind a test listener"
            );
            thread::sleep(Duration::from_millis(5));
        };
        assert!(
            std::net::TcpListener::bind(endpoint).is_err(),
            "worker must retain its active guarded listener"
        );
        let started = Instant::now();
        worker.shutdown().unwrap();
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(
            std::net::TcpListener::bind(endpoint).is_ok(),
            "shutdown must release the real listening socket"
        );
    }

    #[test]
    fn running_worker_closes_authenticated_session_on_durable_revocation() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-auth-revoked-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let host_store = NetworkMembershipStore::new(host_path.clone());
        let client_store = NetworkMembershipStore::new(client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            client_store,
            PeerPinStore::new(root.join("client-pins")),
        );

        // These local fixtures emulate completed enrollment. Production can
        // only persist a pin after independent confirmation and genuine TLS.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            host_store,
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&registry),
        )
        .expect("real TLS and exporter-bound Hello must authenticate the running worker");
        assert_eq!(session.peer(), NodeId::from_bytes([8; 16]));
        session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();

        // Revoke after genuine TLS admission while the client still owns its
        // socket. The worker must observe the durable approval change, close
        // that transport, and preserve the unrelated host NAP listener.
        future::block_on(host_trust.forget_peer(client.node())).unwrap();
        let read_start = Instant::now();
        let read_until = read_start + Duration::from_secs(4);
        loop {
            let now_ms = 3 + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                    assert!(
                        Instant::now() < read_until,
                        "the worker kept an authenticated socket after durable revocation"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => break,
            }
        }
        assert!(session.is_terminal());
        assert!(
            host_trust
                .approved_control_pins(network)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            Some(network)
        );
        assert!(
            std::net::TcpListener::bind(endpoint).is_err(),
            "revoking one peer must not drop the host listener"
        );
        worker.shutdown().unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
    }

    /// RV-05: an inbound connection that never speaks must not freeze the worker for the 15 s
    /// handshake budget. An enrolled client connecting behind it is admitted at once, and a
    /// heartbeat still reaches it while the stalled connection waits.
    #[test]
    fn a_stalled_inbound_connection_does_not_hold_up_an_authenticated_client() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-stalled-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_path),
            PeerPinStore::new(root.join("client-pins")),
        );
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(host_path),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };

        // Connects and never sends a byte: the worker accepts it and starts its handshake.
        let stalled = std::net::TcpStream::connect(endpoint).unwrap();
        thread::sleep(Duration::from_millis(600));

        let started = Instant::now();
        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let mut session = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::new(Mutex::new(ControlSessionRegistry::new())),
        )
        .expect("an enrolled client must be admitted while another connection stalls");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "admission waited {:?} behind a stalled connection",
            started.elapsed()
        );

        // The worker keeps serving this session: its heartbeat arrives within the interval.
        let read_start = Instant::now();
        let mut heartbeat = false;
        while read_start.elapsed() < HEARTBEAT_INTERVAL + Duration::from_secs(3) {
            let now_ms = 3 + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Frames(frames)) => {
                    if frames
                        .iter()
                        .any(|frame| matches!(frame.message, ControlMessage::Heartbeat))
                    {
                        heartbeat = true;
                        break;
                    }
                }
                Ok(ControlSessionRead::Idle) => {}
                Ok(ControlSessionRead::Closed) | Err(_) => panic!("the worker closed the session"),
            }
        }
        assert!(heartbeat, "no heartbeat while another connection stalled");
        drop(stalled);

        // Shutdown cuts any handshake still running short instead of waiting out its budget.
        let stopping = Instant::now();
        let _second_stall = std::net::TcpStream::connect(endpoint).unwrap();
        thread::sleep(Duration::from_millis(600));
        worker.shutdown().unwrap();
        assert!(
            stopping.elapsed() < Duration::from_secs(5),
            "shutdown waited {:?} for a stalled handshake",
            stopping.elapsed()
        );
    }

    #[test]
    fn running_worker_revokes_one_of_two_authenticated_peers_without_dropping_other() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-two-peers-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let first_path = root.join("first-membership");
        let second_path = root.join("second-membership");
        for path in [&host_path, &first_path, &second_path] {
            save_host_membership(path);
        }
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let first = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let second = LocalControlTlsIdentity::generate(NodeId::from_bytes([10; 16])).unwrap();
        let host_node = host.node();
        let host_fingerprint = host.fingerprint();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let first_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(first_path),
            PeerPinStore::new(root.join("first-pins")),
        );
        let second_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(second_path),
            PeerPinStore::new(root.join("second-pins")),
        );
        for peer in [&first, &second] {
            future::block_on(host_trust.trust_peer(peer.node())).unwrap();
            host_trust
                .enroll_verified_key(network, peer.node(), peer.fingerprint(), peer.fingerprint())
                .unwrap();
        }
        for trust in [&first_trust, &second_trust] {
            future::block_on(trust.trust_peer(host_node)).unwrap();
            trust
                .enroll_verified_key(network, host_node, host_fingerprint, host_fingerprint)
                .unwrap();
        }

        // Test pins emulate prior independent enrollment; only the TLS
        // handshake and the running daemon worker are exercised here.
        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(host_path.clone()),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        // Each client has its own registry: both see the same host NodeId,
        // while the host worker owns the shared inbound peer registry.
        let first_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let second_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut first_session = crate::connect_registered_control_session(
            std::net::TcpStream::connect(endpoint).unwrap(),
            &first,
            PinnedControlTlsPeer::new(network, host_node, host_fingerprint).unwrap(),
            &first_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&first_registry),
        )
        .expect("first real mutual-TLS channel must authenticate");
        let mut second_session = crate::connect_registered_control_session(
            std::net::TcpStream::connect(endpoint).unwrap(),
            &second,
            PinnedControlTlsPeer::new(network, host_node, host_fingerprint).unwrap(),
            &second_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&second_registry),
        )
        .expect("second real mutual-TLS channel must authenticate");
        first_session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        second_session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        // Diagnostics list both authenticated peers, sorted, once the worker has admitted them.
        let peers = worker.authenticated_peers();
        let mut both = vec![first.node(), second.node()];
        both.sort_by_key(|node| *node.as_bytes());
        let listed_by = Instant::now() + Duration::from_secs(3);
        while peers.snapshot() != both {
            assert!(
                Instant::now() < listed_by,
                "peers not published: {:?}",
                peers.snapshot()
            );
            thread::sleep(Duration::from_millis(5));
        }

        future::block_on(host_trust.forget_peer(first.node())).unwrap();
        let started = Instant::now();
        let deadline = started + Duration::from_secs(4);
        loop {
            let now_ms =
                ACTIVE_CLOCK_BASE_MS + u64::try_from(started.elapsed().as_millis()).unwrap();
            match first_session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                    assert!(
                        Instant::now() < deadline,
                        "revoked peer retained TLS socket"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => break,
            }
        }
        assert!(first_session.is_terminal());
        assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 1);
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            Some(network)
        );
        assert!(std::net::TcpListener::bind(endpoint).is_err());
        // Revoking the first peer must not retire the unrelated registered
        // generation or prevent it from exchanging another control frame.
        assert!(!second_session.is_terminal());
        // The revoked peer drops out of the published list; the other stays.
        let narrowed_by = Instant::now() + Duration::from_secs(3);
        while peers.snapshot() != vec![second.node()] {
            assert!(Instant::now() < narrowed_by, "revoked peer still listed");
            thread::sleep(Duration::from_millis(5));
        }
        second_session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        let now_ms = ACTIVE_CLOCK_BASE_MS + u64::try_from(started.elapsed().as_millis()).unwrap();
        assert!(matches!(
            second_session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)),
            Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_))
        ));

        worker.shutdown().unwrap();
        let started = Instant::now();
        let deadline = started + Duration::from_secs(4);
        loop {
            let now_ms =
                ACTIVE_CLOCK_BASE_MS + u64::try_from(started.elapsed().as_millis()).unwrap();
            match second_session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                    assert!(
                        Instant::now() < deadline,
                        "shutdown retained second TLS socket"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => break,
            }
        }
        assert!(second_session.is_terminal());
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
        // Nothing is supervised after shutdown.
        assert!(peers.snapshot().is_empty());
    }

    fn assert_authenticated_malformed_peer_isolation(
        case: &str,
        inject: impl FnOnce(&mut crate::control_tls::ControlTlsStream),
    ) {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix(&format!(
                "blueroute-control-worker-malformed-two-peers-{case}-"
            ))
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let first_path = root.join("first-membership");
        let second_path = root.join("second-membership");
        for path in [&host_path, &first_path, &second_path] {
            save_host_membership(path);
        }
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let first = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let second = LocalControlTlsIdentity::generate(NodeId::from_bytes([10; 16])).unwrap();
        let host_node = host.node();
        let host_fingerprint = host.fingerprint();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let first_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(first_path),
            PeerPinStore::new(root.join("first-pins")),
        );
        let second_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(second_path),
            PeerPinStore::new(root.join("second-pins")),
        );
        for peer in [&first, &second] {
            future::block_on(host_trust.trust_peer(peer.node())).unwrap();
            host_trust
                .enroll_verified_key(network, peer.node(), peer.fingerprint(), peer.fingerprint())
                .unwrap();
        }
        for trust in [&first_trust, &second_trust] {
            future::block_on(trust.trust_peer(host_node)).unwrap();
            trust
                .enroll_verified_key(network, host_node, host_fingerprint, host_fingerprint)
                .unwrap();
        }

        // Test pins emulate prior independent enrollment; only the TLS
        // handshake and the running daemon worker are exercised here.
        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(host_path.clone()),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        // Each client has its own registry: both see the same host NodeId,
        // while the host worker owns the shared inbound peer registry.
        let first_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let second_registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        // The first client completes genuine mutual TLS and exporter-bound
        // Hello, but deliberately bypasses the post-Hello writer to inject
        // invalid encrypted control plaintext.
        let (mut hostile, certificate) = crate::connect_pinned_control_tls(
            std::net::TcpStream::connect(endpoint).unwrap(),
            &first,
            network,
            PinnedControlTlsPeer::new(network, host_node, host_fingerprint).unwrap(),
            Instant::now() + Duration::from_secs(5),
        )
        .unwrap();
        hostile
            .exchange_authenticated_hello(
                network,
                &first,
                &certificate,
                control_setup(network, NodeCapabilities::default()).facts,
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
        let mut second_session = crate::connect_registered_control_session(
            std::net::TcpStream::connect(endpoint).unwrap(),
            &second,
            PinnedControlTlsPeer::new(network, host_node, host_fingerprint).unwrap(),
            &second_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&second_registry),
        )
        .expect("unrelated peer must authenticate before malformed traffic");
        second_session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();

        // Keep the hostile TLS socket open: reconnect of the *same* NodeId
        // proves that the worker poisoned and retired only that generation.
        inject(&mut hostile);
        let retry_until = Instant::now() + Duration::from_secs(4);
        let mut recovered = loop {
            let socket = std::net::TcpStream::connect(endpoint).unwrap();
            match crate::connect_registered_control_session(
                socket,
                &first,
                PinnedControlTlsPeer::new(network, host_node, host_fingerprint).unwrap(),
                &first_trust,
                control_setup(network, NodeCapabilities::default()),
                Arc::clone(&first_registry),
            ) {
                Ok(session) => break session,
                Err(error) => {
                    assert!(
                        Instant::now() < retry_until,
                        "malformed authenticated generation was not retired: {error:?}"
                    );
                    thread::sleep(Duration::from_millis(50));
                }
            }
        };
        recovered
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        let started = Instant::now();
        assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 2);
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            Some(network)
        );
        assert!(std::net::TcpListener::bind(endpoint).is_err());
        // Malformed traffic from the first peer must not retire the unrelated
        // registered generation or prevent another control exchange.
        assert!(!second_session.is_terminal());
        second_session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        let now_ms = ACTIVE_CLOCK_BASE_MS + u64::try_from(started.elapsed().as_millis()).unwrap();
        assert!(matches!(
            second_session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)),
            Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_))
        ));

        worker.shutdown().unwrap();
        let started = Instant::now();
        let deadline = started + Duration::from_secs(4);
        loop {
            let now_ms =
                ACTIVE_CLOCK_BASE_MS + u64::try_from(started.elapsed().as_millis()).unwrap();
            match second_session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                    assert!(
                        Instant::now() < deadline,
                        "shutdown retained second TLS socket"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => break,
            }
        }
        assert!(second_session.is_terminal());
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
        drop(recovered);
        drop(hostile);
    }

    #[test]
    fn running_worker_rejects_one_authenticated_malformed_peer_without_dropping_other() {
        use std::io::Write;

        assert_authenticated_malformed_peer_isolation("oversized", |hostile| {
            hostile.write_all(&[0xff, 0xff, 0xff, 0xff]).unwrap();
            hostile.flush().unwrap();
        });
    }

    #[test]
    fn running_worker_rejects_fragmented_malformed_peer_without_dropping_other() {
        use std::io::Write;

        assert_authenticated_malformed_peer_isolation("fragmented", |hostile| {
            // Cross at least one worker poll with an incomplete length prefix.
            // The worker may reject the partial frame immediately or wait
            // for the remaining bytes; either path must retire this peer only.
            hostile.write_all(&[0xff, 0xff]).unwrap();
            hostile.flush().unwrap();
            thread::sleep(Duration::from_millis(400));
            let _ = hostile.write_all(&[0xff, 0xff]);
            let _ = hostile.flush();
        });
    }

    #[test]
    fn running_worker_rejects_split_invalid_json_without_dropping_other_peer() {
        use std::io::Write;

        assert_authenticated_malformed_peer_isolation("split-invalid-json", |hostile| {
            // The length prefix is valid, but the JSON body is deliberately
            // malformed. Delay its delivery across worker polls to exercise
            // the buffered authenticated-frame path, not just header checks.
            let body = b"{invalid-json";
            hostile
                .write_all(&(body.len() as u32).to_be_bytes())
                .unwrap();
            hostile.flush().unwrap();
            thread::sleep(Duration::from_millis(400));
            let _ = hostile.write_all(body);
            let _ = hostile.flush();
        });
    }

    #[test]
    fn running_worker_closes_authenticated_session_on_nap_ownership_loss() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-auth-nap-loss-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let host_store = NetworkMembershipStore::new(host_path.clone());
        let client_store = NetworkMembershipStore::new(client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            client_store,
            PeerPinStore::new(root.join("client-pins")),
        );

        // These local fixtures emulate completed enrollment. Production can
        // only persist a pin after independent confirmation and genuine TLS.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            host_store,
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&registry),
        )
        .expect("real TLS and exporter-bound Hello must authenticate the running worker");
        assert_eq!(session.peer(), NodeId::from_bytes([8; 16]));
        session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();

        // Simulate a lost owned NAP after genuine TLS admission. The worker
        // must close the live authenticated transport and its listener,
        // without rewriting still-valid durable membership or peer pins.
        operations.ownership_lost.store(true, Ordering::Release);
        let read_start = Instant::now();
        let read_until = read_start + Duration::from_secs(4);
        loop {
            let now_ms = 3 + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                    assert!(
                        Instant::now() < read_until,
                        "the worker kept an authenticated socket after NAP ownership loss"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => break,
            }
        }
        assert!(session.is_terminal());
        assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 1);
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            Some(network)
        );
        assert!(
            std::net::TcpListener::bind(endpoint).is_ok(),
            "lost NAP ownership must release the host listener"
        );
        worker.shutdown().unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
    }

    #[test]
    fn running_worker_closes_authenticated_session_on_durable_leave() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-auth-leave-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let host_store = NetworkMembershipStore::new(host_path.clone());
        let client_store = NetworkMembershipStore::new(client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            client_store,
            PeerPinStore::new(root.join("client-pins")),
        );

        // These local fixtures emulate completed enrollment. Production can
        // only persist a pin after independent confirmation and genuine TLS.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            host_store,
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&registry),
        )
        .expect("real TLS and exporter-bound Hello must authenticate the running worker");
        assert_eq!(session.peer(), NodeId::from_bytes([8; 16]));
        session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();

        // Remove durable host membership while the fake NAP backend still
        // reports its stale endpoint. This must retire both the active TLS
        // channel and the listening socket, without accepting stale ingress.
        NetworkMembershipStore::new(host_path.clone())
            .save(&blueroute_core::MembershipRegistry::default())
            .unwrap();
        let read_start = Instant::now();
        let read_until = read_start + Duration::from_secs(4);
        loop {
            let now_ms = 3 + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                    assert!(
                        Instant::now() < read_until,
                        "durable leave kept an authenticated socket alive"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => break,
            }
        }
        assert!(session.is_terminal());
        assert!(host_trust.approved_control_pins(network).is_err());
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            None
        );
        // The worker closes the session and the listener in separate steps of one tick, so the
        // client can see the close first; allow that step, never an unreleased listener.
        let release_by = Instant::now() + Duration::from_secs(1);
        while std::net::TcpListener::bind(endpoint).is_err() {
            assert!(
                Instant::now() < release_by,
                "durable leave must release the host listener"
            );
            thread::sleep(Duration::from_millis(10));
        }
        let binds = operations.binds.load(Ordering::SeqCst);
        thread::sleep(REBIND_INTERVAL + Duration::from_millis(300));
        assert_eq!(
            operations.binds.load(Ordering::SeqCst),
            binds,
            "stale backend NAP must not rebind without durable membership"
        );
        worker.shutdown().unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
    }

    #[test]
    fn a_host_leave_sends_network_closed_to_every_client_before_teardown() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-worker-network-closed-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_path),
            PeerPinStore::new(root.join("client-pins")),
        );
        // Synthetic fixture pins stand in for independently confirmed enrollment;
        // the test still proves actual mutual TLS and exporter-bound Hello.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let peers = AuthenticatedControlPeers::default();
        let worker = spawn_daemon_control_worker_with_peers(
            NetworkMembershipStore::new(host_path.clone()),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
            peers.clone(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(Instant::now() < ready_before, "guarded NAP did not bind");
            thread::sleep(Duration::from_millis(5));
        };

        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let mut first = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&registry),
        )
        .expect("first pinned TLS/Hello session");

        // The worker lists the client once its session is admitted.
        let listed_before = Instant::now() + Duration::from_secs(4);
        while peers.hosted().is_empty() {
            assert!(
                Instant::now() < listed_before,
                "client session never listed"
            );
            thread::sleep(Duration::from_millis(10));
        }
        // The leave's announcement waits until the worker has told the client.
        let outcome = future::block_on(peers.announce_network_closed(network));
        assert_eq!(
            outcome,
            CloseOutcome {
                notified: 1,
                failed: 0,
                applied: true,
                timed_out: false
            }
        );
        assert!(peers.hosted().is_empty());

        let read_start = Instant::now();
        let read_until = read_start + Duration::from_secs(4);
        let mut closed = false;
        while !closed {
            let now_ms =
                ACTIVE_CLOCK_BASE_MS + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match first.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Frames(frames)) => {
                    closed = frames
                        .iter()
                        .any(|frame| matches!(frame.message, ControlMessage::NetworkClosed));
                }
                Ok(ControlSessionRead::Idle) => {}
                other => panic!("the session ended without NetworkClosed: {other:?}"),
            }
            assert!(
                closed || Instant::now() < read_until,
                "NetworkClosed never arrived"
            );
        }
        drop(first);
        worker.shutdown().unwrap();
    }

    #[test]
    fn announcing_with_no_clients_returns_at_once_and_a_stalled_request_is_withdrawn() {
        let network = NetworkId::from_bytes([7; 16]);
        let peers = AuthenticatedControlPeers::default();
        assert_eq!(
            future::block_on(peers.announce_network_closed(network)),
            CloseOutcome::default()
        );
        assert_eq!(peers.take_close_request(), None);
        // A client is listed but no worker answers: the wait ends at its budget and the
        // request is withdrawn, so a later network's sessions can never be closed by it.
        peers.set_for_tests(vec![NodeId::from_bytes([4; 16])]);
        peers.publish_listener(Some((network, 1)));
        let started = Instant::now();
        let outcome = future::block_on(peers.announce_network_closed(network));
        assert!(outcome.timed_out && !outcome.applied);
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(peers.take_close_request(), None);
    }

    #[test]
    fn the_announcement_budget_is_500ms_per_session_capped_at_five_seconds() {
        assert_eq!(network_closed_budget(1), Duration::from_millis(750));
        assert_eq!(network_closed_budget(4), Duration::from_millis(2250));
        assert_eq!(network_closed_budget(9), Duration::from_millis(4750));
        assert_eq!(network_closed_budget(10), Duration::from_secs(5));
        assert_eq!(network_closed_budget(32), Duration::from_secs(5));
    }

    #[test]
    fn a_request_is_scoped_to_its_network_and_dropping_the_waiter_withdraws_it() {
        let first = NetworkId::from_bytes([7; 16]);
        let later = NetworkId::from_bytes([8; 16]);
        let peers = AuthenticatedControlPeers::default();
        peers.set_for_tests(vec![NodeId::from_bytes([4; 16])]);
        peers.publish_listener(Some((first, 1)));
        // A request for a network the listener does not serve is never made.
        assert_eq!(peers.request_network_closed(later), None);
        // Dropping the waiting future (a cancelled leave) withdraws its request.
        let mut waiting = Box::pin(peers.announce_network_closed(first));
        assert!(future::block_on(future::poll_once(&mut waiting)).is_none());
        assert!(peers.0.lock().unwrap().close_pending.is_some());
        drop(waiting);
        assert_eq!(peers.take_close_request(), None);
        // A request made for the first listener still names its generation: a worker on a
        // later generation recognises it as stale.
        let request = peers.request_network_closed(first).unwrap();
        assert_eq!((request.network, request.generation), (first, 1));
        peers.publish_listener(Some((later, 2)));
        assert_ne!(request.generation, 2);
        assert_eq!(peers.request_network_closed(first), None);
    }

    #[test]
    fn running_worker_goodbye_retires_generation_and_allows_reconnect() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-worker-auth-goodbye-reconnect-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_path),
            PeerPinStore::new(root.join("client-pins")),
        );
        // Synthetic fixture pins stand in for independently confirmed enrollment;
        // the test still proves actual mutual TLS and exporter-bound Hello.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(host_path.clone()),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(Instant::now() < ready_before, "guarded NAP did not bind");
            thread::sleep(Duration::from_millis(5));
        };

        // A genuinely authenticated peer ends its generation gracefully. The
        // worker must consume Goodbye, respond, and release its registry slot
        // without retiring the hosted NAP or modifying durable approval.
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let mut first = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&registry),
        )
        .expect("first pinned TLS/Hello session");
        first
            .send_goodbye_until(Instant::now() + Duration::from_secs(2))
            .unwrap();

        let read_start = Instant::now();
        let reply_until = read_start + Duration::from_secs(4);
        loop {
            let now_ms =
                ACTIVE_CLOCK_BASE_MS + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match first.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Frames(frames))
                    if frames
                        .iter()
                        .any(|frame| matches!(frame.message, ControlMessage::Goodbye)) =>
                {
                    break;
                }
                Ok(ControlSessionRead::Frames(_) | ControlSessionRead::Idle) => {
                    assert!(
                        Instant::now() < reply_until,
                        "worker never acknowledged authenticated Goodbye"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => {
                    // The worker's Goodbye response is best-effort: the
                    // client's TLS close-notify may race its reply. A
                    // terminal close is acceptable provided the server
                    // retires this generation and admits a fresh one below.
                    break;
                }
            }
        }
        // Releasing the client-side owner alone cannot release the *server*
        // registry slot. The replacement must be accepted by the live worker.
        drop(first);

        let retry_until = Instant::now() + Duration::from_secs(4);
        let mut recovered = loop {
            let socket = std::net::TcpStream::connect(endpoint).unwrap();
            match crate::connect_registered_control_session(
                socket,
                &client,
                host_pin,
                &client_trust,
                control_setup(network, NodeCapabilities::default()),
                Arc::clone(&registry),
            ) {
                Ok(session) => break session,
                Err(error) => {
                    assert!(
                        Instant::now() < retry_until,
                        "running worker did not retire the Goodbye generation: {error:?}"
                    );
                    thread::sleep(Duration::from_millis(50));
                }
            }
        };
        assert_eq!(recovered.peer(), NodeId::from_bytes([8; 16]));
        recovered
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_err());
        assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 1);
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            Some(network)
        );

        worker.shutdown().unwrap();
        drop(recovered);
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
    }

    /// P9-004 T5b over real mutual TLS with the running host worker: with sending on, the host
    /// offers its client its own signed record and a vouch for the client; the client's record,
    /// sent back, is verified with the client's session pin and stored by the host. Nothing else
    /// changes: the session stays up and approvals are untouched.
    #[test]
    fn running_worker_exchanges_signed_topology_records_with_its_client() {
        use crate::topology_exchange::{
            LocalTopology, TopologyExchange, offer_records_if_due, receive_frames,
        };
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-worker-topology-records-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_node = host.node();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_path),
            PeerPinStore::new(root.join("client-pins")),
        );
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let peers = AuthenticatedControlPeers::default();
        peers.topology().enable_sending();
        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker_with_peers(
            NetworkMembershipStore::new(host_path),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
            peers.clone(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(Instant::now() < ready_before, "guarded NAP did not bind");
            thread::sleep(Duration::from_millis(5));
        };
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let mut session = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&registry),
        )
        .expect("pinned TLS/Hello session");

        // The client's own exchange, as its joiner supervision keeps it.
        let exchange = TopologyExchange::default();
        exchange.enable_sending();
        let signer = crate::control_tls::ControlRecordSigner::new(&client).unwrap();
        let local = LocalTopology {
            network,
            node: client.node(),
            capabilities: NodeCapabilities::default(),
            hosted: None,
            uplink: Some(host_node),
            peers: [(host_node, session.peer_key())].into(),
            approved: [(host_node, session.peer_key())].into(),
            routers: Default::default(),
            revoked: Default::default(),
            radio: None,
        };
        exchange
            .refresh(&local, &signer, crate::unix_time_ms())
            .unwrap();

        let read_start = Instant::now();
        let until = read_start + Duration::from_secs(5);
        let mut offered_at = None;
        loop {
            let now_ms =
                ACTIVE_CLOCK_BASE_MS + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match session.receive_next_with_budget_at(now_ms, Duration::from_millis(50)) {
                Ok(ControlSessionRead::Frames(frames)) => {
                    receive_frames(&exchange, &frames, session.peer(), session.peer_key());
                }
                Ok(ControlSessionRead::Idle) => {}
                Ok(ControlSessionRead::Closed) | Err(_) => panic!("the host ended the session"),
            }
            offer_records_if_due(
                &exchange,
                &mut session,
                &mut offered_at,
                Duration::from_secs(1),
            )
            .unwrap();
            let client_holds_host = exchange
                .current_reports(crate::unix_time_ms())
                .iter()
                .any(|report| report.origin == host_node);
            let host_holds_client = peers
                .topology()
                .current_reports(crate::unix_time_ms())
                .iter()
                .any(|report| report.origin == client.node());
            if client_holds_host && host_holds_client {
                break;
            }
            assert!(Instant::now() < until, "records were not exchanged");
        }
        // The host's record names this client as a peer.
        let reports = exchange.current_reports(crate::unix_time_ms());
        let host_report = reports.iter().find(|r| r.origin == host_node).unwrap();
        assert!(host_report.candidates.contains_key(&client.node()));
        // T6d3b: with acting off (as here), the host's record carries no radio address.
        assert!(exchange.radio_directory(crate::unix_time_ms()).is_empty());
        // The session is still up, and nothing durable changed.
        session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 1);

        worker.shutdown().unwrap();
        drop(session);
    }

    /// P9-004 T4b over real mutual TLS with the running host worker and vouched admission on:
    /// hub 2 approved only hub 1, and holds hub 1's signed vouch for client C, so C's pinned
    /// TLS session is admitted although hub 2 never approved C. After a local ForgetPeer, C's
    /// live session ends and a new one is refused, though the vouch is still held.
    #[test]
    fn running_worker_admits_a_vouched_client_until_it_is_revoked_locally() {
        use crate::topology_exchange::{LocalTopology, TopologyExchange};
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-worker-vouched-admission-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let hub2 = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let hub1 = LocalControlTlsIdentity::generate(NodeId::from_bytes([10; 16])).unwrap();
        let hub2_pin = PinnedControlTlsPeer::new(network, hub2.node(), hub2.fingerprint()).unwrap();
        let peers = AuthenticatedControlPeers::default();
        peers.topology().enable_sending();
        let host_trust = Arc::new(
            DurablePeerTrustOperations::with_peer_pin_store(
                NetworkMembershipStore::new(host_path.clone()),
                PeerPinStore::new(root.join("host-pins")),
            )
            .with_vouched_admission(peers.vouched_admissions()),
        );
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_path),
            PeerPinStore::new(root.join("client-pins")),
        );
        // Hub 2 approves hub 1 only; C pins hub 2 (as T6 will do from a vouch).
        future::block_on(host_trust.enroll_peer_key(hub1.node(), hub1.fingerprint())).unwrap();
        future::block_on(client_trust.trust_peer(hub2.node())).unwrap();
        client_trust
            .enroll_verified_key(network, hub2.node(), hub2.fingerprint(), hub2.fingerprint())
            .unwrap();
        assert!(
            host_trust
                .require_approved_pinned_tls_peer(network, client.node(), client.fingerprint())
                .is_err(),
            "no vouch is held yet"
        );

        // Hub 1 hosts C (approved there) and offers its records to hub 2 over their session.
        let now = crate::unix_time_ms();
        // Hub 1 hosts (a host vouches only while hosting) with C approved there.
        let hub1_exchange = {
            let hosting = TopologyExchange::default();
            hosting
                .refresh(
                    &LocalTopology {
                        network,
                        node: hub1.node(),
                        capabilities: NodeCapabilities::default(),
                        hosted: Some(blueroute_core::IpPrefix {
                            address: std::net::IpAddr::V4(std::net::Ipv4Addr::new(10, 44, 1, 0)),
                            prefix_len: 24,
                        }),
                        uplink: None,
                        peers: [(client.node(), client.fingerprint())].into(),
                        approved: [(client.node(), client.fingerprint())].into(),
                        routers: Default::default(),
                        revoked: Default::default(),
                        radio: None,
                    },
                    &crate::control_tls::ControlRecordSigner::new(&hub1).unwrap(),
                    now,
                )
                .unwrap();
            hosting
        };
        peers
            .topology()
            .refresh(
                &LocalTopology {
                    network,
                    node: hub2.node(),
                    capabilities: NodeCapabilities::default(),
                    hosted: None,
                    uplink: Some(hub1.node()),
                    peers: [(hub1.node(), hub1.fingerprint())].into(),
                    approved: [(hub1.node(), hub1.fingerprint())].into(),
                    routers: Default::default(),
                    revoked: Default::default(),
                    radio: None,
                },
                &crate::control_tls::ControlRecordSigner::new(&hub2).unwrap(),
                now,
            )
            .unwrap();
        for message in hub1_exchange.outgoing_for(hub2.node(), now) {
            peers
                .topology()
                .receive(&message, hub1.node(), hub1.fingerprint(), now);
        }
        host_trust
            .require_approved_pinned_tls_peer(network, client.node(), client.fingerprint())
            .expect("vouched by an approved hub");

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker_with_peers(
            NetworkMembershipStore::new(host_path),
            operations.clone(),
            Arc::clone(&host_trust),
            hub2,
            worker_capabilities(),
            peers.clone(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(Instant::now() < ready_before, "guarded NAP did not bind");
            thread::sleep(Duration::from_millis(5));
        };
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let connect = || {
            crate::connect_registered_control_session(
                std::net::TcpStream::connect(endpoint).unwrap(),
                &client,
                hub2_pin,
                &client_trust,
                control_setup(network, NodeCapabilities::default()),
                Arc::clone(&registry),
            )
        };
        let mut session = connect().expect("a vouched client is admitted");
        session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        let admitted_before = Instant::now() + Duration::from_secs(3);
        while !peers.snapshot().contains(&client.node()) {
            assert!(
                Instant::now() < admitted_before,
                "the session was not listed"
            );
            thread::sleep(Duration::from_millis(10));
        }

        // A local ForgetPeer overrides the vouch: the live session ends, a new one is refused.
        future::block_on(host_trust.forget_peer(client.node())).unwrap();
        let removed_before = Instant::now() + Duration::from_secs(4);
        while peers.snapshot().contains(&client.node()) {
            assert!(
                Instant::now() < removed_before,
                "the revoked session stayed up"
            );
            thread::sleep(Duration::from_millis(20));
        }
        drop(session);
        assert!(
            connect().is_err(),
            "a revoked client is refused despite the vouch"
        );

        worker.shutdown().unwrap();
    }

    #[test]
    fn running_worker_rejects_authenticated_oversized_frame_and_recovers_same_peer() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;
        use std::io::Write;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-worker-auth-hostile-frame-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_path),
            PeerPinStore::new(root.join("client-pins")),
        );
        // Synthetic fixture pins stand in for independently confirmed enrollment;
        // the test still proves actual mutual TLS and exporter-bound Hello.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(host_path.clone()),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(Instant::now() < ready_before, "guarded NAP did not bind");
            thread::sleep(Duration::from_millis(5));
        };

        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let (mut hostile, certificate) = crate::connect_pinned_control_tls(
            socket,
            &client,
            network,
            host_pin,
            Instant::now() + Duration::from_secs(5),
        )
        .unwrap();
        hostile
            .exchange_authenticated_hello(
                network,
                &client,
                &certificate,
                control_setup(network, NodeCapabilities::default()).facts,
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
        // This is TLS plaintext *after* successful certificate/Hello proof,
        // not an invalid pre-TLS record. Keep the hostile socket alive so a
        // successful same-peer replacement proves the worker retired the
        // malformed generation rather than merely noticing client EOF.
        hostile.write_all(&[0xff, 0xff, 0xff, 0xff]).unwrap();
        hostile.flush().unwrap();

        let retry_until = Instant::now() + Duration::from_secs(4);
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut recovered = loop {
            let socket = std::net::TcpStream::connect(endpoint).unwrap();
            match crate::connect_registered_control_session(
                socket,
                &client,
                host_pin,
                &client_trust,
                control_setup(network, NodeCapabilities::default()),
                Arc::clone(&registry),
            ) {
                Ok(session) => break session,
                Err(error) => {
                    assert!(
                        Instant::now() < retry_until,
                        "running worker did not retire hostile authenticated peer: {error:?}"
                    );
                    thread::sleep(Duration::from_millis(50));
                }
            }
        };
        assert_eq!(recovered.peer(), NodeId::from_bytes([8; 16]));
        recovered
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_err());
        assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 1);
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            Some(network)
        );

        worker.shutdown().unwrap();
        drop(recovered);
        drop(hostile);
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
    }

    #[test]
    fn running_worker_rejects_authenticated_replay_scope_and_handshake_frames() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;
        use blueroute_protocol::control::encode_control_frame;
        use std::io::Write;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-worker-auth-frame-scope-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_path),
            PeerPinStore::new(root.join("client-pins")),
        );
        // Synthetic fixture pins; actual TLS 1.3 and exporter-bound Hello.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        fn write_raw_frame(stream: &mut impl std::io::Write, payload: &[u8]) {
            assert!(payload.len() <= blueroute_protocol::control::MAX_CONTROL_FRAME_BYTES);
            stream
                .write_all(&(payload.len() as u32).to_be_bytes())
                .unwrap();
            stream.write_all(payload).unwrap();
        }

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(host_path.clone()),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(Instant::now() < ready_before, "guarded NAP did not bind");
            thread::sleep(Duration::from_millis(5));
        };

        for attack in 0..14 {
            let socket = std::net::TcpStream::connect(endpoint).unwrap();
            let (mut hostile, certificate) = crate::connect_pinned_control_tls(
                socket,
                &client,
                network,
                host_pin,
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
            let authenticated = hostile
                .exchange_authenticated_hello(
                    network,
                    &client,
                    &certificate,
                    control_setup(network, NodeCapabilities::default()).facts,
                    Instant::now() + Duration::from_secs(5),
                )
                .unwrap();
            let mut envelope = blueroute_protocol::control::ControlEnvelope {
                version: blueroute_protocol::control::CONTROL_VERSION,
                network,
                sender: client.node(),
                session_id: *authenticated.session_id(),
                sequence: 3,
                message: ControlMessage::Heartbeat,
            };
            match attack {
                0 => {
                    // Replay a syntactically valid post-Hello Heartbeat.
                    let frame = encode_control_frame(&envelope).unwrap();
                    hostile.write_all(&frame).unwrap();
                    hostile.write_all(&frame).unwrap();
                }
                1 => {
                    envelope.network = NetworkId::from_bytes([6; 16]);
                    hostile
                        .write_all(&encode_control_frame(&envelope).unwrap())
                        .unwrap();
                }
                2 => {
                    envelope.session_id[0] ^= 1;
                    hostile
                        .write_all(&encode_control_frame(&envelope).unwrap())
                        .unwrap();
                }
                3 => {
                    envelope.message = ControlMessage::Hello {
                        challenge: [1; 16],
                        facts: control_setup(network, NodeCapabilities::default()).facts,
                    };
                    hostile
                        .write_all(&encode_control_frame(&envelope).unwrap())
                        .unwrap();
                }
                4 => {
                    // An approved TLS key does not authorize a different NodeId.
                    envelope.sender = NodeId::from_bytes([10; 16]);
                    hostile
                        .write_all(&encode_control_frame(&envelope).unwrap())
                        .unwrap();
                }
                5 => {
                    // The normal encoder refuses unsupported versions, so
                    // mutate the wire JSON after creating a valid envelope.
                    let mut value = serde_json::to_value(&envelope).unwrap();
                    value["version"] = serde_json::json!(2);
                    write_raw_frame(&mut hostile, &serde_json::to_vec(&value).unwrap());
                }
                6 => {
                    // An authenticated channel cannot extend the message set.
                    let mut value = serde_json::to_value(&envelope).unwrap();
                    value["message"] = serde_json::json!({"type": "route_update"});
                    write_raw_frame(&mut hostile, &serde_json::to_vec(&value).unwrap());
                }
                7 => {
                    // Reject ambiguous duplicate JSON keys at the TLS ingress.
                    let mut payload = serde_json::to_string(&envelope).unwrap();
                    assert!(payload.ends_with('}'));
                    payload.pop();
                    payload.push_str(r#","sequence":4}"#);
                    write_raw_frame(&mut hostile, payload.as_bytes());
                }
                8 => {
                    // A valid frame followed by junk inside the same bounded
                    // length prefix is not an accepted Heartbeat.
                    let mut payload = serde_json::to_vec(&envelope).unwrap();
                    payload.extend_from_slice(b"trailing-garbage");
                    write_raw_frame(&mut hostile, &payload);
                }
                9 => {
                    // A zero-byte body cannot advance authenticated liveness.
                    hostile.write_all(&0_u32.to_be_bytes()).unwrap();
                }
                10 => {
                    // TLS authentication does not make arbitrary bytes UTF-8.
                    write_raw_frame(&mut hostile, &[0xff, 0xfe, 0xfd]);
                }
                11 => {
                    // A valid JSON document with the wrong root type is not
                    // a control envelope.
                    write_raw_frame(&mut hostile, b"[]");
                }
                12 => {
                    // The sequence number must be an integer, not a string.
                    let mut value = serde_json::to_value(&envelope).unwrap();
                    value["sequence"] = serde_json::json!("3");
                    write_raw_frame(&mut hostile, &serde_json::to_vec(&value).unwrap());
                }
                13 => {
                    // An authenticated sender cannot add critical envelope
                    // fields to silently change control-plane semantics.
                    let mut value = serde_json::to_value(&envelope).unwrap();
                    value["route_authority"] = serde_json::json!(true);
                    write_raw_frame(&mut hostile, &serde_json::to_vec(&value).unwrap());
                }
                _ => unreachable!(),
            }
            // The worker may already have rejected the frame and closed the session, so the
            // hostile side's flush can fail with a broken pipe. What is under test is that the
            // bad generation is retired and the same peer can recover, checked below.
            let _ = hostile.flush();

            // Keep the hostile TLS socket open. Same-peer recovery requires
            // the daemon to reject and retire the bad session generation.
            let retry_until = Instant::now() + Duration::from_secs(6);
            let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
            let mut recovered = loop {
                let socket = std::net::TcpStream::connect(endpoint).unwrap();
                match crate::connect_registered_control_session(
                    socket,
                    &client,
                    host_pin,
                    &client_trust,
                    control_setup(network, NodeCapabilities::default()),
                    Arc::clone(&registry),
                ) {
                    Ok(session) => break session,
                    Err(error) => {
                        assert!(
                            Instant::now() < retry_until,
                            "worker did not retire attack {attack} generation: {error:?}"
                        );
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            };
            recovered
                .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
                .unwrap();
            drop(recovered);
            drop(hostile);
            assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 1);
            let saved = NetworkMembershipStore::new(host_path.clone())
                .load()
                .unwrap();
            assert_eq!(current_network(&saved).unwrap(), Some(network));
            assert!(std::net::TcpListener::bind(endpoint).is_err());
        }

        worker.shutdown().unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
    }

    #[test]
    fn shutdown_closes_authenticated_worker_session_without_mutating_membership() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-auth-shutdown-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let client_path = root.join("client-membership");
        save_host_membership(&host_path);
        save_host_membership(&client_path);
        let host_store = NetworkMembershipStore::new(host_path.clone());
        let client_store = NetworkMembershipStore::new(client_path);
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let host_pin = PinnedControlTlsPeer::new(network, host.node(), host.fingerprint()).unwrap();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let client_trust = DurablePeerTrustOperations::with_peer_pin_store(
            client_store,
            PeerPinStore::new(root.join("client-pins")),
        );

        // These local fixtures emulate completed enrollment. Production can
        // only persist a pin after independent confirmation and genuine TLS.
        future::block_on(host_trust.trust_peer(client.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network,
                client.node(),
                client.fingerprint(),
                client.fingerprint(),
            )
            .unwrap();
        future::block_on(client_trust.trust_peer(host.node())).unwrap();
        client_trust
            .enroll_verified_key(network, host.node(), host.fingerprint(), host.fingerprint())
            .unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let worker = spawn_daemon_control_worker(
            host_store,
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            worker_capabilities(),
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        // A hostile unauthenticated TCP client can send an invalid TLS
        // record. It must get EOF, not crash the worker, retire the NAP
        // listener, or prevent a separately approved peer from connecting.
        use std::io::{Read, Write};
        let mut attacker = std::net::TcpStream::connect(endpoint).unwrap();
        attacker
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        attacker
            .write_all(b"not-a-valid-TLS-client-record")
            .unwrap();
        attacker.shutdown(std::net::Shutdown::Write).unwrap();
        let mut received = [0_u8; 64];
        loop {
            match attacker.read(&mut received) {
                Ok(0) => break,
                Ok(_) => {}
                Err(error) => panic!("malformed TLS client was not closed: {error}"),
            }
        }
        assert!(
            std::net::TcpListener::bind(endpoint).is_err(),
            "malformed TLS input must not retire the host listener"
        );

        let socket = std::net::TcpStream::connect(endpoint).unwrap();
        let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
        let mut session = crate::connect_registered_control_session(
            socket,
            &client,
            host_pin,
            &client_trust,
            control_setup(network, NodeCapabilities::default()),
            Arc::clone(&registry),
        )
        .expect("real TLS and exporter-bound Hello must authenticate the running worker");
        assert_eq!(session.peer(), NodeId::from_bytes([8; 16]));
        session
            .send_heartbeat_until(Instant::now() + Duration::from_secs(2))
            .unwrap();

        // Stop the daemon worker while an independently pinned mutual-TLS
        // channel is active. Shutdown must close both TLS and the NAP
        // listener without rewriting durable membership or peer pins.
        worker.shutdown().unwrap();
        let read_start = Instant::now();
        let read_until = read_start + Duration::from_secs(4);
        loop {
            let now_ms = 3 + u64::try_from(read_start.elapsed().as_millis()).unwrap();
            match session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                    assert!(
                        Instant::now() < read_until,
                        "the stopped worker kept an authenticated socket alive"
                    );
                }
                Ok(ControlSessionRead::Closed) | Err(_) => break,
            }
        }
        assert!(session.is_terminal());
        assert_eq!(host_trust.approved_control_pins(network).unwrap().len(), 1);
        assert_eq!(
            current_network(&NetworkMembershipStore::new(host_path).load().unwrap()).unwrap(),
            Some(network)
        );
        assert!(
            std::net::TcpListener::bind(endpoint).is_ok(),
            "shutdown must release the host listener"
        );
    }

    #[test]
    fn running_worker_rejects_unenrolled_tcp_without_changing_membership() {
        use blueroute_core::{
            DisplayName, MembershipRegistry, MembershipState, NetworkMembership, NodeId,
        };
        use std::io::Read;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-unauthorized-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        let store = NetworkMembershipStore::new(path.clone());
        let network = NetworkId::from_bytes([7; 16]);
        let mut membership =
            NetworkMembership::new(network, DisplayName::new("Test host").unwrap());
        membership.state = MembershipState::Member;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        store.save(&registry).unwrap();

        let verify = NetworkMembershipStore::new(path.clone());
        let operations = Arc::new(HostedNapOperations::default());
        // No durable enrolled key store: an incoming TCP source is not a peer.
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            store,
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < deadline,
                "worker did not start NAP listener"
            );
            thread::sleep(Duration::from_millis(5));
        };

        let mut untrusted = std::net::TcpStream::connect(endpoint).unwrap();
        untrusted
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut byte = [0_u8; 1];
        assert_eq!(
            untrusted.read(&mut byte).unwrap(),
            0,
            "non-enrolled TCP source must be rejected without a TLS session"
        );
        assert_eq!(
            current_network(&verify.load().unwrap()).unwrap(),
            Some(network)
        );
        assert!(
            std::net::TcpListener::bind(endpoint).is_err(),
            "denying one peer must preserve the owned NAP listener"
        );
        worker.shutdown().unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_ok());
    }

    #[test]
    fn live_listener_retires_when_guarded_nap_ownership_disappears() {
        use blueroute_core::{
            DisplayName, MembershipRegistry, MembershipState, NetworkMembership, NodeId,
        };

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-ownership-loss-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        let store = NetworkMembershipStore::new(path.clone());
        let network = NetworkId::from_bytes([7; 16]);
        let mut membership =
            NetworkMembership::new(network, DisplayName::new("Test host").unwrap());
        membership.state = MembershipState::Member;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        store.save(&registry).unwrap();

        let operations = Arc::new(HostedNapOperations::default());
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            store,
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();

        let wait_until = Instant::now() + Duration::from_secs(2);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < wait_until,
                "NAP test listener was never bound"
            );
            thread::sleep(Duration::from_millis(5));
        };
        assert!(std::net::TcpListener::bind(endpoint).is_err());
        operations.ownership_lost.store(true, Ordering::Release);

        let release_deadline = Instant::now() + Duration::from_secs(4);
        loop {
            if let Ok(probe) = std::net::TcpListener::bind(endpoint) {
                drop(probe);
                break;
            }
            assert!(
                Instant::now() < release_deadline,
                "loss of trusted NAP ownership must retire the bound TCP listener"
            );
            thread::sleep(Duration::from_millis(10));
        }
        // A new guard query must not rebind when the NAP is no longer owned.
        let observed_binds = operations.binds.load(Ordering::SeqCst);
        thread::sleep(Duration::from_millis(300));
        assert_eq!(operations.binds.load(Ordering::SeqCst), observed_binds);
        assert!(std::net::TcpListener::bind(endpoint).is_ok());

        // Recovered local ownership requires a fresh independent guarded bind,
        // not revival of a retired listener or its old session generations.
        operations.ownership_lost.store(false, Ordering::Release);
        let recovery_deadline = Instant::now() + Duration::from_secs(4);
        loop {
            if operations.binds.load(Ordering::SeqCst) > observed_binds {
                break;
            }
            assert!(
                Instant::now() < recovery_deadline,
                "restored NAP ownership must permit a new guarded listener"
            );
            thread::sleep(Duration::from_millis(10));
        }
        let recovered = operations.endpoint.lock().unwrap().unwrap();
        assert!(std::net::TcpListener::bind(recovered).is_err());
        worker.shutdown().unwrap();
        assert!(std::net::TcpListener::bind(recovered).is_ok());
    }

    #[test]
    fn durable_leave_retires_stale_nap_listener() {
        use blueroute_core::NodeId;
        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-durable-leave-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        save_host_membership(&path);
        let operations = Arc::new(HostedNapOperations::default());
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path.clone()),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(path.clone()),
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        };
        NetworkMembershipStore::new(path.clone())
            .save(&blueroute_core::MembershipRegistry::default())
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(4);
        while std::net::TcpListener::bind(endpoint).is_err() {
            assert!(
                Instant::now() < deadline,
                "durable leave must close listener"
            );
            thread::sleep(Duration::from_millis(10));
        }
        let count = operations.binds.load(Ordering::SeqCst);
        thread::sleep(REBIND_INTERVAL + Duration::from_millis(300));
        assert_eq!(operations.binds.load(Ordering::SeqCst), count);
        save_host_membership(&path);
        let deadline = Instant::now() + Duration::from_secs(4);
        while operations.binds.load(Ordering::SeqCst) == count {
            assert!(Instant::now() < deadline, "restored host must rebind");
            thread::sleep(Duration::from_millis(10));
        }
        let replacement = operations.endpoint.lock().unwrap().unwrap();
        assert!(std::net::TcpListener::bind(replacement).is_err());
        worker.shutdown().unwrap();
        assert!(std::net::TcpListener::bind(replacement).is_ok());
    }

    #[test]
    fn cancellation_during_nap_bind_closes_socket_before_any_observation() {
        use blueroute_core::NodeId;
        use std::sync::mpsc;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-worker-cancel-during-bind-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        save_host_membership(&path);
        let operations = Arc::new(HostedNapOperations::default());
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *operations.bind_gate.lock().unwrap() = Some((entered_tx, release_rx));
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path.clone()),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(path),
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();

        // The fake backend owns a real listening socket while its bind
        // future is paused. A cancellation request here is deterministic,
        // not a test of thread scheduling or radio behavior.
        entered_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let endpoint = operations.endpoint.lock().unwrap().unwrap();
        assert!(std::net::TcpListener::bind(endpoint).is_err());
        worker.request_stop();
        release_tx.send(()).unwrap();
        worker.shutdown().unwrap();

        assert_eq!(operations.binds.load(Ordering::SeqCst), 1);
        assert_eq!(
            operations.observed_endpoints.load(Ordering::SeqCst),
            0,
            "cancelled bind must not proceed to guarded NAP observation"
        );
        assert!(
            std::net::TcpListener::bind(endpoint).is_ok(),
            "cancellation must release a TCP listener returned by the backend"
        );
    }

    #[test]
    fn running_worker_without_nap_stops_during_long_rebind_park() {
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-idle-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        save_host_membership(&path);
        let operations = Arc::new(NoNapOperations::default());
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path.clone()),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([7; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(path),
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();
        let wait_until = Instant::now() + Duration::from_secs(2);
        while operations.bind_attempts.load(Ordering::SeqCst) == 0 && Instant::now() < wait_until {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(operations.bind_attempts.load(Ordering::SeqCst) > 0);
        let started = Instant::now();
        worker.shutdown().unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "cancellation must wake the worker rather than waiting for its 2-second rebind park"
        );
    }

    #[test]
    fn worker_retries_transient_bind_failure_and_shutdown_wakes_rebind_park() {
        use blueroute_core::NodeId;

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-bind-error-")
            .tempdir()
            .unwrap();
        let path = temp.path().join("membership");
        save_host_membership(&path);
        let operations = Arc::new(NoNapOperations::default());
        operations.fail_bind.store(true, Ordering::SeqCst);
        let trust = Arc::new(DurablePeerTrustOperations::new(
            NetworkMembershipStore::new(path.clone()),
        ));
        let local = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(path),
            operations.clone(),
            trust,
            local,
            worker_capabilities(),
        )
        .unwrap();

        let first_attempt = Instant::now() + Duration::from_secs(2);
        while operations.bind_attempts.load(Ordering::SeqCst) == 0 && Instant::now() < first_attempt
        {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(operations.bind_attempts.load(Ordering::SeqCst) > 0);
        // The initial error must not permanently poison the worker. A fresh
        // observation after the bounded rebind delay can return no NAP.
        operations.fail_bind.store(false, Ordering::SeqCst);
        let retry_deadline = Instant::now() + Duration::from_secs(4);
        while operations.bind_attempts.load(Ordering::SeqCst) < 2 && Instant::now() < retry_deadline
        {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(
            operations.bind_attempts.load(Ordering::SeqCst) >= 2,
            "a transient bind error must not disable later guarded observations"
        );
        let started = Instant::now();
        worker.shutdown().unwrap();
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "shutdown must interrupt the rebind park after recovery"
        );
    }

    #[test]
    fn shutdown_wakes_parked_worker_and_joins_without_waiting_for_poll_timeout() {
        use std::sync::mpsc;

        let stop = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&stop);
        let (finished, completion) = mpsc::channel();
        let handle = thread::spawn(move || {
            while !observed.load(Ordering::Acquire) {
                thread::park_timeout(Duration::from_secs(60));
            }
            finished.send(()).unwrap();
        });
        let worker = DaemonControlWorker {
            stop,
            handle: Some(handle),
            peers: AuthenticatedControlPeers::default(),
        };
        worker.shutdown().unwrap();
        completion.recv_timeout(Duration::from_secs(1)).unwrap();
    }

    #[test]
    fn drop_requests_cancellation_without_joining_daemon_executor() {
        use std::sync::mpsc;

        let stop = Arc::new(AtomicBool::new(false));
        let observed = Arc::clone(&stop);
        let (finished, completion) = mpsc::channel();
        let handle = thread::spawn(move || {
            while !observed.load(Ordering::Acquire) {
                thread::park_timeout(Duration::from_secs(60));
            }
            finished.send(()).unwrap();
        });
        drop(DaemonControlWorker {
            stop,
            handle: Some(handle),
            peers: AuthenticatedControlPeers::default(),
        });
        completion.recv_timeout(Duration::from_secs(1)).unwrap();
    }

    #[test]
    fn running_worker_refuses_a_peer_over_the_policy_ceiling_until_a_slot_frees() {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::{CapabilitySource, NodeId};

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-ceiling-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let first_path = root.join("first-membership");
        let second_path = root.join("second-membership");
        for path in [&host_path, &first_path, &second_path] {
            save_host_membership(path);
        }
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let first = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let second = LocalControlTlsIdentity::generate(NodeId::from_bytes([10; 16])).unwrap();
        let host_node = host.node();
        let host_fingerprint = host.fingerprint();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let first_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(first_path),
            PeerPinStore::new(root.join("first-pins")),
        );
        let second_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(second_path),
            PeerPinStore::new(root.join("second-pins")),
        );
        // The host enrolls each joiner the production way: the operator types its key.
        for peer in [&first, &second] {
            assert!(
                future::block_on(host_trust.enroll_peer_key(peer.node(), peer.fingerprint()))
                    .unwrap()
            );
        }
        for trust in [&first_trust, &second_trust] {
            future::block_on(trust.trust_peer(host_node)).unwrap();
            trust
                .enroll_verified_key(network, host_node, host_fingerprint, host_fingerprint)
                .unwrap();
        }

        let operations = Arc::new(HostedNapOperations::default());
        let one_client = NodeCapabilities {
            connection_policy_ceiling: Some(Sourced::new(1, CapabilitySource::Configured)),
            ..NodeCapabilities::default()
        };
        let worker = spawn_daemon_control_worker(
            NetworkMembershipStore::new(host_path),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            one_client,
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        let peers = worker.authenticated_peers();
        let wait_for = |expected: Vec<NodeId>| {
            let by = Instant::now() + Duration::from_secs(3);
            while peers.snapshot() != expected {
                assert!(
                    Instant::now() < by,
                    "peers {:?} != {expected:?}",
                    peers.snapshot()
                );
                thread::sleep(Duration::from_millis(5));
            }
        };
        let expected = PinnedControlTlsPeer::new(network, host_node, host_fingerprint).unwrap();
        fn connect<'a>(
            endpoint: std::net::SocketAddrV4,
            identity: &LocalControlTlsIdentity,
            trust: &'a DurablePeerTrustOperations,
            expected: PinnedControlTlsPeer,
        ) -> RegisteredControlSession<'a> {
            crate::connect_registered_control_session(
                std::net::TcpStream::connect(endpoint).unwrap(),
                identity,
                expected,
                trust,
                control_setup(expected.network(), NodeCapabilities::default()),
                Arc::new(Mutex::new(ControlSessionRegistry::new())),
            )
            .expect("mutual TLS authenticates before the ceiling is checked")
        }
        let closed_within = |session: &mut RegisteredControlSession<'_>, seconds: u64| {
            let started = Instant::now();
            let by = started + Duration::from_secs(seconds);
            loop {
                let now_ms =
                    ACTIVE_CLOCK_BASE_MS + u64::try_from(started.elapsed().as_millis()).unwrap();
                match session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                    Ok(ControlSessionRead::Frames(frames))
                        if frames
                            .iter()
                            .any(|frame| matches!(frame.message, ControlMessage::Goodbye)) =>
                    {
                        return true;
                    }
                    Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                        if Instant::now() >= by {
                            return false;
                        }
                    }
                    Ok(ControlSessionRead::Closed) | Err(_) => return true,
                }
            }
        };

        let mut first_session = connect(endpoint, &first, &first_trust, expected);
        wait_for(vec![first.node()]);

        // Over the ceiling: authenticated, then told Goodbye and closed; never listed.
        let mut refused = connect(endpoint, &second, &second_trust, expected);
        assert!(
            closed_within(&mut refused, 4),
            "over-ceiling peer kept its session"
        );
        assert_eq!(peers.snapshot(), vec![first.node()]);
        assert!(!first_session.is_terminal());

        // The first peer leaves; its slot frees and the second is admitted on retry.
        first_session
            .send_goodbye_until(Instant::now() + Duration::from_secs(2))
            .unwrap();
        wait_for(Vec::new());
        let mut admitted = connect(endpoint, &second, &second_trust, expected);
        wait_for(vec![second.node()]);
        assert!(
            !closed_within(&mut admitted, 1),
            "a peer under the ceiling was refused"
        );

        worker.shutdown().unwrap();
    }

    /// P9-004 T6d3d (decision 2026-12-15): the running worker's admission reads the refusals
    /// published on its peer board. A client the plan attaches elsewhere is told Goodbye and
    /// never listed, one the plan does not mention is admitted, and the refused client is
    /// admitted once the plan stops putting it elsewhere.
    #[test]
    fn running_worker_admits_only_the_clients_the_published_plan_assigns() {
        // The first host's actuator and a member hub's publish into separate slots.
        for member_hub in [false, true] {
            worker_admits_only_the_published_plan(member_hub);
        }
    }

    fn worker_admits_only_the_published_plan(member_hub: bool) {
        use crate::{PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer};
        use blueroute_core::{CapabilitySource, NodeId};

        let temp = tempfile::Builder::new()
            .prefix("blueroute-control-worker-plan-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        let host_path = root.join("host-membership");
        let first_path = root.join("first-membership");
        let second_path = root.join("second-membership");
        for path in [&host_path, &first_path, &second_path] {
            save_host_membership(path);
        }
        let network = NetworkId::from_bytes([7; 16]);
        let host = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let first = LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap();
        let second = LocalControlTlsIdentity::generate(NodeId::from_bytes([10; 16])).unwrap();
        let host_node = host.node();
        let host_fingerprint = host.fingerprint();
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_path.clone()),
            PeerPinStore::new(root.join("host-pins")),
        ));
        let first_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(first_path),
            PeerPinStore::new(root.join("first-pins")),
        );
        let second_trust = DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(second_path),
            PeerPinStore::new(root.join("second-pins")),
        );
        // The host enrolls each joiner the production way: the operator types its key.
        for peer in [&first, &second] {
            assert!(
                future::block_on(host_trust.enroll_peer_key(peer.node(), peer.fingerprint()))
                    .unwrap()
            );
        }
        for trust in [&first_trust, &second_trust] {
            future::block_on(trust.trust_peer(host_node)).unwrap();
            trust
                .enroll_verified_key(network, host_node, host_fingerprint, host_fingerprint)
                .unwrap();
        }

        let operations = Arc::new(HostedNapOperations::default());
        let room = NodeCapabilities {
            connection_policy_ceiling: Some(Sourced::new(4, CapabilitySource::Configured)),
            ..NodeCapabilities::default()
        };
        // T6d3d: the sessions the actuator refuses, as published with acting on. Here the
        // plan attaches the second client to another hub; the first it does not mention.
        let board = AuthenticatedControlPeers::default();
        let publish = move |board: &AuthenticatedControlPeers, refused: BTreeSet<NodeId>| {
            if member_hub {
                board.publish_member_plan_refusals(Some((network, refused)));
            } else {
                board.publish_plan_refusals(Some((network, refused)));
            }
        };
        publish(&board, BTreeSet::from([second.node()]));
        let worker = spawn_daemon_control_worker_with_peers(
            NetworkMembershipStore::new(host_path),
            operations.clone(),
            Arc::clone(&host_trust),
            host,
            room,
            board,
        )
        .unwrap();
        let ready_before = Instant::now() + Duration::from_secs(3);
        let endpoint = loop {
            if let Some(endpoint) = *operations.endpoint.lock().unwrap() {
                break endpoint;
            }
            assert!(
                Instant::now() < ready_before,
                "guarded test NAP did not bind"
            );
            thread::sleep(Duration::from_millis(5));
        };
        let peers = worker.authenticated_peers();
        let wait_for = |expected: Vec<NodeId>| {
            let by = Instant::now() + Duration::from_secs(3);
            while peers.snapshot() != expected {
                assert!(
                    Instant::now() < by,
                    "peers {:?} != {expected:?}",
                    peers.snapshot()
                );
                thread::sleep(Duration::from_millis(5));
            }
        };
        let expected = PinnedControlTlsPeer::new(network, host_node, host_fingerprint).unwrap();
        fn connect<'a>(
            endpoint: std::net::SocketAddrV4,
            identity: &LocalControlTlsIdentity,
            trust: &'a DurablePeerTrustOperations,
            expected: PinnedControlTlsPeer,
        ) -> RegisteredControlSession<'a> {
            crate::connect_registered_control_session(
                std::net::TcpStream::connect(endpoint).unwrap(),
                identity,
                expected,
                trust,
                control_setup(expected.network(), NodeCapabilities::default()),
                Arc::new(Mutex::new(ControlSessionRegistry::new())),
            )
            .expect("mutual TLS authenticates before the ceiling is checked")
        }
        let closed_within = |session: &mut RegisteredControlSession<'_>, seconds: u64| {
            let started = Instant::now();
            let by = started + Duration::from_secs(seconds);
            loop {
                let now_ms =
                    ACTIVE_CLOCK_BASE_MS + u64::try_from(started.elapsed().as_millis()).unwrap();
                match session.receive_next_with_budget_at(now_ms, Duration::from_millis(80)) {
                    Ok(ControlSessionRead::Frames(frames))
                        if frames
                            .iter()
                            .any(|frame| matches!(frame.message, ControlMessage::Goodbye)) =>
                    {
                        return true;
                    }
                    Ok(ControlSessionRead::Idle | ControlSessionRead::Frames(_)) => {
                        if Instant::now() >= by {
                            return false;
                        }
                    }
                    Ok(ControlSessionRead::Closed) | Err(_) => return true,
                }
            }
        };

        // Attached elsewhere: authenticated, then told Goodbye and closed; never listed.
        let mut refused = connect(endpoint, &second, &second_trust, expected);
        assert!(
            closed_within(&mut refused, 4),
            "a client the plan attaches elsewhere kept its session"
        );
        assert!(peers.snapshot().is_empty());

        // Not mentioned (no current record, say): admitted, so its records can arrive.
        let mut first_session = connect(endpoint, &first, &first_trust, expected);
        wait_for(vec![first.node()]);
        assert!(
            !closed_within(&mut first_session, 1),
            "a client the plan does not mention was refused"
        );

        // The plan no longer puts the second client elsewhere: it is admitted on retry.
        publish(&peers, BTreeSet::new());
        let mut admitted = connect(endpoint, &second, &second_trust, expected);
        let mut both = vec![first.node(), second.node()];
        both.sort();
        wait_for(both);
        assert!(
            !closed_within(&mut admitted, 1),
            "a newly assigned client was refused"
        );

        worker.shutdown().unwrap();
    }

    #[test]
    fn admission_stops_at_the_policy_ceiling_and_never_counts_a_peer_twice() {
        use blueroute_core::{CapabilitySource, NodeId};
        let node = |value: u8| NodeId::from_bytes([value; 16]);
        let two = Sourced::new(2, CapabilitySource::ConservativeDefault);
        assert_eq!(within_policy_ceiling(Some(&two), [], node(1)), Ok(()));
        assert_eq!(
            within_policy_ceiling(Some(&two), [node(1)], node(2)),
            Ok(())
        );
        assert!(within_policy_ceiling(Some(&two), [node(1), node(2)], node(3)).is_err());
        // An already-admitted peer is not a new client.
        assert_eq!(
            within_policy_ceiling(Some(&two), [node(1), node(2)], node(2)),
            Ok(())
        );
        // Unknown or zero ceilings refuse everyone.
        assert!(within_policy_ceiling(None, [], node(1)).is_err());
        let zero = Sourced::new(0, CapabilitySource::Configured);
        assert!(within_policy_ceiling(Some(&zero), [], node(1)).is_err());
    }

    /// T6d3c2: a client whose NodeId gives the same address as an admitted client's is refused;
    /// distinct addresses, and the same client again, are admitted; with no segment there is
    /// nothing to compare.
    #[test]
    fn a_client_with_an_admitted_clients_address_is_refused() {
        let segment = blueroute_core::IpPrefix::new(
            std::net::IpAddr::V4(std::net::Ipv4Addr::new(10, 201, 40, 0)),
            24,
        )
        .unwrap();
        let first = NodeId::from_bytes([1; 16]);
        let mut twin = [0u8; 16];
        twin[..4].copy_from_slice(&(u32::from_be_bytes([1, 1, 1, 1]) + 253).to_be_bytes());
        let twin = NodeId::from_bytes(twin);
        let other = NodeId::from_bytes([2; 16]);
        assert_eq!(address_free(Some(segment), [first], other), Ok(()));
        assert_eq!(address_free(Some(segment), [first], first), Ok(()));
        assert!(address_free(Some(segment), [other, first], twin).is_err());
        assert_eq!(address_free(None, [first], twin), Ok(()));
    }

    #[test]
    fn active_tls_clocks_are_per_generation_and_fail_closed_on_regression() {
        let first = Instant::now();
        let second = first + Duration::from_secs(10);
        let check = second + Duration::from_secs(5);
        assert_eq!(session_clock_ms(first, check), Some(15_003));
        assert_eq!(session_clock_ms(second, check), Some(5_003));
        assert_eq!(session_clock_ms(second, second), Some(3));
        assert_eq!(session_clock_ms(second, first), None);
    }

    #[test]
    fn heartbeat_schedule_is_bounded_and_rejects_regressed_time() {
        let sent = Instant::now();
        assert!(!heartbeat_due(sent, sent));
        assert!(!heartbeat_due(
            sent,
            sent + HEARTBEAT_INTERVAL - Duration::from_millis(1)
        ));
        assert!(heartbeat_due(sent, sent + HEARTBEAT_INTERVAL));
        assert!(!heartbeat_due(sent, sent - Duration::from_millis(1)));
    }

    #[test]
    fn provisional_hello_has_no_invented_neighbors_or_segment() {
        let network = NetworkId::from_bytes([9; 16]);
        let setup = control_setup(network, NodeCapabilities::default());
        assert_eq!(setup.network, network);
        assert!(setup.facts.direct_neighbors.is_empty());
        assert_eq!(setup.facts.segment, None);
        assert_eq!(setup.active_deadline.stage(), ConnectionStage::Active);
    }

    /// P9-004 T6d3d: a client either published refusal set refuses is refused, the first
    /// host's and a member hub's alike; one for another network, or none, refuses nobody.
    #[test]
    fn the_board_refuses_what_any_published_plan_puts_elsewhere() {
        let network = NetworkId::from_bytes([7; 16]);
        let other = NetworkId::from_bytes([8; 16]);
        let (a, b) = (NodeId::from_bytes([1; 16]), NodeId::from_bytes([2; 16]));
        let board = AuthenticatedControlPeers::default();
        assert_eq!(board.plan_admits(network, a), Ok(()));
        board.publish_plan_refusals(Some((network, BTreeSet::new())));
        board.publish_member_plan_refusals(Some((network, BTreeSet::from([b]))));
        assert_eq!(board.plan_admits(network, a), Ok(()));
        assert!(board.plan_admits(network, b).is_err());
        board.publish_member_plan_refusals(Some((other, BTreeSet::from([b]))));
        assert_eq!(board.plan_admits(network, b), Ok(()));
        board.publish_plan_refusals(Some((network, BTreeSet::from([a]))));
        assert!(board.plan_admits(network, a).is_err());
        // A member actuator that is gone clears its slot; the host's still refuses a.
        board.publish_member_plan_refusals(Some((network, BTreeSet::from([b]))));
        crate::topology_actuator::publish_member_scope(&board, &None);
        assert_eq!(board.plan_admits(network, b), Ok(()));
        assert!(board.plan_admits(network, a).is_err());
        board.publish_plan_refusals(None);
        assert_eq!(board.plan_admits(network, a), Ok(()));
    }
}
