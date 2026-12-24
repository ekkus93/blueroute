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
//! P13-004: the stand-in also lists a second adapter, and can drop the first from its list and
//! answer for it as BlueZ does for a removed object, so a stop on a vanished adapter can be
//! checked to touch only our local object.
//!
//! P6-012: the same stand-in answers the adapter's discovery methods, so the BlueRoute network
//! scan (`start_network_discovery`) can be checked to set its LE filter with an RSSI threshold
//! before it starts scanning, while a plain scan sets none.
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
use blueroute_linux::{AdapterHandle, BluetoothBackend, BluezBackend, NetworkAdvertisement};
use zbus::connection::Builder;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, interface};

const CHILD: &str = "BLUEROUTE_ADVERTISEMENT_LIFECYCLE_CHILD";
const CHILD_BOUND: Duration = Duration::from_secs(120);
const SCENARIOS: usize = 9;
const ADAPTER: &str = "/org/bluez/hci0";
const SECOND_ADAPTER: &str = "/org/bluez/hci1";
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
    /// Reject `SetDiscoveryFilter`.
    reject_filter: bool,
    /// The discovery filter this client set last.
    filter: Option<HashMap<String, OwnedValue>>,
    /// Adapter discovery calls, in order.
    discovery_calls: Vec<&'static str>,
    /// Adapters removed from BlueZ: not listed, and their objects answer `UnknownObject`.
    removed: Vec<&'static str>,
    /// `ActiveInstances` cannot be read (an older BlueZ without the property).
    instances_unreadable: bool,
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
    InvalidArguments(String),
}

struct ObjectManager(Shared);

#[interface(name = "org.freedesktop.DBus.ObjectManager")]
impl ObjectManager {
    fn get_managed_objects(&self) -> Managed {
        let removed = self.0.lock().removed.clone();
        [ADAPTER, SECOND_ADAPTER]
            .into_iter()
            .filter(|path| !removed.contains(path))
            .map(|path| {
                let powered = OwnedValue::try_from(zbus::zvariant::Value::from(true)).unwrap();
                let adapter = HashMap::from([("Powered".to_owned(), powered)]);
                (
                    OwnedObjectPath::try_from(path).unwrap(),
                    HashMap::from([
                        ("org.bluez.Adapter1".to_owned(), adapter),
                        ("org.bluez.LEAdvertisingManager1".to_owned(), HashMap::new()),
                    ]),
                )
            })
            .collect()
    }
}

/// What BlueZ answers on the object path of an adapter it has removed.
fn removed_adapter() -> BluezError {
    BluezError::ZBus(zbus::Error::FDO(Box::new(zbus::fdo::Error::UnknownObject(
        "the adapter was removed".to_owned(),
    ))))
}

