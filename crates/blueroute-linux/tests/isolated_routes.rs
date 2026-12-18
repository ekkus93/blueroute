//! Run with `unshare --user --map-root-user --net` to grant test-local routing privileges.

use std::fs::File;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::process::Command;
use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};

use blueroute_core::{ErrorKind, IpPrefix, NetworkId, SegmentId};
use blueroute_linux::{
    LinuxRoute, LinuxRouteChange, LocalSegmentAttachment, NetworkInterfaceHandle, PanCarrier,
    observe_kernel_ipv4_route_destinations, with_isolated_ipv4_routes,
};
use nix::sched::{CloneFlags, setns, unshare};

fn ip(args: &[&str]) -> String {
    let output = Command::new("ip").args(args).output().unwrap();
    assert!(output.status.success(), "{args:?}: {:?}", output);
    String::from_utf8(output.stdout).unwrap()
}

fn prefix(octets: [u8; 4], length: u8) -> IpPrefix {
    IpPrefix::new(Ipv4Addr::from(octets).into(), length).unwrap()
}

#[test]
#[ignore = "requires permission to create and administer a network namespace"]
fn kernel_routes_are_reconciled_only_in_the_private_namespace() {
    let network = NetworkId::from_bytes([1; 16]);
    let interface = NetworkInterfaceHandle::new("pan-test").unwrap();
    let attachment = LocalSegmentAttachment {
        network,
        segment: SegmentId::from_bytes([2; 16]),
        interface: interface.clone(),
        address: prefix([192, 168, 42, 2], 24),
    };
    let route = LinuxRoute {
        owner: network,
        destination: prefix([10, 201, 42, 0], 24),
        interface,
        via: Some(IpAddr::V4(Ipv4Addr::new(192, 168, 42, 1))),
        metric: 10,
    };
    let before = observe_kernel_ipv4_route_destinations().unwrap();
    with_isolated_ipv4_routes(network, |domain| {
        ip(&[
            "link",
            "add",
            "pan-test",
            "type",
            "veth",
            "peer",
            "name",
            "peer-test",
        ]);
        ip(&["link", "set", "pan-test", "up"]);
        ip(&["link", "set", "peer-test", "up"]);
        let requested = std::slice::from_ref(&route);
        let attachments = std::slice::from_ref(&attachment);
        assert_eq!(
            domain.reconcile(requested, attachments).unwrap_err().kind(),
            ErrorKind::InvalidState
        );
        ip(&["-4", "addr", "add", "192.168.42.2/24", "dev", "pan-test"]);
        ip(&[
            "-4",
            "route",
            "add",
            "default",
            "via",
            "192.168.42.1",
            "dev",
            "pan-test",
        ]);
        ip(&[
            "-4",
            "route",
            "add",
            "10.201.0.0/16",
            "dev",
            "pan-test",
            "table",
            "4042",
        ]);

        assert_eq!(
            domain.reconcile(requested, attachments).unwrap_err().kind(),
            ErrorKind::AddressConflict
        );
        assert!(ip(&["-4", "route", "show", "exact", "10.201.42.0/24"]).is_empty());
        assert!(ip(&["-4", "route", "show", "table", "4042"]).contains("10.201.0.0/16"));
        ip(&[
            "-4",
            "route",
            "del",
            "10.201.0.0/16",
            "dev",
            "pan-test",
            "table",
            "4042",
        ]);
        let applied = domain.reconcile(requested, attachments)?;
        assert_eq!(
            applied.applied,
            vec![LinuxRouteChange::Upsert(route.clone())]
        );
        assert!(ip(&["-4", "route", "get", "10.201.42.10"]).contains("via 192.168.42.1"));
        assert!(domain.reconcile(requested, attachments)?.applied.is_empty());

        let replacement = LinuxRoute {
            via: Some(IpAddr::V4(Ipv4Addr::new(192, 168, 42, 3))),
            ..route.clone()
        };
        let result = domain.reconcile(std::slice::from_ref(&replacement), attachments)?;
        assert_eq!(
            result.applied,
            vec![LinuxRouteChange::Upsert(replacement.clone())]
        );
        let installed = ip(&["-4", "route", "show", "exact", "10.201.42.0/24"]);
        assert_eq!(installed.lines().count(), 1);
        assert!(installed.contains("via 192.168.42.3"));
        let metric_change = LinuxRoute {
            metric: 20,
            ..replacement
        };
        let changed = domain.reconcile(std::slice::from_ref(&metric_change), attachments)?;
        assert_eq!(
            changed.applied,
            vec![LinuxRouteChange::Upsert(metric_change.clone())]
        );
        let installed = ip(&["-4", "route", "show", "exact", "10.201.42.0/24"]);
        assert_eq!(installed.lines().count(), 1);
        assert!(installed.contains("metric 20"));
        ip(&["link", "set", "peer-test", "down"]);
        assert!(ip(&["-4", "route", "show", "exact", "10.201.42.0/24"]).contains("linkdown"));
        assert_eq!(
            domain.reconcile(&[], &[])?.applied,
            vec![LinuxRouteChange::Remove(metric_change)]
        );
        assert!(ip(&["-4", "route", "show", "exact", "10.201.42.0/24"]).is_empty());
        assert!(ip(&["-4", "route", "show", "default"]).contains("via 192.168.42.1"));
        assert_eq!(
            domain.reconcile(requested, attachments).unwrap_err().kind(),
            ErrorKind::InvalidState
        );
        ip(&["link", "set", "peer-test", "up"]);

        // A trusted attachment manager replaced an entry between reconciliation attempts.
        // The stale lease cannot make the replacement ours, even at the same destination.
        domain.reconcile(requested, attachments)?;
        ip(&[
            "-4",
            "route",
            "replace",
            "10.201.42.0/24",
            "via",
            "192.168.42.1",
            "dev",
            "pan-test",
            "proto",
            "boot",
            "metric",
            "10",
        ]);
        assert!(domain.reconcile(&[], &[])?.applied.is_empty());
        assert!(
            ip(&[
                "-4",
                "route",
                "show",
                "exact",
                "10.201.42.0/24",
                "proto",
                "boot"
            ])
            .contains("10.201.42.0/24")
        );
        Ok(())
    })
    .unwrap();
    assert_eq!(before, observe_kernel_ipv4_route_destinations().unwrap());
}

