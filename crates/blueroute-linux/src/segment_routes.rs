//! Bind locally planned segment routes to live Linux PAN attachments.

use std::collections::{BTreeMap, BTreeSet};

use blueroute_core::{
    CoreError, ErrorKind, IpPrefix, Ipv4AddressPool, Ipv4StarAddressPlan, NetworkId, NodeId,
    ReportedTopology, SegmentId, SegmentRoute, client_address, ensure_ipv4_segment_available,
    hub_address, hub_segment_of, star_addresses,
};

use crate::route_projection::private_prefix;
use crate::{
    LinuxOwnedRouteOperator, LinuxRoute, LinuxRouteExecutionReport, NetworkInterfaceHandle,
    execute_linux_route_reconciliation,
};

/// A live local PAN attachment, verified by the caller against local link and address state.
/// Use the bridge for a hosted segment and the PANU interface for an uplink.
/// Privileged route ownership must be verified independently.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalSegmentAttachment {
    pub network: NetworkId,
    pub segment: SegmentId,
    pub interface: NetworkInterfaceHandle,
    pub address: IpPrefix,
}

fn invalid(message: &'static str) -> CoreError {
    CoreError::new(ErrorKind::InvalidInput, message)
}

/// Resolve routes from `plan_segment_routes` against the same verified topology and local
/// attachments. A next hop is identified by both its NodeId and the segment on which it is
/// reached. A missing or ambiguous live binding fails the entire projection.
///
/// The result is desired state for `execute_linux_route_reconciliation`, which separately
/// requires full route observation and atomic ownership checks at the write boundary.
pub fn project_ipv4_segment_routes(
    network: NetworkId,
    pool: Ipv4AddressPool,
    local: NodeId,
    topology: &ReportedTopology,
    routes: &[SegmentRoute],
    attachments: &[LocalSegmentAttachment],
) -> Result<Vec<LinuxRoute>, CoreError> {
    if *network.as_bytes() == [0; 16] || *local.as_bytes() == [0; 16] {
        return Err(invalid("zero route network or local node identity"));
    }

    if routes.is_empty() {
        return Ok(Vec::new());
    }
    let mut output = BTreeMap::new();

    let bootstrap = Ipv4StarAddressPlan::for_network(network, pool)?;
    let hubs: BTreeMap<_, _> = topology
        .graph
        .segments()
        .map(|(id, star)| (*id, star.nap))
        .collect();
    let mut clients = BTreeMap::<_, BTreeSet<_>>::new();
    for (_, link) in topology.graph.links() {
        if link.is_forwarding_candidate() && hubs.get(&link.segment_id) == Some(&link.nap) {
            clients
                .entry(link.segment_id)
                .or_default()
                .insert(link.panu);
        }
    }

    let mut bindings = BTreeMap::new();
    let mut interfaces = BTreeSet::new();
    for attachment in attachments {
        if attachment.network != network
            || bindings.insert(attachment.segment, attachment).is_some()
            || !interfaces.insert(&attachment.interface)
        {
            return Err(invalid("foreign or ambiguous local PAN attachment"));
        }
    }

    for route in routes {
        if route.hops == 0
            || route.via == local
            || *route.via.as_bytes() == [0; 16]
            || *route.segment.as_bytes() == [0; 16]
            || *route.via_segment.as_bytes() == [0; 16]
        {
            return Err(invalid("invalid segment route identity or hop count"));
        }
        private_prefix(route.prefix)?;
        if topology.prefixes.get(&route.segment) != Some(&route.prefix)
            || !hubs.contains_key(&route.segment)
        {
            return Err(invalid("destination does not match the verified segment"));
        }
        if route.prefix != bootstrap.segment {
            hub_segment_of(network, pool, hub_address(route.prefix)?)?;
        }

        // Even a directly connected segment with a missing attachment must not become a
        // routed destination.
        ensure_ipv4_segment_available(
            route.prefix,
            topology.prefixes.iter().filter_map(|(segment, prefix)| {
                let directly_connected = hubs.get(segment) == Some(&local)
                    || clients
                        .get(segment)
                        .is_some_and(|nodes| nodes.contains(&local));
                directly_connected.then_some(*prefix)
            }),
        )?;
        ensure_ipv4_segment_available(route.prefix, output.keys().copied())?;

        let attachment = bindings
            .get(&route.via_segment)
            .ok_or_else(|| invalid("missing live attachment for first-hop segment"))?;
        let segment = *topology
            .prefixes
            .get(&route.via_segment)
            .ok_or_else(|| invalid("first-hop segment has no verified prefix"))?;
        private_prefix(segment)?;
        let hub = *hubs
            .get(&route.via_segment)
            .ok_or_else(|| invalid("first-hop segment has no verified hub"))?;
        let star = star_addresses(
            network,
            pool,
            (segment != bootstrap.segment).then_some(segment),
            local,
        )?;
        let active_clients = clients.get(&route.via_segment);
        for node in [local, route.via] {
            if node != hub && !active_clients.is_some_and(|nodes| nodes.contains(&node)) {
                return Err(invalid(
                    "local node or next hop is absent from the first-hop segment",
                ));
            }
        }
        let local_address = if local == hub { star.hub } else { star.client };
        if attachment.address != local_address {
            return Err(invalid(
                "live local address differs from the first-hop segment plan",
            ));
        }
        let next_hop = if route.via == hub {
            star.hub
        } else {
            client_address(segment, route.via)?
        };
        for client in active_clients.into_iter().flatten() {
            let address = client_address(segment, *client)?;
            if (*client != local && address == local_address)
                || (*client != route.via && address == next_hop)
            {
                return Err(invalid("ambiguous address on the first-hop segment"));
            }
        }

        output.insert(
            route.prefix,
            LinuxRoute {
                destination: route.prefix,
                via: Some(next_hop.address),
                interface: attachment.interface.clone(),
                metric: route.hops,
                owner: network,
            },
        );
    }
    Ok(output.into_values().collect())
}

