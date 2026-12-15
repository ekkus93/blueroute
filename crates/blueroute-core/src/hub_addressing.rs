//! Addresses for a network with several hubs (P9-004 T6e1, design D8). Pure.
//!
//! Each hub hosts its own segment. The network's first host keeps the bootstrap segment
//! ([`Ipv4StarAddressPlan::for_network`]); any other hub chooses one with
//! [`choose_hub_segment`], avoiding the segments other hubs' verified records hold and the
//! host's own routes, and announces it in its signed record. Members read a hub's segment from
//! that record; they never compute it themselves. If two hubs pick overlapping segments before
//! seeing each other's records, [`hub_must_yield`] says which re-chooses, the same on every node.
//!
//! Within a segment the hub is `.1`. A client's address comes from [`client_address`]: a slot
//! derived from its NodeId, probing past clients of the same star that claimed the slot first,
//! so every node computes the same address for the same star.

use std::collections::{BTreeMap, BTreeSet};
use std::net::{IpAddr, Ipv4Addr};

use crate::{
    CoreError, ErrorKind, IpPrefix, Ipv4AddressPool, Ipv4StarAddressPlan, NetworkId, NodeId,
    SegmentId, SegmentIpv4Allocator, normalized_ipv4_prefix,
};

fn overlap(a: IpPrefix, b: IpPrefix) -> bool {
    crate::ensure_ipv4_segment_available(a, [b]).is_err()
}

/// The segment a hub other than the bootstrap host takes: the allocator's deterministic choice
/// for `segment`, avoiding every prefix in `taken` (other hubs' announced segments, the
/// bootstrap segment among them) and `foreign` (this host's own routes and addresses).
pub fn choose_hub_segment(
    network: NetworkId,
    segment: SegmentId,
    pool: Ipv4AddressPool,
    taken: impl IntoIterator<Item = IpPrefix>,
    foreign: impl IntoIterator<Item = IpPrefix>,
) -> Result<IpPrefix, CoreError> {
    let bootstrap = Ipv4StarAddressPlan::for_network(network, pool)?.segment;
    let mut held: Vec<IpPrefix> = vec![bootstrap];
    for prefix in taken {
        held.push(normalized_ipv4_prefix(prefix)?);
    }
    let foreign: Vec<IpPrefix> = foreign.into_iter().collect();
    let mut allocator = SegmentIpv4Allocator::new(pool)?;
    // Treat the held segments as foreign: the allocator then probes past every one of them.
    allocator.allocate(segment, held.into_iter().chain(foreign))
}

/// Whether the hub `own` (announcing `own_prefix`) must choose again because another hub's
/// announced segment overlaps it. A hub on the bootstrap segment yields only to another hub on
/// it with a smaller NodeId (no hub but the first host chooses it, so two there means one is
/// faulty or lying: the T17 bar). Otherwise a hub yields to the bootstrap segment, or to an
/// overlapping hub with a smaller NodeId. Every node reaches the same answer from the same
/// records.
pub fn hub_must_yield(
    network: NetworkId,
    pool: Ipv4AddressPool,
    own: NodeId,
    own_prefix: IpPrefix,
    others: &BTreeMap<NodeId, IpPrefix>,
) -> Result<bool, CoreError> {
    let bootstrap = Ipv4StarAddressPlan::for_network(network, pool)?.segment;
    let own_prefix = normalized_ipv4_prefix(own_prefix)?;
    let own_bootstrap = own_prefix == bootstrap;
    for (other, prefix) in others {
        if *other == own {
            continue;
        }
        let prefix = normalized_ipv4_prefix(*prefix)?;
        if !overlap(own_prefix, prefix) {
            continue;
        }
        let other_bootstrap = prefix == bootstrap;
        let yields = match (own_bootstrap, other_bootstrap) {
            (true, true) => *other < own,
            (true, false) => false,
            (false, true) => true,
            (false, false) => *other < own,
        };
        if yields {
            return Ok(true);
        }
    }
    Ok(false)
}

fn slot_range(prefix: IpPrefix) -> Result<(u32, u32), CoreError> {
    let prefix = normalized_ipv4_prefix(prefix)?;
    let host_bits = 32 - u32::from(prefix.prefix_len);
    if host_bits < 3 {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "a hub segment needs room for its hub and clients",
        ));
    }
    let IpAddr::V4(network) = prefix.address else {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "IPv4 segment required",
        ));
    };
    // .0 is the network, .1 the hub, the last address broadcast: clients take the rest.
    Ok((u32::from(network), (1_u32 << host_bits) - 3))
}

