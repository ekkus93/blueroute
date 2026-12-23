//! RIG-36 part 3: the running host's orphan healing driving the real `BluezBackend` against a
//! stand-in BlueZ on a private bus, with a stand-in kernel BNEP table that knows each session's
//! bridge. The host records its clients, its bridge is replaced (a new kernel index, every port
//! loses its master), and the clients that did not get bridged again are released: BlueZ drops
//! the device first, then the kernel session ends.
//!
//! `BluezBackend::connect_system()` uses the system bus, so the outer test re-runs this binary
//! with `DBUS_SYSTEM_BUS_ADDRESS` pointed at the private bus from `dbus-run-session`:
//!
//! ```text
//! dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- --ignored --exact \
//!     host_orphans::bus_tests::a_replaced_bridge_frees_its_orphaned_clients_over_a_private_bus
//! ```

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blueroute_core::CoreError;
use blueroute_linux::{
    BNEP_ROLE_NAP, BluezBackend, BnepControl, BnepSession, NetworkInterfaceHandle,
};

use super::OrphanWatch;
use crate::topology_actuator::host_bus_tests::{Calls, radio, stand_in_bluez};

const CHILD: &str = "BLUEROUTE_HOST_ORPHANS_BUS_CHILD";
const CHILD_BOUND: Duration = Duration::from_secs(120);
const SCENARIO: &str = "host_orphans::bus_tests::scenario_a_replaced_bridge_frees_its_clients";
const BRIDGE: &str = "brb-stand-in";

/// A NAP session with the bridge it is a port of, if any.
type Port = (BnepSession, Option<String>);

/// The kernel's BNEP table.
#[derive(Clone, Default)]
struct StandInKernel {
    sessions: Arc<Mutex<Vec<Port>>>,
    calls: Calls,
}

impl StandInKernel {
    fn bridged(&self, value: u8) {
        let mut sessions = self.sessions.lock().unwrap();
        let interface = format!("bnep{}", sessions.len());
        sessions.push((
            BnepSession {
                interface,
                peer: radio(value),
                role: BNEP_ROLE_NAP,
            },
            Some(BRIDGE.to_owned()),
        ));
    }

    /// The bridge is removed and recreated: every port loses its master.
    fn replace_the_bridge(&self) {
        for (_, master) in self.sessions.lock().unwrap().iter_mut() {
            *master = None;
        }
    }

    /// BlueZ bridging a client's session into the new bridge.
    fn bridge_again(&self, value: u8) {
        for (session, master) in self.sessions.lock().unwrap().iter_mut() {
            if session.peer == radio(value) {
                *master = Some(BRIDGE.to_owned());
            }
        }
    }

    fn listed(&self) -> Vec<[u8; 6]> {
        let sessions = self.sessions.lock().unwrap();
        sessions.iter().map(|(session, _)| session.peer).collect()
    }
}

impl BnepControl for StandInKernel {
    fn bridge_ports(&self, _bridge: &NetworkInterfaceHandle) -> Result<Vec<String>, CoreError> {
        let sessions = self.sessions.lock().unwrap();
        Ok(sessions
            .iter()
            .filter(|(_, master)| master.as_deref() == Some(BRIDGE))
            .map(|(session, _)| session.interface.clone())
            .collect())
    }
    fn port_adapter(&self, _port: &str) -> Result<String, CoreError> {
        Ok("hci0".to_owned())
    }
    fn port_master(&self, port: &str) -> Result<Option<String>, CoreError> {
        let sessions = self.sessions.lock().unwrap();
        Ok(sessions
            .iter()
            .find(|(session, _)| session.interface == port)
            .and_then(|(_, master)| master.clone()))
    }
    fn sessions(&self) -> Result<Vec<BnepSession>, CoreError> {
        let sessions = self.sessions.lock().unwrap();
        Ok(sessions
            .iter()
            .map(|(session, _)| session.clone())
            .collect())
    }
    fn disconnect(&self, peer: [u8; 6]) -> Result<(), CoreError> {
        let mut calls = self.calls.0.lock().unwrap();
        calls.push(format!("end session {}", peer[5]));
        self.sessions
            .lock()
            .unwrap()
            .retain(|(session, _)| session.peer != peer);
        Ok(())
    }
}

#[test]
#[ignore = "needs a private bus: run with dbus-run-session"]
fn a_replaced_bridge_frees_its_orphaned_clients_over_a_private_bus() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("run under dbus-run-session");
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", SCENARIO])
        .env(CHILD, "1")
        .env("DBUS_SYSTEM_BUS_ADDRESS", address)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > CHILD_BOUND {
            child.kill().unwrap();
            panic!("the scenario did not finish within {CHILD_BOUND:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let output = child.wait_with_output().unwrap();
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{report}");
    assert!(report.contains("test result: ok. 1 passed"), "{report}");
}

/// Clients 3 and 4 are bridged. The bridge is replaced by someone else (a new kernel index),
/// client 4 is bridged into the new bridge again, client 3 is not. Only client 3 is released:
/// BlueZ is asked to drop it first, then its kernel session ends; client 4 is left alone. Runs
/// only in the child, where the system bus is the private one.
#[test]
#[ignore = "run by a_replaced_bridge_frees_its_orphaned_clients_over_a_private_bus"]
fn scenario_a_replaced_bridge_frees_its_clients() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    async_io::block_on(async {
        let calls = Calls::default();
        let _bluez = stand_in_bluez(&calls, &[3, 4]).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        let kernel = StandInKernel {
            calls: calls.clone(),
            ..StandInKernel::default()
        };
        kernel.bridged(3);
        kernel.bridged(4);
        let bridge = NetworkInterfaceHandle::new(BRIDGE).unwrap();
        let mut watch = OrphanWatch::default();

        // A healthy pass records who is bridged in; nothing is released.
        let released = watch
            .pass(&kernel, Some(&backend), &bridge, false, Some(10))
            .await
            .unwrap();
        assert_eq!(released, 0);
        assert!(calls.0.lock().unwrap().is_empty());

        // The bridge comes back with a new index, and only client 4 is bridged into it.
        kernel.replace_the_bridge();
        kernel.bridge_again(4);
        let released = watch
            .pass(&kernel, Some(&backend), &bridge, false, Some(11))
            .await
            .unwrap();
        assert_eq!(released, 1);
        assert_eq!(
            *calls.0.lock().unwrap(),
            ["disconnect 3", "end session 3"],
            "BlueZ drops the device first, then the kernel session ends"
        );
        assert_eq!(kernel.listed(), [radio(4)], "client 4 was left alone");

        // Nothing is left to do on the next pass.
        let released = watch
            .pass(&kernel, Some(&backend), &bridge, false, Some(11))
            .await
            .unwrap();
        assert_eq!(released, 0);
        assert_eq!(calls.0.lock().unwrap().len(), 2);
    });
}
