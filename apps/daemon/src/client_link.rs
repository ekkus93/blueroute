//! Restart and link-loss reconnection of a joined client as a daemon service (P6-009 S5b,
//! P6-010).
//!
//! At startup, a persisted `Client` is reconnected in the **background** so a slow radio can
//! never block daemon start or D-Bus. Each reconnect is bounded (see `ReconnectPolicy`): it ends
//! in `Established`, `NeedsAttention` or `GaveUp`, never retries forever, and never touches
//! durable membership. The user can start a fresh run with `retry`. Leave cancels the run first.
//!
//! Once `Established` (after a reconnect, or after a fresh join via `joined`), the same run keeps
//! **watching** the supervised control session. When the session ends by itself (PANU or TLS
//! lost, idle timeout) it collects the worker and starts a fresh bounded reconnect (P6-010), so
//! a lost host is reported as `Reconnecting` and health returns once it is back.
//!
//! Health is derived from the published state, so the UI can show `Reconnecting` while trying
//! and `Degraded` when it needs the user, without a separate channel.
//!
//! P9-004 T6d3c3: when this member's plan attaches it to a member hub, `retarget` moves it. The
//! target is held in memory only, so a restart reconnects to the network's first host. A move
//! stops the current run, drops the current link and reconnects to the hub's radio, from the
//! client's own address in the hub's segment, expecting the hub's pinned or vouched key. A
//! reconnect to a member hub that ends without a session forgets the target and goes back to
//! the network's first host, so a failed move never leaves the client without a way back.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use blueroute_core::{
    CoreError, ErrorKind, HealthLevel, IpPrefix, Ipv4AddressPool, Ipv4StarAddressPlan,
    MembershipRole, MembershipState, NetworkId,
};
use blueroute_linux::{BackendFuture, NetworkMembershipStore, PeerHandle};
use blueroute_protocol::ClientLinkState;

use crate::{
    ClientHost, ClientRecordStore, ClientRuntime, ClientTarget, ControlSupervisors, JoinIpLease,
    JoinPanLink, ObservedClient, PeerPinStore, ReconnectEnd, ReconnectPolicy, ReconnectProgress,
    SupervisedState, current_network, run_reconnect, single_approved_host,
};

/// How often an established run checks whether its control session is still alive.
const WATCH_INTERVAL: Duration = Duration::from_secs(1);

/// What a run does first.
#[derive(Clone, Copy)]
enum Phase {
    /// Reconnect (startup, user retry, or after a loss).
    Reconnect,
    /// The session for this network is already up (a fresh join): only watch it.
    Watch(NetworkId),
    /// The link was dropped to move to another hub (T6d3c3b): wait for the move, at most
    /// [`PARK_LIMIT`], then reconnect to wherever the client is meant to be.
    Park,
}

/// How long a client waits without a link for its move to name the next hub (T6d3c3b).
pub const PARK_LIMIT: Duration = Duration::from_secs(60);

/// The health a published client-link state implies. `None` (not a client) adds nothing.
pub fn health_for_client_link(state: Option<&ClientLinkState>) -> HealthLevel {
    match state {
        None | Some(ClientLinkState::Established) => HealthLevel::Healthy,
        Some(ClientLinkState::Connecting { .. } | ClientLinkState::Waiting { .. }) => {
            HealthLevel::Reconnecting
        }
        Some(ClientLinkState::NeedsAttention { .. } | ClientLinkState::GaveUp { .. }) => {
            HealthLevel::Degraded
        }
    }
}

type Observer = Arc<dyn Fn(Option<&ClientLinkState>) + Send + Sync>;

/// How often a client whose reconnect stopped for want of a powered adapter looks for one again.
const ADAPTER_POLL: Duration = Duration::from_secs(2);
/// How often a move checks whether its session is up.
const MOVE_POLL: Duration = Duration::from_millis(20);

/// How long a leave waits for a cancelled reconnect to finish its current step.
const LEAVE_SETTLE_LIMIT: Duration = Duration::from_secs(20);
/// Sleep in slices this short so a cancel (leave, retry) is not held up by a long wait.
const WAIT_SLICE: Duration = Duration::from_millis(100);

/// How one bounded reconnect ended, for `run`.
enum Reconnected {
    Established(NetworkId),
    /// A reconnect to a member hub ended without a session; the target is forgotten, so
    /// reconnect again, to the network's first host (T6d3c3).
    FellBack,
    /// It ended because no powered adapter was available: wait for one, then start again.
    AwaitAdapter,
    Over,
}

/// Failures that mean "no usable adapter right now", not "something a person must fix first".
fn adapter_missing(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::AdapterDisabled | ErrorKind::MissingAdapter)
}
type Sleeper = Arc<dyn Fn(Duration) + Send + Sync>;

struct Run {
    stop: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
struct Inner {
    state: Option<ClientLinkState>,
    /// Bumped whenever a run starts or is cancelled; a stale run's updates are ignored.
    generation: u64,
    run: Option<Run>,
}

pub struct ClientReconnector {
    memberships: NetworkMembershipStore,
    pins: PeerPinStore,
    records: Arc<ClientRecordStore>,
    runtime: Arc<dyn ClientRuntime>,
    supervisors: Arc<ControlSupervisors>,
    pool: Ipv4AddressPool,
    policy: ReconnectPolicy,
    sleeper: Sleeper,
    watch_interval: Duration,
    observer: Mutex<Option<Observer>>,
    inner: Mutex<Inner>,
    /// The member hub this client's plan attaches it to, for one network (T6d3c3). Memory only.
    target: Mutex<Option<(NetworkId, ClientTarget)>>,
    /// The link was dropped for a move and the next hub is not named yet (T6d3c3b).
    parked: AtomicBool,
    /// How long a park lasts, in milliseconds: [`PARK_LIMIT`] outside tests.
    park_limit_ms: std::sync::atomic::AtomicU64,
    /// A leave cancelled reconnecting and has not finished: no move may start a run.
    leaving: AtomicBool,
}

/// Where one reconnect goes.
struct Destination {
    network: NetworkId,
    host: ClientHost,
    hint: Option<PeerHandle>,
    expected: IpPrefix,
    /// The member hub's target, or `None` for the network's first host.
    target: Option<ClientTarget>,
}

fn reconnect_cancelled() -> CoreError {
    CoreError::new(ErrorKind::InvalidState, "reconnecting was cancelled")
}

fn lock_error() -> CoreError {
    CoreError::new(
        ErrorKind::Internal,
        "client reconnection state lock poisoned; refusing to use unverified state",
    )
}

impl ClientReconnector {
    pub fn new(
        memberships: NetworkMembershipStore,
        pins: PeerPinStore,
        records: Arc<ClientRecordStore>,
        runtime: Arc<dyn ClientRuntime>,
        supervisors: Arc<ControlSupervisors>,
        pool: Ipv4AddressPool,
        policy: ReconnectPolicy,
    ) -> Arc<Self> {
        Self::with_sleeper(
            memberships,
            pins,
            records,
            runtime,
            supervisors,
            pool,
            policy,
            Arc::new(thread::sleep),
            WATCH_INTERVAL,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn with_sleeper(
        memberships: NetworkMembershipStore,
        pins: PeerPinStore,
        records: Arc<ClientRecordStore>,
        runtime: Arc<dyn ClientRuntime>,
        supervisors: Arc<ControlSupervisors>,
        pool: Ipv4AddressPool,
        policy: ReconnectPolicy,
        sleeper: Sleeper,
        watch_interval: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            memberships,
            pins,
            records,
            runtime,
            supervisors,
            pool,
            policy,
            sleeper,
            watch_interval,
            observer: Mutex::new(None),
            inner: Mutex::new(Inner::default()),
            target: Mutex::new(None),
            parked: AtomicBool::new(false),
            park_limit_ms: std::sync::atomic::AtomicU64::new(PARK_LIMIT.as_millis() as u64),
            leaving: AtomicBool::new(false),
        })
    }

