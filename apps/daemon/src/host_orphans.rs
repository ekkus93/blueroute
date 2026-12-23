//! Healing the clients a removed bridge orphaned (P9-004 RIG-36).
//!
//! When a host's own bridge is removed under a connected client, the bridge comes back (the
//! running host check rebuilds it, or NetworkManager restores its profile first), but the
//! client's kernel BNEP session survives with no master: its link looks up to the client and
//! leads nowhere, so the client never reconnects. The new bridge's ports cannot prove whose
//! session that is, so the host records the clients bridged into its bridge on every healthy
//! pass, and once the bridge has been replaced it ends the recorded clients' sessions that
//! survived with no master. The client's link then drops and its own reconnect logic connects
//! again, into the new bridge.
//!
//! A bridge counts as replaced when this pass rebuilt it, when it was missing at an earlier pass,
//! or when its kernel interface index is not the one seen before. The last two matter because
//! NetworkManager may put the bridge back between two passes, so that the host never had to
//! repair anything (RIG-36 on hardware, default mode).
//!
//! Only a session BlueRoute recorded as bridged into this network's own bridge, still listed as a
//! NAP session of the same peer on the same interface with no master, is ever ended
//! (`blueroute_linux::orphaned_clients`). Ending follows RIG-02: BlueZ drops the device first,
//! then the kernel session ends ([`release_clients`]). A release that fails is retried on the
//! next pass, without waiting for another rebuilt bridge.

use std::time::{Duration, Instant};

use async_io::Timer;
use blueroute_core::{CoreError, ErrorKind};
use blueroute_linux::{
    BackendFuture, BnepControl, BridgedClient, NetworkInterfaceHandle, PeerHandle, RecordedClient,
    orphaned_clients, recorded_clients,
};
use futures_lite::future;

use crate::client_leave::{DeviceDisconnect, release_clients};

/// How long the host waits for BlueZ to drop one client before giving up on this pass. The host's
/// check holds its transition guard while it releases clients, so a BlueZ call that never returns
/// would stop the whole check and every control listener rebind (RIG-36 on hardware: one pass was
/// stuck for four minutes). A client not dropped in time stays pending for the next pass.
const BLUEZ_DISCONNECT_LIMIT: Duration = Duration::from_secs(15);

/// BlueZ's disconnect, bounded and timed. Only the number of milliseconds and the outcome are
/// logged.
struct BoundedDisconnect<'a> {
    inner: &'a dyn DeviceDisconnect,
    limit: Duration,
}

impl DeviceDisconnect for BoundedDisconnect<'_> {
    fn disconnect_device<'a>(&'a self, device: &'a PeerHandle) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let started = Instant::now();
            let result = future::or(self.inner.disconnect_device(device), async {
                Timer::after(self.limit).await;
                Err(CoreError::new(
                    ErrorKind::PanFailure,
                    "BlueZ did not finish disconnecting a client in time",
                ))
            })
            .await;
            eprintln!(
                "{}",
                serde_json::json!({
                    "component": "daemon_runtime",
                    "event": "host_orphans_bluez_disconnect",
                    "outcome": if result.is_ok() { "succeeded" } else { "failed" },
                    "elapsed_ms": started.elapsed().as_millis() as u64,
                })
            );
            result
        })
    }
}

/// What a running host remembers between passes of its check.
pub(crate) struct OrphanWatch {
    /// The clients bridged into the bridge at the last pass that did not rebuild it.
    recorded: Vec<RecordedClient>,
    /// Clients found orphaned, or that could not be checked, and not yet released.
    pending: Vec<RecordedClient>,
    /// The kernel index of the bridge at the last pass that saw it.
    seen_index: Option<u32>,
    /// The bridge was missing at an earlier pass and has not been seen again since.
    gone: bool,
    /// What the last logged pass looked like: recorded, pending, replaced.
    logged: Option<(usize, usize, bool)>,
    /// How long one BlueZ disconnect may take.
    disconnect_limit: Duration,
}

impl Default for OrphanWatch {
    fn default() -> Self {
        Self {
            recorded: Vec::new(),
            pending: Vec::new(),
            seen_index: None,
            gone: false,
            logged: None,
            disconnect_limit: BLUEZ_DISCONNECT_LIMIT,
        }
    }
}

