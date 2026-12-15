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
//! derived from its NodeId alone, so every node computes the same address and it never moves.
//! A hub refuses a client whose slot an admitted client already holds ([`colliding_client`]).

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr};

use crate::{
    CoreError, ErrorKind, IpPrefix, Ipv4AddressPool, Ipv4StarAddressPlan, NetworkId, NodeId,
    SegmentId, SegmentIpv4Allocator, normalized_ipv4_prefix,
};

pub(crate) fn overlap(a: IpPrefix, b: IpPrefix) -> bool {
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

/// The address of `client` in the segment `prefix` (P9-004 T6d3c2): `.2` plus a slot taken
/// from the first four bytes of its NodeId. It depends on nothing but the client and the
/// segment, so a joining client knows it before it holds any record, and it never moves when
/// others join or leave. Two clients of one star can share a slot; the hub refuses the later
/// one ([`colliding_client`]) rather than let both use one address.
pub fn client_address(prefix: IpPrefix, client: NodeId) -> Result<IpPrefix, CoreError> {
    let (network, slots) = slot_range(prefix)?;
    let bytes = client.as_bytes();
    let slot = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % slots;
    IpPrefix::new(
        IpAddr::V4(Ipv4Addr::from(network + 2 + slot)),
        prefix.prefix_len,
    )
}

/// The first of `others` whose address in `prefix` is `candidate`'s, if any: the hub admits
/// `candidate` only when there is none (T6d3c2).
pub fn colliding_client(
    prefix: IpPrefix,
    candidate: NodeId,
    others: impl IntoIterator<Item = NodeId>,
) -> Result<Option<NodeId>, CoreError> {
    let wanted = client_address(prefix, candidate)?;
    for other in others {
        if other != candidate && client_address(prefix, other)? == wanted {
            return Ok(Some(other));
        }
    }
    Ok(None)
}

/// The hub's own address in its segment: `.1`.
pub fn hub_address(prefix: IpPrefix) -> Result<IpPrefix, CoreError> {
    let (network, _) = slot_range(prefix)?;
    IpPrefix::new(IpAddr::V4(Ipv4Addr::from(network + 1)), prefix.prefix_len)
}

/// The addresses of one star as a client sees it (P9-004 T6d3c2b).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarAddresses {
    pub segment: IpPrefix,
    /// The hub's control address: `.1` of the segment.
    pub hub: IpPrefix,
    /// This client's address in the segment.
    pub client: IpPrefix,
}

/// The star `node` is a client of: the network's bootstrap star with no `hub_segment`, or the
/// star of the hub announcing `hub_segment`, which must be a segment the plan lets a hub serve.
pub fn star_addresses(
    network: NetworkId,
    pool: Ipv4AddressPool,
    hub_segment: Option<IpPrefix>,
    node: NodeId,
) -> Result<StarAddresses, CoreError> {
    let segment = match hub_segment {
        None => Ipv4StarAddressPlan::for_network(network, pool)?.segment,
        Some(segment) => {
            if hub_segment_of(network, pool, hub_address(segment)?)? != segment {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "the hub's segment is not one this network's plan allows",
                ));
            }
            segment
        }
    };
    let hub = match hub_segment {
        None => Ipv4StarAddressPlan::for_network(network, pool)?.host,
        Some(_) => hub_address(segment)?,
    };
    Ok(StarAddresses {
        segment,
        hub,
        client: client_address(segment, node)?,
    })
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

    /// T6d3c2: a client's address comes from its NodeId alone, inside the segment's client
    /// range, the same whoever else is in the star. Two NodeIds that share a slot share an
    /// address, and the collision check names the other one; distinct slots do not collide.
    #[test]
    fn a_clients_address_comes_from_its_node_id_alone() {
        let hub = prefix(201, 40, 0, 24);
        assert_eq!(hub_address(hub).unwrap(), prefix(201, 40, 1, 24));
        for value in [1, 2, 7, 200, 255] {
            let address = client_address(hub, node(value)).unwrap();
            let IpAddr::V4(v4) = address.address else {
                panic!()
            };
            assert!((2..=254).contains(&v4.octets()[3]), "{v4}");
            assert_eq!(v4.octets()[..3], [10, 201, 40]);
            assert_eq!(address.prefix_len, 24);
        }
        // The slot is the first four bytes, big-endian, modulo 253: these land on .7 and .8.
        let id = |bytes: [u8; 4]| {
            let mut full = [0u8; 16];
            full[..4].copy_from_slice(&bytes);
            NodeId::from_bytes(full)
        };
        assert_eq!(
            client_address(hub, id([0, 0, 0, 5])).unwrap(),
            prefix(201, 40, 7, 24)
        );
        assert_eq!(
            client_address(hub, id([0, 0, 0, 6])).unwrap(),
            prefix(201, 40, 8, 24)
        );
        // 256 = 253 + 3: the high bytes count too.
        assert_eq!(
            client_address(hub, id([0, 0, 1, 0])).unwrap(),
            prefix(201, 40, 5, 24)
        );
        // Nodes 1 and this one prefer the same slot (their first four bytes agree modulo 253).
        let first = u32::from_be_bytes([1, 1, 1, 1]);
        let twin_value = first + 253;
        let mut twin = [0u8; 16];
        twin[..4].copy_from_slice(&twin_value.to_be_bytes());
        let twin = NodeId::from_bytes(twin);
        assert_eq!(
            client_address(hub, twin).unwrap(),
            client_address(hub, node(1)).unwrap()
        );
        assert_eq!(
            colliding_client(hub, twin, [node(2), node(1)]).unwrap(),
            Some(node(1))
        );
        assert_eq!(
            colliding_client(hub, node(2), [node(1), twin]).unwrap(),
            None
        );
        // Its own NodeId never counts as a collision.
        assert_eq!(colliding_client(hub, node(1), [node(1)]).unwrap(), None);
        assert!(client_address(prefix(201, 40, 0, 30), node(2)).is_err());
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

    /// T6d3c2b: with no hub segment a client sees the bootstrap star; with a member hub's
    /// segment it sees that hub's `.1` and its own address there. A segment the plan does not
    /// let a hub serve, or a non-canonical one, is refused.
    #[test]
    fn a_clients_star_is_the_bootstrap_or_an_allowed_hub_segment() {
        let plan = Ipv4StarAddressPlan::for_network(network(), pool()).unwrap();
        let bootstrap = star_addresses(network(), pool(), None, node(3)).unwrap();
        assert_eq!(bootstrap.segment, plan.segment);
        assert_eq!(bootstrap.hub, plan.host);
        assert_eq!(bootstrap.client, plan.client(node(3)).unwrap());
        let segment = prefix(201, 91, 0, 24);
        let member = star_addresses(network(), pool(), Some(segment), node(3)).unwrap();
        assert_eq!(member.segment, segment);
        assert_eq!(member.hub, prefix(201, 91, 1, 24));
        assert_eq!(member.client, client_address(segment, node(3)).unwrap());
        for refused in [
            IpPrefix::new(IpAddr::V4(Ipv4Addr::new(192, 168, 5, 0)), 24).unwrap(),
            prefix(201, 91, 0, 25),
            prefix(201, 91, 1, 24),
        ] {
            assert!(
                star_addresses(network(), pool(), Some(refused), node(3)).is_err(),
                "{refused:?}"
            );
        }
    }
}