    /// Drop the link to move to another hub (T6d3c3b): the session stops and the link goes,
    /// and nothing reconnects until `retarget` names the next hub or [`PARK_LIMIT`] passes,
    /// after which the client reconnects to the network's first host.
    pub fn park(self: &Arc<Self>, network: NetworkId) -> Result<(), CoreError> {
        if !self.is_client()? {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "this node is not a joined client, so it has no hub to leave",
            ));
        }
        if let Ok(mut slot) = self.target.lock() {
            *slot = None;
        }
        self.parked.store(true, Ordering::SeqCst);
        self.stop_run();
        let _ = self.supervisors.stop(network);
        let released = futures_lite::future::block_on(self.runtime.release_link(network));
        if released.is_err() {
            // The link may still be up: reconnect where it was rather than wait without one.
            self.parked.store(false, Ordering::SeqCst);
            self.begin(Phase::Reconnect)?;
            return released;
        }
        self.begin(Phase::Park)
    }

    /// The network this node is a joined client of, if any (T6d3c3b2). An unreadable store
    /// counts as none: the member does not act.
    pub fn joined_network(&self) -> Option<NetworkId> {
        if !self.is_client().unwrap_or(false) {
            return None;
        }
        current_network(&self.memberships.load().ok()?)
            .ok()
            .flatten()
    }

    /// The network's first host: the one member this client approved itself.
    pub fn first_host(&self, network: NetworkId) -> Result<blueroute_core::NodeId, CoreError> {
        let registry = self.memberships.load()?;
        let membership = registry.network(&network).ok_or_else(|| {
            CoreError::new(ErrorKind::InvalidState, "this node is not in that network")
        })?;
        Ok(single_approved_host(membership, &self.pins.load()?)?.node)
    }

    /// Wait until a session to `target` (`None`: the first host) is established, at most
    /// `limit`. Fails at once when the target was forgotten after a failed move.
    fn wait_established(
        &self,
        network: NetworkId,
        target: &Option<ClientTarget>,
        limit: Duration,
    ) -> Result<(), CoreError> {
        let deadline = std::time::Instant::now() + limit;
        loop {
            let held = self.target_for(network);
            if &held != target {
                return Err(CoreError::new(
                    ErrorKind::PanFailure,
                    "the move to the hub failed; the client went back to the network's first host",
                ));
            }
            if self.state() == Some(ClientLinkState::Established)
                && !self.parked.load(Ordering::SeqCst)
            {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err(CoreError::new(
                    ErrorKind::PanFailure,
                    "the move to the hub did not finish in time",
                ));
            }
            thread::sleep(MOVE_POLL);
        }
    }

    /// Move this client to `target`'s member hub, or back to the network's first host with
    /// `None` (P9-004 T6d3c3; memory only). The same target again changes nothing. Otherwise
    /// the current run and session stop, the current link is dropped (a client detaches before
    /// it attaches), and a reconnect to the new destination starts. If the link cannot be
    /// dropped, the target is forgotten and the client reconnects where it was.
    pub fn retarget(
        self: &Arc<Self>,
        network: NetworkId,
        target: Option<ClientTarget>,
    ) -> Result<(), CoreError> {
        if !self.is_client()? {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "this node is not a joined client, so it has no hub to move from",
            ));
        }
        if self.leaving.load(Ordering::SeqCst) {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "this client is leaving its network, so it does not move between hubs",
            ));
        }
        {
            let mut slot = self.target.lock().map_err(|_| lock_error())?;
            let wanted = target.map(|target| (network, target));
            if *slot == wanted && !self.parked.load(Ordering::SeqCst) {
                return Ok(());
            }
            *slot = wanted;
        }
        self.parked.store(false, Ordering::SeqCst);
        self.stop_run();
        let _ = self.supervisors.stop(network);
        let released = futures_lite::future::block_on(self.runtime.release_link(network));
        if released.is_err()
            && let Ok(mut slot) = self.target.lock()
        {
            *slot = None;
        }
        self.begin(Phase::Reconnect)?;
        released
    }

    /// The member hub target for `network`, if any. An unreadable slot means none: the client
    /// then reconnects to the network's first host.
    fn target_for(&self, network: NetworkId) -> Option<ClientTarget> {
        self.target.lock().ok().and_then(|slot| {
            slot.as_ref()
                .filter(|(held, _)| *held == network)
                .map(|(_, target)| target.clone())
        })
    }

    /// Forget `target` if it is still the one held; `true` when it was.
    fn forget_target(&self, network: NetworkId, target: &ClientTarget) -> bool {
        let Ok(mut slot) = self.target.lock() else {
            return false;
        };
        if slot.as_ref() == Some(&(network, target.clone())) {
            *slot = None;
            return true;
        }
        false
    }

    /// End the current run without reporting it, and wait for its thread unless this is it.
    fn stop_run(&self) {
        let run = {
            let Ok(mut inner) = self.inner.lock() else {
                return;
            };
            inner.generation += 1;
            if let Some(run) = &inner.run {
                run.stop.store(true, Ordering::SeqCst);
            }
            inner.run.take()
        };
        if let Some(thread) = run.and_then(|mut run| run.thread.take())
            && thread.thread().id() != thread::current().id()
        {
            let _ = thread.join();
        }
    }

    /// After the computer wakes from sleep (P13-005): conditions may have changed (back in range,
    /// adapter powered again), so a reconnect that gave up starts again. A running reconnect or
    /// a supervised session already notices a lost link by itself.
    pub fn resumed(self: &Arc<Self>) -> Result<(), CoreError> {
        let gave_up = matches!(self.state(), Some(ClientLinkState::GaveUp { .. }));
        if gave_up { self.retry() } else { Ok(()) }
    }

    /// Called with every published state change (for health reporting).
    pub fn set_observer(&self, observer: Observer) {
        if let Ok(mut slot) = self.observer.lock() {
            *slot = Some(observer);
        }
    }

    pub fn state(&self) -> Option<ClientLinkState> {
        self.inner.lock().ok().and_then(|inner| inner.state.clone())
    }

    /// Startup: reconnect in the background if durable membership says this node is a client.
    /// `Ok(false)` means it is not (a host, or in no network); nothing was started.
    pub fn start(self: &Arc<Self>) -> Result<bool, CoreError> {
        match self.begin(Phase::Reconnect) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == ErrorKind::InvalidState && !self.is_client()? => {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    /// The user asked to try again. Refused unless this is a joined client. A client already
    /// connected, or already reconnecting, has nothing more to do: that is a success, not a
    /// failure, and no second run starts.
    pub fn retry(self: &Arc<Self>) -> Result<(), CoreError> {
        if self.is_client()? && self.run_active()? {
            return Ok(());
        }
        self.leaving.store(false, Ordering::SeqCst);
        self.begin(Phase::Reconnect)
    }

    fn run_active(&self) -> Result<bool, CoreError> {
        let inner = self.inner.lock().map_err(|_| lock_error())?;
        Ok(inner
            .run
            .as_ref()
            .is_some_and(|run| !run.done.load(Ordering::SeqCst)))
    }

    /// A join for `network` just succeeded with its session supervised: report `Established`
    /// and watch the session so a later link loss is reconnected (P6-010).
    pub fn joined(self: &Arc<Self>, network: NetworkId) -> Result<(), CoreError> {
        self.leaving.store(false, Ordering::SeqCst);
        self.begin(Phase::Watch(network))
    }

    /// Stop the run for a leave. A late result from it is ignored, and `start_supervisor` is
    /// refused from now on, so it cannot bring a session back after the leave tears it down.
    /// Moves are refused until the leave finishes or the user retries. The stopped run still
    /// counts as running until its thread ends: a leave waits for that with [`Self::settled`]
    /// before it removes anything, since a run in the middle of a step finishes the step.
    pub fn cancel(&self) {
        self.leaving.store(true, Ordering::SeqCst);
        if let Ok(mut slot) = self.target.lock() {
            *slot = None;
        }
        self.parked.store(false, Ordering::SeqCst);
        let notify = {
            let Ok(mut inner) = self.inner.lock() else {
                return;
            };
            let had_run = inner.run.is_some() || inner.state.is_some();
            inner.generation += 1;
            if let Some(run) = &inner.run {
                run.stop.store(true, Ordering::SeqCst);
            }
            if had_run {
                inner.state = Some(ClientLinkState::NeedsAttention {
                    reason: "reconnecting was stopped; leave the network or try again".into(),
                });
            }
            had_run
        };
        if notify {
            self.publish_current();
        }
    }

    /// A leave: cancel, then wait up to [`LEAVE_SETTLE_LIMIT`] for the run to finish its step.
    pub async fn stop_for_leave(&self) -> Result<(), CoreError> {
        self.cancel();
        self.settled(LEAVE_SETTLE_LIMIT).await
    }

    /// Wait, without blocking the caller's executor, until a cancelled run's thread has ended,
    /// at most `limit`. An error means it is still in a step: nothing may be torn down yet.
    pub async fn settled(&self, limit: Duration) -> Result<(), CoreError> {
        let deadline = std::time::Instant::now() + limit;
        loop {
            let finished = {
                let mut inner = self.inner.lock().map_err(|_| lock_error())?;
                match &inner.run {
                    Some(run) if !run.done.load(Ordering::SeqCst) => None,
                    _ => Some(inner.run.take()),
                }
            };
            if let Some(run) = finished {
                // The thread has returned (or never started); collect it.
                if let Some(thread) = run.and_then(|mut run| run.thread.take())
                    && thread.thread().id() != thread::current().id()
                {
                    let _ = thread.join();
                }
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "BlueRoute is still stopping a reconnect; try leaving again",
                ));
            }
            async_io::Timer::after(MOVE_POLL).await;
        }
    }

    /// The leave finished: this node is no longer a client, so there is no state to report.
    pub fn cleared(&self) {
        self.leaving.store(false, Ordering::SeqCst);
        if let Ok(mut slot) = self.target.lock() {
            *slot = None;
        }
        self.parked.store(false, Ordering::SeqCst);
        if let Ok(mut inner) = self.inner.lock() {
            inner.generation += 1;
            if let Some(run) = &inner.run {
                run.stop.store(true, Ordering::SeqCst);
            }
            inner.run = None;
            inner.state = None;
        }
        self.publish_current();
    }

    fn is_client(&self) -> Result<bool, CoreError> {
        let registry = self.memberships.load()?;
        let Some(network) = current_network(&registry)? else {
            return Ok(false);
        };
        Ok(registry.network(&network).is_some_and(|membership| {
            membership.state == MembershipState::Member
                && membership.role == Some(MembershipRole::Client)
        }))
    }

    fn publish_current(&self) {
        let state = self.state();
        self.publish(state.as_ref());
    }

    fn publish(&self, state: Option<&ClientLinkState>) {
        let observer = self.observer.lock().ok().and_then(|slot| slot.clone());
        if let Some(observer) = observer {
            observer(state);
        }
    }

    fn set_state(&self, generation: u64, state: ClientLinkState) {
        {
            let Ok(mut inner) = self.inner.lock() else {
                return;
            };
            if inner.generation != generation {
                return;
            }
            inner.state = Some(state.clone());
        }
        self.publish(Some(&state));
    }

    fn is_current(&self, generation: u64) -> bool {
        self.inner
            .lock()
            .is_ok_and(|inner| inner.generation == generation)
    }

    fn begin(self: &Arc<Self>, phase: Phase) -> Result<(), CoreError> {
        if !self.is_client()? {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "this node is not a joined client, so there is nothing to reconnect",
            ));
        }
        let (generation, stop, done) = {
            let mut inner = self.inner.lock().map_err(|_| lock_error())?;
            if inner
                .run
                .as_ref()
                .is_some_and(|run| !run.done.load(Ordering::SeqCst))
            {
                let message = if inner.state == Some(ClientLinkState::Established) {
                    "already connected to the host"
                } else {
                    "BlueRoute is already trying to reconnect"
                };
                return Err(CoreError::new(ErrorKind::InvalidState, message));
            }
            inner.generation += 1;
            let stop = Arc::new(AtomicBool::new(false));
            let done = Arc::new(AtomicBool::new(false));
            inner.run = Some(Run {
                stop: stop.clone(),
                done: done.clone(),
                thread: None,
            });
            inner.state = Some(match phase {
                Phase::Reconnect => ClientLinkState::Connecting { attempt: 1 },
                Phase::Watch(_) => ClientLinkState::Established,
                Phase::Park => ClientLinkState::Waiting {
                    attempt: 0,
                    retry_in_seconds: PARK_LIMIT.as_secs(),
                },
            });
            (inner.generation, stop, done)
        };
        self.publish_current();
        let worker = Arc::clone(self);
        let worker_stop = stop.clone();
        let worker_done = done.clone();
        let spawned = thread::Builder::new()
            .name("blueroute-client-reconnect".to_owned())
            .spawn(move || {
                worker.run(generation, &worker_stop, phase);
                worker_done.store(true, Ordering::SeqCst);
            });
        match spawned {
            Ok(handle) => {
                if let Ok(mut inner) = self.inner.lock()
                    && inner.generation == generation
                    && let Some(run) = &mut inner.run
                {
                    run.thread = Some(handle);
                }
                Ok(())
            }
            Err(error) => {
                done.store(true, Ordering::SeqCst);
                let reason = "BlueRoute could not start reconnecting".to_owned();
                self.set_state(generation, ClientLinkState::NeedsAttention { reason });
                Err(CoreError::with_diagnostic(
                    ErrorKind::Internal,
                    "failed to start the reconnection worker",
                    error.to_string(),
                ))
            }
        }
    }

    fn run(&self, generation: u64, stop: &Arc<AtomicBool>, mut phase: Phase) {
        loop {
            let network = match phase {
                Phase::Reconnect => match self.reconnect(generation, stop) {
                    Reconnected::Established(network) => network,
                    // P13-004: the adapter was off or gone. The state keeps saying so; once a
                    // powered adapter is back, reconnect again without waiting for the user.
                    Reconnected::AwaitAdapter => {
                        if !self.wait_for_adapter(generation, stop) {
                            return;
                        }
                        eprintln!("BlueRoute sees a powered Bluetooth adapter again; reconnecting");
                        continue;
                    }
                    Reconnected::FellBack => continue,
                    Reconnected::Over => return,
                },
                Phase::Watch(network) => network,
                Phase::Park => {
                    if !self.wait_parked(generation, stop) {
                        return;
                    }
                    phase = Phase::Reconnect;
                    continue;
                }
            };
            match self.watch(generation, stop, network) {
                Some(reason) => {
                    eprintln!(
                        "BlueRoute lost the control session to its host ({reason}); reconnecting"
                    );
                    phase = Phase::Reconnect;
                }
                None => return,
            }
        }
    }

    /// Wait while the session for `network` runs. `Some(reason)` when it ended by itself (the
    /// worker is collected first); `None` when this run was cancelled or superseded, or nothing
    /// is supervised for the network any more (a leave stopped it), so there is nothing to do.
    fn watch(&self, generation: u64, stop: &AtomicBool, network: NetworkId) -> Option<String> {
        loop {
            if stop.load(Ordering::SeqCst) || !self.is_current(generation) {
                return None;
            }
            match self.supervisors.state(network) {
                None => return None,
                Some(SupervisedState::Ended(reason)) => {
                    let _ = self.supervisors.stop(network);
                    if stop.load(Ordering::SeqCst) || !self.is_current(generation) {
                        return None;
                    }
                    return Some(reason.unwrap_or_else(|| "the session ended".to_owned()));
                }
                // P7-006: the host closed its network. Reconnecting cannot help; say so and stop.
                // Membership and the owned state stay for the user to leave.
                Some(SupervisedState::HostClosed) => {
                    let _ = self.supervisors.stop(network);
                    if stop.load(Ordering::SeqCst) || !self.is_current(generation) {
                        return None;
                    }
                    eprintln!("BlueRoute's host closed the network; not reconnecting");
                    let reason = blueroute_protocol::HOST_CLOSED_NETWORK_REASON.to_owned();
                    self.set_state(generation, ClientLinkState::NeedsAttention { reason });
                    return None;
                }
                Some(SupervisedState::Establishing | SupervisedState::Running) => {}
            }
            thread::sleep(self.watch_interval);
        }
    }

    /// Wait out a park. `false` when this run was cancelled or superseded first, as a move
    /// to the next hub does.
    fn wait_parked(&self, generation: u64, stop: &AtomicBool) -> bool {
        let limit = Duration::from_millis(self.park_limit_ms.load(Ordering::SeqCst));
        let deadline = std::time::Instant::now() + limit;
        loop {
            if stop.load(Ordering::SeqCst) || !self.is_current(generation) {
                return false;
            }
            let now = std::time::Instant::now();
            if now >= deadline {
                break;
            }
            thread::sleep(WAIT_SLICE.min(deadline - now));
        }
        self.parked.store(false, Ordering::SeqCst);
        !stop.load(Ordering::SeqCst) && self.is_current(generation)
    }

    /// Wait until a powered adapter is available. `false` when this run was cancelled or
    /// superseded first.
    fn wait_for_adapter(&self, generation: u64, stop: &AtomicBool) -> bool {
        loop {
            let mut waited = Duration::ZERO;
            while waited < ADAPTER_POLL {
                if stop.load(Ordering::SeqCst) || !self.is_current(generation) {
                    return false;
                }
                (self.sleeper)(WAIT_SLICE);
                waited += WAIT_SLICE;
            }
            if stop.load(Ordering::SeqCst) || !self.is_current(generation) {
                return false;
            }
            if futures_lite::future::block_on(self.runtime.adapter_ready()).unwrap_or(false) {
                return true;
            }
        }
    }

    /// One bounded reconnect.
    fn reconnect(&self, generation: u64, stop: &Arc<AtomicBool>) -> Reconnected {
        let attention = |reason: String| {
            self.set_state(generation, ClientLinkState::NeedsAttention { reason });
        };
        let destination = match self.prepare() {
            Ok(destination) => destination,
            Err((network, Some(target), error)) => {
                return self.fall_back(network, &target, &error);
            }
            Err((_, None, error)) => {
                attention(error.message().to_owned());
                return Reconnected::Over;
            }
        };
        let Destination {
            network,
            host,
            hint,
            expected,
            target,
        } = destination;
        let segment = target.as_ref().map(|target| target.segment);
        let runtime = CancellableRuntime {
            inner: self.runtime.clone(),
            stop: stop.clone(),
            supervisors: self.supervisors.clone(),
        };
        let sleeper = self.sleeper.clone();
        let end = futures_lite::future::block_on(run_reconnect(
            &runtime,
            network,
            host,
            hint,
            expected,
            segment,
            self.policy,
            stop,
            |delay| {
                sleeper(delay);
                async {}
            },
            &|progress| {
                let state = match progress {
                    ReconnectProgress::Attempting { attempt } => {
                        ClientLinkState::Connecting { attempt: *attempt }
                    }
                    ReconnectProgress::Waiting { attempt, delay, .. } => ClientLinkState::Waiting {
                        attempt: *attempt,
                        retry_in_seconds: delay.as_secs(),
                    },
                };
                self.set_state(generation, state);
            },
        ));
        if let Some(target) = &target {
            match &end {
                ReconnectEnd::Degraded(error) | ReconnectEnd::GaveUp { last: error, .. } => {
                    return self.fall_back(network, target, error);
                }
                ReconnectEnd::Started { .. } | ReconnectEnd::Stopped => {}
            }
        }
        match end {
            ReconnectEnd::Started { .. } => {
                self.set_state(generation, ClientLinkState::Established);
                Reconnected::Established(network)
            }
            ReconnectEnd::Degraded(error) => {
                attention(error.message().to_owned());
                if adapter_missing(error.kind()) {
                    Reconnected::AwaitAdapter
                } else {
                    Reconnected::Over
                }
            }
            ReconnectEnd::GaveUp { attempts, .. } => {
                self.set_state(generation, ClientLinkState::GaveUp { attempts });
                // Retries that ran out while the adapter was off would otherwise never resume.
                if futures_lite::future::block_on(self.runtime.adapter_ready()).unwrap_or(true) {
                    Reconnected::Over
                } else {
                    Reconnected::AwaitAdapter
                }
            }
            // Cancelled: `cancel` already published the state.
            ReconnectEnd::Stopped => Reconnected::Over,
        }
    }

    /// Where to reconnect: the member hub target if one is held, otherwise the network's first
    /// host. A failure while preparing a target's destination carries that target, so the
    /// caller falls back instead of stopping.
    #[allow(clippy::result_large_err)]
    fn prepare(&self) -> Result<Destination, (NetworkId, Option<ClientTarget>, CoreError)> {
        let registry = self
            .memberships
            .load()
            .map_err(|error| (NetworkId::from_bytes([0; 16]), None, error))?;
        let network = current_network(&registry)
            .and_then(|network| {
                network.ok_or_else(|| {
                    CoreError::new(ErrorKind::InvalidState, "this node is not in a network")
                })
            })
            .map_err(|error| (NetworkId::from_bytes([0; 16]), None, error))?;
        let membership = registry.network(&network).ok_or_else(|| {
            (
                network,
                None,
                CoreError::new(
                    ErrorKind::InvalidState,
                    "joined network is missing from membership",
                ),
            )
        })?;
        if let Some(target) = self.target_for(network) {
            return self
                .target_destination(network, &target)
                .map_err(|error| (network, Some(target), error));
        }
        let host = single_approved_host(
            membership,
            &self.pins.load().map_err(|e| (network, None, e))?,
        )
        .map_err(|error| (network, None, error))?;
        // The recorded device path is only a hint; an unreadable record just means no hint.
        let hint = self
            .records
            .load_for(network)
            .ok()
            .flatten()
            .and_then(|record| record.device_hint().cloned());
        let expected = Ipv4StarAddressPlan::for_network(network, self.pool)
            .and_then(|plan| plan.client(self.runtime.local_node()))
            .map_err(|error| (network, None, error))?;
        Ok(Destination {
            network,
            host,
            hint,
            expected,
            target: None,
        })
    }

    /// The destination for a member hub: its radio's device, its pinned or vouched key, and
    /// this client's address in its segment.
    fn target_destination(
        &self,
        network: NetworkId,
        target: &ClientTarget,
    ) -> Result<Destination, CoreError> {
        if target.pin.network() != network || target.pin.node() != target.hub {
            return Err(CoreError::new(
                ErrorKind::AuthenticationFailed,
                "the member hub's key is not pinned for this hub and network",
            ));
        }
        if target.lease
            != blueroute_core::client_address(target.segment, self.runtime.local_node())?
        {
            return Err(CoreError::new(
                ErrorKind::AddressConflict,
                "the target's address is not this client's address in the hub's segment",
            ));
        }
        let device = futures_lite::future::block_on(self.runtime.radio_peer(target.radio))?
            .ok_or_else(|| {
                CoreError::new(
                    ErrorKind::PanFailure,
                    "no device is known for the member hub's radio",
                )
            })?;
        Ok(Destination {
            network,
            host: ClientHost {
                node: target.hub,
                fingerprint: target.pin.fingerprint(),
            },
            hint: Some(device),
            expected: target.lease,
            target: Some(target.clone()),
        })
    }

    /// A reconnect to a member hub failed: forget the target if it is still held, drop the
    /// link and reconnect to the network's first host.
    fn fall_back(
        &self,
        network: NetworkId,
        target: &ClientTarget,
        error: &CoreError,
    ) -> Reconnected {
        eprintln!(
            "{}",
            serde_json::json!({
                "component": "client_link",
                "event": "member_hub_fallback",
                "outcome": "failed",
                "failure_class": format!("{:?}", error.kind()),
            })
        );
        if self.forget_target(network, target) {
            let _ = futures_lite::future::block_on(self.runtime.release_link(network));
        }
        Reconnected::FellBack
    }

    #[cfg(test)]
    fn take_run_thread(&self) -> Option<JoinHandle<()>> {
        self.inner
            .lock()
            .ok()
            .and_then(|mut inner| inner.run.as_mut().and_then(|run| run.thread.take()))
    }

    #[cfg(test)]
    fn wait_for_run(&self) {
        if let Some(handle) = self.take_run_thread() {
            handle.join().unwrap();
        }
    }
}

