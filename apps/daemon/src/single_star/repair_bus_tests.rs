//! C-01-04: the daemon's running-host repair (`reassert_bluetooth`) driving the real
//! `BluezBackend` against a stand-in BlueZ on a private bus. The stand-in owns `org.bluez`, lists
//! one powered adapter whose `UUIDs` include NAP, and serves `LEAdvertisingManager1`, which can
//! reject `RegisterAdvertisement` and refuses a duplicate registration.
//!
//! The NAP is listed throughout: the repair's NAP step needs a real Linux bridge, which a test
//! cannot create. The first rejection is produced with the same backend calls that step makes
//! (stop, then a rejected start). From there the real repair entry point runs: it must stop an
//! advertisement whose local object the rejection already removed, register again, and settle.
//!
//! `BluezBackend::connect_system()` uses the system bus, so the outer test re-runs this binary
//! with `DBUS_SYSTEM_BUS_ADDRESS` pointed at the private bus from `dbus-run-session`:
//!
//! ```text
//! dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- --ignored --exact \
//!     single_star::repair_bus_tests::repair_entry_point_recovers_the_advertisement_over_a_private_bus
//! ```

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use blueroute_core::NetworkId;
use blueroute_linux::{AdapterHandle, BluezBackend, NetworkInterfaceHandle};
use zbus::connection::Builder;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, interface};

use super::{BluetoothHosting, reassert_bluetooth};

const CHILD: &str = "BLUEROUTE_REPAIR_BUS_CHILD";
const CHILD_BOUND: Duration = Duration::from_secs(120);
const ADAPTER: &str = "/org/bluez/hci0";
const NAP_UUID: &str = "00001116-0000-1000-8000-00805f9b34fb";
const SCENARIO: &str =
    "single_star::repair_bus_tests::scenario_rejected_then_repaired_through_reassert";

type Managed = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

#[derive(Default)]
struct Script {
    reject: u32,
    registered: Option<String>,
    register_calls: u32,
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Script>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Script> {
        self.0.lock().unwrap()
    }
}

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
        HashMap::from([(
            OwnedObjectPath::try_from(ADAPTER).unwrap(),
            HashMap::from([
                (
                    "org.bluez.Adapter1".to_owned(),
                    HashMap::from([("Powered".to_owned(), powered)]),
                ),
                ("org.bluez.NetworkServer1".to_owned(), HashMap::new()),
                ("org.bluez.LEAdvertisingManager1".to_owned(), HashMap::new()),
            ]),
        )])
    }
}

struct Adapter;

#[interface(name = "org.bluez.Adapter1")]
impl Adapter {
    #[zbus(property)]
    fn powered(&self) -> bool {
        true
    }

    #[zbus(property, name = "UUIDs")]
    fn uuids(&self) -> Vec<String> {
        vec![NAP_UUID.to_owned()]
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
        if self.0.lock().registered.take().is_none() {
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
        .serve_at(ADAPTER, Adapter)
        .unwrap()
        .serve_at(ADAPTER, AdvertisingManager(script.clone()))
        .unwrap()
        .build()
        .await
        .unwrap()
}

#[test]
#[ignore = "needs a private bus: run with dbus-run-session"]
fn repair_entry_point_recovers_the_advertisement_over_a_private_bus() {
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

/// Same owner and adapter, NAP listed, the advertisement rejected once: the repair entry point
/// stops the advertisement whose local object is already gone, registers again, and settles with
/// one registration. Runs only in the child, where the system bus is the private one.
#[test]
#[ignore = "run by repair_entry_point_recovers_the_advertisement_over_a_private_bus"]
fn scenario_rejected_then_repaired_through_reassert() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _bluez = stand_in_bluez(&script).await;
        let backend = BluezBackend::connect_system().await.unwrap();
        let adapter = AdapterHandle::new(ADAPTER).unwrap();
        let network = NetworkId::from_bytes([0x5b; 16]);
        let bridge = NetworkInterfaceHandle::new("brb-5b5b5b5b").unwrap();
        let owner = backend.service_owner().await.unwrap();
        let held = backend
            .start_network_advertisement(adapter.clone(), network)
            .await
            .unwrap();

        // An earlier pass re-registered the NAP, then BlueZ rejected the advertisement: the
        // backend removed its local object and the host is recorded as not advertised.
        script.lock().registered = None;
        script.lock().reject = 1;
        backend
            .stop_network_advertisement(held.clone())
            .await
            .unwrap();
        backend
            .start_network_advertisement(adapter.clone(), network)
            .await
            .expect_err("the stand-in rejects this registration");
        let incomplete = BluetoothHosting {
            adapter: adapter.clone(),
            advertisement: held,
            advertised: false,
            bluez_owner: owner.clone(),
        };

        // The next running check, through the real repair entry point.
        let (repaired, result) = reassert_bluetooth(
            &backend,
            network,
            &bridge,
            &incomplete,
            false,
            owner.clone(),
        )
        .await;
        assert!(
            result.as_ref().is_ok_and(|changed| *changed),
            "the repair must register again: {result:?}"
        );
        assert!(repaired.advertised);
        assert_eq!(repaired.adapter, adapter);
        assert_eq!(repaired.bluez_owner, owner);
        {
            let script = script.lock();
            assert!(script.registered.is_some(), "BlueZ holds the advertisement");
            assert_eq!(script.register_calls, 3, "initial, rejected, repaired");
        }

        // An unchanged sample: nothing more to do, no second registration.
        let (_, settled) =
            reassert_bluetooth(&backend, network, &bridge, &repaired, false, owner).await;
        assert!(!settled.unwrap());
        assert_eq!(script.lock().register_calls, 3);
    });
}
