//! P9-004 T7c: keeps one route worker for the network this node belongs to.
//!
//! The worker (`TopologyRouteWorker`) owns a private network namespace. This supervisor decides
//! when one exists: exactly one while the node is in a network and routing is switched on, none
//! otherwise. A network change stops the old worker before the new one starts, and a failed
//! start is retried only after a pause. It attaches nothing and routes nothing by itself.
//!
//! The tick only repairs. A create or join asks for its worker synchronously ([`RouteOwner::ensure`])
//! before it mutates anything, and a leave stops it synchronously ([`RouteOwner::stop_network`])
//! after everything else is gone, so neither depends on the 5 second tick (design rules 5 and 6).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blueroute_core::{CoreError, ErrorKind, Ipv4AddressPool, NetworkId};
use blueroute_linux::NetworkMembershipStore;

use crate::{TopologyExchange, TopologyRouteWorker};

/// Environment switch for isolated cross-star routing. It needs acting on too, so a node routes
/// only after it already acts on its plan, and single-star networks never see a namespace.
pub const TOPOLOGY_ROUTES_ENV: &str = "BLUEROUTE_TOPOLOGY_ROUTES";

/// How often the supervisor compares the wanted network with the running worker.
const OWNER_TICK: Duration = Duration::from_secs(5);
/// How long after a failed start the supervisor waits before starting again.
const START_RETRY: Duration = Duration::from_secs(30);
/// How long a worker asked for by a create or join stays wanted before membership names its
/// network. Far longer than either operation takes; an unclaimed worker just idles until then.
const PIN_GRACE: Duration = Duration::from_secs(600);

/// Whether this build and environment turn isolated routing on.
pub fn routes_requested() -> bool {
    routes_enabled(
        crate::acting_requested(),
        std::env::var_os(TOPOLOGY_ROUTES_ENV).as_deref(),
    )
}

fn routes_enabled(acting: bool, value: Option<&std::ffi::OsStr>) -> bool {
    acting && value.is_some_and(|value| value == "1")
}

/// What the supervisor needs from a worker, so its lifecycle is tested without a namespace.
pub trait RouteWorkerHandle: Send + Sync + 'static {
    fn network(&self) -> NetworkId;
    /// Tear the worker down and report how that went. A failed teardown does not change on a
    /// second call.
    fn stop(&self) -> Result<(), CoreError>;
}

impl RouteWorkerHandle for TopologyRouteWorker {
    fn network(&self) -> NetworkId {
        Self::network(self)
    }

    fn stop(&self) -> Result<(), CoreError> {
        Self::stop(self)
    }
}

/// One step's outcome, for the caller to log.
#[derive(Debug, Eq, PartialEq)]
pub enum OwnerEvent {
    Started(NetworkId),
    Stopped(NetworkId),
    /// The worker is gone but its teardown failed; its namespace may keep a resource.
    StopFailed(NetworkId, ErrorKind),
    StartFailed(NetworkId, ErrorKind),
}

struct Slot<W> {
    worker: Option<Arc<W>>,
    /// No start before this instant, after a failed start.
    retry_at: Option<Instant>,
    /// A network a create or join asked for, wanted until `Instant` or until membership names
    /// it (the operation commits membership last, so the tick would otherwise stop its worker).
    pinned: Option<(NetworkId, Instant)>,
    /// A leave's worker teardown failed. The worker's result never changes, so a retried leave
    /// gets the same error until the daemon restarts and its namespace is gone.
    failed_stop: Option<(NetworkId, CoreError)>,
}

/// What the runtimes need from the owner: the worker before they attach, its teardown after
/// they have detached. Behind a trait so they are tested without a namespace.
pub trait RouteWorkers: Send + Sync {
    /// A running worker for `network`, started now if need be. Fails before any mutation.
    fn ensure(&self, network: NetworkId) -> Result<(), CoreError>;
    /// Stop the worker for `network` and wait for its teardown result. Nothing running is
    /// success; a failed teardown is reported again on every retry.
    fn release(&self, network: NetworkId) -> Result<(), CoreError>;
}

impl<W: RouteWorkerHandle> RouteWorkers for RouteOwner<W> {
    fn ensure(&self, network: NetworkId) -> Result<(), CoreError> {
        RouteOwner::ensure(self, network, Instant::now()).map(|_| ())
    }

    fn release(&self, network: NetworkId) -> Result<(), CoreError> {
        self.stop_network(network)
    }
}

