//! Routes mode against a real namespace (P9-004 T7c, slice 5).
//!
//! Every test here is ignored in an ordinary run: it needs permission to create a user and
//! network namespace, and re-runs its own binary under `unshare --user --map-root-user --net`
//! so it works in a disposable outer namespace even from a privileged runner. Stand-in carriers
//! are veth pairs and a bridge; the route workers are the real ones, started and stopped through
//! the same `RoutesMode` the daemon builds, so these tests exercise slices 1 to 4 end to end
//! against the kernel instead of fakes. The NetworkManager profile itself is still not here.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use blueroute_core::{IpPrefix, Ipv4AddressPool, NetworkId, NodeId};
use blueroute_linux::{BackendFuture, InterfaceAddress, NetworkInterfaceHandle};

use crate::topology_exchange::segment_id;
use crate::{
    ControlDial, HostAddressBackend, RouteOwner, RoutesMode, TopologyExchange, TopologyRouteWorker,
};

const OUTER: &str = "BLUEROUTE_ROUTES_NAMESPACE_OUTER";
const DAEMON: &str = "BLUEROUTE_ROUTES_NAMESPACE_DAEMON";
const TIMEOUT: Duration = Duration::from_secs(3);

fn ip(args: &[&str]) -> String {
    let output = Command::new("ip").args(args).output().unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// Run `test` again inside a fresh user and network namespace and return once it has passed
/// there. Returns `true` in the outer process, which has nothing more to do.
fn in_disposable_namespace(test: &str) -> bool {
    if std::env::var_os(OUTER).is_some() {
        return false;
    }
    let child = Command::new("unshare")
        .args(["--user", "--map-root-user", "--net"])
        .arg(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", test])
        .env(OUTER, "1")
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success() && log.contains("1 passed"),
        "{log}\n{}",
        String::from_utf8_lossy(&child.stderr)
    );
    true
}

/// NetworkManager is not involved in routes mode; fail the test if anything asks it.
struct NoNetworkManager;

impl HostAddressBackend for NoNetworkManager {
    fn addresses(&self) -> BackendFuture<'_, Vec<InterfaceAddress>> {
        panic!("routes mode asked NetworkManager for addresses");
    }

    fn ensure_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
        panic!("routes mode asked NetworkManager to add an address");
    }

    fn remove_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
        panic!("routes mode asked NetworkManager to remove an address");
    }

    fn address_is_live<'a>(&'a self, _address: &'a InterfaceAddress) -> BackendFuture<'a, bool> {
        panic!("routes mode asked NetworkManager about an address");
    }
}

fn block<T>(future: impl std::future::Future<Output = T>) -> T {
    futures_lite::future::block_on(future)
}

fn handle(name: &str) -> NetworkInterfaceHandle {
    NetworkInterfaceHandle::new(name).unwrap()
}

fn prefix(text: &str) -> IpPrefix {
    IpPrefix::new(text.parse().unwrap(), 24).unwrap()
}

/// One node's routes mode over a real worker, built the way `main` builds it.
fn routes_mode(node: NodeId) -> (Arc<RouteOwner<TopologyRouteWorker>>, RoutesMode) {
    let exchange = Arc::new(TopologyExchange::default());
    let owner = Arc::new(RouteOwner::new(move |network| {
        TopologyRouteWorker::start(network, Ipv4AddressPool::default(), exchange.clone())
    }));
    let mode = RoutesMode::new(owner.clone(), node);
    (owner, mode)
}

fn network() -> NetworkId {
    NetworkId::from_bytes([0x61; 16])
}

fn node(value: u8) -> NodeId {
    NodeId::from_bytes([value; 16])
}

/// A veth pair standing in for a PANU carrier: `name` is the carrier, `peer` its other end.
fn veth(name: &str, peer: &str) {
    ip(&["link", "add", name, "type", "veth", "peer", "name", peer]);
    ip(&["link", "set", name, "up"]);
    ip(&["link", "set", peer, "up"]);
}

fn has_no_ipv4(interface: &str) -> bool {
    ip(&["-4", "addr", "show", "dev", interface])
        .trim()
        .is_empty()
}

/// Whether anything still answers at `endpoint`: a connection, or a refusal, which is a host
/// that is there and has no listener. A dead daemon's sockets close at once but its namespace
/// is destroyed a little later, so a refusal is not yet "gone".
fn answers(endpoint: SocketAddrV4) -> bool {
    match TcpStream::connect_timeout(&endpoint.into(), Duration::from_millis(500)) {
        Ok(_) => true,
        Err(error) => matches!(
            error.kind(),
            std::io::ErrorKind::ConnectionRefused
                | std::io::ErrorKind::ConnectionReset
                | std::io::ErrorKind::ConnectionAborted
        ),
    }
}