/// What a member client's moves need besides the reconnector (T6d3c3b).
pub struct MoveInputs {
    pub network: NetworkId,
    pub pool: Ipv4AddressPool,
    /// Each hub's segment, from its own verified record.
    pub hub_segments:
        Box<dyn Fn() -> std::collections::BTreeMap<blueroute_core::NodeId, IpPrefix> + Send>,
    /// The key this node expects of a member: a direct pin or a vouch.
    pub pin_for: Box<
        dyn Fn(blueroute_core::NodeId) -> Result<crate::PinnedControlTlsPeer, CoreError> + Send,
    >,
    /// How long a join may take before the step fails.
    pub limit: Duration,
}

/// [`crate::topology_actuator::ClientMoves`] through the reconnector (T6d3c3b, decision (a)).
/// Leaving parks the client; joining the network's first host clears any target, and joining
/// a member hub sets the target `client_target` computes from the adopted plan. A join returns
/// once the session is up.
pub struct ReconnectorMoves {
    reconnector: Arc<ClientReconnector>,
    inputs: MoveInputs,
}

impl ReconnectorMoves {
    pub fn new(reconnector: Arc<ClientReconnector>, inputs: MoveInputs) -> Self {
        Self {
            reconnector,
            inputs,
        }
    }
}

impl crate::topology_actuator::ClientMoves for ReconnectorMoves {
    fn leave(&mut self, _hub: blueroute_core::NodeId) -> Result<(), CoreError> {
        self.reconnector.park(self.inputs.network)
    }

