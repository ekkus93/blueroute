//! P9-004 T6d3e: the running host's actuator (`tick_host_actuator`) driving the real
//! `LinuxRadioLinks` and `BluezBackend` against a stand-in BlueZ on a private bus, with a
//! stand-in kernel BNEP table, from an adopted plan over real signed records.
//!
//! `BluezBackend::connect_system()` uses the system bus, so the outer test re-runs this binary
//! with `DBUS_SYSTEM_BUS_ADDRESS` pointed at the private bus from `dbus-run-session`:
//!
//! ```text
//! dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- --ignored --exact \
//!     topology_actuator::host_bus_tests::the_host_actuator_releases_a_moved_client_over_a_private_bus
//! ```

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blueroute_core::{CapabilitySource, IpPrefix, NetworkId, NodeCapabilities, NodeId, Sourced};
use blueroute_linux::{
    BNEP_ROLE_NAP, BluezBackend, BnepControl, BnepSession, LinuxRadioLinks, NetworkInterfaceHandle,
};
use blueroute_protocol::peer_pin::SpkiSha256;
use zbus::connection::Builder;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, interface};

use crate::LocalControlTlsIdentity;
use crate::control_tls::ControlRecordSigner;
use crate::topology_exchange::{LocalTopology, TopologyExchange};

const CHILD: &str = "BLUEROUTE_HOST_ACTUATOR_BUS_CHILD";
const CHILD_BOUND: Duration = Duration::from_secs(120);
const ADAPTER: &str = "/org/bluez/hci0";
const SCENARIO: &str =
    "topology_actuator::host_bus_tests::scenario_a_moved_client_is_released_through_bluez";

type Managed = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

pub(crate) fn radio(value: u8) -> [u8; 6] {
    [0x02, 0, 0, 0, 0, value]
}

fn device_path(value: u8) -> String {
    format!("{ADAPTER}/dev_02_00_00_00_00_{value:02X}")
}

/// What the stand-in BlueZ was asked to do.
#[derive(Clone, Default)]
pub(crate) struct Calls(pub(crate) Arc<Mutex<Vec<String>>>);

struct ObjectManager;

#[interface(name = "org.freedesktop.DBus.ObjectManager")]
impl ObjectManager {
    fn get_managed_objects(&self) -> Managed {
        let powered = OwnedValue::try_from(zbus::zvariant::Value::from(true)).unwrap();
        HashMap::from([(
            OwnedObjectPath::try_from(ADAPTER).unwrap(),
            HashMap::from([(
                "org.bluez.Adapter1".to_owned(),
                HashMap::from([("Powered".to_owned(), powered)]),
            )]),
        )])
    }
}

/// A client device: `Disconnect` is recorded, after which it reports itself disconnected.
struct Device {
    value: u8,
    calls: Calls,
    connected: Arc<Mutex<bool>>,
}

#[interface(name = "org.bluez.Device1")]
impl Device {
    fn disconnect(&self) {
        self.calls
            .0
            .lock()
            .unwrap()
            .push(format!("disconnect {}", self.value));
        *self.connected.lock().unwrap() = false;
    }

    #[zbus(property)]
    fn connected(&self) -> bool {
        *self.connected.lock().unwrap()
    }
}

/// The kernel's BNEP table: NAP sessions bridged into this network, ended on request.
#[derive(Clone, Default)]
struct StandInKernel {
    sessions: Arc<Mutex<Vec<BnepSession>>>,
    calls: Calls,
}

impl StandInKernel {
    fn bridged(&self, value: u8) {
        let mut sessions = self.sessions.lock().unwrap();
        let interface = format!("bnep{}", sessions.len());
        sessions.push(BnepSession {
            interface,
            peer: radio(value),
            role: BNEP_ROLE_NAP,
        });
    }
}

impl BnepControl for StandInKernel {
    fn bridge_ports(
        &self,
        _bridge: &NetworkInterfaceHandle,
    ) -> Result<Vec<String>, blueroute_core::CoreError> {
        Ok(self
            .sessions
            .lock()
            .unwrap()
            .iter()
            .map(|session| session.interface.clone())
            .collect())
    }
    fn port_adapter(&self, _port: &str) -> Result<String, blueroute_core::CoreError> {
        Ok("hci0".to_owned())
    }
    fn port_master(&self, _port: &str) -> Result<Option<String>, blueroute_core::CoreError> {
        // Every session here is bridged into this network's bridge.
        Ok(Some("brb-stand-in".to_owned()))
    }
    fn sessions(&self) -> Result<Vec<BnepSession>, blueroute_core::CoreError> {
        Ok(self.sessions.lock().unwrap().clone())
    }
    fn disconnect(&self, peer: [u8; 6]) -> Result<(), blueroute_core::CoreError> {
        self.calls
            .0
            .lock()
            .unwrap()
            .push(format!("end session {}", peer[5]));
        self.sessions
            .lock()
            .unwrap()
            .retain(|session| session.peer != peer);
        Ok(())
    }
}