fn reachable(endpoint: SocketAddrV4) -> bool {
    TcpStream::connect_timeout(&endpoint.into(), Duration::from_millis(500)).is_ok()
}

#[test]
#[ignore = "requires permission to create and administer a user and network namespace"]
fn both_ends_attach_dial_and_leave_through_their_owners_in_real_namespaces() {
    if in_disposable_namespace(
        "routes_namespace_tests::both_ends_attach_dial_and_leave_through_their_owners_in_real_namespaces",
    ) {
        return;
    }
    let network = network();
    let (host_node, client_node) = (node(0x62), node(0x63));
    // The host's bridge is the NAP bridge; the client's carrier is the other end of a veth
    // whose first end is a port of that bridge, so the two ends share a layer 2 segment.
    let bridge = crate::single_star::bridge_name(network).unwrap();
    ip(&["link", "add", bridge.as_str(), "type", "bridge"]);
    veth("rm-port", "rm-cli");
    ip(&["link", "set", "rm-port", "master", bridge.as_str()]);
    ip(&["link", "set", bridge.as_str(), "up"]);
    let carrier = handle("rm-cli");

    let (host_owner, host) = routes_mode(host_node);
    let (client_owner, client) = routes_mode(client_node);
    let host_address = InterfaceAddress {
        owner: network,
        interface: bridge.clone(),
        prefix: prefix("192.168.61.1"),
    };

    // The workers exist before anything attaches (design rule 5).
    assert!(host_owner.current().is_none() && client_owner.current().is_none());
    host.host.require_worker(network).unwrap();
    client.client.ensure_worker(network).unwrap();
    assert!(host_owner.current().is_some() && client_owner.current().is_some());

    // The host's address goes on a MACVLAN on its bridge, never through NetworkManager.
    block(host.host.ensure(&NoNetworkManager, &bridge, &host_address)).unwrap();
    let hosted = host.host.route_worker(network).unwrap().unwrap();
    let mut listener = hosted.bind_listener().unwrap().unwrap();
    assert_eq!(*listener.endpoint().ip(), Ipv4Addr::new(192, 168, 61, 1));
    assert!(block(host.host.is_live(&NoNetworkManager, &bridge, &host_address)).unwrap());

    // The client's address goes on a MACVLAN on its carrier, and its lease says so.
    let lease = client
        .client
        .attach(network, host_node, &carrier, prefix("192.168.61.2"))
        .unwrap();
    assert_eq!(lease.carrier(), &carrier);
    assert_ne!(lease.interface(), &carrier);
    // The carrier itself got no address; the namespace has it.
    assert!(has_no_ipv4("rm-cli"));

    // The client dials the host through its own namespace and the two talk.
    let transport = client.client.transport(network, host_node);
    let endpoint = listener.endpoint();
    let mut dialled = transport
        .connect(ControlDial {
            source: Ipv4Addr::new(192, 168, 61, 2),
            endpoint,
            interface: &carrier,
            deadline: Instant::now() + TIMEOUT,
        })
        .unwrap();
    let deadline = Instant::now() + TIMEOUT;
    let mut accepted = loop {
        let current = hosted.endpoint().unwrap();
        if let Some(socket) = listener.accept_if_current(Some(network), current).unwrap() {
            break socket;
        }
        assert!(Instant::now() < deadline, "the host did not accept");
        std::thread::sleep(Duration::from_millis(5));
    };
    accepted.set_read_timeout(Some(TIMEOUT)).unwrap();
    dialled.write_all(b"ROUTES").unwrap();
    let mut data = [0_u8; 6];
    accepted.read_exact(&mut data).unwrap();
    assert_eq!(&data, b"ROUTES");
    drop((dialled, accepted));

    // Leave: the client detaches and its worker stops last; then the host does the same.
    client.client.detach(network).unwrap();
    client.client.release_worker_after(network, Ok(())).unwrap();
    assert!(client_owner.current().is_none());
    block(host.host.remove(&NoNetworkManager, &bridge, &host_address)).unwrap();
    host.host.release_worker_after(network, Ok(())).unwrap();
    assert!(host_owner.current().is_none());
    // Only the carrier survives, and it never held an address.
    assert!(has_no_ipv4("rm-cli"));
    assert!(ip(&["link", "show", "rm-cli"]).contains("rm-cli"));
}

