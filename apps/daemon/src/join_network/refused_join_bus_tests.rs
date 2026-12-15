//! P6-011: a join refused because the client's BlueZ record of the host lacks its network service
//! (RIG-21) must not block later joins. The real join coordinator and `LinuxJoinRuntime` (gate
//! opened for the test) drive the real `BluezBackend` and `NetworkManagerBackend` against stand-in
//! BlueZ and NetworkManager services on a private bus.
//!
//! The stand-in answers like the real BlueZ on the rig: the host's device object lists services
//! without NAP, and a read of its `org.bluez.Network1` properties is refused with
//! `org.freedesktop.DBus.Error.InvalidArgs` "No such interface 'org.bluez.Network1'". zbus's own
//! object server would answer `UnknownInterface`, which the code already understood, so the
//! stand-in handles raw method calls itself. NetworkManager lists no devices and no profiles.
//!
//! The backends use the system bus, so the outer test re-runs this binary with
//! `DBUS_SYSTEM_BUS_ADDRESS` pointed at the private bus from `dbus-run-session`:
//!
//! ```text
//! dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- --ignored --exact \
//!     join_network::refused_join_bus_tests::a_refused_join_does_not_block_the_next_over_a_private_bus
//! ```

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use blueroute_core::{CoreError, NetworkId};
use blueroute_linux::{NetworkMembershipStore, PeerHandle};
use blueroute_protocol::peer_pin::SpkiSha256;
use futures_lite::StreamExt;
use zbus::Connection;
use zbus::message::Type;
use zbus::zvariant::{OwnedObjectPath, Value};

use super::{
    JoinNetworkFuture, JoinNetworkOperations, LinuxJoinRuntime, TransactionalJoinNetworkOperations,
};
use crate::{PeerLocator, PendingJoinHost, PendingJoinOperations, PendingJoinStore};

const CHILD: &str = "BLUEROUTE_REFUSED_JOIN_BUS_CHILD";
const CHILD_BOUND: Duration = Duration::from_secs(120);
const SCENARIO: &str =
    "join_network::refused_join_bus_tests::scenario_refused_joins_then_an_admitted_join";
const HOST: &str = "/org/bluez/hci0/dev_AA_00_00_00_00_01";
const NAP_UUID: &str = "00001116-0000-1000-8000-00805f9b34fb";
const GUARD_HELD: &str = "another BlueRoute join operation is already in progress";
const NO_NETWORK_SERVICE: &str = "does not include its network service";

#[derive(Default)]
struct Script {
    /// The host's cached services include NAP (after pairing again).
    offers_nap: bool,
    /// Reads of the host's `Network1` properties, refused or answered.
    network_reads: u32,
    /// NetworkManager profile listings (the retired check's first observation).
    profile_listings: u32,
    /// Calls the stand-in does not implement, by `interface.member`.
    unhandled: Vec<String>,
}

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Script>>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Script> {
        self.0.lock().unwrap()
    }
}

/// Owns `org.bluez` and `org.freedesktop.NetworkManager` on the private bus and answers raw
/// method calls; no object server, so nothing else replies.
async fn stand_in(script: Shared) -> Connection {
    let connection = Connection::system().await.unwrap();
    connection.request_name("org.bluez").await.unwrap();
    connection
        .request_name("org.freedesktop.NetworkManager")
        .await
        .unwrap();
    let serving = connection.clone();
    std::thread::spawn(move || async_io::block_on(serve(serving, script)));
    connection
}

async fn serve(connection: Connection, script: Shared) {
    let mut stream = zbus::MessageStream::from(&connection);
    while let Some(Ok(message)) = stream.next().await {
        if message.message_type() != Type::MethodCall {
            continue;
        }
        let header = message.header();
        let path = header
            .path()
            .map(|p| p.as_str().to_owned())
            .unwrap_or_default();
        let interface = header
            .interface()
            .map(|i| i.as_str().to_owned())
            .unwrap_or_default();
        let member = header
            .member()
            .map(|m| m.as_str().to_owned())
            .unwrap_or_default();
        let sent = match (path.as_str(), interface.as_str(), member.as_str()) {
            (HOST, "org.freedesktop.DBus.Properties", "Get") => {
                let (target, property): (String, String) = message.body().deserialize().unwrap();
                match target.as_str() {
                    "org.bluez.Device1" if property == "UUIDs" => {
                        let mut uuids = vec!["0000110e-0000-1000-8000-00805f9b34fb".to_owned()];
                        if script.lock().offers_nap {
                            uuids.push(NAP_UUID.to_owned());
                        }
                        connection.reply(&header, &Value::from(uuids)).await
                    }
                    "org.bluez.Network1" => {
                        let offers_nap = {
                            let mut script = script.lock();
                            script.network_reads += 1;
                            script.offers_nap
                        };
                        if offers_nap {
                            // Network service present, no link: `Connected` is false.
                            connection.reply(&header, &Value::from(false)).await
                        } else {
                            // What the real BlueZ answers for a device without Network1.
                            connection
                                .reply_error(
                                    &header,
                                    "org.freedesktop.DBus.Error.InvalidArgs",
                                    &"No such interface 'org.bluez.Network1'",
                                )
                                .await
                        }
                    }
                    _ => unknown(&connection, &header, &script, &interface, &member).await,
                }
            }
            ("/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager", "GetDevices") => {
                connection
                    .reply(&header, &Vec::<OwnedObjectPath>::new())
                    .await
            }
            (
                "/org/freedesktop/NetworkManager/Settings",
                "org.freedesktop.NetworkManager.Settings",
                "ListConnections",
            ) => {
                script.lock().profile_listings += 1;
                connection
                    .reply(&header, &Vec::<OwnedObjectPath>::new())
                    .await
            }
            _ => unknown(&connection, &header, &script, &interface, &member).await,
        };
        sent.unwrap();
    }
}