    fn join(
        &mut self,
        hub: blueroute_core::NodeId,
        plan: &blueroute_core::NapSelection,
        radios: &std::collections::BTreeMap<blueroute_core::NodeId, [u8; 6]>,
    ) -> Result<(), CoreError> {
        let network = self.inputs.network;
        let target = if hub == self.reconnector.first_host(network)? {
            None
        } else {
            let hub_segments = (self.inputs.hub_segments)();
            let pin_for = &self.inputs.pin_for;
            let target = crate::client_target(
                &crate::TargetInputs {
                    network,
                    pool: self.inputs.pool,
                    node: self.reconnector.runtime.local_node(),
                    adopted: plan,
                    hub_segments: &hub_segments,
                    radios,
                },
                pin_for,
            )?
            .filter(|target| target.hub == hub)
            .ok_or_else(|| {
                CoreError::new(
                    ErrorKind::InvalidState,
                    "the adopted plan does not attach this node to that hub",
                )
            })?;
            Some(target)
        };
        self.reconnector.retarget(network, target.clone())?;
        self.reconnector
            .wait_established(network, &target, self.inputs.limit)
    }
}

/// Wraps the real runtime so a cancelled run can never start a session after a leave.
struct CancellableRuntime {
    inner: Arc<dyn ClientRuntime>,
    stop: Arc<AtomicBool>,
    supervisors: Arc<ControlSupervisors>,
}

impl ClientRuntime for CancellableRuntime {
    fn local_node(&self) -> blueroute_core::NodeId {
        self.inner.local_node()
    }