struct AdvertisingManager(Shared, &'static str);

#[interface(name = "org.bluez.LEAdvertisingManager1")]
impl AdvertisingManager {
    /// BlueZ's count of registered advertising instances.
    #[zbus(property)]
    fn active_instances(&self) -> zbus::fdo::Result<u8> {
        let script = self.0.lock();
        if script.instances_unreadable {
            return Err(zbus::fdo::Error::Failed("not supported".to_owned()));
        }
        Ok(u8::from(script.registered.is_some()))
    }

    fn register_advertisement(
        &self,
        path: OwnedObjectPath,
        _options: HashMap<String, OwnedValue>,
    ) -> Result<(), BluezError> {
        let mut script = self.0.lock();
        if script.removed.contains(&self.1) {
            return Err(removed_adapter());
        }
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
        if script.removed.contains(&self.1) {
            return Err(removed_adapter());
        }
        if script.registered.take().is_none() {
            return Err(BluezError::DoesNotExist("not registered".to_owned()));
        }
        Ok(())
    }
}

struct Adapter(Shared);

#[interface(name = "org.bluez.Adapter1")]
impl Adapter {
    fn set_discovery_filter(&self, filter: HashMap<String, OwnedValue>) -> Result<(), BluezError> {
        let mut script = self.0.lock();
        script.discovery_calls.push("SetDiscoveryFilter");
        if script.reject_filter {
            return Err(BluezError::InvalidArguments(
                "rejected by the stand-in".to_owned(),
            ));
        }
        script.filter = Some(filter);
        Ok(())
    }

    fn start_discovery(&self) {
        self.0.lock().discovery_calls.push("StartDiscovery");
    }

    fn stop_discovery(&self) {
        self.0.lock().discovery_calls.push("StopDiscovery");
    }
}

async fn stand_in_bluez(script: &Shared) -> Connection {
    Builder::session()
        .unwrap()
        .name("org.bluez")
        .unwrap()
        .serve_at("/", ObjectManager(script.clone()))
        .unwrap()
        .serve_at(ADAPTER, AdvertisingManager(script.clone(), ADAPTER))
        .unwrap()
        .serve_at(
            SECOND_ADAPTER,
            AdvertisingManager(script.clone(), SECOND_ADAPTER),
        )
        .unwrap()
        .serve_at(ADAPTER, Adapter(script.clone()))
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

/// P6-012: a BlueRoute network scan sets its filter (LE only, an int16 RSSI threshold of -127)
/// before it starts, so the kernel turns the controller's duplicate filter off. A plain scan, as
/// pairing and peer discovery use, sets no filter.
#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_a_network_scan_filters_before_it_starts_and_a_plain_scan_does_not() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        backend.start_network_discovery(adapter()).await.unwrap();
        backend.stop_discovery(adapter()).await.unwrap();
        {
            let script = script.lock();
            assert_eq!(
                script.discovery_calls,
                ["SetDiscoveryFilter", "StartDiscovery", "StopDiscovery"]
            );
            let filter = script.filter.as_ref().expect("the scan set a filter");
            assert_eq!(filter.len(), 2, "{filter:?}");
            let transport = String::try_from(filter["Transport"].try_clone().unwrap()).unwrap();
            assert_eq!(transport, "le");
            let rssi = i16::try_from(filter["RSSI"].try_clone().unwrap()).unwrap();
            assert_eq!(rssi, -127);
        }

        {
            let mut script = script.lock();
            script.discovery_calls.clear();
            script.filter = None;
        }
        let plain = BluezBackend::connect_system().await.unwrap();
        plain.start_discovery(adapter()).await.unwrap();
        let script = script.lock();
        assert_eq!(script.discovery_calls, ["StartDiscovery"]);
        assert!(script.filter.is_none());
    });
}

/// P6-012: a filter BlueZ rejects is reported, and no unfiltered scan is started in its place.
#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_a_rejected_scan_filter_is_reported_and_starts_no_scan() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        script.lock().reject_filter = true;
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        let error = backend
            .start_network_discovery(adapter())
            .await
            .expect_err("the stand-in rejects the filter");
        assert_eq!(
            error.message(),
            "failed to set the Bluetooth discovery filter"
        );
        assert!(
            error
                .diagnostic()
                .unwrap_or_default()
                .contains("InvalidArguments"),
            "{error:?}"
        );
        assert_eq!(script.lock().discovery_calls, ["SetDiscoveryFilter"]);
    });
}

/// P13-004: the advertisement's adapter is removed (hci0 replaced by hci1), and BlueZ drops the
/// registration with it. Stopping must not fail on the vanished adapter: it removes only our
/// local object, without asking BlueZ, and the advertisement then registers on hci1.
#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_an_advertisement_on_a_removed_adapter_stops_locally_and_moves() {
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
        {
            let mut script = script.lock();
            script.removed.push(ADAPTER);
            script.registered = None;
        }
        backend
            .stop_network_advertisement(held)
            .await
            .expect("a stop on a removed adapter must complete");
        assert_eq!(script.lock().unregister_calls, 0, "BlueZ was not asked");

        let second = AdapterHandle::new(SECOND_ADAPTER).unwrap();
        let moved = backend
            .start_network_advertisement(second.clone(), network())
            .await
            .expect("the local object is gone, so hci1 can register it");
        assert_eq!(moved.adapter(), &second);
        assert!(script.lock().registered.is_some());
    });
}

/// B: the host can ask BlueZ whether any advertising instance is active. Registered: yes. After
/// BlueZ loses it: no. A BlueZ that cannot answer gives `None`, never a failure.
#[test]
#[ignore = "run by advertisement_lifecycle_scenarios_over_a_private_bus"]
fn scenario_active_instances_follow_the_registration_and_an_unreadable_count_is_unknown() {
    if !in_child() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        assert_eq!(
            backend.advertising_instances_active(&adapter()).await,
            Some(false)
        );
        backend
            .start_network_advertisement(adapter(), network())
            .await
            .unwrap();
        assert_eq!(
            backend.advertising_instances_active(&adapter()).await,
            Some(true)
        );
        script.lock().registered = None; // BlueZ lost it
        assert_eq!(
            backend.advertising_instances_active(&adapter()).await,
            Some(false)
        );
        script.lock().instances_unreadable = true;
        assert_eq!(backend.advertising_instances_active(&adapter()).await, None);
    });
}