/// The address of `client` in the star whose hub hosts `prefix`, given the star's clients.
/// Clients are placed in order of their preferred slot, then NodeId; each takes its preferred
/// slot or, if an earlier one holds it, the next free one. `client` must be in `star_clients`.
pub fn client_address(
    prefix: IpPrefix,
    client: NodeId,
    star_clients: &BTreeSet<NodeId>,
) -> Result<IpPrefix, CoreError> {
    if !star_clients.contains(&client) {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "the client is not in this star",
        ));
    }
    let (network, slots) = slot_range(prefix)?;
    if star_clients.len() as u64 > u64::from(slots) {
        return Err(CoreError::new(
            ErrorKind::CapabilityUnavailable,
            "more clients than addresses in the hub segment",
        ));
    }
    let preferred = |node: &NodeId| {
        let bytes = node.as_bytes();
        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % slots
    };
    let mut order: Vec<(u32, NodeId)> = star_clients
        .iter()
        .map(|node| (preferred(node), *node))
        .collect();
    order.sort();
    let mut used = BTreeSet::new();
    for (start, node) in order {
        let mut slot = start;
        while !used.insert(slot) {
            slot = (slot + 1) % slots;
        }
        if node == client {
            let address = Ipv4Addr::from(network + 2 + slot);
            return IpPrefix::new(IpAddr::V4(address), prefix.prefix_len);
        }
    }
    unreachable!("the client is in the star")
}

/// The hub's own address in its segment: `.1`.
pub fn hub_address(prefix: IpPrefix) -> Result<IpPrefix, CoreError> {
    let (network, _) = slot_range(prefix)?;
    IpPrefix::new(IpAddr::V4(Ipv4Addr::from(network + 1)), prefix.prefix_len)
}