/// Project and reconcile the complete desired route set of one network. An empty route set
/// withdraws its stale routes. The operator must prove ownership of the profile and route state
/// at the write boundary and confirm the active attachment for an upsert. Any write failure
/// requires a fresh reconciliation.
pub fn reconcile_ipv4_segment_routes(
    network: NetworkId,
    pool: Ipv4AddressPool,
    local: NodeId,
    topology: &ReportedTopology,
    routes: &[SegmentRoute],
    attachments: &[LocalSegmentAttachment],
    operator: &mut impl LinuxOwnedRouteOperator,
) -> Result<LinuxRouteExecutionReport, CoreError> {
    let desired = project_ipv4_segment_routes(network, pool, local, topology, routes, attachments)?;
    execute_linux_route_reconciliation(network, &desired, operator)
}

#[cfg(test)]
pub(super) mod tests {
    use std::net::Ipv4Addr;

    use blueroute_core::{
        LinkHealth, MemberReport, NodeCapabilities, build_reported_topology, plan_segment_routes,
        reported,
    };

    use super::*;

    pub(crate) const NETWORK: NetworkId = NetworkId::from_bytes([1; 16]);
    pub(crate) const POOL: Ipv4AddressPool = Ipv4AddressPool {
        network: Ipv4Addr::new(10, 7, 0, 0),
        pool_prefix_len: 16,
        segment_prefix_len: 24,
    };
    pub(crate) const BOOTSTRAP: SegmentId = SegmentId::from_bytes([1; 16]);
    const SECOND: SegmentId = SegmentId::from_bytes([2; 16]);
    pub(crate) const HOST: NodeId = NodeId::from_bytes([1; 16]);
    pub(crate) const ROUTER: NodeId = NodeId::from_bytes([2; 16]);
    const CLIENT: NodeId = NodeId::from_bytes([3; 16]);

    fn report(origin: NodeId) -> MemberReport {
        MemberReport {
            origin,
            sequence: 1,
            expires_at_ms: 60_000,
            capabilities: NodeCapabilities {
                routing: reported(Some(origin == ROUTER)),
                ..NodeCapabilities::default()
            },
            hosted_segment: None,
            uplink: None,
            links: BTreeMap::new(),
            candidates: BTreeMap::new(),
        }
    }

    pub(crate) fn two_stars() -> ReportedTopology {
        let mut host = report(HOST);
        let mut router = report(ROUTER);
        let mut client = report(CLIENT);
        let bootstrap = Ipv4StarAddressPlan::for_network(NETWORK, POOL).unwrap();
        host.hosted_segment = Some((BOOTSTRAP, bootstrap.segment));
        router.hosted_segment = Some((
            SECOND,
            IpPrefix::new(Ipv4Addr::new(10, 7, 2, 0).into(), 24).unwrap(),
        ));
        host.links.insert(ROUTER, (BOOTSTRAP, LinkHealth::Healthy));
        router.links.insert(HOST, (BOOTSTRAP, LinkHealth::Healthy));
        router.links.insert(CLIENT, (SECOND, LinkHealth::Healthy));
        client.links.insert(ROUTER, (SECOND, LinkHealth::Healthy));
        router.uplink = Some(HOST);
        client.uplink = Some(ROUTER);

        build_reported_topology([&host, &router, &client]).unwrap()
    }

    pub(crate) fn attachment(
        segment: SegmentId,
        address: IpPrefix,
        interface: &str,
    ) -> LocalSegmentAttachment {
        LocalSegmentAttachment {
            network: NETWORK,
            segment,
            interface: NetworkInterfaceHandle::new(interface).unwrap(),
            address,
        }
    }