#[test]
#[ignore = "requires permission to create and administer a user and network namespace"]
fn an_idle_host_stays_live_and_keeps_its_listener_until_a_client_arrives() {
    if in_disposable_namespace(
        "routes_namespace_tests::an_idle_host_stays_live_and_keeps_its_listener_until_a_client_arrives",
    ) {
        return;
    }
    let network = network();
    let (host_node, client_node) = (node(0x64), node(0x65));
    // A host with no client has a bridge with no port, so the bridge and the host's MACVLAN on
    // it have no carrier. That is the normal idle state of a hub, not a lost attachment.
    let bridge = crate::single_star::bridge_name(network).unwrap();
    ip(&["link", "add", bridge.as_str(), "type", "bridge"]);
    ip(&["link", "set", bridge.as_str(), "up"]);
    // A bridge that has had a port and lost it, or that NetworkManager has set up, reports no
    // carrier until a port is up again; a bridge never touched keeps its carrier. Put this one
    // in the state the real host is in.
    veth("rm-spare", "rm-spare-peer");
    ip(&["link", "set", "rm-spare", "master", bridge.as_str()]);
    ip(&["link", "set", "rm-spare", "nomaster"]);
    ip(&["link", "delete", "rm-spare"]);
    assert!(ip(&["-br", "link", "show", bridge.as_str()]).contains("NO-CARRIER"));
    let (_host_owner, host) = routes_mode(host_node);
    let (_client_owner, client) = routes_mode(client_node);
    let host_address = InterfaceAddress {
        owner: network,
        interface: bridge.clone(),
        prefix: prefix("192.168.62.1"),
    };
    host.host.require_worker(network).unwrap();
    block(host.host.ensure(&NoNetworkManager, &bridge, &host_address)).unwrap();
    let hosted = host.host.route_worker(network).unwrap().unwrap();
    let mut listener = hosted.bind_listener().unwrap().unwrap();
    let endpoint = listener.endpoint();

    // The running host's repair rebuilds an attachment it finds not live (single_star's
    // `reassert_host`). An idle host must not look lost, or every check rebuilds its MACVLAN and
    // the listener bound to the old one never hears a client.
    for _ in 0..3 {
        if !block(host.host.is_live(&NoNetworkManager, &bridge, &host_address)).unwrap() {
            block(host.host.ensure(&NoNetworkManager, &bridge, &host_address)).unwrap();
            panic!("an idle host with a bridge but no client was not live");
        }
    }

    // A client arrives on a port of the bridge and reaches the host's original listener.
    veth("rm-port", "rm-cli");
    ip(&["link", "set", "rm-port", "master", bridge.as_str()]);
    ip(&["link", "set", "rm-port", "up"]);
    ip(&["link", "set", "rm-cli", "up"]);
    let carrier = handle("rm-cli");
    client.client.ensure_worker(network).unwrap();
    client
        .client
        .attach(network, host_node, &carrier, prefix("192.168.62.2"))
        .unwrap();
    let transport = client.client.transport(network, host_node);
    let mut dialled = None;
    let deadline = Instant::now() + TIMEOUT;
    while dialled.is_none() {
        dialled = transport
            .connect(ControlDial {
                source: Ipv4Addr::new(192, 168, 62, 2),
                endpoint,
                interface: &carrier,
                deadline: Instant::now() + Duration::from_secs(2),
            })
            .ok();
        assert!(
            Instant::now() < deadline,
            "the client could not reach the idle host"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let current = hosted.endpoint().unwrap();
        if listener
            .accept_if_current(Some(network), current)
            .unwrap()
            .is_some()
        {
            break;
        }
        assert!(Instant::now() < deadline, "the host did not accept");
        std::thread::sleep(Duration::from_millis(5));
    }
    client.client.detach(network).unwrap();
    client.client.release_worker_after(network, Ok(())).unwrap();
    block(host.host.remove(&NoNetworkManager, &bridge, &host_address)).unwrap();
    host.host.release_worker_after(network, Ok(())).unwrap();
}

#[test]
#[ignore = "requires permission to create and administer a user and network namespace"]
fn a_host_whose_bridge_was_replaced_still_hears_its_client() {
    if in_disposable_namespace(
        "routes_namespace_tests::a_host_whose_bridge_was_replaced_still_hears_its_client",
    ) {
        return;
    }
    let network = network();
    let (host_node, client_node) = (node(0x66), node(0x67));
    let bridge = crate::single_star::bridge_name(network).unwrap();
    let make_bridge = || {
        ip(&["link", "add", bridge.as_str(), "type", "bridge"]);
        ip(&["link", "set", bridge.as_str(), "up"]);
    };
    make_bridge();
    let (_host_owner, host) = routes_mode(host_node);
    let (_client_owner, client) = routes_mode(client_node);
    let host_address = InterfaceAddress {
        owner: network,
        interface: bridge.clone(),
        prefix: prefix("192.168.64.1"),
    };
    host.host.require_worker(network).unwrap();
    block(host.host.ensure(&NoNetworkManager, &bridge, &host_address)).unwrap();
    let hosted = host.host.route_worker(network).unwrap().unwrap();
    let mut listener = hosted.bind_listener().unwrap().unwrap();
    let endpoint = listener.endpoint();

    // NetworkManager recreates the host's bridge (for example after it restarts). The running
    // host's repair finds its attachment gone and attaches again on the new bridge.
    ip(&["link", "delete", bridge.as_str()]);
    make_bridge();
    if !block(host.host.is_live(&NoNetworkManager, &bridge, &host_address)).unwrap() {
        block(host.host.ensure(&NoNetworkManager, &bridge, &host_address)).unwrap();
    }

    // The control worker keeps its listener while the observed endpoint is unchanged, and a
    // client that arrives afterwards must reach it. A listener bound to the old MACVLAN would
    // refuse every connection while everything above still looks healthy.
    veth("rm-port", "rm-cli");
    ip(&["link", "set", "rm-port", "master", bridge.as_str()]);
    ip(&["link", "set", "rm-port", "up"]);
    ip(&["link", "set", "rm-cli", "up"]);
    let carrier = handle("rm-cli");
    client.client.ensure_worker(network).unwrap();
    client
        .client
        .attach(network, host_node, &carrier, prefix("192.168.64.2"))
        .unwrap();
    let transport = client.client.transport(network, host_node);
    let mut reached = false;
    let deadline = Instant::now() + TIMEOUT;
    while !reached && Instant::now() < deadline {
        // The control worker's pass, on its own timer: keep the listener while the observed
        // endpoint is the one it was bound to, retire it when it is not and bind a new one.
        match listener.accept_if_current(Some(network), hosted.endpoint().unwrap()) {
            Ok(Some(_)) => reached = true,
            Ok(None) => {}
            Err(_) => listener = hosted.bind_listener().unwrap().unwrap(),
        }
        if !reached {
            let _ = transport.connect(ControlDial {
                source: Ipv4Addr::new(192, 168, 64, 2),
                endpoint,
                interface: &carrier,
                deadline: Instant::now() + Duration::from_millis(500),
            });
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    assert!(
        reached,
        "the host's listener never heard the client after the bridge was replaced"
    );
    client.client.detach(network).unwrap();
    client.client.release_worker_after(network, Ok(())).unwrap();
    block(host.host.remove(&NoNetworkManager, &bridge, &host_address)).unwrap();
    host.host.release_worker_after(network, Ok(())).unwrap();
}

/// The part of the crash test that runs as the daemon: it attaches the client's uplink and
/// then waits to be killed, so nothing is stopped or detached.
fn daemon_that_will_be_killed() -> ! {
    let network = network();
    let (_owner, mode) = routes_mode(node(0x63));
    mode.client.ensure_worker(network).unwrap();
    mode.client
        .attach(
            network,
            node(0x62),
            &handle("rm-cli"),
            prefix("192.168.62.2"),
        )
        .unwrap();
    // A listener makes the endpoint answer connections while the namespace lives.
    let worker = _owner.current().unwrap();
    let _listener = worker
        .bind_guarded_control_listener(segment_id(network, node(0x62)))
        .unwrap()
        .unwrap();
    println!("READY");
    std::io::stdout().flush().unwrap();
    loop {
        std::thread::sleep(Duration::from_secs(60));
    }
}

fn spawn_daemon(test: &str) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", test, "--nocapture"])
        .env(OUTER, "1")
        .env(DAEMON, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

fn wait_ready(child: &mut Child) {
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    for line in lines.by_ref() {
        if line.unwrap().trim() == "READY" {
            return;
        }
    }
    panic!("the daemon exited before it was ready");
}

#[test]
#[ignore = "requires permission to create and administer a user and network namespace"]
fn a_killed_daemon_leaves_no_address_behind_and_a_restart_attaches_again() {
    const TEST: &str = "routes_namespace_tests::a_killed_daemon_leaves_no_address_behind_and_a_restart_attaches_again";
    if std::env::var_os(DAEMON).is_some() {
        daemon_that_will_be_killed();
    }
    if in_disposable_namespace(TEST) {
        return;
    }
    let network = network();
    // The carrier's other end plays the host: it holds the address the client talks to.
    veth("rm-cli", "rm-peer");
    ip(&["-4", "addr", "add", "192.168.62.1/24", "dev", "rm-peer"]);
    let endpoint = SocketAddrV4::new(Ipv4Addr::new(192, 168, 62, 2), crate::CONTROL_TCP_PORT);

    let mut daemon = spawn_daemon(TEST);
    wait_ready(&mut daemon);
    assert!(reachable(endpoint), "the attached uplink should answer");

    // A crash: no stop, no detach, no teardown of any kind.
    daemon.kill().unwrap();
    daemon.wait().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while answers(endpoint) {
        assert!(
            Instant::now() < deadline,
            "the address outlived the daemon that held it"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    // The kernel destroyed the namespace and its MACVLAN; only the carrier is left, with no
    // address, so a restart finds a clean carrier to attach to.
    assert!(has_no_ipv4("rm-cli"));
    assert!(ip(&["link", "show", "rm-cli"]).contains("rm-cli"));
    assert!(!ip(&["-o", "link", "show"]).contains("brc-"));

    // The restart re-attaches the same carrier and address through a fresh worker.
    let (owner, mode) = routes_mode(node(0x63));
    mode.client.ensure_worker(network).unwrap();
    mode.client
        .attach(
            network,
            node(0x62),
            &handle("rm-cli"),
            prefix("192.168.62.2"),
        )
        .unwrap();
    let worker = owner.current().unwrap();
    let _listener = worker
        .bind_guarded_control_listener(segment_id(network, node(0x62)))
        .unwrap()
        .unwrap();
    // The new MACVLAN has a new hardware address, and the peer still caches the old one for
    // this IP until its neighbour entry expires, which can take about a minute. The test
    // drops that entry so it checks the attachment and not the kernel's timers; a real
    // restart waits it out, or announces the address (a note for the hardware test).
    ip(&["neigh", "flush", "dev", "rm-peer"]);
    assert!(reachable(endpoint));
    mode.client.detach(network).unwrap();
    mode.client.release_worker_after(network, Ok(())).unwrap();
}

#[test]
#[ignore = "requires permission to create and administer a user and network namespace"]
fn a_replaced_carrier_is_not_a_live_attachment_and_is_rebuilt_not_refused() {
    if in_disposable_namespace(
        "routes_namespace_tests::a_replaced_carrier_is_not_a_live_attachment_and_is_rebuilt_not_refused",
    ) {
        return;
    }
    let network = network();
    veth("rm-cli", "rm-peer");
    ip(&["-4", "addr", "add", "192.168.63.1/24", "dev", "rm-peer"]);
    let endpoint = SocketAddrV4::new(Ipv4Addr::new(192, 168, 63, 2), crate::CONTROL_TCP_PORT);
    let (owner, mode) = routes_mode(node(0x63));
    let carrier = handle("rm-cli");
    mode.client.ensure_worker(network).unwrap();
    mode.client
        .attach(network, node(0x62), &carrier, prefix("192.168.63.2"))
        .unwrap();
    let worker = owner.current().unwrap();
    let observed = || mode.client.observed(network, Some(&carrier)).unwrap().len();
    assert_eq!(observed(), 1);

    // NetworkManager replaces the link: the carrier of that name is a different device now.
    ip(&["link", "del", "rm-cli"]);
    veth("rm-cli", "rm-peer");
    ip(&["-4", "addr", "add", "192.168.63.1/24", "dev", "rm-peer"]);
    // The old attachment is not live, so it is neither reported nor reused.
    assert_eq!(observed(), 0);
    assert!(!reachable(endpoint));

    // The client attaches again from a fresh observation of the new carrier: rebuilt, not
    // refused because a dead entry still holds the segment.
    let lease = mode
        .client
        .attach(network, node(0x62), &carrier, prefix("192.168.63.2"))
        .unwrap();
    assert_eq!(lease.carrier(), &carrier);
    assert_eq!(observed(), 1);
    // The probe above left an unresolved neighbour entry for this IP; drop it so the check
    // below sees the rebuilt attachment and not the kernel's retry timer.
    ip(&["neigh", "flush", "dev", "rm-peer"]);
    let _listener = worker
        .bind_guarded_control_listener(segment_id(network, node(0x62)))
        .unwrap()
        .unwrap();
    assert!(reachable(endpoint));
    mode.client.detach(network).unwrap();
    mode.client.release_worker_after(network, Ok(())).unwrap();
    assert!(has_no_ipv4("rm-cli"));
}