pub(crate) async fn stand_in_bluez(calls: &Calls, clients: &[u8]) -> Connection {
    let mut builder = Builder::session()
        .unwrap()
        .name("org.bluez")
        .unwrap()
        .serve_at("/", ObjectManager)
        .unwrap();
    for value in clients {
        builder = builder
            .serve_at(
                device_path(*value),
                Device {
                    value: *value,
                    calls: calls.clone(),
                    connected: Arc::new(Mutex::new(true)),
                },
            )
            .unwrap();
    }
    builder.build().await.unwrap()
}

fn network() -> NetworkId {
    NetworkId::from_bytes([0x6e; 16])
}

fn caps(nap: bool) -> NodeCapabilities {
    NodeCapabilities {
        adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
        nap: Some(Sourced::new(nap, CapabilitySource::Measured)),
        panu: Some(Sourced::new(true, CapabilitySource::Measured)),
        connection_policy_ceiling: nap.then(|| Sourced::new(4, CapabilitySource::Measured)),
        ..NodeCapabilities::default()
    }
}

fn segment(third: u8) -> IpPrefix {
    IpPrefix::new(std::net::Ipv4Addr::new(10, 201, third, 0).into(), 24).unwrap()
}

/// One member: its identity and its own exchange.
struct Member {
    identity: LocalControlTlsIdentity,
    exchange: Arc<TopologyExchange>,
}

impl Member {
    fn new(value: u8) -> Self {
        Self {
            identity: LocalControlTlsIdentity::generate(NodeId::from_bytes([value; 16])).unwrap(),
            exchange: Arc::new(TopologyExchange::default()),
        }
    }

    fn id(&self) -> NodeId {
        self.identity.node()
    }

    fn key(&self) -> SpkiSha256 {
        self.identity.fingerprint()
    }

    /// Sign this member's record: hosting `hosted`, attached to `uplink`, with its radio.
    fn refresh(
        &self,
        hosted: Option<IpPrefix>,
        uplink: Option<&Member>,
        approved: &[&Member],
        routers: &[&Member],
        now: u64,
    ) {
        let local = LocalTopology {
            network: network(),
            node: self.id(),
            capabilities: caps(hosted.is_some()),
            hosted,
            uplink: uplink.map(Member::id),
            peers: approved
                .iter()
                .map(|peer| (peer.id(), peer.key()))
                .collect(),
            approved: approved
                .iter()
                .map(|peer| (peer.id(), peer.key()))
                .collect(),
            routers: routers.iter().map(|router| router.id()).collect(),
            revoked: BTreeSet::new(),
            radio: Some(radio(self.id().as_bytes()[0])),
        };
        let signer = ControlRecordSigner::new(&self.identity).unwrap();
        self.exchange.refresh(&local, &signer, now).unwrap();
    }

    /// Sign this joined client's record as production builds it, with its link's adapter
    /// address (rig 2026-12-15: a client that signed none was refused on its next session).
    fn refresh_client(&self, uplink: &Member, now: u64) {
        let local = crate::outbound_control::joined_client_topology(
            network(),
            self.id(),
            &caps(false),
            (uplink.id(), uplink.key()),
            Some(radio(self.id().as_bytes()[0])),
        );
        let signer = ControlRecordSigner::new(&self.identity).unwrap();
        self.exchange.refresh(&local, &signer, now).unwrap();
    }

    fn offer(&self, to: &Member, now: u64) {
        for message in self.exchange.outgoing_for(to.id(), now) {
            to.exchange.receive(&message, self.id(), self.key(), now);
        }
    }
}