    #[test]
    fn same_router_binds_as_client_on_one_star_and_hub_on_another() {
        let topology = two_stars();
        let approved = BTreeSet::from([ROUTER]);
        let bootstrap = topology.prefixes[&BOOTSTRAP];
        let second = topology.prefixes[&SECOND];
        let host_address = Ipv4StarAddressPlan::for_network(NETWORK, POOL)
            .unwrap()
            .host;

        for (local, binding, destination, via) in [
            (
                HOST,
                attachment(BOOTSTRAP, host_address, "br0"),
                second,
                client_address(bootstrap, ROUTER).unwrap(),
            ),
            (
                CLIENT,
                attachment(SECOND, client_address(second, CLIENT).unwrap(), "bnep0"),
                bootstrap,
                blueroute_core::hub_address(second).unwrap(),
            ),
        ] {
            let routes = plan_segment_routes(&topology, &approved, local);
            let interface = binding.interface.clone();
            assert_eq!(
                project_ipv4_segment_routes(NETWORK, POOL, local, &topology, &routes, &[binding])
                    .unwrap(),
                [LinuxRoute {
                    destination,
                    via: Some(via.address),
                    interface,
                    metric: 1,
                    owner: NETWORK,
                }]
            );
        }
    }

    #[test]
    fn missing_stale_or_ambiguous_local_binding_rejects_projection() {
        let topology = two_stars();
        let routes = plan_segment_routes(&topology, &BTreeSet::from([ROUTER]), HOST);
        let bootstrap = topology.prefixes[&BOOTSTRAP];
        let host_address = Ipv4StarAddressPlan::for_network(NETWORK, POOL)
            .unwrap()
            .host;
        let correct = attachment(BOOTSTRAP, host_address, "br0");
        let mut foreign = correct.clone();
        foreign.network = NetworkId::from_bytes([8; 16]);

        for bindings in [
            vec![],
            vec![attachment(
                BOOTSTRAP,
                client_address(bootstrap, ROUTER).unwrap(),
                "br0",
            )],
            vec![correct.clone(), attachment(BOOTSTRAP, host_address, "br1")],
            vec![foreign],
        ] {
            assert!(
                project_ipv4_segment_routes(NETWORK, POOL, HOST, &topology, &routes, &bindings)
                    .is_err()
            );
        }
    }

    #[test]
    fn losing_approval_yields_empty_desired_routes_even_after_detachment() {
        let topology = two_stars();
        let routes = plan_segment_routes(&topology, &BTreeSet::new(), HOST);
        assert_eq!(
            project_ipv4_segment_routes(NETWORK, POOL, HOST, &topology, &routes, &[]).unwrap(),
            []
        );
    }

    #[test]
    fn next_hop_membership_and_destination_prefix_must_match_topology() {
        let topology = two_stars();
        let routes = plan_segment_routes(&topology, &BTreeSet::from([ROUTER]), HOST);
        let bootstrap = topology.prefixes[&BOOTSTRAP];
        let host_address = Ipv4StarAddressPlan::for_network(NETWORK, POOL)
            .unwrap()
            .host;
        let binding = attachment(BOOTSTRAP, host_address, "br0");
        for forged in [
            SegmentRoute {
                via: CLIENT,
                ..routes[0]
            },
            SegmentRoute {
                prefix: bootstrap,
                ..routes[0]
            },
        ] {
            assert!(
                project_ipv4_segment_routes(
                    NETWORK,
                    POOL,
                    HOST,
                    &topology,
                    &[forged],
                    std::slice::from_ref(&binding),
                )
                .is_err()
            );
        }
    }

    #[test]
    fn reported_destination_must_be_a_segment_in_the_network_address_plan() {
        let host = Ipv4StarAddressPlan::for_network(NETWORK, POOL)
            .unwrap()
            .host;
        let binding = attachment(BOOTSTRAP, host, "br0");
        for prefix in [
            IpPrefix::new(Ipv4Addr::new(10, 8, 0, 0).into(), 24).unwrap(),
            IpPrefix::new(Ipv4Addr::new(10, 7, 2, 0).into(), 25).unwrap(),
        ] {
            let mut topology = two_stars();
            topology.prefixes.insert(SECOND, prefix);
            let routes = plan_segment_routes(&topology, &BTreeSet::from([ROUTER]), HOST);
            assert_eq!(routes.len(), 1);
            assert!(
                project_ipv4_segment_routes(
                    NETWORK,
                    POOL,
                    HOST,
                    &topology,
                    &routes,
                    std::slice::from_ref(&binding),
                )
                .is_err(),
                "accepted remote segment {prefix:?} outside the address plan"
            );
        }
    }
}