/// Owns at most one route worker.
pub struct RouteOwner<W: RouteWorkerHandle> {
    start: Box<dyn Fn(NetworkId) -> Result<W, CoreError> + Send + Sync>,
    slot: Mutex<Slot<W>>,
}

impl<W: RouteWorkerHandle> RouteOwner<W> {
    pub fn new(start: impl Fn(NetworkId) -> Result<W, CoreError> + Send + Sync + 'static) -> Self {
        Self {
            start: Box::new(start),
            slot: Mutex::new(Slot {
                worker: None,
                retry_at: None,
                pinned: None,
                failed_stop: None,
            }),
        }
    }

    /// The worker for `network`, started now if none runs, and kept wanted until membership
    /// names the network (or the grace ends). Refused while a worker for another network still
    /// runs: that network is left first. Refused again after a failed teardown for `network`.
    pub fn ensure(&self, network: NetworkId, now: Instant) -> Result<Arc<W>, CoreError> {
        let mut slot = self.slot.lock().map_err(|_| owner_poisoned())?;
        if let Some((failed, error)) = &slot.failed_stop
            && *failed == network
        {
            return Err(error.clone());
        }
        let worker = match slot.worker.clone() {
            Some(worker) if worker.network() == network => worker,
            Some(_) => {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "routing for another network is still running; leave that network first",
                ));
            }
            None => {
                let worker = Arc::new((self.start)(network)?);
                slot.worker = Some(worker.clone());
                slot.retry_at = None;
                worker
            }
        };
        slot.pinned = Some((network, now + PIN_GRACE));
        Ok(worker)
    }

    /// Stop `network`'s worker and wait for its teardown result, for a leave that has already
    /// stopped its sessions, detached and removed the carrier. Nothing running is success. A
    /// failed teardown is remembered and returned again on a retry, so the leave stays
    /// unresolved instead of reporting the worker gone.
    pub fn stop_network(&self, network: NetworkId) -> Result<(), CoreError> {
        let mut slot = self.slot.lock().map_err(|_| owner_poisoned())?;
        if let Some((failed, error)) = &slot.failed_stop
            && *failed == network
        {
            return Err(error.clone());
        }
        if slot.pinned.is_some_and(|(pinned, _)| pinned == network) {
            slot.pinned = None;
        }
        let Some(worker) = slot.worker.take_if(|worker| worker.network() == network) else {
            return Ok(());
        };
        worker.stop().inspect_err(|error| {
            slot.failed_stop = Some((network, error.clone()));
        })
    }

    /// The running worker, for the network it was started for.
    pub fn current(&self) -> Option<Arc<W>> {
        self.slot.lock().ok()?.worker.clone()
    }

    /// Bring the running worker in line with `wanted`: stop one for another network or for none,
    /// then start one for `wanted` unless a failed start is still being waited out. A worker
    /// whose teardown failed is dropped, because its result cannot change; a new network gets a
    /// new namespace either way.
    pub fn reconcile(&self, wanted: Option<NetworkId>, now: Instant) -> Vec<OwnerEvent> {
        let Ok(mut slot) = self.slot.lock() else {
            return Vec::new();
        };
        // A create or join's network stays wanted until membership names it or its grace ends;
        // membership, once it names a network, is the only authority.
        let pinned = match slot.pinned {
            Some((network, until)) if now < until && wanted.is_none() => Some(network),
            Some(_) => {
                slot.pinned = None;
                None
            }
            None => None,
        };
        let wanted = wanted.or(pinned);
        let mut events = Vec::new();
        if let Some(worker) = slot
            .worker
            .take_if(|worker| Some(worker.network()) != wanted)
        {
            let network = worker.network();
            events.push(match worker.stop() {
                Ok(()) => OwnerEvent::Stopped(network),
                Err(error) => OwnerEvent::StopFailed(network, error.kind()),
            });
        }
        let Some(network) = wanted else {
            slot.retry_at = None;
            return events;
        };
        if slot.worker.is_none() && slot.retry_at.is_none_or(|retry| now >= retry) {
            match (self.start)(network) {
                Ok(worker) => {
                    slot.worker = Some(Arc::new(worker));
                    slot.retry_at = None;
                    events.push(OwnerEvent::Started(network));
                }
                Err(error) => {
                    slot.retry_at = Some(now + START_RETRY);
                    events.push(OwnerEvent::StartFailed(network, error.kind()));
                }
            }
        }
        events
    }
}

