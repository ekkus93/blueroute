//! Two hubs and a routed client against real namespaces (P9-004 T7d).
//!
//! A host H (segment A), a member hub M (a client of A and the hub of its own segment B) and a
//! client C of M. Each node has its own route worker, so its own namespace, built the way `main`
//! builds it; H, M and C hold each other's signed topology records, so the routes and M's
//! forwarding come from the real planner on the real worker tick, not from the test. Stand-in
//! carriers are bridges and veth pairs. The test then checks the data path: C connects to a
//! listener in H's namespace across M, and the routes and forwarding are withdrawn when the
//! network is left. Run under `unshare --user --map-root-user --net` with the switches on:
//!
//! ```text
//! BLUEROUTE_TOPOLOGY_RECORDS=1 BLUEROUTE_TOPOLOGY_ACT=1 \
//!   unshare --user --map-root-user --net cargo test -p blueroute-daemon \
//!   --features experimental-join --lib -- --ignored --exact \
//!   two_hub_namespace_tests::<name>
//! ```

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use blueroute_core::{
    CapabilitySource, IpPrefix, Ipv4AddressPool, Ipv4StarAddressPlan, NetworkId, NodeCapabilities,
    NodeId, Sourced, star_addresses,
};
use blueroute_linux::{BackendFuture, InterfaceAddress, NetworkInterfaceHandle};
use blueroute_protocol::peer_pin::SpkiSha256;

use crate::control_tls::ControlRecordSigner;
use crate::topology_exchange::LocalTopology;
use crate::{
    HostAddressBackend, LocalControlTlsIdentity, RouteOwner, RoutesMode, TopologyExchange,
    TopologyRouteWorker,
};

const OUTER: &str = "BLUEROUTE_TWO_HUB_NAMESPACE_OUTER";
const PORT: u16 = 5599;

fn ip(args: &[&str]) {
    let output = Command::new("ip").args(args).output().unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
}

