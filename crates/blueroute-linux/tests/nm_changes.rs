//! RIG-27: `NetworkManagerChanges` against a stand-in for NetworkManager on a private bus. The
//! stand-in owns NetworkManager's name and sends the real change signals; a sender that does not
//! own the name, and Wi-Fi access point updates, are not changes. Run with `dbus-run-session --
//! cargo test -p blueroute-linux --test nm_changes -- --ignored`.
use std::collections::HashMap;
use std::time::Duration;

use blueroute_linux::NetworkManagerChanges;
use zbus::Connection;
use zbus::zvariant::{ObjectPath, Value};

const DEVICE_PATH: &str = "/org/freedesktop/NetworkManager/Devices/1";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";

async fn properties_changed(connection: &Connection, path: &str, interface: &str) {
    let changed: HashMap<&str, Value<'_>> = HashMap::from([("State", Value::from(100_u32))]);
    connection
        .emit_signal(
            None::<&str>,
            path,
            PROPERTIES,
            "PropertiesChanged",
            &(interface, changed, Vec::<&str>::new()),
        )
        .await
        .unwrap();
}

async fn settle() {
    async_io::Timer::after(Duration::from_millis(300)).await;
}

/// Wait (bounded) until a change is reported.
async fn reported(changes: &mut NetworkManagerChanges) -> bool {
    for _ in 0..50 {
        if changes.take_changed().unwrap() {
            return true;
        }
        async_io::Timer::after(Duration::from_millis(20)).await;
    }
    false
}

#[test]
#[ignore = "needs a private session bus (dbus-run-session)"]
fn networkmanager_changes_are_reported_and_other_signals_are_not() {
    async_io::block_on(async {
        let watcher = Connection::session().await.unwrap();
        let nm = Connection::session().await.unwrap();
        nm.request_name("org.freedesktop.NetworkManager")
            .await
            .unwrap();
        let impostor = Connection::session().await.unwrap();
        let mut changes = NetworkManagerChanges::connect(&watcher).await.unwrap();
        assert!(!changes.take_changed().unwrap(), "nothing has changed yet");

        // A device change from a sender that is not NetworkManager, and a Wi-Fi access point
        // update from NetworkManager itself: neither is a change.
        properties_changed(
            &impostor,
            DEVICE_PATH,
            "org.freedesktop.NetworkManager.Device",
        )
        .await;
        properties_changed(
            &nm,
            "/org/freedesktop/NetworkManager/AccessPoint/7",
            "org.freedesktop.NetworkManager.AccessPoint",
        )
        .await;
        settle().await;
        assert!(
            !changes.take_changed().unwrap(),
            "ignored signals counted as changes"
        );

        // Each kind of real change is reported once, then drained.
        properties_changed(&nm, DEVICE_PATH, "org.freedesktop.NetworkManager.Device").await;
        assert!(reported(&mut changes).await, "device change");
        settle().await;
        assert!(
            !changes.take_changed().unwrap(),
            "a change was reported twice"
        );

        properties_changed(
            &nm,
            "/org/freedesktop/NetworkManager/IP4Config/3",
            "org.freedesktop.NetworkManager.IP4Config",
        )
        .await;
        assert!(reported(&mut changes).await, "IPv4 address change");

        properties_changed(
            &nm,
            "/org/freedesktop/NetworkManager/ActiveConnection/2",
            "org.freedesktop.NetworkManager.Connection.Active",
        )
        .await;
        assert!(reported(&mut changes).await, "active connection change");

        let profile = ObjectPath::try_from("/org/freedesktop/NetworkManager/Settings/9").unwrap();
        nm.emit_signal(
            None::<&str>,
            "/org/freedesktop/NetworkManager/Settings",
            "org.freedesktop.NetworkManager.Settings",
            "ConnectionAdded",
            &(profile,),
        )
        .await
        .unwrap();
        assert!(reported(&mut changes).await, "profile added");

        nm.emit_signal(
            None::<&str>,
            "/org/freedesktop/NetworkManager/Settings/9",
            "org.freedesktop.NetworkManager.Settings.Connection",
            "Updated",
            &(),
        )
        .await
        .unwrap();
        assert!(reported(&mut changes).await, "profile updated");

        // A burst far larger than the queue is reported and then fully drained without hanging.
        for _ in 0..200 {
            properties_changed(&nm, DEVICE_PATH, "org.freedesktop.NetworkManager.Device").await;
        }
        assert!(reported(&mut changes).await, "burst");
        let mut drained = false;
        for _ in 0..50 {
            settle().await;
            if !changes.take_changed().unwrap() {
                drained = true;
                break;
            }
        }
        assert!(drained, "the burst never drained");
    });
}
