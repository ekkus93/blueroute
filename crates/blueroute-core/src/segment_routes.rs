//! P9-004 T7a: the routes one node needs to reach the other stars, computed from the verified
//! reports alone (design D9, P8-005 D5). Pure: nothing here touches the kernel.
//!
//! Every star is one bridged segment, so all members of a segment reach each other directly. A
//! node therefore routes each remote segment's prefix to a router on one of its own segments,
//! and only approved routers carry traffic between segments. Nothing is routed to or through a
//! segment whose prefix overlaps another segment's.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    IpPrefix, NetworkId, NodeId, ReportedTopology, Route, RouteDestination, RouteOwner, SegmentId,
};

/// One route to a remote segment.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SegmentRoute {
    pub segment: SegmentId,
    pub prefix: IpPrefix,
    /// The router, on one of this node's own segments, that traffic for `segment` goes to first.
    pub via: NodeId,
    /// The segment of this node's on which `via` is reached.
    pub via_segment: SegmentId,
    /// Routers crossed on the way, `via` included: at least 1.
    pub hops: u32,
}

impl SegmentRoute {
    /// The logical route, for the ownership-scoped Linux projection.
    pub fn route(&self, network: NetworkId) -> Route {
        Route {
            destination: RouteDestination::Segment(self.segment),
            next_hop: self.via,
            cost: self.hops,
            owner: RouteOwner::BlueRouteNetwork(network),
        }
    }
}

/// Who may carry traffic between segments: an approved router (`routers`, by this node's own
/// approval or a vouch chain from it) whose own record also claims routing. A claim alone, or an
/// approval alone, is not enough (P8-005 D5).
fn transit(topology: &ReportedTopology, routers: &BTreeSet<NodeId>, node: NodeId) -> bool {
    routers.contains(&node)
        && topology.graph.node(&node).and_then(|caps| caps.can_route()) == Some(true)
}

/// Each usable segment's members: its hub and the clients of its active links. A segment whose
/// prefix overlaps another segment's is left out.
fn usable_segments(topology: &ReportedTopology) -> BTreeMap<SegmentId, BTreeSet<NodeId>> {
    let mut members: BTreeMap<SegmentId, BTreeSet<NodeId>> = BTreeMap::new();
    for (id, segment) in topology.graph.segments() {
        if topology.prefixes.contains_key(id) {
            members.entry(*id).or_default().insert(segment.nap);
        }
    }
    for (_, link) in topology.graph.links() {
        if link.is_forwarding_candidate()
            && let Some(set) = members.get_mut(&link.segment_id)
        {
            set.insert(link.nap);
            set.insert(link.panu);
        }
    }
    let overlapping: BTreeSet<SegmentId> = members
        .keys()
        .filter(|id| {
            members.keys().any(|other| {
                other != *id
                    && crate::hub_addressing::overlap(
                        topology.prefixes[*id],
                        topology.prefixes[other],
                    )
            })
        })
        .copied()
        .collect();
    members.retain(|id, _| !overlapping.contains(id));
    members
}