/// Run `test` again inside a fresh user and network namespace with the topology switches on, and
/// return once it has passed there. `true` in the outer process.
fn in_disposable_namespace(test: &str) -> bool {
    if std::env::var_os(OUTER).is_some() {
        return false;
    }
    let child = Command::new("unshare")
        .args(["--user", "--map-root-user", "--net"])
        .arg(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", test])
        .env(OUTER, "1")
        .env(crate::topology_exchange::TOPOLOGY_RECORDS_ENV, "1")
        .env(crate::TOPOLOGY_ACT_ENV, "1")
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

fn network() -> NetworkId {
    NetworkId::from_bytes([0x71; 16])
}

fn handle(name: &str) -> NetworkInterfaceHandle {
    NetworkInterfaceHandle::new(name).unwrap()
}

/// A veth pair: `port` joins a bridge, `carrier` is the client's end.
fn veth(port: &str, carrier: &str, bridge: &str) {
    ip(&["link", "add", port, "type", "veth", "peer", "name", carrier]);
    ip(&["link", "set", port, "master", bridge]);
    ip(&["link", "set", port, "up"]);
    ip(&["link", "set", carrier, "up"]);
}

fn bridge(name: &str) {
    ip(&["link", "add", name, "type", "bridge"]);
    ip(&["link", "set", name, "up"]);
}

/// One member: its identity, its exchange and its routes mode over its own worker.
struct Node {
    identity: LocalControlTlsIdentity,
    exchange: Arc<TopologyExchange>,
    owner: Arc<RouteOwner<TopologyRouteWorker>>,
    mode: RoutesMode,
}

impl Node {
    fn new(value: u8) -> Self {
        let identity = LocalControlTlsIdentity::generate(NodeId::from_bytes([value; 16])).unwrap();
        let exchange = Arc::new(TopologyExchange::default());
        let worker_exchange = exchange.clone();
        let owner = Arc::new(RouteOwner::new(move |network| {
            TopologyRouteWorker::start(network, Ipv4AddressPool::default(), worker_exchange.clone())
        }));
        let mode = RoutesMode::new(owner.clone(), identity.node());
        Self {
            identity,
            exchange,
            owner,
            mode,
        }
    }

    fn id(&self) -> NodeId {
        self.identity.node()
    }

    fn key(&self) -> SpkiSha256 {
        self.identity.fingerprint()
    }

    fn worker(&self) -> Arc<TopologyRouteWorker> {
        self.owner.current().expect("the node's worker is running")
    }

    fn sign(&self, local: &LocalTopology) {
        let signer = ControlRecordSigner::new(&self.identity).unwrap();
        self.exchange
            .refresh(local, &signer, crate::unix_time_ms())
            .unwrap();
    }

    /// Deliver everything `self` offers `to`, as the control session would.
    fn offer(&self, to: &Node) {
        let now = crate::unix_time_ms();
        for message in self.exchange.outgoing_for(to.id(), now) {
            to.exchange.receive(&message, self.id(), self.key(), now);
        }
    }
}

fn caps(routing: bool) -> NodeCapabilities {
    NodeCapabilities {
        adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
        nap: Some(Sourced::new(true, CapabilitySource::Measured)),
        panu: Some(Sourced::new(true, CapabilitySource::Measured)),
        routing: routing.then(|| Sourced::new(true, CapabilitySource::Configured)),
        ..NodeCapabilities::default()
    }
}

fn pairs(nodes: &[&Node]) -> std::collections::BTreeMap<NodeId, SpkiSha256> {
    nodes.iter().map(|node| (node.id(), node.key())).collect()
}

#[test]
#[ignore = "requires permission to create and administer a user and network namespace"]
fn a_client_of_a_member_hub_reaches_the_host_across_the_hub_until_the_router_approval_is_withdrawn()
{
    if in_disposable_namespace(
        "two_hub_namespace_tests::a_client_of_a_member_hub_reaches_the_host_across_the_hub_until_the_router_approval_is_withdrawn",
    ) {
        return;
    }
    let network = network();
    let pool = Ipv4AddressPool::default();
    let bootstrap = Ipv4StarAddressPlan::for_network(network, pool).unwrap();
    let (h, m, c) = (Node::new(1), Node::new(2), Node::new(3));

    // Segment B is another /24 of the pool.
    let IpPrefix {
        address: std::net::IpAddr::V4(first),
        ..
    } = bootstrap.segment
    else {
        panic!("an IPv4 pool");
    };
    let octets = first.octets();
    let segment_b = IpPrefix::new(
        Ipv4Addr::new(octets[0], octets[1], octets[2] ^ 1, 0).into(),
        24,
    )
    .unwrap();
    let b_addresses_m = star_addresses(network, pool, Some(segment_b), m.id()).unwrap();
    let b_addresses_c = star_addresses(network, pool, Some(segment_b), c.id()).unwrap();

    // Carriers: segment A is H's bridge with a port for M's uplink; segment B is M's bridge with
    // a port for C's uplink.
    let bridge_a = crate::single_star::bridge_name(network).unwrap();
    let bridge_b = handle("brb-hubb0001");
    bridge(bridge_a.as_str());
    bridge(bridge_b.as_str());
    veth("th-pa", "th-ma", bridge_a.as_str());
    veth("th-pb", "th-cb", bridge_b.as_str());

    // Every node's worker exists first, then the addresses go on their MACVLANs.
    h.mode.host.require_worker(network).unwrap();
    m.mode.host.require_worker(network).unwrap();
    m.mode.client.ensure_worker(network).unwrap();
    c.mode.client.ensure_worker(network).unwrap();
    let a_host = InterfaceAddress {
        owner: network,
        interface: bridge_a.clone(),
        prefix: bootstrap.host,
    };
    block(h.mode.host.ensure(&NoNetworkManager, &bridge_a, &a_host)).unwrap();
    let b_host = InterfaceAddress {
        owner: network,
        interface: bridge_b.clone(),
        prefix: b_addresses_m.hub,
    };
    block(m.mode.host.ensure(&NoNetworkManager, &bridge_b, &b_host)).unwrap();
    m.mode
        .client
        .attach(
            network,
            h.id(),
            &handle("th-ma"),
            bootstrap.client(m.id()).unwrap(),
        )
        .unwrap();
    c.mode
        .client
        .attach(network, m.id(), &handle("th-cb"), b_addresses_c.client)
        .unwrap();

    // The signed records: H hosts A and approves M as a router; M hosts B above H and is
    // willing to route; C is M's client.
    let records = |approved_router: bool| {
        h.sign(&LocalTopology {
            network,
            node: h.id(),
            capabilities: caps(false),
            hosted: Some(bootstrap.segment),
            uplink: None,
            peers: pairs(&[&m]),
            approved: pairs(&[&m]),
            routers: if approved_router {
                BTreeSet::from([m.id()])
            } else {
                BTreeSet::new()
            },
            revoked: BTreeSet::new(),
            radio: None,
        });
        m.sign(&LocalTopology {
            network,
            node: m.id(),
            capabilities: caps(true),
            hosted: Some(segment_b),
            uplink: Some(h.id()),
            peers: pairs(&[&h, &c]),
            approved: pairs(&[&h, &c]),
            routers: BTreeSet::new(),
            revoked: BTreeSet::new(),
            radio: None,
        });
        // C enrolled H's key itself, as well as its hub's: without that, H's vouch for M reaches C
        // only through M, which never makes M a router at C (SPEC, router approval).
        c.sign(&LocalTopology {
            network,
            node: c.id(),
            capabilities: caps(false),
            hosted: None,
            uplink: Some(m.id()),
            peers: pairs(&[&m]),
            approved: pairs(&[&m, &h]),
            routers: BTreeSet::new(),
            revoked: BTreeSet::new(),
            radio: None,
        });
        for (from, to) in [(&h, &m), (&c, &m), (&m, &h), (&m, &c)] {
            from.offer(to);
        }
    };
    records(true);

    // H listens in its namespace; C connects to it from its own, through M, once the real
    // worker tick has planned and applied the routes and M's forwarding.
    let listener_address = SocketAddrV4::new(
        match bootstrap.host.address {
            std::net::IpAddr::V4(address) => address,
            std::net::IpAddr::V6(_) => unreachable!("an IPv4 pool"),
        },
        PORT,
    );
    let listener: TcpListener = h
        .worker()
        .in_namespace(move || TcpListener::bind(listener_address).unwrap())
        .unwrap();
    let connect = |node: &Node| -> Option<TcpStream> {
        node.worker()
            .in_namespace(move || {
                TcpStream::connect_timeout(
                    &SocketAddr::V4(listener_address),
                    Duration::from_secs(1),
                )
                .ok()
            })
            .unwrap()
    };
    let deadline = Instant::now() + Duration::from_secs(40);
    let mut stream = loop {
        if let Some(stream) = connect(&c) {
            break stream;
        }
        if Instant::now() >= deadline {
            for (name, node) in [("H", &h), ("M", &m), ("C", &c)] {
                let dump = node
                    .worker()
                    .in_namespace(|| {
                        let run = |args: &[&str]| {
                            let out = Command::new("ip").args(args).output().unwrap();
                            String::from_utf8_lossy(&out.stdout).into_owned()
                        };
                        format!(
                            "{}{}forward={}",
                            run(&["-4", "-o", "addr", "show"]),
                            run(&["-4", "route", "show"]),
                            std::fs::read_to_string("/proc/sys/net/ipv4/ip_forward")
                                .unwrap_or_default()
                        )
                    })
                    .unwrap();
                let view = node.exchange.routing_inputs(network, crate::unix_time_ms());
                eprintln!(
                    "--- {name}\n{dump}\nreports={:?} routers={:?}",
                    view.as_ref()
                        .map(|v| v.reports.iter().map(|r| r.origin).collect::<Vec<_>>()),
                    view.as_ref().map(|v| v.routers.clone())
                );
            }
            panic!("C never reached H across M: the routes or M's forwarding did not appear");
        }
        records(true);
        std::thread::sleep(Duration::from_millis(500));
    };
    let (mut accepted, _) = listener.accept().unwrap();
    accepted
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    stream.write_all(b"ACROSS").unwrap();
    let mut data = [0_u8; 6];
    accepted.read_exact(&mut data).unwrap();
    assert_eq!(&data, b"ACROSS");
    drop((stream, accepted));

    // H withdraws M's router approval. On the next ticks nobody routes through M: M stops
    // forwarding, and C can no longer reach H.
    let forwarding = |node: &Node| -> String {
        node.worker()
            .in_namespace(|| {
                std::fs::read_to_string("/proc/sys/net/ipv4/ip_forward").unwrap_or_default()
            })
            .unwrap()
    };
    assert_eq!(
        forwarding(&m).trim(),
        "1",
        "M forwards while it is a router"
    );
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        records(false);
        if connect(&c).is_none() && forwarding(&m).trim() == "0" {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the routes or M's forwarding stayed after its router approval was withdrawn"
        );
        std::thread::sleep(Duration::from_millis(500));
    }
}
