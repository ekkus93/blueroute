//! RIG-28: `BluezLinkChanges` against a stand-in for BlueZ on a private bus. The stand-in owns
//! BlueZ's name and sends the real signals. Changes to the watched peer, its network profile, its
//! adapter, or either object appearing or going away count; another device (such as headphones),
//! another interface and a sender that is not BlueZ do not. Run with `dbus-run-session -- cargo
//! test -p blueroute-linux --test bluez_link_changes -- --ignored`.
use std::collections::HashMap;
use std::time::Duration;

use blueroute_linux::{BluezLinkChanges, PeerHandle};
use zbus::Connection;
use zbus::zvariant::{ObjectPath, Value};

const ADAPTER: &str = "/org/bluez/hci0";
const PEER: &str = "/org/bluez/hci0/dev_50_76_AF_6F_41_F3";
const HEADPHONES: &str = "/org/bluez/hci0/dev_74_75_48_C5_01_38";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";

async fn properties_changed(connection: &Connection, path: &str, interface: &str) {
    let changed: HashMap<&str, Value<'_>> = HashMap::from([("Connected", Value::from(false))]);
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

async fn interfaces_removed(connection: &Connection, object: &str) {
    connection
        .emit_signal(
            None::<&str>,
            "/",
            OBJECT_MANAGER,
            "InterfacesRemoved",
            &(
                ObjectPath::try_from(object).unwrap(),
                vec!["org.bluez.Device1"],
            ),
        )
        .await
        .unwrap();
}

async fn settle() {
    async_io::Timer::after(Duration::from_millis(300)).await;
}

/// Wait (bounded) until a change is reported.
async fn reported(changes: &mut BluezLinkChanges) -> bool {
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
fn changes_to_the_peer_link_are_reported_and_other_bluetooth_activity_is_not() {
    async_io::block_on(async {
        let watcher = Connection::session().await.unwrap();
        let bluez = Connection::session().await.unwrap();
        bluez.request_name("org.bluez").await.unwrap();
        let impostor = Connection::session().await.unwrap();
        let peer = PeerHandle::new(PEER).unwrap();
        let mut changes = BluezLinkChanges::connect(&watcher, &peer).await.unwrap();
        assert!(!changes.take_changed().unwrap(), "nothing has changed yet");

        // Headphones changing, another interface on the peer, a peer change from a sender that
        // is not BlueZ, and the headphones going away: none is a change to this link.
        properties_changed(&bluez, HEADPHONES, "org.bluez.Device1").await;
        properties_changed(&bluez, HEADPHONES, "org.bluez.MediaTransport1").await;
        properties_changed(&bluez, PEER, "org.bluez.MediaControl1").await;
        properties_changed(&impostor, PEER, "org.bluez.Network1").await;
        interfaces_removed(&bluez, HEADPHONES).await;
        settle().await;
        assert!(
            !changes.take_changed().unwrap(),
            "unrelated signals counted as changes"
        );

        // Each real change is reported once, then drained.
        properties_changed(&bluez, PEER, "org.bluez.Network1").await;
        assert!(reported(&mut changes).await, "network profile change");
        settle().await;
        assert!(
            !changes.take_changed().unwrap(),
            "a change was reported twice"
        );

        properties_changed(&bluez, PEER, "org.bluez.Device1").await;
        assert!(reported(&mut changes).await, "device change");

        properties_changed(&bluez, ADAPTER, "org.bluez.Adapter1").await;
        assert!(reported(&mut changes).await, "adapter change");

        interfaces_removed(&bluez, PEER).await;
        assert!(reported(&mut changes).await, "peer removed");

        interfaces_removed(&bluez, ADAPTER).await;
        assert!(reported(&mut changes).await, "adapter removed");
    });
}