#[test]
#[ignore = "requires permission to create and administer a network namespace"]
fn route_writer_refuses_to_work_after_leaving_its_namespace() {
    let original = File::open("/proc/thread-self/ns/net").unwrap();
    with_isolated_ipv4_routes(NetworkId::from_bytes([1; 16]), |domain| {
        let isolated = File::open("/proc/thread-self/ns/net").unwrap();
        setns(&original, CloneFlags::CLONE_NEWNET).unwrap();
        assert_eq!(
            domain.reconcile(&[], &[]).unwrap_err().kind(),
            ErrorKind::InvalidState
        );
        setns(&isolated, CloneFlags::CLONE_NEWNET).unwrap();
        Ok(())
    })
    .unwrap();
}

#[test]
#[ignore = "requires permission to create and administer a network namespace"]
fn forwarding_stays_in_the_private_namespace_and_is_released_on_failure_and_exit() {
    let forwarding = || std::fs::read_to_string("/proc/sys/net/ipv4/ip_forward").unwrap();
    let before = forwarding();
    let network = NetworkId::from_bytes([1; 16]);
    let namespace = with_isolated_ipv4_routes(network, |domain| {
        assert_eq!(forwarding().trim(), "0");
        let first = LocalSegmentAttachment {
            network,
            segment: SegmentId::from_bytes([1; 16]),
            interface: NetworkInterfaceHandle::new("pan1").unwrap(),
            address: prefix([192, 168, 41, 2], 24),
        };
        let second = LocalSegmentAttachment {
            network,
            segment: SegmentId::from_bytes([2; 16]),
            interface: NetworkInterfaceHandle::new("pan2").unwrap(),
            address: prefix([192, 168, 42, 2], 24),
        };
        for (name, peer, address) in [
            ("pan1", "peer1", "192.168.41.2/24"),
            ("pan2", "peer2", "192.168.42.2/24"),
        ] {
            ip(&["link", "add", name, "type", "veth", "peer", "name", peer]);
            ip(&["link", "set", name, "up"]);
            ip(&["link", "set", peer, "up"]);
            ip(&["-4", "addr", "add", address, "dev", name]);
        }
        let attachments = [first, second];
        assert_eq!(
            domain
                .reconcile_with_forwarding(&[], &attachments, &attachments[..1])
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
        assert_eq!(forwarding().trim(), "0");

        domain.reconcile_with_forwarding(&[], &attachments, &attachments)?;
        assert_eq!(forwarding().trim(), "1");
        domain.reconcile_with_forwarding(&[], &attachments, &[])?;
        assert_eq!(forwarding().trim(), "0");

        domain.reconcile_with_forwarding(&[], &attachments, &attachments)?;
        ip(&["link", "set", "peer2", "down"]);
        assert_eq!(
            domain
                .reconcile_with_forwarding(&[], &attachments, &attachments)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
        assert_eq!(forwarding().trim(), "0");
        ip(&["link", "set", "peer2", "up"]);
        domain.reconcile_with_forwarding(&[], &attachments, &attachments)?;
        assert_eq!(forwarding().trim(), "1");
        Ok(File::open("/proc/thread-self/ns/net").unwrap())
    })
    .unwrap();

    std::thread::spawn(move || {
        setns(namespace, CloneFlags::CLONE_NEWNET).unwrap();
        assert_eq!(forwarding().trim(), "0");
    })
    .join()
    .unwrap();
    assert_eq!(forwarding(), before);
}

#[test]
#[ignore = "requires permission to create and administer a network namespace"]
fn pan_carrier_keeps_its_host_link_while_macvlan_addresses_and_cleanup_stay_isolated() {
    std::thread::spawn(|| {
        unshare(CloneFlags::CLONE_NEWNET).unwrap();
        ip(&[
            "link",
            "add",
            "pan-carrier",
            "type",
            "veth",
            "peer",
            "name",
            "pan-peer",
        ]);
        ip(&["link", "set", "pan-carrier", "up"]);
        ip(&["link", "set", "pan-peer", "up"]);
        ip(&["-4", "addr", "add", "192.168.55.1/24", "dev", "pan-peer"]);
        let observed = || PanCarrier::observe(NetworkInterfaceHandle::new("pan-carrier").unwrap());
        let network = NetworkId::from_bytes([1; 16]);
        let attachment = LocalSegmentAttachment {
            network,
            segment: SegmentId::from_bytes([2; 16]),
            interface: NetworkInterfaceHandle::new("pan-data").unwrap(),
            address: prefix([192, 168, 55, 2], 24),
        };

        let stale = observed().unwrap();
        ip(&["-4", "addr", "add", "192.168.59.2/24", "dev", "pan-carrier"]);
        assert!(observed().is_err());
        with_isolated_ipv4_routes(network, |domain| {
            assert_eq!(
                domain
                    .attach_pan(stale, attachment.clone())
                    .unwrap_err()
                    .kind(),
                ErrorKind::InvalidState
            );
            Ok(())
        })
        .unwrap();
        assert!(ip(&["-4", "addr", "show", "dev", "pan-carrier"]).contains("192.168.59.2/24"));
        ip(&["-4", "addr", "del", "192.168.59.2/24", "dev", "pan-carrier"]);

        let occupied = observed().unwrap();
        let conflicting = observed().unwrap();
        let carrier = observed().unwrap();
        let replacement = observed().unwrap();
        let peer_listener = TcpListener::bind(("192.168.55.1", 0)).unwrap();
        let SocketAddr::V4(peer_endpoint) = peer_listener.local_addr().unwrap() else {
            unreachable!();
        };
        let (send_sockets, receive_sockets) = sync_channel::<(TcpListener, TcpStream)>(1);
        let (confirmed, confirmation) = sync_channel(1);
        let outside_worker = std::thread::spawn(move || {
            let timeout = Duration::from_secs(3);
            let (listener, mut outgoing) = receive_sockets.recv_timeout(timeout).unwrap();
            let mut peer =
                TcpStream::connect_timeout(&listener.local_addr().unwrap(), timeout).unwrap();
            let (mut inbound, _) = listener.accept().unwrap();
            inbound.set_read_timeout(Some(timeout)).unwrap();
            peer.write_all(b"host").unwrap();
            let mut data = [0; 4];
            inbound.read_exact(&mut data).unwrap();
            assert_eq!(&data, b"host");
            let (mut destination, source) = peer_listener.accept().unwrap();
            assert_eq!(source.ip(), IpAddr::V4(Ipv4Addr::new(192, 168, 55, 2)));
            destination.set_read_timeout(Some(timeout)).unwrap();
            outgoing.write_all(b"peer").unwrap();
            destination.read_exact(&mut data).unwrap();
            assert_eq!(&data, b"peer");
            confirmed.send(()).unwrap();
        });
        let namespace = with_isolated_ipv4_routes(network, move |domain| {
            ip(&["link", "add", "pan-data", "type", "dummy"]);
            assert_eq!(
                domain
                    .attach_pan(occupied, attachment.clone())
                    .unwrap_err()
                    .kind(),
                ErrorKind::InvalidState
            );
            assert!(ip(&["-d", "link", "show", "dev", "pan-data"]).contains("dummy"));
            ip(&["link", "del", "pan-data"]);

            ip(&["link", "set", "lo", "up"]);
            ip(&[
                "-4",
                "route",
                "add",
                "192.168.55.0/24",
                "dev",
                "lo",
                "table",
                "4042",
            ]);
            assert_eq!(
                domain
                    .attach_pan(conflicting, attachment.clone())
                    .unwrap_err()
                    .kind(),
                ErrorKind::AddressConflict
            );
            assert!(ip(&["-4", "route", "show", "table", "4042"]).contains("192.168.55.0/24"));
            ip(&[
                "-4",
                "route",
                "del",
                "192.168.55.0/24",
                "dev",
                "lo",
                "table",
                "4042",
            ]);

            domain.attach_pan(carrier, attachment.clone())?;
            assert_eq!(domain.pan_attachments()?, vec![attachment.clone()]);
            assert!(ip(&["-d", "link", "show", "dev", "pan-data"]).contains("macvlan mode bridge"));
            assert!(ip(&["-4", "addr", "show", "dev", "pan-data"]).contains("192.168.55.2/24"));
            assert!(
                Command::new("ping")
                    .args(["-c", "2", "-W", "1", "192.168.55.1"])
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
            let listener = domain.bind_pan_control(attachment.segment, 0)?;
            let deadline = Instant::now() + Duration::from_secs(3);
            assert_eq!(
                domain
                    .connect_pan_control(
                        attachment.segment,
                        SocketAddrV4::new(Ipv4Addr::new(192, 168, 56, 1), peer_endpoint.port()),
                        deadline
                    )
                    .unwrap_err()
                    .kind(),
                ErrorKind::InvalidInput
            );
            let outgoing =
                domain.connect_pan_control(attachment.segment, peer_endpoint, deadline)?;
            send_sockets.send((listener, outgoing)).unwrap();
            confirmation.recv_timeout(Duration::from_secs(3)).unwrap();

            ip(&["link", "set", "pan-data", "name", "pan-renamed"]);
            assert!(domain.pan_attachments()?.is_empty());
            assert!(domain.bind_pan_control(attachment.segment, 0).is_err());
            domain.detach_pan(attachment.segment)?;
            domain.detach_pan(attachment.segment)?;
            assert!(!ip(&["-o", "link", "show"]).contains("pan-renamed"));
            domain.attach_pan(replacement, attachment)?;
            Ok(File::open("/proc/thread-self/ns/net").unwrap())
        })
        .unwrap();
        outside_worker.join().unwrap();

        assert!(ip(&["-4", "-o", "addr", "show", "dev", "pan-carrier"]).is_empty());
        assert!(ip(&["-o", "link", "show", "dev", "pan-carrier"]).contains("LOWER_UP"));
        assert!(!ip(&["-o", "link", "show"]).contains("pan-data"));
        std::thread::spawn(move || {
            setns(namespace, CloneFlags::CLONE_NEWNET).unwrap();
            assert!(!ip(&["-o", "link", "show"]).contains("pan-data"));
        })
        .join()
        .unwrap();
    })
    .join()
    .unwrap();
}