impl OrphanWatch {
    /// One pass of the running host check. `rebuilt` is true when this pass recreated the bridge;
    /// `index` is the bridge's kernel index now, `None` when it does not exist. Returns how many
    /// clients were released. An error leaves what still has to be done pending, so the next pass
    /// resumes there.
    pub(crate) async fn pass(
        &mut self,
        control: &dyn BnepControl,
        bluez: Option<&dyn DeviceDisconnect>,
        bridge: &NetworkInterfaceHandle,
        rebuilt: bool,
        index: Option<u32>,
    ) -> Result<usize, CoreError> {
        let replaced = self.observe_bridge(index) || rebuilt;
        self.log_when_changed(replaced, rebuilt, index.is_some());
        if replaced {
            // The ports of the new bridge prove nothing, so the record decides who to look at.
            for entry in &self.recorded {
                if !self.pending.contains(entry) {
                    self.pending.push(entry.clone());
                }
            }
        }
        let released = self.release_pending(control, bluez).await;
        if replaced || index.is_none() {
            // Keep the record until a healthy pass records who is bridged into the new bridge;
            // while the bridge is missing there is nothing to record, and an empty list would
            // erase who was there.
            return released;
        }
        match recorded_clients(control, bridge) {
            Ok(bridged) => {
                self.recorded = bridged;
                released
            }
            Err(error) => released.and(Err(error)),
        }
    }

    /// Say in the journal what the watch holds when that changes: the rig showed a restored
    /// bridge whose clients were not released, and the journal could not say why. Only counts and
    /// flags are logged, once per change.
    fn log_when_changed(&mut self, replaced: bool, rebuilt: bool, bridge_present: bool) {
        let state = (self.recorded.len(), self.pending.len(), replaced);
        if !self.changed_since_logged(state) {
            return;
        }
        eprintln!(
            "{}",
            serde_json::json!({
                "component": "daemon_runtime",
                "event": "host_orphans_watch",
                "recorded": state.0,
                "pending": state.1,
                "replaced": replaced,
                "rebuilt": rebuilt,
                "bridge_present": bridge_present,
            })
        );
    }

    /// Whether `state` differs from the last one logged; remembers it.
    fn changed_since_logged(&mut self, state: (usize, usize, bool)) -> bool {
        self.logged.replace(state) != Some(state)
    }

    /// Note the bridge's kernel index and say whether it is a different bridge from the last one
    /// seen: its index changed, or it was missing at an earlier pass and is back.
    fn observe_bridge(&mut self, index: Option<u32>) -> bool {
        let Some(now) = index else {
            self.gone |= self.seen_index.is_some();
            return false;
        };
        let replaced = self.gone || self.seen_index.is_some_and(|seen| seen != now);
        self.seen_index = Some(now);
        self.gone = false;
        replaced
    }

    async fn release_pending(
        &mut self,
        control: &dyn BnepControl,
        bluez: Option<&dyn DeviceDisconnect>,
    ) -> Result<usize, CoreError> {
        if self.pending.is_empty() {
            return Ok(0);
        }
        // An error here keeps every candidate pending: nothing is dropped unchecked.
        let orphans = orphaned_clients(control, &self.pending)?;
        self.pending.clone_from(&orphans);
        if orphans.is_empty() {
            return Ok(0);
        }
        let clients: Vec<BridgedClient> =
            orphans.iter().map(|entry| entry.client.clone()).collect();
        let bounded = bluez.map(|inner| BoundedDisconnect {
            inner,
            limit: self.disconnect_limit,
        });
        let released = release_clients(
            control,
            &clients,
            bounded.as_ref().map(|bluez| bluez as &dyn DeviceDisconnect),
        )
        .await?;
        self.pending.clear();
        Ok(released)
    }
}