async fn unknown(
    connection: &Connection,
    header: &zbus::message::Header<'_>,
    script: &Shared,
    interface: &str,
    member: &str,
) -> zbus::Result<()> {
    script
        .lock()
        .unhandled
        .push(format!("{interface}.{member}"));
    connection
        .reply_error(
            header,
            "org.freedesktop.DBus.Error.UnknownMethod",
            &"not implemented by the stand-in",
        )
        .await
}

/// The device the join should try, as the BlueZ locator would report it.
struct FixedLocator;

impl PeerLocator for FixedLocator {
    fn locate(&self, _network: NetworkId) -> JoinNetworkFuture<'_, PeerHandle> {
        Box::pin(async { Ok(PeerHandle::new(HOST).unwrap()) })
    }
}

fn message(result: Result<(), CoreError>) -> String {
    result
        .expect_err("no join can complete against the stand-ins")
        .to_string()
}

#[test]
#[ignore = "needs a private bus: run with dbus-run-session"]
fn a_refused_join_does_not_block_the_next_over_a_private_bus() {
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

/// Three joins refused by the network-service check, each with that message and never the join
/// guard's; then, with the host's record including NAP, a fourth join is admitted past the check
/// and gets as far as NetworkManager, and a fifth is admitted after that one fails. No daemon
/// restart in between. Runs only in the child.
#[test]
#[ignore = "run by a_refused_join_does_not_block_the_next_over_a_private_bus"]
fn scenario_refused_joins_then_an_admitted_join() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    async_io::block_on(async {
        let script = Shared::default();
        let _stand_in = stand_in(script.clone()).await;
        let temp = tempfile::Builder::new()
            .prefix("blueroute-p6-011-")
            .tempdir()
            .unwrap();
        let root = temp.path().join("state");
        std::fs::create_dir_all(&root).unwrap();
        let network = NetworkId::from_bytes([0x61; 16]);
        let pending = Arc::new(PendingJoinOperations::new(
            NetworkMembershipStore::new(root.join("memberships-v1")),
            PendingJoinStore::new(root.join("pending")),
        ));
        let key = SpkiSha256::from_verified_certificate_digest([0x61; 32]).unwrap();
        pending
            .record_host(
                PendingJoinHost::new(network, blueroute_core::NodeId::from_bytes([3; 16]), key)
                    .unwrap(),
            )
            .unwrap();
        let runtime = LinuxJoinRuntime::default()
            .hardware_verified_for_tests()
            .local_node_for_tests(blueroute_core::NodeId::from_bytes([0x71; 16]))
            .with_pending_join(pending)
            .with_locator_for_tests(Arc::new(FixedLocator));
        let operations = TransactionalJoinNetworkOperations::with_runtime(
            NetworkMembershipStore::new(root.join("memberships-v1")),
            runtime,
        );

        for attempt in 1..=3 {
            let refused = message(operations.join_network(network).await);
            assert!(
                refused.contains(NO_NETWORK_SERVICE) && !refused.contains(GUARD_HELD),
                "join {attempt} must be refused by the network-service check, not the guard: \
                 {refused}"
            );
        }
        {
            let script = script.lock();
            // Each refusal was followed by the retired check: no owned profile, and BlueZ's
            // refusal of the Network1 read understood as "no link".
            assert_eq!(script.profile_listings, 3);
            assert_eq!(script.network_reads, 3);
        }

        // Paired again while the host's network runs: the record now includes NAP. The join is
        // admitted past the check and asks NetworkManager for the link, which the stand-in does
        // not implement.
        script.lock().offers_nap = true;
        let admitted = message(operations.join_network(network).await);
        assert!(
            !admitted.contains(GUARD_HELD) && !admitted.contains(NO_NETWORK_SERVICE),
            "the join after pairing again must be admitted: {admitted}"
        );
        {
            let script = script.lock();
            assert!(
                script
                    .unhandled
                    .iter()
                    .any(|call| call.starts_with("org.freedesktop.NetworkManager")),
                "the admitted join must reach NetworkManager's link setup: {:?}",
                script.unhandled
            );
            // Its failure was followed by the retired check, now answered `Connected = false`.
            assert_eq!(script.network_reads, 4);
        }
        // That failed attempt left nothing either, so the guard is free again.
        let again = message(operations.join_network(network).await);
        assert!(!again.contains(GUARD_HELD), "{again}");
    });
}
