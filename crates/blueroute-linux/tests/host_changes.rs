//! P13-001: `HostChanges` against stand-ins for BlueZ and NetworkManager on a private bus. The
//! stand-ins own the real names and send the real signals. A service restarting (its name
//! changing owner), a NetworkManager profile, device or address change, and an adapter changing,
//! appearing or going away count; a remote Bluetooth device (headphones, a scan result), another
//! interface and a sender that is not the service do not. Run with `dbus-run-session -- cargo
//! test -p blueroute-linux --test host_changes -- --ignored`.
use std::collections::HashMap;
use std::time::Duration;

use blueroute_linux::HostChanges;
use futures_lite::future;
use zbus::Connection;
use zbus::zvariant::{ObjectPath, Value};

const ADAPTER: &str = "/org/bluez/hci0";
const HEADPHONES: &str = "/org/bluez/hci0/dev_74_75_48_C5_01_38";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";

async fn properties_changed(connection: &Connection, path: &str, interface: &str) {
    let changed: HashMap<&str, Value<'_>> = HashMap::from([("Powered", Value::from(false))]);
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

async fn object_signal(connection: &Connection, member: &str, object: &str) {
    let path = ObjectPath::try_from(object).unwrap();
    if member == "InterfacesAdded" {
        let empty: HashMap<&str, Value<'_>> = HashMap::new();
        let interfaces = HashMap::from([("org.bluez.Device1", empty)]);
        connection
            .emit_signal(
                None::<&str>,
                "/",
                OBJECT_MANAGER,
                member,
                &(path, interfaces),
            )
            .await
            .unwrap();
    } else {
        connection
            .emit_signal(
                None::<&str>,
                "/",
                OBJECT_MANAGER,
                member,
                &(path, vec!["org.bluez.Adapter1"]),
            )
            .await
            .unwrap();
    }
}

async fn profile_updated(connection: &Connection) {
    connection
        .emit_signal(
            None::<&str>,
            "/org/freedesktop/NetworkManager/Settings/7",
            "org.freedesktop.NetworkManager.Settings.Connection",
            "Updated",
            &(),
        )
        .await
        .unwrap();
}

/// Whether a change that counts arrives within a short bound.
async fn reported(changes: &mut HostChanges) -> bool {
    let wait = async {
        changes.next_change().await.unwrap();
        true
    };
    let timeout = async {
        async_io::Timer::after(Duration::from_millis(1500)).await;
        false
    };
    future::or(wait, timeout).await
}

async fn settle() {
    async_io::Timer::after(Duration::from_millis(300)).await;
}

#[test]
#[ignore = "needs a private session bus (dbus-run-session)"]
fn service_restarts_and_host_relevant_changes_count_and_other_activity_does_not() {
    async_io::block_on(async {
        let watcher = Connection::session().await.unwrap();
        let bluez = Connection::session().await.unwrap();
        bluez.request_name("org.bluez").await.unwrap();
        let network_manager = Connection::session().await.unwrap();
        network_manager
            .request_name("org.freedesktop.NetworkManager")
            .await
            .unwrap();
        let impostor = Connection::session().await.unwrap();
        let mut changes = HostChanges::connect(&watcher).await.unwrap();

        // Headphones changing, a scan result appearing and going away, another BlueZ interface,
        // an adapter change and a profile edit from senders that are not the services, and an
        // unrelated name changing owner: none counts.
        properties_changed(&bluez, HEADPHONES, "org.bluez.Device1").await;
        object_signal(&bluez, "InterfacesAdded", HEADPHONES).await;
        object_signal(&bluez, "InterfacesRemoved", HEADPHONES).await;
        properties_changed(&bluez, ADAPTER, "org.bluez.Media1").await;
        properties_changed(&impostor, ADAPTER, "org.bluez.Adapter1").await;
        profile_updated(&impostor).await;
        impostor.request_name("org.example.Other").await.unwrap();
        settle().await;
        assert!(!reported(&mut changes).await, "unrelated signals counted");

        // Each real change counts, and a burst is dropped in one go.
        properties_changed(&bluez, ADAPTER, "org.bluez.Adapter1").await;
        assert!(reported(&mut changes).await, "adapter change");
        properties_changed(&bluez, ADAPTER, "org.bluez.Adapter1").await;
        properties_changed(&bluez, ADAPTER, "org.bluez.Adapter1").await;
        settle().await;
        changes.drain().unwrap();
        assert!(!reported(&mut changes).await, "a drained burst came back");

        object_signal(&bluez, "InterfacesRemoved", ADAPTER).await;
        assert!(reported(&mut changes).await, "adapter removed");

        profile_updated(&network_manager).await;
        assert!(reported(&mut changes).await, "profile edit");

        properties_changed(
            &network_manager,
            "/org/freedesktop/NetworkManager/Devices/4",
            "org.freedesktop.NetworkManager.Device",
        )
        .await;
        assert!(reported(&mut changes).await, "device change");

        // A service restarting: its name losing and gaining an owner.
        drop(bluez);
        assert!(reported(&mut changes).await, "BlueZ went away");
        let bluez = Connection::session().await.unwrap();
        bluez.request_name("org.bluez").await.unwrap();
        assert!(reported(&mut changes).await, "BlueZ came back");
        network_manager
            .release_name("org.freedesktop.NetworkManager")
            .await
            .unwrap();
        assert!(reported(&mut changes).await, "NetworkManager went away");
    });
}