#[cfg(test)]
mod bus_tests;

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use blueroute_core::ErrorKind;
    use blueroute_linux::{BNEP_ROLE_NAP, BackendFuture, BnepSession, PeerHandle};
    use futures_lite::future::block_on;

    use super::*;

    const CLIENT: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];
    const OTHER: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x03];
    const BRIDGE: &str = "brb-94bd7e05";

    fn bridge() -> NetworkInterfaceHandle {
        NetworkInterfaceHandle::new(BRIDGE).unwrap()
    }

    /// The kernel's BNEP table and BlueZ in one place, with one ordered log of what was done.
    #[derive(Default)]
    struct World {
        /// Each session with the bridge it is a port of, if any.
        sessions: Mutex<Vec<(BnepSession, Option<String>)>>,
        log: Mutex<Vec<String>>,
        bluez_refuses: AtomicBool,
        /// BlueZ never answers a disconnect.
        bluez_hangs: AtomicBool,
        master_unreadable: AtomicBool,
        /// How many times the bridge was replaced: each replacement is a new kernel index.
        replacements: AtomicU32,
        bridge_missing: AtomicBool,
    }

    impl World {
        fn add(&self, interface: &str, peer: [u8; 6], master: Option<&str>) {
            self.sessions.lock().unwrap().push((
                BnepSession {
                    interface: interface.to_owned(),
                    peer,
                    role: BNEP_ROLE_NAP,
                },
                master.map(str::to_owned),
            ));
        }

        /// What removing and recreating the bridge does: every port loses its master.
        fn remove_the_bridge(&self) {
            for (_, master) in self.sessions.lock().unwrap().iter_mut() {
                *master = None;
            }
        }

        /// The kernel index of the bridge now; `None` while it does not exist.
        fn index(&self) -> Option<u32> {
            (!self.bridge_missing.load(Ordering::SeqCst))
                .then(|| 10 + self.replacements.load(Ordering::SeqCst))
        }

        /// The bridge is removed and put back by someone else (NetworkManager, not the daemon's
        /// own repair): a new kernel index, and every port has lost its master.
        fn replace_the_bridge(&self) {
            self.remove_the_bridge();
            self.replacements.fetch_add(1, Ordering::SeqCst);
        }

        /// BlueZ bridging a session into the new bridge.
        fn bridge_again(&self, interface: &str) {
            for (session, master) in self.sessions.lock().unwrap().iter_mut() {
                if session.interface == interface {
                    *master = Some(BRIDGE.to_owned());
                }
            }
        }

        fn log(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }

        fn listed(&self, peer: [u8; 6]) -> bool {
            self.sessions
                .lock()
                .unwrap()
                .iter()
                .any(|(session, _)| session.peer == peer)
        }
    }

    impl BnepControl for World {
        fn bridge_ports(&self, bridge: &NetworkInterfaceHandle) -> Result<Vec<String>, CoreError> {
            Ok(self
                .sessions
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, master)| master.as_deref() == Some(bridge.as_str()))
                .map(|(session, _)| session.interface.clone())
                .collect())
        }

        fn port_adapter(&self, _port: &str) -> Result<String, CoreError> {
            Ok("hci0".to_owned())
        }

        fn port_master(&self, port: &str) -> Result<Option<String>, CoreError> {
            if self.master_unreadable.load(Ordering::SeqCst) {
                return Err(CoreError::new(ErrorKind::PanFailure, "unreadable"));
            }
            self.sessions
                .lock()
                .unwrap()
                .iter()
                .find(|(session, _)| session.interface == port)
                .map(|(_, master)| master.clone())
                .ok_or_else(|| CoreError::new(ErrorKind::PanFailure, "no such device"))
        }

        fn sessions(&self) -> Result<Vec<BnepSession>, CoreError> {
            Ok(self
                .sessions
                .lock()
                .unwrap()
                .iter()
                .map(|(session, _)| session.clone())
                .collect())
        }

        fn disconnect(&self, peer: [u8; 6]) -> Result<(), CoreError> {
            self.log
                .lock()
                .unwrap()
                .push(format!("kernel {:02X}", peer[5]));
            self.sessions
                .lock()
                .unwrap()
                .retain(|(session, _)| session.peer != peer);
            Ok(())
        }
    }

    impl DeviceDisconnect for World {
        fn disconnect_device<'a>(&'a self, device: &'a PeerHandle) -> BackendFuture<'a, ()> {
            Box::pin(async move {
                let path = device.as_str();
                self.log
                    .lock()
                    .unwrap()
                    .push(format!("bluez {}", &path[path.len() - 2..]));
                if self.bluez_hangs.load(Ordering::SeqCst) {
                    return std::future::pending().await;
                }
                if self.bluez_refuses.load(Ordering::SeqCst) {
                    return Err(CoreError::new(ErrorKind::PanFailure, "BlueZ refused"));
                }
                Ok(())
            })
        }
    }

    fn pass(watch: &mut OrphanWatch, world: &World, rebuilt: bool) -> Result<usize, CoreError> {
        block_on(watch.pass(world, Some(world), &bridge(), rebuilt, world.index()))
    }

    /// A healthy host with one client bridged in, recorded by a pass that rebuilt nothing.
    fn recorded_host() -> (World, OrphanWatch) {
        let world = World::default();
        world.add("bnep0", CLIENT, Some(BRIDGE));
        let mut watch = OrphanWatch::default();
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        (world, watch)
    }

    #[test]
    fn the_watch_state_is_logged_once_per_change() {
        let mut watch = OrphanWatch::default();
        assert!(watch.changed_since_logged((0, 0, false)));
        assert!(!watch.changed_since_logged((0, 0, false)));
        assert!(watch.changed_since_logged((1, 0, false)));
        assert!(watch.changed_since_logged((1, 1, true)));
        assert!(!watch.changed_since_logged((1, 1, true)));
    }

    #[test]
    fn a_healthy_pass_records_the_bridged_clients_and_ends_nothing() {
        let (world, watch) = recorded_host();
        assert_eq!(watch.recorded.len(), 1);
        assert!(watch.pending.is_empty());
        assert!(world.log().is_empty());
    }

    #[test]
    fn a_rebuilt_bridge_ends_the_orphaned_session_with_bluez_first_then_the_kernel() {
        let (world, mut watch) = recorded_host();
        world.remove_the_bridge();
        assert_eq!(pass(&mut watch, &world, true).unwrap(), 1);
        // RIG-02 order: BlueZ drops the device, then the kernel session ends.
        assert_eq!(world.log(), ["bluez 02", "kernel 02"]);
        assert!(!world.listed(CLIENT));
        assert!(watch.pending.is_empty());
    }

    #[test]
    fn a_session_bridged_into_the_rebuilt_bridge_is_left_alone() {
        let (world, mut watch) = recorded_host();
        world.remove_the_bridge();
        world.bridge_again("bnep0");
        assert_eq!(pass(&mut watch, &world, true).unwrap(), 0);
        assert!(world.log().is_empty());
        assert!(world.listed(CLIENT));
    }

    #[test]
    fn nothing_is_ended_when_the_bridge_was_not_rebuilt() {
        let (world, mut watch) = recorded_host();
        // A recorded session loses its master, but this pass rebuilt nothing: not touched.
        world.remove_the_bridge();
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert!(world.log().is_empty());
        assert!(world.listed(CLIENT));
    }

    #[test]
    fn a_session_that_was_never_recorded_is_never_ended() {
        let (world, mut watch) = recorded_host();
        // Another client with no master that BlueRoute never saw bridged.
        world.add("bnep1", OTHER, None);
        world.remove_the_bridge();
        assert_eq!(pass(&mut watch, &world, true).unwrap(), 1);
        assert_eq!(world.log(), ["bluez 02", "kernel 02"]);
        assert!(
            world.listed(OTHER),
            "an unrecorded session is not ours to end"
        );
    }

    #[test]
    fn a_release_that_fails_is_retried_on_the_next_pass_without_another_rebuild() {
        let (world, mut watch) = recorded_host();
        world.remove_the_bridge();
        world.bluez_refuses.store(true, Ordering::SeqCst);
        assert!(pass(&mut watch, &world, true).is_err());
        // BlueZ refused, so the kernel session was kept and the client is still found.
        assert!(world.listed(CLIENT));
        assert_eq!(watch.pending.len(), 1);

        world.bluez_refuses.store(false, Ordering::SeqCst);
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 1);
        assert!(!world.listed(CLIENT));
        assert!(watch.pending.is_empty());
        assert_eq!(
            world.log(),
            ["bluez 02", "bluez 02", "kernel 02"],
            "the retry drops the device again, then ends the session"
        );
    }

    #[test]
    fn a_disconnect_that_never_returns_ends_the_pass_and_is_retried() {
        let (world, mut watch) = recorded_host();
        watch.disconnect_limit = Duration::from_millis(100);
        world.remove_the_bridge();
        world.bluez_hangs.store(true, Ordering::SeqCst);
        let started = Instant::now();
        assert!(pass(&mut watch, &world, true).is_err());
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the pass was not bounded"
        );
        // Nothing was ended behind BlueZ's back, and the client is still to be released.
        assert!(world.listed(CLIENT));
        assert_eq!(watch.pending.len(), 1);

        world.bluez_hangs.store(false, Ordering::SeqCst);
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 1);
        assert!(!world.listed(CLIENT));
    }

    #[test]
    fn a_check_that_cannot_read_keeps_the_candidates_for_the_next_pass() {
        let (world, mut watch) = recorded_host();
        world.remove_the_bridge();
        world.master_unreadable.store(true, Ordering::SeqCst);
        assert!(pass(&mut watch, &world, true).is_err());
        assert_eq!(watch.pending.len(), 1, "nothing was dropped unchecked");

        world.master_unreadable.store(false, Ordering::SeqCst);
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 1);
        assert!(!world.listed(CLIENT));
    }

    #[test]
    fn a_retried_client_that_left_in_the_meantime_is_not_released() {
        let (world, mut watch) = recorded_host();
        world.remove_the_bridge();
        world.bluez_refuses.store(true, Ordering::SeqCst);
        assert!(pass(&mut watch, &world, true).is_err());

        // The client's session ends on its own before the retry.
        world.sessions.lock().unwrap().clear();
        world.bluez_refuses.store(false, Ordering::SeqCst);
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert!(watch.pending.is_empty());
        assert_eq!(world.log(), ["bluez 02"], "nothing more was done");
    }

    #[test]
    fn the_record_follows_who_is_bridged_and_a_rebuilt_pass_keeps_it() {
        let (world, mut watch) = recorded_host();
        world.add("bnep1", OTHER, Some(BRIDGE));
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert_eq!(watch.recorded.len(), 2);

        // The first client leaves; the next healthy pass forgets it.
        world
            .sessions
            .lock()
            .unwrap()
            .retain(|(session, _)| session.peer != CLIENT);
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert_eq!(watch.recorded.len(), 1);

        // A rebuilt pass does not overwrite the record with the new bridge's empty ports.
        world.remove_the_bridge();
        assert_eq!(pass(&mut watch, &world, true).unwrap(), 1);
        assert_eq!(watch.recorded.len(), 1);
    }

    #[test]
    fn a_bridge_put_back_by_someone_else_still_has_its_orphans_ended() {
        // RIG-36 in default mode: NetworkManager restored the bridge before the host check ran,
        // so the pass rebuilt nothing. The new kernel index is what shows the bridge was replaced.
        let (world, mut watch) = recorded_host();
        world.replace_the_bridge();
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 1);
        assert_eq!(world.log(), ["bluez 02", "kernel 02"]);
        assert!(!world.listed(CLIENT));
    }

    #[test]
    fn a_bridge_seen_missing_and_then_back_has_its_orphans_ended() {
        let (world, mut watch) = recorded_host();
        world.remove_the_bridge();
        world.bridge_missing.store(true, Ordering::SeqCst);
        // While the bridge is missing nothing is ended and the record is kept.
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert!(world.log().is_empty());
        assert_eq!(
            watch.recorded.len(),
            1,
            "an absent bridge must not erase the record"
        );

        world.bridge_missing.store(false, Ordering::SeqCst);
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 1);
        assert_eq!(world.log(), ["bluez 02", "kernel 02"]);
    }

    #[test]
    fn the_same_bridge_across_passes_is_not_a_replacement() {
        let (world, mut watch) = recorded_host();
        // Same index, a session that lost its master: not a replaced bridge, so not touched.
        world.remove_the_bridge();
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert!(world.log().is_empty());
        assert!(world.listed(CLIENT));
    }

    #[test]
    fn the_first_pass_is_not_a_replacement_whatever_the_index() {
        let world = World::default();
        world.add("bnep0", CLIENT, None);
        world.replacements.store(7, Ordering::SeqCst);
        let mut watch = OrphanWatch::default();
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert!(world.log().is_empty());
        assert!(watch.recorded.is_empty());
    }

    #[test]
    fn a_replacement_is_acted_on_once_and_the_record_is_refreshed_afterwards() {
        let (world, mut watch) = recorded_host();
        world.replace_the_bridge();
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 1);
        // The client reconnects into the new bridge; the next pass records it and ends nothing.
        world.add("bnep1", CLIENT, Some(BRIDGE));
        assert_eq!(pass(&mut watch, &world, false).unwrap(), 0);
        assert_eq!(watch.recorded.len(), 1);
        assert_eq!(
            world.log(),
            ["bluez 02", "kernel 02"],
            "nothing more was done"
        );
    }
}
