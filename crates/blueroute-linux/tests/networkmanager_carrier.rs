//! Verify the PANU carrier mode against a private D-Bus and an unaddressed kernel link.

#[path = "networkmanager_backend/fake.rs"]
#[allow(
    dead_code,
    reason = "the shared D-Bus fixture also serves the broader backend suite"
)]
mod fake;

use std::net::Ipv4Addr;
use std::process::Command;

use blueroute_core::{IpPrefix, NetworkId};
use blueroute_linux::{IpNetworkBackend, NetworkManagerBackend};
use fake::{FakeNetworkManager, host_name};

#[test]
#[ignore = "needs dbus-run-session and a disposable user and network namespace"]
fn owned_panu_carrier_migrates_the_profile_without_an_ipv4_lease() {
    const CARRIER_CHILD: &str = "BLUEROUTE_NM_CARRIER_CHILD";
    if std::env::var_os(CARRIER_CHILD).is_none() {
        let child = Command::new("unshare")
            .args([
                "--user",
                "--map-root-user",
                "--net",
                "dbus-run-session",
                "--",
                "sh",
                "-c",
                r#"export DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS"; exec "$@""#,
                "blueroute-test",
            ])
            .arg(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "owned_panu_carrier_migrates_the_profile_without_an_ipv4_lease",
            ])
            .env(CARRIER_CHILD, "1")
            .output()
            .unwrap();
        let report = String::from_utf8_lossy(&child.stdout);
        assert!(
            child.status.success() && report.contains("test result: ok. 1 passed"),
            "{report}\n{:?}",
            child.stderr
        );
        return;
    }

    let link = Command::new("ip")
        .args(["link", "add", "bnep0", "type", "dummy"])
        .output()
        .unwrap();
    assert!(link.status.success(), "{link:?}");
    const HOST: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];
    async_io::block_on(async {
        let fake = FakeNetworkManager::start().await.unwrap();
        fake.pair_bluetooth_host(HOST);
        let name = host_name(HOST);
        let backend = NetworkManagerBackend::connect_system().await.unwrap();
        let network = NetworkId::from_bytes([0xa1; 16]);
        let lease = IpPrefix::new(Ipv4Addr::new(10, 201, 166, 2).into(), 24).unwrap();

        backend
            .connect_owned_panu(network, HOST, lease)
            .await
            .unwrap();
        let profile = fake.active_profile(&name).unwrap();
        fake.clear_calls();
        let carrier = backend
            .connect_owned_panu_carrier(network, HOST)
            .await
            .unwrap();
        assert_eq!(carrier.as_str(), "bnep0");
        assert_eq!(fake.active_profile(&name), Some(profile.clone()));
        assert!(backend.addresses().await.unwrap().is_empty());
        assert_eq!(
            fake.calls()
                .iter()
                .map(|call| (call.method, call.profile.as_str()))
                .collect::<Vec<_>>(),
            [
                ("Update2", profile.as_str()),
                ("ActivateConnection", profile.as_str())
            ]
        );

        fake.clear_calls();
        assert_eq!(
            backend
                .connect_owned_panu_carrier(network, HOST)
                .await
                .unwrap(),
            carrier
        );
        assert!(fake.calls().is_empty());

        backend.remove_owned_panu(network).await.unwrap();
        let calls = fake.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!((calls[0].method, &calls[0].profile), ("Delete", &profile));
        assert!(!fake.has_device(&name));
        fake.stop().await.unwrap();
    });
}