#[test]
#[ignore = "needs a private bus: run with dbus-run-session"]
fn the_host_actuator_releases_a_moved_client_over_a_private_bus() {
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

/// The network's first host (1) with a member hub (2) and two clients (3, 4). Client 4's own
/// record says it moved to the member hub, but the kernel still shows its session bridged
/// here. Once the plan is adopted the real actuator releases client 4 through the real links
/// and BlueZ backend, and its admission refuses client 4 from then on. Runs only in the child,
/// where the system bus is the private one.
#[test]
#[ignore = "run by the_host_actuator_releases_a_moved_client_over_a_private_bus"]
fn scenario_a_moved_client_is_released_through_bluez() {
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

        let (host, hub, a, b) = (
            Member::new(1),
            Member::new(2),
            Member::new(3),
            Member::new(4),
        );
        let mut slot: Option<super::HostActuator> = None;
        let admits = |slot: &Option<super::HostActuator>, client: &Member| {
            super::plan_admits(
                slot.as_ref().map(super::HostActuator::refused_sessions),
                network(),
                client.id(),
            )
            .is_ok()
        };
        // The actuator reads its radio directory with the real clock, as in production, so the
        // simulated record times start from it.
        let start = crate::unix_time_ms();
        let mut adopted_at = None;
        // Rig, 2026-12-15: a host that has just started acts before any client's record has
        // come back, since records travel over the sessions it admits. It must not refuse the
        // clients still linked to it, or their records never arrive.
        host.refresh(Some(segment(40)), None, &[&hub, &a, &b], &[&hub], start);
        let links_kernel = kernel.clone();
        let links_backend = backend.clone();
        super::tick_host_actuator_with(
            &mut slot,
            network(),
            host.exchange.clone(),
            host.id(),
            start,
            move || {
                Ok(LinuxRadioLinks::new(
                    links_backend,
                    "hci0",
                    NetworkInterfaceHandle::new("brb-6e6e6e6e").unwrap(),
                )?
                .with_bnep_control(Box::new(links_kernel)))
            },
        );
        assert!(slot.is_some(), "built over the stand-in");
        assert!(
            admits(&slot, &a) && admits(&slot, &b),
            "refused before any record"
        );
        for step in 0..8_u64 {
            let now = start + step * 20_000;
            // The member hub (a router the host approved) serves client 4, whose own record
            // names the hub as its uplink; client 3 stays with the host.
            host.refresh(Some(segment(40)), None, &[&hub, &a, &b], &[&hub], now);
            hub.refresh(Some(segment(91)), Some(&host), &[&host, &b], &[], now);
            a.refresh_client(&host, now);
            b.refresh_client(&hub, now);
            for member in [&hub, &a, &b] {
                member.offer(&host, now);
            }
            let links_kernel = kernel.clone();
            let links_backend = backend.clone();
            super::tick_host_actuator_with(
                &mut slot,
                network(),
                host.exchange.clone(),
                host.id(),
                now,
                move || {
                    Ok(LinuxRadioLinks::new(
                        links_backend,
                        "hci0",
                        NetworkInterfaceHandle::new("brb-6e6e6e6e").unwrap(),
                    )?
                    .with_bnep_control(Box::new(links_kernel)))
                },
            );
            let host_actuator = slot.as_ref().expect("built over the stand-in");
            if host_actuator.inner.operator().adopted().is_none() {
                // Before a plan is adopted nothing is released, and both linked clients may
                // keep their sessions.
                assert!(calls.0.lock().unwrap().is_empty(), "step {step}");
                assert!(admits(&slot, &a) && admits(&slot, &b), "step {step}");
            } else if adopted_at.is_none() {
                adopted_at = Some(now - start);
            }
        }
        // Adopted only once the proposal had persisted for the agreement minimum.
        let adopted_at = adopted_at.expect("the plan is adopted");
        assert!(
            adopted_at >= blueroute_core::MIN_AGREEMENT_PERSISTENCE_MS,
            "{adopted_at}"
        );
        // Client 4 moved: BlueZ drops the device first, then its kernel session ends (RIG-02).
        // Client 3 is untouched, and no PANU link was made or dropped.
        assert_eq!(
            *calls.0.lock().unwrap(),
            vec!["disconnect 4".to_owned(), "end session 4".to_owned()]
        );
        let left: Vec<u8> = kernel
            .sessions
            .lock()
            .unwrap()
            .iter()
            .map(|session| session.peer[5])
            .collect();
        assert_eq!(left, vec![3]);
        // T6d3d: from now on the host admits client 3's session and refuses client 4's.
        assert!(admits(&slot, &a));
        assert!(!admits(&slot, &b));
    });
}