/// The routes `local` needs to every segment it can reach through approved routers but is not
/// on, in segment order. Each member has at most one uplink, so the segments form a tree and the
/// path is unique; should two ever tie, fewest routers crossed wins, then the lowest first-hop
/// NodeId and the lowest segment it is reached on, so every node gives the same answer. Empty when
/// `local` is on no usable segment.
pub fn plan_segment_routes(
    topology: &ReportedTopology,
    routers: &BTreeSet<NodeId>,
    local: NodeId,
) -> Vec<SegmentRoute> {
    let members = usable_segments(topology);
    let mut segments_of: BTreeMap<NodeId, BTreeSet<SegmentId>> = BTreeMap::new();
    for (segment, nodes) in &members {
        for node in nodes {
            segments_of.entry(*node).or_default().insert(*segment);
        }
    }
    let direct = segments_of.get(&local).cloned().unwrap_or_default();
    // For each segment reached so far: how many routers away, and the first hop.
    let mut reached: BTreeMap<SegmentId, (u32, NodeId, SegmentId)> = BTreeMap::new();
    let mut frontier: Vec<SegmentId> = direct.iter().copied().collect();
    let mut hops = 0;
    while !frontier.is_empty() {
        hops += 1;
        let mut next: BTreeMap<SegmentId, (NodeId, SegmentId)> = BTreeMap::new();
        for from in &frontier {
            let inherited = reached.get(from).map(|(_, via, on)| (*via, *on));
            for router in &members[from] {
                if *router == local || !transit(topology, routers, *router) {
                    continue;
                }
                for to in &segments_of[router] {
                    if direct.contains(to) || reached.contains_key(to) {
                        continue;
                    }
                    let candidate = inherited.unwrap_or((*router, *from));
                    next.entry(*to)
                        .and_modify(|best| *best = (*best).min(candidate))
                        .or_insert(candidate);
                }
            }
        }
        frontier = next.keys().copied().collect();
        for (segment, (via, on)) in next {
            reached.insert(segment, (hops, via, on));
        }
    }
    reached
        .into_iter()
        .map(|(segment, (hops, via, via_segment))| SegmentRoute {
            segment,
            prefix: topology.prefixes[&segment],
            via,
            via_segment,
            hops,
        })
        .collect()
}

/// Whether `local` must forward IPv4 between segments: only when it is an approved router whose
/// record claims routing and it is on at least two usable segments. A single star's hub bridges
/// its clients at layer 2 and never needs it.
pub fn segment_forwarding(
    topology: &ReportedTopology,
    routers: &BTreeSet<NodeId>,
    local: NodeId,
) -> bool {
    !forwarding_segments(topology, routers, local).is_empty()
}

