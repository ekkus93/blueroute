//! Where a client dials when its plan attaches it to a hub (P9-004 T6d3c1). Pure.
//!
//! A client's adopted plan names its hub. Everything else comes from verified records and this
//! node's own trust: the hub's segment from the hub's own signed record, its radio address
//! from an unambiguous radio hint, and the key to expect from a direct pin or a vouch chain
//! rooted in this node's approvals ([`crate::DurablePeerTrustOperations::control_pin_for`]).
//! The client's own address in that segment comes from its NodeId alone
//! ([`blueroute_core::client_address`]); if another client of the same star shares it, there
//! is no target. Any missing or inconsistent piece means no target: the client keeps
//! the link it has and dials nothing new (fail closed).

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddrV4};

use blueroute_core::{
    CoreError, ErrorKind, IpPrefix, Ipv4AddressPool, NapSelection, NetworkId, NodeId,
};

use crate::{CONTROL_TCP_PORT, PinnedControlTlsPeer};

/// A hub a client may dial, and the address it dials from.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientTarget {
    pub hub: NodeId,
    /// The hub's radio address, from its verified record.
    pub radio: [u8; 6],
    /// The key the hub must prove in TLS.
    pub pin: PinnedControlTlsPeer,
    /// The segment the hub announces.
    pub segment: IpPrefix,
    /// This client's address in that segment.
    pub lease: IpPrefix,
    /// The hub's control listener: `.1` of its segment.
    pub endpoint: SocketAddrV4,
}

/// The verified inputs a client target is computed from.
pub struct TargetInputs<'a> {
    pub network: NetworkId,
    pub pool: Ipv4AddressPool,
    /// This node.
    pub node: NodeId,
    /// The plan this node's operator adopted.
    pub adopted: &'a NapSelection,
    /// Each hub's segment, from its own verified record.
    pub hub_segments: &'a BTreeMap<NodeId, IpPrefix>,
    /// Unambiguous radio hints from verified records.
    pub radios: &'a BTreeMap<NodeId, [u8; 6]>,
}

fn missing(message: &'static str) -> CoreError {
    CoreError::new(ErrorKind::InvalidState, message)
}