/// The segment a hub whose own address is `host` serves (T6e2c1), or an error when `host` is
/// not a hub address this network allows. On the bootstrap segment only the bootstrap host's
/// address is accepted, exactly as before; elsewhere the address must be `.1` of a segment of
/// the pool's size, inside the pool.
pub fn hub_segment_of(
    network: NetworkId,
    pool: Ipv4AddressPool,
    host: IpPrefix,
) -> Result<IpPrefix, CoreError> {
    let plan = Ipv4StarAddressPlan::for_network(network, pool)?;
    let segment = normalized_ipv4_prefix(host)?;
    let refused = || {
        CoreError::new(
            ErrorKind::InvalidState,
            "the hub address is not one this network's address plan allows",
        )
    };
    if overlap(segment, plan.segment) {
        return if host == plan.host {
            Ok(plan.segment)
        } else {
            Err(refused())
        };
    }
    let whole_pool = IpPrefix::new(IpAddr::V4(pool.network), pool.pool_prefix_len)?;
    if segment.prefix_len != pool.segment_prefix_len
        || !overlap(segment, whole_pool)
        || host != hub_address(segment)?
    {
        return Err(refused());
    }
    Ok(segment)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network() -> NetworkId {
        NetworkId::from_bytes([0x5a; 16])
    }

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    fn segment(value: u8) -> SegmentId {
        SegmentId::from_bytes([value; 16])
    }

    fn prefix(a: u8, b: u8, c: u8, len: u8) -> IpPrefix {
        IpPrefix::new(IpAddr::V4(Ipv4Addr::new(10, a, b, c)), len).unwrap()
    }

    fn pool() -> Ipv4AddressPool {
        Ipv4AddressPool::default()
    }

    #[test]
    fn a_new_hub_avoids_the_bootstrap_other_hubs_and_local_routes() {
        let bootstrap = Ipv4StarAddressPlan::for_network(network(), pool())
            .unwrap()
            .segment;
        let first = choose_hub_segment(network(), segment(1), pool(), [], []).unwrap();
        assert!(!overlap(first, bootstrap));
        // The same inputs give the same segment.
        assert_eq!(
            first,
            choose_hub_segment(network(), segment(1), pool(), [], []).unwrap()
        );
        // Another hub holds it: probe past. A local route covers the next: past that too.
        let second = choose_hub_segment(network(), segment(1), pool(), [first], []).unwrap();
        assert!(!overlap(second, first) && !overlap(second, bootstrap));
        let third = choose_hub_segment(network(), segment(1), pool(), [first], [second]).unwrap();
        assert!(
            ![first, second, bootstrap]
                .iter()
                .any(|p| overlap(third, *p))
        );
    }

    #[test]
    fn overlapping_hubs_settle_the_same_way_everywhere() {
        let bootstrap = Ipv4StarAddressPlan::for_network(network(), pool())
            .unwrap()
            .segment;
        let shared = prefix(201, 77, 0, 24);
        let others = BTreeMap::from([(node(1), shared), (node(3), prefix(201, 91, 0, 24))]);
        // Node 2 overlaps node 1, which has the smaller id: node 2 yields, node 1 keeps it.
        assert!(hub_must_yield(network(), pool(), node(2), shared, &others).unwrap());
        let mut from_two = others.clone();
        from_two.insert(node(2), shared);
        assert!(!hub_must_yield(network(), pool(), node(1), shared, &from_two).unwrap());
        // A hub on the bootstrap segment keeps it against everyone else, and anyone else
        // overlapping it yields.
        let with_bootstrap = BTreeMap::from([(node(9), bootstrap)]);
        assert!(!hub_must_yield(network(), pool(), node(9), bootstrap, &others).unwrap());
        // Half of the bootstrap segment: overlapping, not equal.
        let IpAddr::V4(boot) = bootstrap.address else {
            unreachable!()
        };
        let overlapping = prefix(boot.octets()[1], boot.octets()[2], 128, 25);
        assert!(hub_must_yield(network(), pool(), node(1), overlapping, &with_bootstrap).unwrap());
        // Two on the bootstrap segment (one faulty): the smaller NodeId keeps it.
        assert!(
            hub_must_yield(
                network(),
                pool(),
                node(9),
                bootstrap,
                &BTreeMap::from([(node(1), bootstrap)])
            )
            .unwrap()
        );
        assert!(!hub_must_yield(network(), pool(), node(1), bootstrap, &with_bootstrap).unwrap());
        // No overlap: keep.
        assert!(
            !hub_must_yield(network(), pool(), node(5), prefix(201, 99, 0, 24), &others).unwrap()
        );
    }

    #[test]
    fn clients_get_distinct_stable_addresses_inside_the_segment() {
        let hub = prefix(201, 40, 0, 24);
        assert_eq!(hub_address(hub).unwrap(), prefix(201, 40, 1, 24));
        // Nodes 1 and 254 prefer the same slot (their first bytes agree modulo 253).
        let colliding = NodeId::from_bytes([1, 1, 1, 254, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let star: BTreeSet<NodeId> = [node(1), node(2), colliding].into();
        let addresses: BTreeSet<IpPrefix> = star
            .iter()
            .map(|client| client_address(hub, *client, &star).unwrap())
            .collect();
        assert_eq!(addresses.len(), 3);
        for address in &addresses {
            let IpAddr::V4(v4) = address.address else {
                panic!()
            };
            let last = v4.octets()[3];
            assert!((2..=254).contains(&last), "{v4}");
            assert_eq!(v4.octets()[..3], [10, 201, 40]);
        }
        // A client that does not collide keeps its address when others join or leave.
        let alone: BTreeSet<NodeId> = [node(2)].into();
        assert_eq!(
            client_address(hub, node(2), &alone).unwrap(),
            client_address(hub, node(2), &star).unwrap()
        );
        assert!(client_address(hub, node(7), &star).is_err());
        assert!(client_address(prefix(201, 40, 0, 30), node(2), &alone).is_err());
    }

    /// T6e2c1: the bootstrap host's address serves the bootstrap segment, and nothing else on
    /// that segment is a hub. A member hub's `.1` in a pool segment serves its segment; a
    /// client address, a wrong size, or an address outside the pool is refused.
    #[test]
    fn a_hub_address_names_the_segment_it_serves() {
        let v4 = |octets: [u8; 4], len| IpPrefix::new(IpAddr::V4(octets.into()), len).unwrap();
        let plan = Ipv4StarAddressPlan::for_network(network(), pool()).unwrap();
        assert_eq!(
            hub_segment_of(network(), pool(), plan.host).unwrap(),
            plan.segment
        );
        let IpAddr::V4(host) = plan.host.address else {
            unreachable!()
        };
        let not_host = v4((u32::from(host) + 1).to_be_bytes(), plan.host.prefix_len);
        assert!(hub_segment_of(network(), pool(), not_host).is_err());
        let member = v4([10, 201, 91, 1], 24);
        assert_eq!(
            hub_segment_of(network(), pool(), member).unwrap(),
            v4([10, 201, 91, 0], 24)
        );
        for refused in [
            v4([10, 201, 91, 7], 24),
            v4([10, 201, 91, 1], 25),
            v4([192, 168, 5, 1], 24),
        ] {
            assert!(
                hub_segment_of(network(), pool(), refused).is_err(),
                "{refused:?}"
            );
        }
    }
}
