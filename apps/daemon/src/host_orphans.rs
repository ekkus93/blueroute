//! Healing the clients a removed bridge orphaned (P9-004 RIG-36).
//!
//! When a host's own bridge is removed under a connected client, the running host check rebuilds
//! the bridge and its address, but the client's kernel BNEP session survives with no master: its
//! link looks up to the client and leads nowhere, so the client never reconnects. The rebuilt
//! bridge's ports cannot prove whose session that is, so the host records the clients bridged
//! into its bridge on every healthy pass, and after a pass that rebuilt the bridge it ends the
//! recorded clients' sessions that survived with no master. The client's link then drops and its
//! own reconnect logic connects again, into the new bridge.
//!
//! Only a session BlueRoute recorded as bridged into this network's own bridge, still listed as a
//! NAP session of the same peer on the same interface with no master, is ever ended
//! (`blueroute_linux::orphaned_clients`). Ending follows RIG-02: BlueZ drops the device first,
//! then the kernel session ends ([`release_clients`]). A release that fails is retried on the
//! next pass, without waiting for another rebuilt bridge.

use blueroute_core::CoreError;
use blueroute_linux::{
    BnepControl, BridgedClient, NetworkInterfaceHandle, RecordedClient, orphaned_clients,
    recorded_clients,
};

use crate::client_leave::{DeviceDisconnect, release_clients};

/// What a running host remembers between passes of its check.
#[derive(Default)]
pub(crate) struct OrphanWatch {
    /// The clients bridged into the bridge at the last pass that did not rebuild it.
    recorded: Vec<RecordedClient>,
    /// Clients found orphaned, or that could not be checked, and not yet released.
    pending: Vec<RecordedClient>,
}

impl OrphanWatch {
    /// One pass of the running host check. `rebuilt` is true when this pass recreated the bridge.
    /// Returns how many clients were released. An error leaves what still has to be done pending,
    /// so the next pass resumes there.
    pub(crate) async fn pass(
        &mut self,
        control: &dyn BnepControl,
        bluez: Option<&dyn DeviceDisconnect>,
        bridge: &NetworkInterfaceHandle,
        rebuilt: bool,
    ) -> Result<usize, CoreError> {
        if rebuilt {
            // The ports of the new bridge prove nothing, so the record decides who to look at.
            for entry in &self.recorded {
                if !self.pending.contains(entry) {
                    self.pending.push(entry.clone());
                }
            }
        }
        let released = self.release_pending(control, bluez).await;
        if rebuilt {
            // Keep the record until a healthy pass records who is bridged into the new bridge.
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
        let released = release_clients(control, &clients, bluez).await?;
        self.pending.clear();
        Ok(released)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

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
        master_unreadable: AtomicBool,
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
                if self.bluez_refuses.load(Ordering::SeqCst) {
                    return Err(CoreError::new(ErrorKind::PanFailure, "BlueZ refused"));
                }
                Ok(())
            })
        }
    }

    fn pass(watch: &mut OrphanWatch, world: &World, rebuilt: bool) -> Result<usize, CoreError> {
        block_on(watch.pass(world, Some(world), &bridge(), rebuilt))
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
}