/// Start the supervisor thread for the real worker. It reads the current network from the
/// durable membership each tick, so a create, join or leave is noticed within [`OWNER_TICK`].
pub fn spawn_route_owner(
    exchange: Arc<TopologyExchange>,
    pool: Ipv4AddressPool,
    membership: NetworkMembershipStore,
) -> Result<Arc<RouteOwner<TopologyRouteWorker>>, CoreError> {
    let owner = Arc::new(RouteOwner::new(move |network| {
        TopologyRouteWorker::start(network, pool, exchange.clone())
    }));
    let running = owner.clone();
    std::thread::Builder::new()
        .name("blueroute-route-supervisor".to_owned())
        .spawn(move || {
            loop {
                // An unreadable membership file wants no network: fail closed, retry next tick.
                let wanted = membership
                    .load()
                    .ok()
                    .and_then(|registry| crate::current_network(&registry).ok().flatten());
                for event in running.reconcile(wanted, Instant::now()) {
                    log_event(&event);
                }
                std::thread::sleep(OWNER_TICK);
            }
        })
        .map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::Internal,
                "failed to start the route supervisor",
                error.to_string(),
            )
        })?;
    Ok(owner)
}

/// A recording stand-in for the owner, for the tests of the runtimes that call it.
#[cfg(test)]
pub(crate) mod test_support {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    pub(crate) struct FakeWorkers {
        pub(crate) calls: Mutex<Vec<String>>,
        pub(crate) fail_ensure: Mutex<bool>,
        pub(crate) fail_release: Mutex<bool>,
    }

    impl FakeWorkers {
        pub(crate) fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl RouteWorkers for FakeWorkers {
        fn ensure(&self, network: NetworkId) -> Result<(), CoreError> {
            self.calls.lock().unwrap().push(format!("ensure {network}"));
            if *self.fail_ensure.lock().unwrap() {
                return Err(CoreError::new(
                    ErrorKind::NetworkBackendUnavailable,
                    "no worker",
                ));
            }
            Ok(())
        }

        fn release(&self, network: NetworkId) -> Result<(), CoreError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("release {network}"));
            if *self.fail_release.lock().unwrap() {
                return Err(CoreError::new(ErrorKind::RouteFailure, "teardown failed"));
            }
            Ok(())
        }
    }
}

fn owner_poisoned() -> CoreError {
    CoreError::new(ErrorKind::Internal, "the route owner is unavailable")
}