/// The hub this node's adopted plan attaches it to, as a target; `None` when it is attached to
/// no hub. `pin_for` gives the key this node expects of a member (direct pin or vouch).
pub fn client_target(
    inputs: &TargetInputs<'_>,
    pin_for: impl FnOnce(NodeId) -> Result<PinnedControlTlsPeer, CoreError>,
) -> Result<Option<ClientTarget>, CoreError> {
    let part = blueroute_core::local_nap_part(inputs.adopted, inputs.node)?;
    let Some(hub) = part.attached_to else {
        return Ok(None);
    };
    let segment = *inputs
        .hub_segments
        .get(&hub)
        .ok_or_else(|| missing("the assigned hub's record announces no segment"))?;
    let host = blueroute_core::hub_address(segment)?;
    // The segment must be one this network's plan allows a hub to serve.
    if blueroute_core::hub_segment_of(inputs.network, inputs.pool, host)? != segment {
        return Err(missing(
            "the assigned hub's segment is not one the plan allows",
        ));
    }
    let clients: Vec<NodeId> = inputs
        .adopted
        .stars
        .iter()
        .find(|star| star.hub == hub)
        .map(|star| star.clients.clone())
        .ok_or_else(|| missing("the adopted plan has no star for the assigned hub"))?;
    let lease = blueroute_core::client_address(segment, inputs.node)?;
    // Another client of the same star on this address: the hub would refuse one of the two.
    if blueroute_core::colliding_client(segment, inputs.node, clients)?.is_some() {
        return Err(CoreError::new(
            ErrorKind::AddressConflict,
            "another client of the assigned hub has this node's address",
        ));
    }
    let radio = *inputs
        .radios
        .get(&hub)
        .ok_or_else(|| missing("the assigned hub has no unambiguous radio address"))?;
    let pin = pin_for(hub)?;
    if pin.network() != inputs.network || pin.node() != hub {
        return Err(CoreError::new(
            ErrorKind::AuthenticationFailed,
            "the expected key is not scoped to the assigned hub and network",
        ));
    }
    let IpAddr::V4(address) = host.address else {
        return Err(missing("the hub address is not IPv4"));
    };
    Ok(Some(ClientTarget {
        hub,
        radio,
        pin,
        segment,
        lease,
        endpoint: SocketAddrV4::new(address, CONTROL_TCP_PORT),
    }))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use blueroute_core::NapAssignment;
    use blueroute_protocol::peer_pin::SpkiSha256;

    use super::*;

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    fn network() -> NetworkId {
        NetworkId::from_bytes([0x5a; 16])
    }

    fn prefix(octets: [u8; 4], len: u8) -> IpPrefix {
        IpPrefix::new(IpAddr::V4(octets.into()), len).unwrap()
    }

    fn pin(of: u8) -> PinnedControlTlsPeer {
        PinnedControlTlsPeer::new(
            network(),
            node(of),
            SpkiSha256::from_verified_certificate_digest([of; 32]).unwrap(),
        )
        .unwrap()
    }

    /// Hub 1 (the first host) serves 4; member hub 2 serves 3 and 5.
    fn plan() -> NapSelection {
        NapSelection {
            stars: vec![
                NapAssignment {
                    hub: node(1),
                    clients: vec![node(2), node(4)],
                },
                NapAssignment {
                    hub: node(2),
                    clients: vec![node(3), node(5)],
                },
            ],
            unserved: BTreeSet::new(),
        }
    }

    fn segments() -> BTreeMap<NodeId, IpPrefix> {
        let bootstrap =
            blueroute_core::Ipv4StarAddressPlan::for_network(network(), Ipv4AddressPool::default())
                .unwrap()
                .segment;
        [
            (node(1), bootstrap),
            (node(2), prefix([10, 201, 91, 0], 24)),
        ]
        .into()
    }

    fn radios() -> BTreeMap<NodeId, [u8; 6]> {
        [
            (node(1), [0x02, 0, 0, 0, 0, 1]),
            (node(2), [0x02, 0, 0, 0, 0, 2]),
        ]
        .into()
    }

    /// T6d3c1: client 3, assigned to member hub 2, dials 2's `.1` from its own address in 2's
    /// segment, over 2's radio address, expecting the key `pin_for` gives for 2. Client 5 in
    /// the same star gets a different address. A hub with no uplink has no target.
    #[test]
    fn a_client_targets_its_assigned_hub_from_verified_records() {
        let (plan, segments, radios) = (plan(), segments(), radios());
        let inputs = |me| TargetInputs {
            network: network(),
            pool: Ipv4AddressPool::default(),
            node: node(me),
            adopted: &plan,
            hub_segments: &segments,
            radios: &radios,
        };
        let target = client_target(&inputs(3), |hub| Ok(pin(hub.as_bytes()[0])))
            .unwrap()
            .unwrap();
        assert_eq!(target.hub, node(2));
        assert_eq!(target.radio, [0x02, 0, 0, 0, 0, 2]);
        assert_eq!(target.pin, pin(2));
        assert_eq!(target.segment, prefix([10, 201, 91, 0], 24));
        assert_eq!(
            *target.endpoint.ip(),
            std::net::Ipv4Addr::new(10, 201, 91, 1)
        );
        assert_eq!(target.endpoint.port(), CONTROL_TCP_PORT);
        assert_eq!(
            target.lease,
            blueroute_core::client_address(target.segment, node(3)).unwrap()
        );
        let other = client_target(&inputs(5), |hub| Ok(pin(hub.as_bytes()[0])))
            .unwrap()
            .unwrap();
        assert_ne!(other.lease, target.lease);
        // Hub 1 attaches to no hub; member hub 2 attaches to hub 1 (its uplink).
        assert_eq!(client_target(&inputs(1), |_| unreachable!()).unwrap(), None);
        assert_eq!(
            client_target(&inputs(2), |hub| Ok(pin(hub.as_bytes()[0])))
                .unwrap()
                .unwrap()
                .hub,
            node(1)
        );
    }

    /// No target without the hub's segment, an allowed segment, its radio address, or a key
    /// scoped to that hub; a refused key refuses the target.
    #[test]
    fn any_missing_or_inconsistent_piece_means_no_target() {
        let plan = plan();
        let radios = radios();
        let check =
            |segments: &BTreeMap<NodeId, IpPrefix>,
             radios: &BTreeMap<NodeId, [u8; 6]>,
             pin_for: &dyn Fn(NodeId) -> Result<PinnedControlTlsPeer, CoreError>| {
                client_target(
                    &TargetInputs {
                        network: network(),
                        pool: Ipv4AddressPool::default(),
                        node: node(3),
                        adopted: &plan,
                        hub_segments: segments,
                        radios,
                    },
                    pin_for,
                )
            };
        let good = |hub: NodeId| Ok(pin(hub.as_bytes()[0]));
        assert!(check(&segments(), &radios, &good).unwrap().is_some());
        let mut no_segment = segments();
        no_segment.remove(&node(2));
        assert!(check(&no_segment, &radios, &good).is_err());
        let mut outside = segments();
        outside.insert(node(2), prefix([192, 168, 7, 0], 24));
        assert!(check(&outside, &radios, &good).is_err());
        let mut no_radio = radios.clone();
        no_radio.remove(&node(2));
        assert!(check(&segments(), &no_radio, &good).is_err());
        let wrong_hub = |_: NodeId| Ok(pin(9));
        assert_eq!(
            check(&segments(), &radios, &wrong_hub).unwrap_err().kind(),
            ErrorKind::AuthenticationFailed
        );
        let refused = |_: NodeId| {
            Err(CoreError::new(
                ErrorKind::AuthenticationFailed,
                "no key for this member",
            ))
        };
        assert!(check(&segments(), &radios, &refused).is_err());
        // Another client of hub 2 with node 3's address: no target.
        let mut twin = [0u8; 16];
        twin[..4].copy_from_slice(&(u32::from_be_bytes([3, 3, 3, 3]) + 253).to_be_bytes());
        let mut shared = plan.clone();
        shared.stars[1].clients.push(NodeId::from_bytes(twin));
        let error = client_target(
            &TargetInputs {
                network: network(),
                pool: Ipv4AddressPool::default(),
                node: node(3),
                adopted: &shared,
                hub_segments: &segments(),
                radios: &radios,
            },
            good,
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::AddressConflict);
    }
}