    fn observe(
        &self,
        network: NetworkId,
        hint: Option<PeerHandle>,
    ) -> BackendFuture<'_, ObservedClient> {
        self.inner.observe(network, hint)
    }

    fn lease_segment_free(
        &self,
        network: NetworkId,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, bool> {
        self.inner.lease_segment_free(network, segment)
    }

    fn reestablish_panu(
        &self,
        network: NetworkId,
        hint: Option<PeerHandle>,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinPanLink> {
        // A cancelled run makes no new link: a leave is about to remove it.
        if self.stop.load(Ordering::SeqCst) {
            return Box::pin(async { Err(reconnect_cancelled()) });
        }
        self.inner.reestablish_panu(network, hint, segment)
    }

    fn apply_lease(
        &self,
        network: NetworkId,
        link: &JoinPanLink,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinIpLease> {
        if self.stop.load(Ordering::SeqCst) {
            return Box::pin(async { Err(reconnect_cancelled()) });
        }
        self.inner.apply_lease(network, link, segment)
    }

    fn apply_lease_for(
        &self,
        network: NetworkId,
        host: ClientHost,
        link: &JoinPanLink,
        segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinIpLease> {
        if self.stop.load(Ordering::SeqCst) {
            return Box::pin(async { Err(reconnect_cancelled()) });
        }
        self.inner.apply_lease_for(network, host, link, segment)
    }

    fn adopt_lease(
        &self,
        network: NetworkId,
        link: &JoinPanLink,
        address: blueroute_linux::InterfaceAddress,
    ) -> JoinIpLease {
        self.inner.adopt_lease(network, link, address)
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
            let cancelled = || {
                CoreError::new(
                    ErrorKind::InvalidState,
                    "reconnecting was cancelled before the session started",
                )
            };
            if self.stop.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            self.inner
                .start_supervisor(network, host, link, lease, segment)
                .await?;
            // A leave may have cancelled while the session was starting: take it down again.
            if self.stop.load(Ordering::SeqCst) {
                let _ = self.supervisors.stop(network);
                return Err(cancelled());
            }
            Ok(())
        })
    }

    fn radio_peer(&self, radio: [u8; 6]) -> BackendFuture<'_, Option<PeerHandle>> {
        self.inner.radio_peer(radio)
    }

    fn release_link(&self, network: NetworkId) -> BackendFuture<'_, ()> {
        self.inner.release_link(network)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::path::PathBuf;
    use std::sync::atomic::AtomicUsize;

    use blueroute_core::{DisplayName, IpPrefix, MembershipRegistry, NetworkMembership, NodeId};
    use blueroute_linux::{InterfaceAddress, NetworkInterfaceHandle, PanAttachment, PanRole};
    use blueroute_protocol::peer_pin::{PeerKeyPins, SpkiSha256};

    use super::*;

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn net() -> NetworkId {
        NetworkId::from_bytes([0x81; 16])
    }

    fn host_node() -> NodeId {
        NodeId::from_bytes([0x82; 16])
    }

    fn peer() -> PeerHandle {
        PeerHandle::new("/org/bluez/hci0/dev_AA_00_00_00_00_01").unwrap()
    }

    fn hub_node() -> NodeId {
        NodeId::from_bytes([0x90; 16])
    }

    fn hub_device() -> PeerHandle {
        PeerHandle::new("/org/bluez/hci0/dev_02_00_00_00_00_09").unwrap()
    }

    fn hub_segment() -> IpPrefix {
        IpPrefix::new("10.201.91.0".parse().unwrap(), 24).unwrap()
    }

    /// A member hub this client's plan attaches it to (T6d3c3).
    fn hub_target() -> ClientTarget {
        let key = SpkiSha256::from_verified_certificate_digest([0x91; 32]).unwrap();
        let local = NodeId::from_bytes([0x71; 16]);
        ClientTarget {
            hub: hub_node(),
            radio: [2, 0, 0, 0, 0, 9],
            pin: crate::PinnedControlTlsPeer::new(net(), hub_node(), key).unwrap(),
            segment: hub_segment(),
            lease: blueroute_core::client_address(hub_segment(), local).unwrap(),
            endpoint: "10.201.91.1:7468".parse().unwrap(),
        }
    }

    /// Each `observe` pops the next scripted result; a link that is up with its owned lease
    /// present leads straight to the supervisor, so the script alone drives the outcome.
    /// With `live` set, `start_supervisor` registers a real supervised worker that runs until it
    /// is stopped or `lose` is raised, which ends it by itself like a lost PANU link.
    struct Scripted {
        script: Mutex<VecDeque<Result<(), CoreError>>>,
        supervisor_starts: AtomicUsize,
        pool: Ipv4AddressPool,
        live: Option<Arc<ControlSupervisors>>,
        lose: Arc<AtomicBool>,
        /// What `adapter_ready` reports, and how often it was asked.
        adapter: Arc<AtomicBool>,
        adapter_checks: AtomicUsize,
        /// The device `radio_peer` finds for a member hub's radio (T6d3c3), if any.
        radio: Mutex<Option<PeerHandle>>,
        /// Each started session's host and segment, and how often a link was dropped.
        starts: Mutex<Vec<(NodeId, Option<IpPrefix>)>>,
        releases: AtomicUsize,
        /// While raised, `observe` waits inside its step; `held` counts the steps that waited.
        hold: Arc<AtomicBool>,
        held: AtomicUsize,
    }

    impl Scripted {
        fn new(
            script: Vec<Result<(), CoreError>>,
            live: Option<Arc<ControlSupervisors>>,
        ) -> Arc<Self> {
            Arc::new(Self {
                script: Mutex::new(script.into()),
                supervisor_starts: AtomicUsize::new(0),
                pool: Ipv4AddressPool::default(),
                live,
                lose: Arc::new(AtomicBool::new(false)),
                adapter: Arc::new(AtomicBool::new(true)),
                adapter_checks: AtomicUsize::new(0),
                radio: Mutex::new(None),
                starts: Mutex::new(Vec::new()),
                releases: AtomicUsize::new(0),
                hold: Arc::new(AtomicBool::new(false)),
                held: AtomicUsize::new(0),
            })
        }
    }

    fn supervise_until_lost(supervisors: &ControlSupervisors, lose: Arc<AtomicBool>) {
        futures_lite::future::block_on(supervisors.start(net(), move |stop, established| {
            established.report(Ok(()));
            while !stop.load(Ordering::Acquire) {
                if lose.swap(false, Ordering::SeqCst) {
                    return Err(CoreError::new(ErrorKind::PanFailure, "PANU link lost"));
                }
                thread::sleep(Duration::from_millis(2));
            }
            Ok(())
        }))
        .unwrap();
    }

    fn until(mut condition: impl FnMut() -> bool) {
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !condition() {
            assert!(
                std::time::Instant::now() < deadline,
                "condition not reached in time"
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    impl ClientRuntime for Scripted {
        fn local_node(&self) -> blueroute_core::NodeId {
            blueroute_core::NodeId::from_bytes([0x71; 16])
        }

        fn adapter_ready(&self) -> BackendFuture<'_, bool> {
            Box::pin(async move {
                self.adapter_checks.fetch_add(1, Ordering::SeqCst);
                Ok(self.adapter.load(Ordering::SeqCst))
            })
        }

        fn observe(
            &self,
            network: NetworkId,
            hint: Option<PeerHandle>,
        ) -> BackendFuture<'_, ObservedClient> {
            Box::pin(async move {
                if self.hold.load(Ordering::SeqCst) {
                    self.held.fetch_add(1, Ordering::SeqCst);
                    while self.hold.load(Ordering::SeqCst) {
                        thread::sleep(Duration::from_millis(2));
                    }
                }
                let next = self.script.lock().unwrap().pop_front().unwrap_or(Ok(()));
                // The member hub's radio is linked on its own interface, with this client's
                // address in the hub's segment; anything else is the first host's star.
                let (interface, device, prefix) = if hint.as_ref() == Some(&hub_device()) {
                    let lease = blueroute_core::client_address(hub_segment(), self.local_node());
                    ("bnep1", hub_device(), lease.unwrap())
                } else {
                    let plan = Ipv4StarAddressPlan::for_network(network, self.pool).unwrap();
                    ("bnep0", peer(), plan.client(self.local_node()).unwrap())
                };
                next.map(|()| ObservedClient {
                    panu: Some(PanAttachment {
                        role: PanRole::Panu,
                        interface: NetworkInterfaceHandle::new(interface).unwrap(),
                        peer: Some(device),
                    }),
                    owned_addresses: vec![InterfaceAddress {
                        interface: NetworkInterfaceHandle::new(interface).unwrap(),
                        prefix,
                        owner: network,
                    }],
                    owned_profile: true,
                })
            })
        }

        fn radio_peer(&self, _radio: [u8; 6]) -> BackendFuture<'_, Option<PeerHandle>> {
            Box::pin(async move { Ok(self.radio.lock().unwrap().clone()) })
        }

        fn release_link(&self, _network: NetworkId) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                self.releases.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        }

        fn lease_segment_free(
            &self,
            _network: NetworkId,
            _segment: Option<blueroute_core::IpPrefix>,
        ) -> BackendFuture<'_, bool> {
            Box::pin(async { Ok(true) })
        }

        fn reestablish_panu(
            &self,
            _network: NetworkId,
            _hint: Option<PeerHandle>,
            _segment: Option<blueroute_core::IpPrefix>,
        ) -> BackendFuture<'_, JoinPanLink> {
            Box::pin(async { Err(CoreError::new(ErrorKind::Internal, "not expected")) })
        }

        fn apply_lease(
            &self,
            _network: NetworkId,
            _link: &JoinPanLink,
            _segment: Option<blueroute_core::IpPrefix>,
        ) -> BackendFuture<'_, JoinIpLease> {
            Box::pin(async { Err(CoreError::new(ErrorKind::Internal, "not expected")) })
        }

        fn start_supervisor(
            &self,
            _network: NetworkId,
            host: ClientHost,
            _link: JoinPanLink,
            _lease: JoinIpLease,
            segment: Option<blueroute_core::IpPrefix>,
        ) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                self.starts.lock().unwrap().push((host.node, segment));
                self.supervisor_starts.fetch_add(1, Ordering::SeqCst);
                if let Some(supervisors) = &self.live {
                    supervise_until_lost(supervisors, self.lose.clone());
                }
                Ok(())
            })
        }
    }

    struct Fixture {
        root: PathBuf,
        reconnector: Arc<ClientReconnector>,
        runtime: Arc<Scripted>,
        supervisors: Arc<ControlSupervisors>,
        seen: Arc<Mutex<Vec<Option<ClientLinkState>>>>,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn fixture(
        role: Option<MembershipRole>,
        pinned: bool,
        script: Vec<Result<(), CoreError>>,
        max_attempts: u32,
    ) -> Fixture {
        fixture_with(role, pinned, script, max_attempts, false)
    }

    /// A joined client whose supervised sessions are real workers that a test can end.
    fn live_fixture(script: Vec<Result<(), CoreError>>, max_attempts: u32) -> Fixture {
        fixture_with(
            Some(MembershipRole::Client),
            true,
            script,
            max_attempts,
            true,
        )
    }

    fn fixture_with(
        role: Option<MembershipRole>,
        pinned: bool,
        script: Vec<Result<(), CoreError>>,
        max_attempts: u32,
        live: bool,
    ) -> Fixture {
        let root = std::env::temp_dir().join(format!(
            "blueroute-client-link-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).unwrap();
        let memberships = NetworkMembershipStore::new(root.join("memberships"));
        let mut membership = NetworkMembership::new(net(), DisplayName::new("Joined").unwrap());
        membership.state = MembershipState::Member;
        membership.role = role;
        membership.trust_peer(host_node());
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        memberships.save(&registry).unwrap();

        let pin_store = PeerPinStore::new(root.join("pins"));
        if pinned {
            let mut pins = PeerKeyPins::new();
            let key = SpkiSha256::from_verified_certificate_digest([0x83; 32]).unwrap();
            pins.enroll_verified(net(), host_node(), key).unwrap();
            pin_store.save(&pins).unwrap();
        }
        let supervisors = Arc::new(ControlSupervisors::new());
        let runtime = Scripted::new(script, live.then(|| supervisors.clone()));
        let reconnector = ClientReconnector::with_sleeper(
            memberships,
            pin_store,
            Arc::new(ClientRecordStore::new(root.join("client"))),
            runtime.clone(),
            supervisors.clone(),
            Ipv4AddressPool::default(),
            ReconnectPolicy {
                max_attempts,
                initial_delay: Duration::from_secs(1),
                max_delay: Duration::from_secs(1),
            },
            Arc::new(|_| {}),
            Duration::from_millis(2),
        );
        let seen = Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        reconnector.set_observer(Arc::new(move |state| {
            sink.lock().unwrap().push(state.cloned());
        }));
        Fixture {
            root,
            reconnector,
            runtime,
            supervisors,
            seen,
        }
    }

    fn transient() -> Result<(), CoreError> {
        Err(CoreError::new(ErrorKind::PanFailure, "host not in range"))
    }

    #[test]
    fn health_follows_the_published_state() {
        let health = |state: Option<ClientLinkState>| health_for_client_link(state.as_ref());
        assert_eq!(health(None), HealthLevel::Healthy);
        assert_eq!(
            health(Some(ClientLinkState::Established)),
            HealthLevel::Healthy
        );
        assert_eq!(
            health(Some(ClientLinkState::Connecting { attempt: 1 })),
            HealthLevel::Reconnecting
        );
        assert_eq!(
            health(Some(ClientLinkState::Waiting {
                attempt: 1,
                retry_in_seconds: 2
            })),
            HealthLevel::Reconnecting
        );
        assert_eq!(
            health(Some(ClientLinkState::GaveUp { attempts: 3 })),
            HealthLevel::Degraded
        );
        assert_eq!(
            health(Some(ClientLinkState::NeedsAttention { reason: "x".into() })),
            HealthLevel::Degraded
        );
    }

    #[test]
    fn a_host_or_a_node_with_no_role_is_never_reconnected_as_a_client() {
        for role in [Some(MembershipRole::Host), None] {
            let fx = fixture(role, true, vec![], 3);
            assert!(!fx.reconnector.start().unwrap());
            assert_eq!(fx.reconnector.state(), None);
            assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
            assert_eq!(
                fx.reconnector.retry().unwrap_err().kind(),
                ErrorKind::InvalidState
            );
        }
    }

    #[test]
    fn a_persisted_client_reconnects_in_the_background_and_reports_established() {
        let fx = fixture(
            Some(MembershipRole::Client),
            true,
            vec![transient(), Ok(())],
            5,
        );
        assert!(fx.reconnector.start().unwrap());
        fx.reconnector.wait_for_run();
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 1);
        let seen = fx.seen.lock().unwrap();
        assert_eq!(
            seen.first(),
            Some(&Some(ClientLinkState::Connecting { attempt: 1 }))
        );
        assert!(seen.contains(&Some(ClientLinkState::Waiting {
            attempt: 1,
            retry_in_seconds: 1
        })));
        assert_eq!(seen.last(), Some(&Some(ClientLinkState::Established)));
    }

    #[test]
    fn it_gives_up_after_the_budget_and_the_user_can_retry() {
        let fx = fixture(
            Some(MembershipRole::Client),
            true,
            vec![transient(), transient(), Ok(())],
            2,
        );
        fx.reconnector.start().unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(
            fx.reconnector.state(),
            Some(ClientLinkState::GaveUp { attempts: 2 })
        );
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
        // The user asks again; the script now succeeds.
        fx.reconnector.retry().unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
    }

    #[test]
    fn a_second_retry_while_one_is_running_succeeds_and_starts_nothing() {
        let fx = fixture(Some(MembershipRole::Client), true, vec![Ok(())], 3);
        // Hold the run "active" by never letting the first one finish before the second call.
        {
            let mut inner = fx.reconnector.inner.lock().unwrap();
            inner.run = Some(Run {
                stop: Arc::new(AtomicBool::new(false)),
                done: Arc::new(AtomicBool::new(false)),
                thread: None,
            });
        }
        let generation = fx.reconnector.inner.lock().unwrap().generation;
        fx.reconnector.retry().unwrap();
        // The running attempt is left alone: no new generation, no second worker.
        let inner = fx.reconnector.inner.lock().unwrap();
        assert_eq!(inner.generation, generation);
        assert!(inner.run.as_ref().is_some_and(|run| run.thread.is_none()));
    }

    #[test]
    fn something_that_needs_a_person_is_reported_in_plain_words_and_not_retried() {
        let fx = fixture(
            Some(MembershipRole::Client),
            true,
            vec![Err(CoreError::with_diagnostic(
                ErrorKind::AuthenticationFailed,
                "the host key did not match",
                "raw: spki mismatch deadbeef",
            ))],
            5,
        );
        fx.reconnector.start().unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(
            fx.reconnector.state(),
            Some(ClientLinkState::NeedsAttention {
                reason: "the host key did not match".into()
            })
        );
    }

    #[test]
    fn a_client_with_no_approved_host_key_needs_attention_and_does_not_dial() {
        let fx = fixture(Some(MembershipRole::Client), false, vec![Ok(())], 3);
        fx.reconnector.start().unwrap();
        fx.reconnector.wait_for_run();
        assert!(matches!(
            fx.reconnector.state(),
            Some(ClientLinkState::NeedsAttention { .. })
        ));
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn cancel_ignores_a_late_result_and_cleared_reports_nothing() {
        let fx = fixture(Some(MembershipRole::Client), true, vec![Ok(())], 3);
        fx.reconnector.start().unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
        fx.reconnector.cancel();
        assert!(matches!(
            fx.reconnector.state(),
            Some(ClientLinkState::NeedsAttention { .. })
        ));
        fx.reconnector.cleared();
        assert_eq!(fx.reconnector.state(), None);
        assert_eq!(fx.seen.lock().unwrap().last(), Some(&None));
    }

    #[test]
    fn a_cancelled_run_is_refused_when_it_tries_to_start_a_session() {
        let fx = fixture(Some(MembershipRole::Client), true, vec![], 3);
        let stop = Arc::new(AtomicBool::new(true));
        let guarded = CancellableRuntime {
            inner: fx.runtime.clone(),
            stop,
            supervisors: Arc::new(ControlSupervisors::new()),
        };
        let link = JoinPanLink::new(
            peer(),
            PanAttachment {
                role: PanRole::Panu,
                interface: NetworkInterfaceHandle::new("bnep0").unwrap(),
                peer: Some(peer()),
            },
        )
        .unwrap();
        let lease = JoinIpLease::new(InterfaceAddress {
            interface: NetworkInterfaceHandle::new("bnep0").unwrap(),
            prefix: IpPrefix::new("192.168.77.2".parse().unwrap(), 24).unwrap(),
            owner: net(),
        });
        let host = ClientHost {
            node: host_node(),
            fingerprint: SpkiSha256::from_verified_certificate_digest([0x83; 32]).unwrap(),
        };
        let error = futures_lite::future::block_on(guarded.start_supervisor(
            net(),
            host,
            link,
            lease,
            None,
        ))
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn published_health_is_the_worse_of_the_capability_monitor_and_the_reconnection() {
        use crate::DaemonService;
        let fx = fixture(
            Some(MembershipRole::Client),
            true,
            vec![transient(), transient(), Ok(())],
            2,
        );
        let service = DaemonService::new(
            NodeId::from_bytes([0x84; 16]),
            HealthLevel::Healthy,
            blueroute_core::NodeCapabilities::default(),
        )
        .with_client_reconnector(fx.reconnector.clone());
        let health = || service.status_snapshot().unwrap().health;
        assert_eq!(health(), HealthLevel::Healthy);

        // Gave up: Degraded, and a Healthy reading from the capability monitor cannot hide it.
        fx.reconnector.start().unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(health(), HealthLevel::Degraded);
        service.update_runtime_health(HealthLevel::Healthy).unwrap();
        assert_eq!(health(), HealthLevel::Degraded);

        // Established: the capability reading shows through again, including when it is worse.
        fx.reconnector.retry().unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(health(), HealthLevel::Healthy);
        service.update_runtime_health(HealthLevel::Error).unwrap();
        assert_eq!(health(), HealthLevel::Error);

        // A leave clears the client's contribution.
        fx.reconnector.cleared();
        service.update_runtime_health(HealthLevel::Healthy).unwrap();
        assert_eq!(health(), HealthLevel::Healthy);
    }

    #[test]
    fn every_link_phase_is_announced_even_when_health_does_not_change() {
        use crate::DaemonService;
        // Connecting 1 → Waiting 1 → Connecting 2 → Gave up: health only moves Healthy →
        // Reconnecting → Degraded, yet observers must reread at each phase (CR-F1-05).
        let fx = fixture(
            Some(MembershipRole::Client),
            true,
            vec![transient(), transient()],
            2,
        );
        let service = DaemonService::new(
            NodeId::from_bytes([0x85; 16]),
            HealthLevel::Healthy,
            blueroute_core::NodeCapabilities::default(),
        )
        .with_client_reconnector(fx.reconnector.clone());
        let publisher = service.state_publisher();
        let before = service.observable_state().unwrap();
        fx.reconnector.start().unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(
            fx.reconnector.state(),
            Some(ClientLinkState::GaveUp { attempts: 2 })
        );
        assert!(
            publisher.marks() >= 4,
            "only {} marks for four phases",
            publisher.marks()
        );
        let after = service.observable_state().unwrap();
        assert_ne!(before, after);
        assert!(after.contains("gave_up"), "{after}");
    }

    fn established_after(fx: &Fixture, supervisor_starts: usize) {
        until(|| {
            fx.runtime.supervisor_starts.load(Ordering::SeqCst) == supervisor_starts
                && fx.reconnector.state() == Some(ClientLinkState::Established)
                && fx.supervisors.state(net()) == Some(SupervisedState::Running)
        });
    }

    fn adapter_off() -> Result<(), CoreError> {
        Err(CoreError::new(
            ErrorKind::AdapterDisabled,
            "no powered Bluetooth adapter is available to find the network host",
        ))
    }

    #[test]
    fn a_reconnect_stopped_by_a_powered_off_adapter_resumes_when_it_is_back() {
        // P13-004, seen on the rig: the adapter is off, so the attempt ends needing attention.
        let fx = live_fixture(vec![adapter_off(), Ok(())], 5);
        fx.runtime.adapter.store(false, Ordering::SeqCst);
        fx.reconnector.start().unwrap();
        until(|| {
            matches!(
                fx.reconnector.state(),
                Some(ClientLinkState::NeedsAttention { .. })
            ) && fx.runtime.adapter_checks.load(Ordering::SeqCst) >= 2
        });
        // Still waiting: nothing was started and the user is told why.
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
        let Some(ClientLinkState::NeedsAttention { reason }) = fx.reconnector.state() else {
            panic!("needs attention while the adapter is off");
        };
        assert!(reason.contains("powered Bluetooth adapter"), "{reason}");
        // A retry while it waits is a no-op, not a second run.
        fx.reconnector.retry().unwrap();
        // The adapter is powered again: it reconnects by itself.
        fx.runtime.adapter.store(true, Ordering::SeqCst);
        established_after(&fx, 1);
        let thread = fx.reconnector.take_run_thread().unwrap();
        fx.reconnector.cleared();
        thread.join().unwrap();
        fx.supervisors.stop(net()).unwrap();
    }

    #[test]
    fn waking_from_sleep_restarts_a_reconnect_that_gave_up_and_nothing_else() {
        let fx = live_fixture(vec![transient(), transient(), Ok(())], 2);
        fx.reconnector.start().unwrap();
        until(|| matches!(fx.reconnector.state(), Some(ClientLinkState::GaveUp { .. })));
        fx.reconnector.take_run_thread().unwrap().join().unwrap();
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
        // P13-005: the computer woke up; conditions may have changed, so it tries again.
        fx.reconnector.resumed().unwrap();
        established_after(&fx, 1);
        // Waking while connected starts nothing new.
        fx.reconnector.resumed().unwrap();
        thread::sleep(Duration::from_millis(20));
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 1);
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
        let thread = fx.reconnector.take_run_thread().unwrap();
        fx.reconnector.cleared();
        thread.join().unwrap();
        fx.supervisors.stop(net()).unwrap();
    }

    /// Rig, 2026-12-15: a leave during a reconnect deleted the client's profile, and the run,
    /// already inside a step, made the link again 0.2 s later. A leave now waits for the
    /// cancelled run to finish its step before anything is removed, and the run makes no
    /// session after it.
    #[test]
    fn a_leave_waits_for_a_reconnect_in_the_middle_of_a_step() {
        let fx = live_fixture(vec![Ok(()), Ok(())], 5);
        fx.reconnector.start().unwrap();
        established_after(&fx, 1);
        // The session is lost and the reconnect stops inside a step.
        fx.runtime.hold.store(true, Ordering::SeqCst);
        fx.runtime.lose.store(true, Ordering::SeqCst);
        until(|| fx.runtime.held.load(Ordering::SeqCst) == 1);

        fx.reconnector.cancel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let reconnector = fx.reconnector.clone();
        let leave = thread::spawn(move || {
            let settled =
                futures_lite::future::block_on(reconnector.settled(Duration::from_secs(5)));
            done_tx.send(settled).unwrap();
        });
        // Still in its step: the leave may not tear anything down yet.
        assert!(
            done_rx.recv_timeout(Duration::from_millis(200)).is_err(),
            "the leave went ahead while the reconnect was still in a step"
        );
        fx.runtime.hold.store(false, Ordering::SeqCst);
        let settled = done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        leave.join().unwrap();
        assert_eq!(settled, Ok(()));
        // The run has ended and started no session after the cancel.
        assert!(!fx.reconnector.run_active().unwrap());
        thread::sleep(Duration::from_millis(50));
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 1);
        fx.reconnector.cleared();
        let _ = fx.supervisors.stop(net());
    }

    /// A run that does not finish its step in time refuses the leave; once it has, the leave
    /// can go ahead. Until then, and until the user retries, no move starts a run.
    #[test]
    fn a_reconnect_that_does_not_stop_in_time_refuses_the_leave_and_any_move() {
        let fx = live_fixture(vec![Ok(()), Ok(())], 5);
        fx.reconnector.start().unwrap();
        established_after(&fx, 1);
        fx.runtime.hold.store(true, Ordering::SeqCst);
        fx.runtime.lose.store(true, Ordering::SeqCst);
        until(|| fx.runtime.held.load(Ordering::SeqCst) == 1);

        fx.reconnector.cancel();
        let refused =
            futures_lite::future::block_on(fx.reconnector.settled(Duration::from_millis(50)));
        assert!(refused.is_err());
        // A move during the leave is refused at once: it neither waits for the run in its
        // step nor starts another.
        let (moved_tx, moved_rx) = std::sync::mpsc::channel();
        let reconnector = fx.reconnector.clone();
        thread::spawn(move || {
            let _ = moved_tx.send(reconnector.retarget(net(), Some(hub_target())).is_err());
        });
        assert_eq!(
            moved_rx.recv_timeout(Duration::from_secs(1)),
            Ok(true),
            "a move during the leave was not refused at once"
        );
        assert_eq!(fx.reconnector.target_for(net()), None);

        fx.runtime.hold.store(false, Ordering::SeqCst);
        let settled =
            futures_lite::future::block_on(fx.reconnector.settled(Duration::from_secs(5)));
        assert_eq!(settled, Ok(()));
        // Moves stay refused until the user retries.
        assert!(fx.reconnector.retarget(net(), Some(hub_target())).is_err());
        fx.reconnector.retry().unwrap();
        established_after(&fx, 2);
        let thread = fx.reconnector.take_run_thread().unwrap();
        fx.reconnector.cancel();
        thread.join().unwrap();
        let _ = fx.supervisors.stop(net());
    }

    #[test]
    fn waiting_for_the_adapter_ends_when_the_client_leaves() {
        let fx = live_fixture(vec![adapter_off()], 5);
        fx.runtime.adapter.store(false, Ordering::SeqCst);
        fx.reconnector.start().unwrap();
        until(|| fx.runtime.adapter_checks.load(Ordering::SeqCst) >= 1);
        let thread = fx.reconnector.take_run_thread().unwrap();
        fx.reconnector.cancel();
        thread.join().unwrap();
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_lost_session_is_reconnected_and_health_returns_when_the_host_is_back() {
        // Established, then the link is lost; the first reconnect attempt fails, the next works.
        let fx = live_fixture(vec![Ok(()), transient(), Ok(())], 5);
        fx.reconnector.start().unwrap();
        established_after(&fx, 1);
        let established_at = fx.seen.lock().unwrap().len();

        fx.runtime.lose.store(true, Ordering::SeqCst);
        established_after(&fx, 2);
        let seen = fx.seen.lock().unwrap()[established_at..].to_vec();
        assert_eq!(
            seen.first(),
            Some(&Some(ClientLinkState::Connecting { attempt: 1 }))
        );
        assert!(seen.contains(&Some(ClientLinkState::Waiting {
            attempt: 1,
            retry_in_seconds: 1
        })));
        assert_eq!(seen.last(), Some(&Some(ClientLinkState::Established)));

        // A leave: the watcher ends and nothing is reconnected afterwards.
        let thread = fx.reconnector.take_run_thread().unwrap();
        fx.reconnector.cancel();
        thread.join().unwrap();
        fx.supervisors.stop(net()).unwrap();
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_loss_that_keeps_failing_gives_up_and_waits_for_the_user() {
        let fx = live_fixture(vec![Ok(()), transient(), transient(), Ok(())], 2);
        fx.reconnector.start().unwrap();
        established_after(&fx, 1);
        fx.runtime.lose.store(true, Ordering::SeqCst);
        // The run ends after its budget; the lost worker was collected, not left registered.
        fx.reconnector.wait_for_run();
        assert_eq!(
            fx.reconnector.state(),
            Some(ClientLinkState::GaveUp { attempts: 2 })
        );
        assert_eq!(fx.supervisors.state(net()), None);
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 1);
        // The user retries once the host is back.
        fx.reconnector.retry().unwrap();
        established_after(&fx, 2);
        let thread = fx.reconnector.take_run_thread().unwrap();
        fx.reconnector.cleared();
        thread.join().unwrap();
        fx.supervisors.stop(net()).unwrap();
    }

    #[test]
    fn a_fresh_join_is_watched_without_dialing_again() {
        let fx = live_fixture(vec![Ok(())], 3);
        // The join supervised its session itself.
        supervise_until_lost(&fx.supervisors, fx.runtime.lose.clone());
        fx.reconnector.joined(net()).unwrap();
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
        // Retrying a working link succeeds and changes nothing: no second session.
        fx.reconnector.retry().unwrap();
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);

        fx.runtime.lose.store(true, Ordering::SeqCst);
        established_after(&fx, 1);
        let thread = fx.reconnector.take_run_thread().unwrap();
        fx.reconnector.cleared();
        thread.join().unwrap();
        fx.supervisors.stop(net()).unwrap();
    }

    #[test]
    fn a_host_that_closed_the_network_is_not_reconnected() {
        let fx = live_fixture(vec![Ok(())], 3);
        let close = Arc::new(AtomicBool::new(false));
        let closing = close.clone();
        futures_lite::future::block_on(fx.supervisors.start(net(), move |stop, established| {
            established.report(Ok(()));
            while !stop.load(Ordering::Acquire) {
                if closing.load(Ordering::SeqCst) {
                    return Err(crate::control_supervisor::host_closed_network());
                }
                thread::sleep(Duration::from_millis(2));
            }
            Ok(())
        }))
        .unwrap();
        fx.reconnector.joined(net()).unwrap();
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));

        close.store(true, Ordering::SeqCst);
        until(|| {
            matches!(
                fx.reconnector.state(),
                Some(ClientLinkState::NeedsAttention { .. })
            )
        });
        assert_eq!(
            fx.reconnector.state(),
            Some(ClientLinkState::NeedsAttention {
                reason: blueroute_protocol::HOST_CLOSED_NETWORK_REASON.to_owned()
            })
        );
        // The watch ended without dialing again.
        fx.reconnector.take_run_thread().unwrap().join().unwrap();
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 0);
        assert_eq!(fx.supervisors.state(net()), None);
    }

    #[test]
    fn a_session_stopped_by_a_leave_is_not_treated_as_a_loss() {
        let fx = live_fixture(vec![Ok(())], 3);
        fx.reconnector.start().unwrap();
        established_after(&fx, 1);
        // The leave's teardown stops the supervisor; the watcher sees nothing supervised and ends.
        fx.supervisors.stop(net()).unwrap();
        fx.reconnector.wait_for_run();
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 1);
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
    }

    fn last_start(fx: &Fixture) -> Option<(NodeId, Option<IpPrefix>)> {
        fx.runtime.starts.lock().unwrap().last().copied()
    }

    /// T6d3c3: a target moves the client. The link is dropped first, then it dials the hub's
    /// radio from its address in the hub's segment, expecting the hub's key. The same target
    /// again changes nothing, and `None` brings it back to the network's first host.
    #[test]
    fn a_member_hub_target_moves_the_client_and_none_brings_it_back() {
        let fx = live_fixture(Vec::new(), 3);
        *fx.runtime.radio.lock().unwrap() = Some(hub_device());
        assert!(fx.reconnector.start().unwrap());
        until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 1);
        assert_eq!(last_start(&fx), Some((host_node(), None)));

        fx.reconnector.retarget(net(), Some(hub_target())).unwrap();
        until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 2);
        assert_eq!(last_start(&fx), Some((hub_node(), Some(hub_segment()))));
        assert_eq!(fx.runtime.releases.load(Ordering::SeqCst), 1);
        until(|| fx.reconnector.state() == Some(ClientLinkState::Established));

        fx.reconnector.retarget(net(), Some(hub_target())).unwrap();
        assert_eq!(fx.runtime.releases.load(Ordering::SeqCst), 1);
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 2);

        fx.reconnector.retarget(net(), None).unwrap();
        until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 3);
        assert_eq!(last_start(&fx), Some((host_node(), None)));
        assert_eq!(fx.runtime.releases.load(Ordering::SeqCst), 2);
        fx.reconnector.cleared();
    }

    /// T6d3c3: a move that cannot reach the hub forgets the target and goes back to the
    /// network's first host, whether the hub's radio is unknown or its session needs a person.
    #[test]
    fn a_move_that_fails_falls_back_to_the_first_host() {
        for radio_known in [false, true] {
            let fx = live_fixture(Vec::new(), 3);
            assert!(fx.reconnector.start().unwrap());
            until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 1);
            if radio_known {
                *fx.runtime.radio.lock().unwrap() = Some(hub_device());
                fx.runtime
                    .script
                    .lock()
                    .unwrap()
                    .push_back(Err(CoreError::new(
                        ErrorKind::AuthenticationFailed,
                        "the hub's key did not match",
                    )));
            }
            fx.reconnector.retarget(net(), Some(hub_target())).unwrap();
            until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 2);
            assert_eq!(last_start(&fx), Some((host_node(), None)), "{radio_known}");
            assert!(fx.reconnector.target_for(net()).is_none());
            // Dropped once for the move and once for the way back.
            assert_eq!(fx.runtime.releases.load(Ordering::SeqCst), 2);
            fx.reconnector.cleared();
        }
    }

    /// T6d3c3: a target must name this client's own address and the hub's own pin; a leave
    /// forgets it, and only a joined client can be moved.
    #[test]
    fn a_target_is_checked_and_a_leave_forgets_it() {
        let fx = live_fixture(Vec::new(), 3);
        *fx.runtime.radio.lock().unwrap() = Some(hub_device());
        let mut foreign = hub_target();
        foreign.lease = blueroute_core::client_address(hub_segment(), host_node()).unwrap();
        assert_eq!(
            fx.reconnector
                .target_destination(net(), &foreign)
                .err()
                .map(|e| e.kind()),
            Some(ErrorKind::AddressConflict)
        );
        let mut wrong_pin = hub_target();
        wrong_pin.hub = host_node();
        assert_eq!(
            fx.reconnector
                .target_destination(net(), &wrong_pin)
                .err()
                .map(|e| e.kind()),
            Some(ErrorKind::AuthenticationFailed)
        );
        fx.reconnector.retarget(net(), Some(hub_target())).unwrap();
        fx.reconnector.cleared();
        assert!(fx.reconnector.target_for(net()).is_none());

        let host = fixture(Some(MembershipRole::Host), true, Vec::new(), 3);
        assert!(
            host.reconnector
                .retarget(net(), Some(hub_target()))
                .is_err()
        );
        assert!(host.reconnector.target_for(net()).is_none());
    }

    fn moves(fx: &Fixture) -> ReconnectorMoves {
        let key = SpkiSha256::from_verified_certificate_digest([0x91; 32]).unwrap();
        ReconnectorMoves::new(
            fx.reconnector.clone(),
            MoveInputs {
                network: net(),
                pool: Ipv4AddressPool::default(),
                hub_segments: Box::new(|| [(hub_node(), hub_segment())].into()),
                pin_for: Box::new(move |node| {
                    crate::PinnedControlTlsPeer::new(net(), node, key)
                        .map_err(|_| CoreError::new(ErrorKind::AuthenticationFailed, "no pin"))
                }),
                limit: Duration::from_secs(5),
            },
        )
    }

    /// The adopted plan: this client in `hub`'s star.
    fn plan_under(hub: NodeId) -> blueroute_core::NapSelection {
        blueroute_core::NapSelection {
            stars: vec![blueroute_core::NapAssignment {
                hub,
                clients: vec![NodeId::from_bytes([0x71; 16])],
            }],
            unserved: Default::default(),
        }
    }

    fn radios() -> std::collections::BTreeMap<NodeId, [u8; 6]> {
        [(hub_node(), [2, 0, 0, 0, 0, 9])].into()
    }

    /// T6d3c3b: leaving parks the client with no link and no reconnect; joining a member hub
    /// moves it there and returns once the session is up; leaving that hub and joining the
    /// first host brings it back.
    #[test]
    fn leave_parks_and_join_moves_between_the_first_host_and_a_member_hub() {
        use crate::topology_actuator::ClientMoves;
        let fx = live_fixture(Vec::new(), 3);
        *fx.runtime.radio.lock().unwrap() = Some(hub_device());
        assert!(fx.reconnector.start().unwrap());
        until(|| fx.reconnector.state() == Some(ClientLinkState::Established));
        let mut moves = moves(&fx);

        moves.leave(host_node()).unwrap();
        assert!(matches!(
            fx.reconnector.state(),
            Some(ClientLinkState::Waiting { attempt: 0, .. })
        ));
        assert_eq!(fx.runtime.releases.load(Ordering::SeqCst), 1);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(fx.runtime.supervisor_starts.load(Ordering::SeqCst), 1);

        moves
            .join(hub_node(), &plan_under(hub_node()), &radios())
            .unwrap();
        assert_eq!(fx.reconnector.state(), Some(ClientLinkState::Established));
        assert_eq!(last_start(&fx), Some((hub_node(), Some(hub_segment()))));

        moves.leave(hub_node()).unwrap();
        moves
            .join(host_node(), &plan_under(host_node()), &radios())
            .unwrap();
        assert_eq!(last_start(&fx), Some((host_node(), None)));
        assert!(fx.reconnector.target_for(net()).is_none());
        fx.reconnector.cleared();
    }

    /// T6d3c3b: a park that no join ends reconnects to the first host after its limit.
    #[test]
    fn a_park_no_join_ends_reconnects_to_the_first_host() {
        use crate::topology_actuator::ClientMoves;
        let fx = live_fixture(Vec::new(), 3);
        fx.reconnector.park_limit_ms.store(30, Ordering::SeqCst);
        assert!(fx.reconnector.start().unwrap());
        until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 1);
        moves(&fx).leave(host_node()).unwrap();
        until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 2);
        assert_eq!(last_start(&fx), Some((host_node(), None)));
        until(|| fx.reconnector.state() == Some(ClientLinkState::Established));
        fx.reconnector.cleared();
    }

    /// T6d3c3b: a join to a hub the adopted plan does not assign changes nothing; a join whose
    /// move fails reports the failure, with the client back on the first host.
    #[test]
    fn a_join_off_the_plan_or_one_that_fails_is_reported() {
        use crate::topology_actuator::ClientMoves;
        let fx = live_fixture(Vec::new(), 3);
        assert!(fx.reconnector.start().unwrap());
        until(|| fx.reconnector.state() == Some(ClientLinkState::Established));
        let mut moves = moves(&fx);
        let refused = moves
            .join(hub_node(), &plan_under(host_node()), &radios())
            .unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::InvalidState);
        assert_eq!(fx.runtime.releases.load(Ordering::SeqCst), 0);

        // No device for the hub's radio: the move falls back.
        let failed = moves
            .join(hub_node(), &plan_under(hub_node()), &radios())
            .unwrap_err();
        assert_eq!(failed.kind(), ErrorKind::PanFailure);
        until(|| fx.runtime.supervisor_starts.load(Ordering::SeqCst) == 2);
        assert_eq!(last_start(&fx), Some((host_node(), None)));
        fx.reconnector.cleared();
    }

    /// T6d3c3b2: the member actuator acts only for the network this node is a joined client
    /// of; a host or a node with no role names none.
    #[test]
    fn only_a_joined_client_names_a_network_to_act_for() {
        let client = fixture(Some(MembershipRole::Client), true, Vec::new(), 3);
        assert_eq!(client.reconnector.joined_network(), Some(net()));
        let host = fixture(Some(MembershipRole::Host), true, Vec::new(), 3);
        assert_eq!(host.reconnector.joined_network(), None);
        let unknown = fixture(None, true, Vec::new(), 3);
        assert_eq!(unknown.reconnector.joined_network(), None);
    }
}
