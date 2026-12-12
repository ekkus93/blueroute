//! C-01: the production BlueZ advertisement lifecycle (`start_network_advertisement` and
//! `stop_network_advertisement` on the real `BluezBackend`) against a stand-in BlueZ on a private
//! bus. The stand-in owns `org.bluez`, lists one powered adapter with `LEAdvertisingManager1`,
//! and can reject `RegisterAdvertisement`. It also refuses a second registration of the same
//! object, so a duplicate registration shows up as an error.
//!
//! The running-host repair stops the old advertisement and registers again. A registration that
//! BlueZ rejects has already removed the exported local object, so the next repair stops an
//! advertisement whose local object is already gone. That must complete, not fail forever.
//!
//! `BluezBackend::connect_system()` uses the *system* bus. The outer test re-runs this binary
//! with `DBUS_SYSTEM_BUS_ADDRESS` pointed at the private bus from `dbus-run-session` (setting it
//! in-process would need `unsafe`). The child runs each `scenario_*` test one at a time, because
//! each one owns `org.bluez`:
//!
//! ```text
//! dbus-run-session -- cargo test -p blueroute-linux --test advertisement_lifecycle \
//!     --locked -- --ignored
//! ```

use std::collections::HashMap;
use std::fs::File;
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use blueroute_core::{ErrorKind, NetworkId};
use blueroute_linux::{AdapterHandle, BluezBackend, NetworkAdvertisement};
use zbus::connection::Builder;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, interface};

const CHILD: &str = "BLUEROUTE_ADVERTISEMENT_LIFECYCLE_CHILD";
const CHILD_BOUND: Duration = Duration::from_secs(120);
const SCENARIOS: usize = 5;
const ADAPTER: &str = "/org/bluez/hci0";
const NETWORK: [u8; 16] = [0x5a; 16];

type Managed = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

/// What the stand-in BlueZ has been asked and what it holds.
#[derive(Default)]
struct Script {
    /// Reject this many further `RegisterAdvertisement` calls.
    reject: u32,
    /// The advertisement path BlueZ currently has registered.
    registered: Option<String>,
    register_calls: u32,
    unregister_calls: u32,
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Script>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Script> {
        self.0.lock().unwrap()
    }
}

/// BlueZ's own error names, so the backend sees what it would see from `bluetoothd`.
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum BluezError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    AlreadyExists(String),
    DoesNotExist(String),
}

struct ObjectManager;

#[interface(name = "org.freedesktop.DBus.ObjectManager")]
impl ObjectManager {
    fn get_managed_objects(&self) -> Managed {
        let powered = OwnedValue::try_from(zbus::zvariant::Value::from(true)).unwrap();
        let adapter = HashMap::from([("Powered".to_owned(), powered)]);
        HashMap::from([(
            OwnedObjectPath::try_from(ADAPTER).unwrap(),
            HashMap::from([
                ("org.bluez.Adapter1".to_owned(), adapter),
                ("org.bluez.LEAdvertisingManager1".to_owned(), HashMap::new()),
            ]),
        )])
    }
}

struct AdvertisingManager(Shared);

#[interface(name = "org.bluez.LEAdvertisingManager1")]
impl AdvertisingManager {
    fn register_advertisement(
        &self,
        path: OwnedObjectPath,
        _options: HashMap<String, OwnedValue>,
    ) -> Result<(), BluezError> {
        let mut script = self.0.lock();
        script.register_calls += 1;
        if script.reject > 0 {
            script.reject -= 1;
            return Err(BluezError::Failed("rejected by the stand-in".to_owned()));
        }
        if script.registered.is_some() {
            return Err(BluezError::AlreadyExists("already registered".to_owned()));
        }
        script.registered = Some(path.to_string());
        Ok(())
    }

    fn unregister_advertisement(&self, _path: OwnedObjectPath) -> Result<(), BluezError> {
        let mut script = self.0.lock();
        script.unregister_calls += 1;
        if script.registered.take().is_none() {
            return Err(BluezError::DoesNotExist("not registered".to_owned()));
        }
        Ok(())
    }
}

async fn stand_in_bluez(script: &Shared) -> Connection {
    Builder::session()
        .unwrap()
        .name("org.bluez")
        .unwrap()
        .serve_at("/", ObjectManager)
        .unwrap()
        .serve_at(ADAPTER, AdvertisingManager(script.clone()))
        .unwrap()
        .build()
        .await
        .unwrap()
}

/// A scenario runs only in the child, where `DBUS_SYSTEM_BUS_ADDRESS` names the private bus. In
/// the outer process `connect_system()` would reach the real system bus.
fn in_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

fn network() -> NetworkId {
    NetworkId::from_bytes(NETWORK)
}

fn adapter() -> AdapterHandle {
    AdapterHandle::new(ADAPTER).unwrap()
}

/// What the repair does with the advertisement it holds: stop it, then register again.
async fn repair(
    backend: &BluezBackend,
    held: &NetworkAdvertisement,
) -> Result<NetworkAdvertisement, blueroute_core::CoreError> {
    backend.stop_network_advertisement(held.clone()).await?;
    backend
        .start_network_advertisement(adapter(), network())
        .await
}