fn log_event(event: &OwnerEvent) {
    let (name, outcome, class) = match event {
        OwnerEvent::Started(_) => ("route_worker_start", "started", None),
        OwnerEvent::Stopped(_) => ("route_worker_stop", "stopped", None),
        OwnerEvent::StopFailed(_, kind) => ("route_worker_stop", "failed", Some(*kind)),
        OwnerEvent::StartFailed(_, kind) => ("route_worker_start", "failed", Some(*kind)),
    };
    eprintln!(
        "{}",
        serde_json::json!({
            "component": "topology_route_owner",
            "event": name,
            "outcome": outcome,
            "failure_class": class.map(|kind| format!("{kind:?}")),
        })
    );
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    fn network(value: u8) -> NetworkId {
        NetworkId::from_bytes([value; 16])
    }

    struct Fake {
        network: NetworkId,
        stops: Arc<Mutex<Vec<NetworkId>>>,
        stop_fails: bool,
    }

    impl RouteWorkerHandle for Fake {
        fn network(&self) -> NetworkId {
            self.network
        }

        fn stop(&self) -> Result<(), CoreError> {
            self.stops.lock().unwrap().push(self.network);
            if self.stop_fails {
                Err(CoreError::new(ErrorKind::RouteFailure, "teardown failed"))
            } else {
                Ok(())
            }
        }
    }

    struct Rig {
        owner: RouteOwner<Fake>,
        starts: Arc<AtomicUsize>,
        stops: Arc<Mutex<Vec<NetworkId>>>,
        start_fails: Arc<AtomicBool>,
        stop_fails: Arc<AtomicBool>,
    }

    fn rig() -> Rig {
        let starts = Arc::new(AtomicUsize::new(0));
        let stops = Arc::new(Mutex::new(Vec::new()));
        let start_fails = Arc::new(AtomicBool::new(false));
        let stop_fails = Arc::new(AtomicBool::new(false));
        let owner = RouteOwner::new({
            let (starts, stops) = (starts.clone(), stops.clone());
            let (start_fails, stop_fails) = (start_fails.clone(), stop_fails.clone());
            move |network| {
                starts.fetch_add(1, Ordering::SeqCst);
                if start_fails.load(Ordering::SeqCst) {
                    return Err(CoreError::new(
                        ErrorKind::NetworkBackendUnavailable,
                        "no namespace",
                    ));
                }
                Ok(Fake {
                    network,
                    stops: stops.clone(),
                    stop_fails: stop_fails.load(Ordering::SeqCst),
                })
            }
        });
        Rig {
            owner,
            starts,
            stops,
            start_fails,
            stop_fails,
        }
    }

    #[test]
    fn the_switch_needs_acting_and_the_exact_value() {
        let one = std::ffi::OsStr::new("1");
        assert!(routes_enabled(true, Some(one)));
        assert!(!routes_enabled(false, Some(one)));
        assert!(!routes_enabled(true, None));
        assert!(!routes_enabled(true, Some(std::ffi::OsStr::new("yes"))));
        assert!(!routes_enabled(true, Some(std::ffi::OsStr::new("0"))));
    }

    #[test]
    fn one_worker_runs_for_the_network_and_none_without_one() {
        let rig = rig();
        let now = Instant::now();
        assert!(rig.owner.reconcile(None, now).is_empty());
        assert!(rig.owner.current().is_none());
        assert_eq!(
            rig.owner.reconcile(Some(network(1)), now),
            [OwnerEvent::Started(network(1))]
        );
        assert!(rig.owner.reconcile(Some(network(1)), now).is_empty());
        assert_eq!(rig.starts.load(Ordering::SeqCst), 1);
        assert_eq!(rig.owner.current().unwrap().network(), network(1));
        assert_eq!(
            rig.owner.reconcile(None, now),
            [OwnerEvent::Stopped(network(1))]
        );
        assert!(rig.owner.current().is_none());
        assert_eq!(*rig.stops.lock().unwrap(), [network(1)]);
    }

    #[test]
    fn a_new_network_stops_the_old_worker_before_starting_its_own() {
        let rig = rig();
        let now = Instant::now();
        rig.owner.reconcile(Some(network(1)), now);
        assert_eq!(
            rig.owner.reconcile(Some(network(2)), now),
            [
                OwnerEvent::Stopped(network(1)),
                OwnerEvent::Started(network(2))
            ]
        );
        assert_eq!(rig.owner.current().unwrap().network(), network(2));
        assert_eq!(*rig.stops.lock().unwrap(), [network(1)]);
    }

    #[test]
    fn a_failed_teardown_is_reported_and_does_not_block_the_next_network() {
        let rig = rig();
        let now = Instant::now();
        rig.stop_fails.store(true, Ordering::SeqCst);
        rig.owner.reconcile(Some(network(1)), now);
        rig.stop_fails.store(false, Ordering::SeqCst);
        assert_eq!(
            rig.owner.reconcile(Some(network(2)), now),
            [
                OwnerEvent::StopFailed(network(1), ErrorKind::RouteFailure),
                OwnerEvent::Started(network(2)),
            ]
        );
        // The failed worker is gone, not stopped again on every tick.
        assert!(rig.owner.reconcile(Some(network(2)), now).is_empty());
        assert_eq!(*rig.stops.lock().unwrap(), [network(1)]);
    }

    #[test]
    fn a_failed_start_waits_before_trying_again() {
        let rig = rig();
        let now = Instant::now();
        rig.start_fails.store(true, Ordering::SeqCst);
        assert_eq!(
            rig.owner.reconcile(Some(network(1)), now),
            [OwnerEvent::StartFailed(
                network(1),
                ErrorKind::NetworkBackendUnavailable
            )]
        );
        assert!(rig.owner.current().is_none());
        // Still waiting: no second attempt.
        assert!(
            rig.owner
                .reconcile(Some(network(1)), now + START_RETRY - Duration::from_secs(1))
                .is_empty()
        );
        assert_eq!(rig.starts.load(Ordering::SeqCst), 1);
        // Once the pause is over, the next attempt succeeds.
        rig.start_fails.store(false, Ordering::SeqCst);
        assert_eq!(
            rig.owner.reconcile(Some(network(1)), now + START_RETRY),
            [OwnerEvent::Started(network(1))]
        );
        assert_eq!(rig.starts.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn leaving_the_network_clears_a_pending_retry() {
        let rig = rig();
        let now = Instant::now();
        rig.start_fails.store(true, Ordering::SeqCst);
        rig.owner.reconcile(Some(network(1)), now);
        rig.owner.reconcile(None, now);
        rig.start_fails.store(false, Ordering::SeqCst);
        // A later network is not held back by the earlier one's failed start.
        assert_eq!(
            rig.owner.reconcile(Some(network(2)), now),
            [OwnerEvent::Started(network(2))]
        );
    }

    #[test]
    fn ensure_starts_the_worker_now_and_the_tick_keeps_it_until_membership_names_it() {
        let rig = rig();
        let now = Instant::now();
        let worker = rig.owner.ensure(network(1), now).unwrap();
        assert_eq!(worker.network(), network(1));
        // The operation has not committed membership yet: the tick wants no network.
        assert!(rig.owner.reconcile(None, now).is_empty());
        assert_eq!(rig.owner.current().unwrap().network(), network(1));
        // Asking again is the same worker, not a second start.
        rig.owner.ensure(network(1), now).unwrap();
        assert_eq!(rig.starts.load(Ordering::SeqCst), 1);
        // Once membership names the network the pin is spent, so a later leave stops it.
        assert!(rig.owner.reconcile(Some(network(1)), now).is_empty());
        assert_eq!(
            rig.owner.reconcile(None, now),
            [OwnerEvent::Stopped(network(1))]
        );
    }

    #[test]
    fn an_unclaimed_worker_is_stopped_when_its_grace_ends() {
        let rig = rig();
        let now = Instant::now();
        rig.owner.ensure(network(1), now).unwrap();
        assert!(
            rig.owner
                .reconcile(None, now + PIN_GRACE - Duration::from_secs(1))
                .is_empty()
        );
        assert_eq!(
            rig.owner.reconcile(None, now + PIN_GRACE),
            [OwnerEvent::Stopped(network(1))]
        );
    }

    #[test]
    fn ensure_fails_before_anything_else_when_the_worker_cannot_start_or_another_runs() {
        let rig = rig();
        let now = Instant::now();
        rig.start_fails.store(true, Ordering::SeqCst);
        let error = rig.owner.ensure(network(1), now).map(|_| ()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::NetworkBackendUnavailable);
        assert!(rig.owner.current().is_none());
        // The failed ask pins nothing: the tick still wants no network.
        assert!(rig.owner.reconcile(None, now).is_empty());
        rig.start_fails.store(false, Ordering::SeqCst);
        rig.owner.ensure(network(1), now).unwrap();
        let error = rig.owner.ensure(network(2), now).map(|_| ()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert_eq!(rig.owner.current().unwrap().network(), network(1));
    }

    #[test]
    fn stop_network_waits_for_the_teardown_and_nothing_running_is_success() {
        let rig = rig();
        let now = Instant::now();
        rig.owner.stop_network(network(1)).unwrap();
        rig.owner.ensure(network(1), now).unwrap();
        // Another network's leave leaves this worker alone.
        rig.owner.stop_network(network(2)).unwrap();
        assert!(rig.owner.current().is_some());
        rig.owner.stop_network(network(1)).unwrap();
        assert!(rig.owner.current().is_none());
        assert_eq!(*rig.stops.lock().unwrap(), [network(1)]);
        // The pin went with it: nothing is restarted by the tick.
        assert!(rig.owner.reconcile(None, now).is_empty());
        rig.owner.stop_network(network(1)).unwrap();
    }

    #[test]
    fn a_failed_teardown_on_leave_is_reported_again_on_every_retry_and_blocks_a_restart() {
        let rig = rig();
        let now = Instant::now();
        rig.stop_fails.store(true, Ordering::SeqCst);
        rig.owner.ensure(network(1), now).unwrap();
        let first = rig.owner.stop_network(network(1)).unwrap_err();
        assert_eq!(first.kind(), ErrorKind::RouteFailure);
        // Not reported gone: a retry gets the same error without stopping a second time.
        assert_eq!(rig.owner.stop_network(network(1)).unwrap_err(), first);
        assert_eq!(*rig.stops.lock().unwrap(), [network(1)]);
        assert_eq!(
            rig.owner.ensure(network(1), now).map(|_| ()).unwrap_err(),
            first
        );
        // Another network is not blocked (the existing rule for a failed teardown).
        rig.owner.ensure(network(2), now).unwrap();
    }

    #[test]
    fn the_owner_serves_the_runtimes_through_the_route_workers_trait() {
        let rig = rig();
        let workers: &dyn RouteWorkers = &rig.owner;
        workers.ensure(network(1)).unwrap();
        assert_eq!(rig.owner.current().unwrap().network(), network(1));
        workers.release(network(1)).unwrap();
        assert!(rig.owner.current().is_none());
    }
}