/// The usable local segments that require forwarding, or none if forwarding is unauthorized.
pub fn forwarding_segments(
    topology: &ReportedTopology,
    routers: &BTreeSet<NodeId>,
    local: NodeId,
) -> BTreeSet<SegmentId> {
    if !transit(topology, routers, local) {
        return BTreeSet::new();
    }
    let mut segments: BTreeSet<_> = usable_segments(topology)
        .into_iter()
        .filter_map(|(segment, nodes)| nodes.contains(&local).then_some(segment))
        .collect();
    if segments.len() < 2 {
        segments.clear();
    }
    segments
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;
    use crate::{MemberReport, NodeCapabilities, build_reported_topology, reported};

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    fn segment(value: u8) -> SegmentId {
        SegmentId::from_bytes([value; 16])
    }

    fn prefix(third: u8, len: u8) -> IpPrefix {
        IpPrefix {
            address: IpAddr::V4(Ipv4Addr::new(10, 7, third, 0)),
            prefix_len: len,
        }
    }

    fn report(origin: u8, routing: bool) -> MemberReport {
        MemberReport {
            origin: node(origin),
            sequence: 1,
            expires_at_ms: 60_000,
            capabilities: NodeCapabilities {
                routing: reported(Some(routing)),
                ..NodeCapabilities::default()
            },
            hosted_segment: None,
            uplink: None,
            links: BTreeMap::new(),
            candidates: BTreeMap::new(),
        }
    }

    /// Reports for stars given as (hub, segment byte, prefix, clients); a hub may also be a
    /// client of another star. Every link is reported by both ends.
    struct Net {
        reports: BTreeMap<u8, MemberReport>,
    }

    impl Net {
        fn new(nodes: &[(u8, bool)]) -> Self {
            Self {
                reports: nodes.iter().map(|(id, r)| (*id, report(*id, *r))).collect(),
            }
        }

        fn star(mut self, hub: u8, seg: u8, prefix: IpPrefix, clients: &[u8]) -> Self {
            self.reports.get_mut(&hub).unwrap().hosted_segment = Some((segment(seg), prefix));
            for client in clients {
                let health = crate::LinkHealth::Healthy;
                let c = self.reports.get_mut(client).unwrap();
                c.uplink = Some(node(hub));
                c.links.insert(node(hub), (segment(seg), health));
                self.reports
                    .get_mut(&hub)
                    .unwrap()
                    .links
                    .insert(node(*client), (segment(seg), health));
            }
            self
        }

        fn topology(&self) -> ReportedTopology {
            build_reported_topology(self.reports.values()).unwrap()
        }
    }

    fn routers(ids: &[u8]) -> BTreeSet<NodeId> {
        ids.iter().map(|id| node(*id)).collect()
    }

    /// A hosts S1 with clients B and L; B, a router, hosts S2 with client C.
    fn two_stars() -> Net {
        Net::new(&[(1, true), (2, true), (3, false), (4, false)])
            .star(1, 0x11, prefix(1, 24), &[2, 4])
            .star(2, 0x22, prefix(2, 24), &[3])
    }

    fn only(routes: &[SegmentRoute]) -> (SegmentId, NodeId, SegmentId, u32) {
        assert_eq!(routes.len(), 1, "{routes:?}");
        let route = routes[0];
        (route.segment, route.via, route.via_segment, route.hops)
    }

    #[test]
    fn each_star_routes_the_other_through_the_router_both_share() {
        let topology = two_stars().topology();
        let approved = routers(&[2]);
        // The hub and its other client reach S2 through B on S1.
        for local in [1, 4] {
            assert_eq!(
                only(&plan_segment_routes(&topology, &approved, node(local))),
                (segment(0x22), node(2), segment(0x11), 1)
            );
        }
        // B's client reaches S1 through B on S2.
        let routes = plan_segment_routes(&topology, &approved, node(3));
        assert_eq!(only(&routes), (segment(0x11), node(2), segment(0x22), 1));
        assert_eq!(routes[0].prefix, prefix(1, 24));
        // B is on both segments and needs no route.
        assert!(plan_segment_routes(&topology, &approved, node(2)).is_empty());
        // Only B forwards.
        assert!(segment_forwarding(&topology, &approved, node(2)));
        for other in [1, 3, 4] {
            assert!(!segment_forwarding(&topology, &approved, node(other)));
        }
        let route = routes[0].route(NetworkId::from_bytes([9; 16]));
        assert_eq!(route.destination, RouteDestination::Segment(segment(0x11)));
        assert_eq!((route.next_hop, route.cost), (node(2), 1));
    }

    #[test]
    fn a_router_needs_both_its_approval_and_its_own_claim() {
        let topology = two_stars().topology();
        // Not approved: no routes and no forwarding anywhere.
        for local in [1, 2, 3, 4] {
            assert!(plan_segment_routes(&topology, &routers(&[]), node(local)).is_empty());
            assert!(!segment_forwarding(&topology, &routers(&[]), node(local)));
        }
        // Approved but claiming no routing: the same.
        let mut net = two_stars();
        net.reports.get_mut(&2).unwrap().capabilities.routing = reported(Some(false));
        let topology = net.topology();
        assert!(plan_segment_routes(&topology, &routers(&[2]), node(3)).is_empty());
        assert!(!segment_forwarding(&topology, &routers(&[2]), node(2)));
        // Approving a leaf that claims nothing makes it no router either.
        let topology = two_stars().topology();
        assert!(plan_segment_routes(&topology, &routers(&[3, 4]), node(1)).is_empty());
    }

    #[test]
    fn a_chain_of_stars_routes_through_the_first_router_and_counts_hops() {
        // S1 (hub 1) - router 2 - S2 (hub 2) - router 5 - S3 (hub 5) with client 6.
        let net = Net::new(&[(1, true), (2, true), (5, true), (6, false)])
            .star(1, 0x11, prefix(1, 24), &[2])
            .star(2, 0x22, prefix(2, 24), &[5])
            .star(5, 0x33, prefix(3, 24), &[6]);
        let topology = net.topology();
        let approved = routers(&[2, 5]);
        let routes = plan_segment_routes(&topology, &approved, node(1));
        let got: Vec<_> = routes.iter().map(|r| (r.segment, r.via, r.hops)).collect();
        assert_eq!(
            got,
            vec![(segment(0x22), node(2), 1), (segment(0x33), node(2), 2)]
        );
        let routes = plan_segment_routes(&topology, &approved, node(6));
        let got: Vec<_> = routes.iter().map(|r| (r.segment, r.via, r.hops)).collect();
        assert_eq!(
            got,
            vec![(segment(0x11), node(5), 2), (segment(0x22), node(5), 1)]
        );
        // Without the middle router's approval the far star is cut off, not routed around.
        let routes = plan_segment_routes(&topology, &routers(&[2]), node(1));
        assert_eq!(only(&routes), (segment(0x22), node(2), segment(0x11), 1));
    }

    #[test]
    fn each_star_is_reached_through_its_own_router_whatever_the_report_order() {
        // S1's hub 1 has two router clients: 2 hosts S2 (client 7) and 3 hosts S3 (no clients).
        let net = Net::new(&[(1, true), (2, true), (3, true), (7, false)])
            .star(1, 0x11, prefix(1, 24), &[2, 3])
            .star(2, 0x22, prefix(2, 24), &[7])
            .star(3, 0x33, prefix(3, 24), &[]);
        let topology = net.topology();
        let approved = routers(&[2, 3]);
        let routes = plan_segment_routes(&topology, &approved, node(7));
        let got: Vec<_> = routes.iter().map(|r| (r.segment, r.via, r.hops)).collect();
        assert_eq!(
            got,
            vec![(segment(0x11), node(2), 1), (segment(0x33), node(2), 2)]
        );
        let routes = plan_segment_routes(&topology, &approved, node(1));
        let got: Vec<_> = routes.iter().map(|r| (r.segment, r.via, r.hops)).collect();
        assert_eq!(
            got,
            vec![(segment(0x22), node(2), 1), (segment(0x33), node(3), 1)]
        );
        let reversed: Vec<MemberReport> = net.reports.values().rev().cloned().collect();
        let again = build_reported_topology(reversed.iter()).unwrap();
        assert_eq!(plan_segment_routes(&again, &approved, node(1)), routes);
    }

    #[test]
    fn overlapping_segments_are_neither_routed_to_nor_through() {
        // S2's prefix sits inside S3's: neither counts, so S3's client 6 is unreachable and S2
        // carries nothing.
        let net = Net::new(&[(1, true), (2, true), (5, true), (6, false)])
            .star(1, 0x11, prefix(1, 24), &[2])
            .star(2, 0x22, prefix(2, 24), &[5])
            .star(5, 0x33, prefix(0, 22), &[6]);
        let topology = net.topology();
        let approved = routers(&[2, 5]);
        assert!(plan_segment_routes(&topology, &approved, node(1)).is_empty());
        assert!(plan_segment_routes(&topology, &approved, node(6)).is_empty());
        assert!(!segment_forwarding(&topology, &approved, node(2)));
    }

    #[test]
    fn a_node_on_no_segment_or_a_lone_star_routes_nothing() {
        let topology = two_stars().topology();
        assert!(plan_segment_routes(&topology, &routers(&[2]), node(99)).is_empty());
        let single = Net::new(&[(1, true), (2, true)])
            .star(1, 0x11, prefix(1, 24), &[2])
            .topology();
        for local in [1, 2] {
            assert!(plan_segment_routes(&single, &routers(&[1, 2]), node(local)).is_empty());
            assert!(!segment_forwarding(&single, &routers(&[1, 2]), node(local)));
        }
    }

    #[test]
    fn a_link_one_end_does_not_confirm_carries_nothing() {
        // B claims its uplink to A, but A does not list B: B is not on S1, so S1 and S2 are
        // separate and nobody routes between them.
        let mut net = two_stars();
        net.reports.get_mut(&1).unwrap().links.remove(&node(2));
        let topology = net.topology();
        for local in [1, 3, 4] {
            assert!(plan_segment_routes(&topology, &routers(&[2]), node(local)).is_empty());
        }
        assert!(!segment_forwarding(&topology, &routers(&[2]), node(2)));
    }
}