#[test]
#[ignore = "needs a private bus: run with dbus-run-session"]
fn advertisement_lifecycle_scenarios_over_a_private_bus() {
    if std::env::var_os(CHILD).is_some() {
        return; // the child runs only the scenarios
    }
    let address = std::env::var("DBUS_SESSION_BUS_ADDRESS").expect("run under dbus-run-session");
    let log_path = format!(
        "{}/advertisement_lifecycle_child.log",
        env!("CARGO_TARGET_TMPDIR")
    );
    let log = File::create(&log_path).unwrap();
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--test-threads=1", "scenario_"])
        .env(CHILD, "1")
        .env("DBUS_SYSTEM_BUS_ADDRESS", address)
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if started.elapsed() > CHILD_BOUND {
            child.kill().unwrap();
            child.wait().unwrap();
            let report = std::fs::read_to_string(&log_path).unwrap_or_default();
            panic!("scenarios did not finish within {CHILD_BOUND:?}:\n{report}");
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let report = std::fs::read_to_string(&log_path).unwrap();
    assert!(status.success(), "{report}");
    assert!(
        report.contains(&format!("test result: ok. {SCENARIOS} passed")),
        "expected {SCENARIOS} scenarios to run:\n{report}"
    );
}

/// The reviewed defect: a rejected registration removes the local object, and the next repair's
/// stop then failed on the missing object, so registration was never attempted again.
#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_rejected_registration_then_repair_registers_again() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        let held = backend
            .start_network_advertisement(adapter(), network())
            .await
            .unwrap();

        // BlueZ forgets the advertisement and rejects the next registration (first repair).
        script.lock().registered = None;
        script.lock().reject = 1;
        backend
            .stop_network_advertisement(held.clone())
            .await
            .unwrap();
        let rejected = backend
            .start_network_advertisement(adapter(), network())
            .await
            .expect_err("the stand-in rejects this registration");
        assert_ne!(rejected.kind(), ErrorKind::InvalidState, "{rejected:?}");
        assert_eq!(script.lock().registered, None);

        // The next repair pass stops the advertisement it holds (its local object is already
        // gone) and registers again with the same backend.
        let restored = repair(&backend, &held)
            .await
            .expect("the repair must register again after a rejected registration");
        assert_eq!(restored.network(), network());
        let script = script.lock();
        assert!(script.registered.is_some(), "BlueZ holds the advertisement");
        assert_eq!(script.register_calls, 3);
    });
}

#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_several_rejections_stay_retryable_without_duplicates() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        let held = backend
            .start_network_advertisement(adapter(), network())
            .await
            .unwrap();
        script.lock().registered = None;
        script.lock().reject = 3;
        for attempt in 1..=3 {
            let outcome = repair(&backend, &held).await;
            assert!(outcome.is_err(), "attempt {attempt} is rejected");
            assert_eq!(script.lock().registered, None, "attempt {attempt}");
        }
        repair(&backend, &held).await.expect("the fourth attempt");
        let script = script.lock();
        assert!(script.registered.is_some());
        assert_eq!(script.register_calls, 5, "one registration per attempt");
    });
}

#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_repeated_stop_after_cleanup_is_idempotent() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        let held = backend
            .start_network_advertisement(adapter(), network())
            .await
            .unwrap();
        for _ in 0..3 {
            backend
                .stop_network_advertisement(held.clone())
                .await
                .unwrap();
        }
        assert_eq!(script.lock().registered, None);
        // Stopping did not leave a stale exported object behind: registering works again.
        backend
            .start_network_advertisement(adapter(), network())
            .await
            .unwrap();
    });
}

#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_unchanged_sample_after_repair_adds_no_second_registration() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        backend
            .start_network_advertisement(adapter(), network())
            .await
            .unwrap();
        // A second start must be refused locally: exactly one exported object and registration.
        let again = backend
            .start_network_advertisement(adapter(), network())
            .await
            .expect_err("no duplicate advertisement");
        assert_eq!(again.kind(), ErrorKind::InvalidState);
        let script = script.lock();
        assert_eq!(script.register_calls, 1);
        assert!(script.registered.is_some());
    });
}

#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_real_backend_errors_stay_visible_and_retryable() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        let held = backend
            .start_network_advertisement(adapter(), network())
            .await
            .unwrap();

        // BlueZ goes away: the stop is a real failure, not a completed cleanup.
        bluez.release_name("org.bluez").await.unwrap();
        async_io::Timer::after(Duration::from_millis(300)).await;
        assert!(
            backend
                .stop_network_advertisement(held.clone())
                .await
                .is_err()
        );
        assert!(
            backend
                .start_network_advertisement(adapter(), network())
                .await
                .is_err()
        );

        // BlueZ comes back as a new owner without the registration. The local object is still
        // exported, so the same repair stops it and registers again without a restart.
        let restarted = Shared::default();
        let _bluez = stand_in_bluez(&restarted).await;
        let restored = repair(&backend, &held).await.expect("repair after restart");
        assert_eq!(restored.network(), network());
        assert!(restarted.lock().registered.is_some());
        assert_eq!(restarted.lock().register_calls, 1);
    });
}
