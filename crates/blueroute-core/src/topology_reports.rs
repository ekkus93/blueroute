//! P9-004 stage T3 (with P8-005 S2): from verified member reports to planning inputs and the
//! active topology graph, and admission through vouch chains (design D2, D6; P8-005 D4 to D6).
//!
//! The protocol layer verifies each record's signature against the key pinned or vouched for its
//! signer and converts it into the types here; nothing in this module checks signatures. What it
//! enforces is everything after that: replay and rollback, expiry, bilateral confirmation of
//! every edge and link, segment conflicts, and the chain rules for vouches. It is pure: the
//! caller supplies the clock and keeps one store per network.
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    CandidateLink, CapabilitySource, CoreError, ErrorKind, IpPrefix, LinkHealth, LinkId, LinkState,
    NodeCapabilities, NodeId, PanLink, PanSegment, SegmentId, TopologyCandidate, TopologyGraph,
    TopologyPolicyInputs,
};

/// Most members one network's store holds.
pub const MAX_STORED_MEMBERS: usize = 256;
/// Most vouches one network's store holds.
pub const MAX_STORED_VOUCHES: usize = 1_024;
/// Longest vouch chain accepted: the member's voucher, then up to two more hosts back to one
/// this node approved itself.
pub const MAX_VOUCH_CHAIN: usize = 3;
/// Cost of a graph link whose ends did not both report a path cost for each other.
pub const UNREPORTED_LINK_COST: u32 = 1_000;

/// A control key digest (SHA-256 of the DER SubjectPublicKeyInfo).
pub type KeyDigest = [u8; 32];

/// One member's verified link-state record, in domain terms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberReport {
    pub origin: NodeId,
    pub sequence: u64,
    /// When the record stops counting, by the local clock.
    pub expires_at_ms: u64,
    pub capabilities: NodeCapabilities,
    pub hosted_segment: Option<(SegmentId, IpPrefix)>,
    pub uplink: Option<NodeId>,
    pub links: BTreeMap<NodeId, (SegmentId, LinkHealth)>,
    pub candidates: BTreeMap<NodeId, CandidateLink>,
}

/// What [`ReportStore::accept`] did with a report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReportOutcome {
    /// Newer than anything held for its origin: stored.
    Stored,
    /// The same sequence as the held report and identical to it: a harmless relay duplicate.
    Duplicate,
}

fn refused(message: &'static str) -> CoreError {
    CoreError::new(ErrorKind::InvalidInput, message)
}

/// The current report of each member. Sequences only move forward: an older sequence is a replay
/// or rollback, and the same sequence with different content is an equivocation; both are
/// refused. Forgetting an origin (revocation) also forgets its last sequence, so the caller must
/// stop admitting its records through its removed pin.
#[derive(Clone, Debug, Default)]
pub struct ReportStore {
    reports: BTreeMap<NodeId, MemberReport>,
    /// The last sequence accepted from each origin, kept after its report expires: a record's
    /// lifetime runs from when it is received, so without this a relay could replay an expired
    /// record and have it counted again. Forgetting an origin clears it.
    floors: BTreeMap<NodeId, u64>,
}

impl ReportStore {
    pub fn accept(
        &mut self,
        report: MemberReport,
        now_ms: u64,
    ) -> Result<ReportOutcome, CoreError> {
        if report.expires_at_ms <= now_ms {
            return Err(refused("report has already expired"));
        }
        let held = self.reports.get(&report.origin);
        if held.is_none()
            && self
                .floors
                .get(&report.origin)
                .is_some_and(|floor| report.sequence <= *floor)
        {
            return Err(refused("report sequence is not newer than an expired one"));
        }
        match held {
            Some(held) if report.sequence < held.sequence => {
                Err(refused("report sequence rolled back"))
            }
            // The same record relayed later carries a later receipt-based expiry: compare the
            // rest, and keep the held expiry, so relaying cannot extend a record's life.
            Some(held) if report.sequence == held.sequence => {
                let same = MemberReport {
                    expires_at_ms: held.expires_at_ms,
                    ..report
                };
                if *held == same {
                    Ok(ReportOutcome::Duplicate)
                } else {
                    Err(refused("different report with the same sequence"))
                }
            }
            held => {
                if held.is_none()
                    && (self.reports.len() >= MAX_STORED_MEMBERS
                        || (!self.floors.contains_key(&report.origin)
                            && self.floors.len() >= MAX_STORED_MEMBERS * 4))
                {
                    return Err(refused("report store is full"));
                }
                self.floors.insert(report.origin, report.sequence);
                self.reports.insert(report.origin, report);
                Ok(ReportOutcome::Stored)
            }
        }
    }

    pub fn forget(&mut self, origin: NodeId) -> bool {
        self.floors.remove(&origin);
        self.reports.remove(&origin).is_some()
    }

    /// Reports still current at `now_ms`.
    pub fn current(&self, now_ms: u64) -> impl Iterator<Item = &MemberReport> {
        self.reports
            .values()
            .filter(move |report| report.expires_at_ms > now_ms)
    }

    /// Drop expired reports, returning their origins (whose links then leave the graph).
    pub fn expire(&mut self, now_ms: u64) -> BTreeSet<NodeId> {
        let expired: BTreeSet<NodeId> = self
            .reports
            .values()
            .filter(|report| report.expires_at_ms <= now_ms)
            .map(|report| report.origin)
            .collect();
        self.reports.retain(|origin, _| !expired.contains(origin));
        expired
    }
}

/// Planning inputs from the current reports. A candidate edge counts only when both ends list
/// each other (P8-005 D4); an edge to a member with no current report is dropped. A member that
/// reports a hosted segment is treated as currently hosting.
pub fn build_policy_inputs<'a>(
    reports: impl IntoIterator<Item = &'a MemberReport>,
) -> Result<TopologyPolicyInputs, CoreError> {
    let reports: BTreeMap<NodeId, &MemberReport> = reports
        .into_iter()
        .map(|report| (report.origin, report))
        .collect();
    let mut inputs = TopologyPolicyInputs::default();
    for (origin, report) in &reports {
        let neighbors = report
            .candidates
            .iter()
            .filter(|(peer, _)| {
                reports
                    .get(peer)
                    .is_some_and(|other| other.candidates.contains_key(origin))
            })
            .map(|(peer, link)| (*peer, *link))
            .collect();
        inputs.candidates.insert(
            *origin,
            TopologyCandidate {
                id: *origin,
                capabilities: report.capabilities.clone(),
                neighbors,
                currently_hosting: report.hosted_segment.is_some(),
                gateway_preferred: false,
            },
        );
    }
    inputs.validate()?;
    Ok(inputs)
}

fn severity(health: LinkHealth) -> u8 {
    match health {
        LinkHealth::Healthy => 0,
        LinkHealth::Unknown => 1,
        LinkHealth::Degraded => 2,
        LinkHealth::Failed => 3,
    }
}

/// The active graph and the prefix of each segment in it.
#[derive(Clone, Debug, Default)]
pub struct ReportedTopology {
    pub graph: TopologyGraph,
    pub prefixes: BTreeMap<SegmentId, IpPrefix>,
}

/// The active PAN graph from the current reports (P8-005 S2). A segment counts only when exactly
/// one member hosts it and no other segment claims its prefix; conflicting claims drop every
/// claimant. A link A–B on segment S enters only when A and B both list each other on S, one of
/// them hosts S, and the other names that host as its uplink. The link's health is the worse of
/// the two ends' reports and its cost the worse reported path cost.
pub fn build_reported_topology<'a>(
    reports: impl IntoIterator<Item = &'a MemberReport>,
) -> Result<ReportedTopology, CoreError> {
    let reports: BTreeMap<NodeId, &MemberReport> = reports
        .into_iter()
        .map(|report| (report.origin, report))
        .collect();
    let mut topology = ReportedTopology::default();
    for (origin, report) in &reports {
        topology
            .graph
            .add_node(*origin, report.capabilities.clone());
    }

    let mut by_segment: BTreeMap<SegmentId, Vec<(NodeId, IpPrefix)>> = BTreeMap::new();
    let mut by_prefix: BTreeMap<IpPrefix, usize> = BTreeMap::new();
    for report in reports.values() {
        if let Some((segment, prefix)) = report.hosted_segment {
            by_segment
                .entry(segment)
                .or_default()
                .push((report.origin, prefix));
            *by_prefix.entry(prefix).or_default() += 1;
        }
    }
    let mut hosts: BTreeMap<SegmentId, NodeId> = BTreeMap::new();
    for (segment, claims) in by_segment {
        if let [(nap, prefix)] = claims[..]
            && by_prefix[&prefix] == 1
        {
            topology.graph.add_segment(PanSegment::new(segment, nap))?;
            topology.prefixes.insert(segment, prefix);
            hosts.insert(segment, nap);
        }
    }

    let mut confirmed = BTreeSet::new();
    for (origin, report) in &reports {
        for (peer, (segment, _)) in &report.links {
            let Some(nap) = hosts.get(segment).copied() else {
                continue;
            };
            let panu = if nap == *origin { *peer } else { *origin };
            let mirrored = reports
                .get(peer)
                .and_then(|other| other.links.get(origin))
                .is_some_and(|(other_segment, _)| other_segment == segment);
            let attached = reports
                .get(&panu)
                .is_some_and(|client| client.uplink == Some(nap));
            if (nap == *origin || nap == *peer) && mirrored && attached {
                confirmed.insert((*segment, nap, panu));
            }
        }
    }
    for (index, (segment, nap, panu)) in confirmed.into_iter().enumerate() {
        let health = [nap, panu]
            .iter()
            .filter_map(|end| {
                let other = if *end == nap { panu } else { nap };
                reports[end].links.get(&other).map(|(_, health)| *health)
            })
            .max_by_key(|health| severity(*health))
            .unwrap_or(LinkHealth::Unknown);
        let cost = match (
            reports[&nap].candidates.get(&panu),
            reports[&panu].candidates.get(&nap),
        ) {
            (Some(forward), Some(reverse)) => forward.path_cost.max(reverse.path_cost),
            _ => UNREPORTED_LINK_COST,
        };
        let mut id = [0_u8; 16];
        id[8..].copy_from_slice(&(index as u64 + 1).to_be_bytes());
        topology.graph.add_link(PanLink {
            id: LinkId::from_bytes(id),
            segment_id: segment,
            nap,
            panu,
            state: LinkState::Active,
            health,
            cost,
        })?;
    }
    Ok(topology)
}

/// One verified vouch, in domain terms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberVouch {
    pub voucher: NodeId,
    /// The key the vouch's signature verified against: it counts only while that is still the
    /// voucher's admitted key.
    pub voucher_key: KeyDigest,
    pub member: NodeId,
    pub member_key: KeyDigest,
    pub sequence: u64,
    pub expires_at_ms: u64,
    pub router: bool,
    pub withdrawn: bool,
}

/// A member this node approved itself, with the key it pinned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalApproval {
    pub key: KeyDigest,
    pub router: bool,
}

/// How a member came to be admitted, and with which key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Admission {
    pub key: KeyDigest,
    pub router: bool,
    /// Zero for a local approval, else the number of vouches back to one.
    pub chain: usize,
}

/// The current vouch of each (voucher, member) pair, with the same forward-only sequence rule as
/// reports. A withdrawal is kept (until it expires) so an older vouch cannot be replayed over it.
#[derive(Clone, Debug, Default)]
pub struct VouchStore {
    vouches: BTreeMap<(NodeId, NodeId), MemberVouch>,
    /// As for reports: the last accepted sequence per pair, kept after expiry.
    floors: BTreeMap<(NodeId, NodeId), u64>,
}

impl VouchStore {
    pub fn accept(&mut self, vouch: MemberVouch, now_ms: u64) -> Result<ReportOutcome, CoreError> {
        if vouch.expires_at_ms <= now_ms {
            return Err(refused("vouch has already expired"));
        }
        if vouch.voucher == vouch.member {
            return Err(refused("self vouch"));
        }
        let key = (vouch.voucher, vouch.member);
        let held = self.vouches.get(&key);
        if held.is_none()
            && self
                .floors
                .get(&key)
                .is_some_and(|floor| vouch.sequence <= *floor)
        {
            return Err(refused("vouch sequence is not newer than an expired one"));
        }
        match held {
            Some(held) if vouch.sequence < held.sequence => {
                Err(refused("vouch sequence rolled back"))
            }
            Some(held) if vouch.sequence == held.sequence => {
                let same = MemberVouch {
                    expires_at_ms: held.expires_at_ms,
                    ..vouch
                };
                if *held == same {
                    Ok(ReportOutcome::Duplicate)
                } else {
                    Err(refused("different vouch with the same sequence"))
                }
            }
            held => {
                if held.is_none()
                    && (self.vouches.len() >= MAX_STORED_VOUCHES
                        || (!self.floors.contains_key(&key)
                            && self.floors.len() >= MAX_STORED_VOUCHES * 4))
                {
                    return Err(refused("vouch store is full"));
                }
                self.floors.insert(key, vouch.sequence);
                self.vouches.insert(key, vouch);
                Ok(ReportOutcome::Stored)
            }
        }
    }

    /// Drop expired vouches.
    pub fn expire(&mut self, now_ms: u64) {
        self.vouches.retain(|_, vouch| vouch.expires_at_ms > now_ms);
    }

    /// Whether, and with which key, `member` is admitted at `now_ms` (D6). A local approval
    /// admits directly. Otherwise an unexpired, unwithdrawn vouch admits it if its voucher is
    /// itself admitted, with the key the vouch verified against, by a chain no longer than
    /// [`MAX_VOUCH_CHAIN`] that ends at a local approval. A locally revoked node is never admitted
    /// and never vouches. Among admitting chains the shortest wins, then the one that grants
    /// router approval, then the smallest voucher. Two chains naming different keys for the member
    /// refuse it: the vouches disagree, and admission fails closed.
    /// Whether `member` is a router (P9-004 answer 4: an approving host's router approval is
    /// carried network-wide). Its own admission must hold, and either carry the router flag
    /// (this node's own approval, or the vouch that admitted it) or some other unexpired vouch
    /// for the same key must carry it, from a voucher admitted within the chain bound and not
    /// only through the member itself.
    pub fn router_approved(
        &self,
        member: NodeId,
        local: &BTreeMap<NodeId, LocalApproval>,
        revoked: &BTreeSet<NodeId>,
        now_ms: u64,
    ) -> bool {
        let Some(admitted) = self.admission(member, local, revoked, now_ms) else {
            return false;
        };
        if admitted.router {
            return true;
        }
        self.vouches.values().any(|vouch| {
            vouch.member == member
                && vouch.router
                && !vouch.withdrawn
                && vouch.expires_at_ms > now_ms
                && vouch.member_key == admitted.key
                && self
                    .admission_within(
                        vouch.voucher,
                        local,
                        revoked,
                        now_ms,
                        MAX_VOUCH_CHAIN - 1,
                        // A voucher admitted only through the member cannot make it a router:
                        // otherwise a member could vouch for a second key it holds and have
                        // that key approve it.
                        &mut vec![member],
                    )
                    .is_some_and(|voucher| voucher.key == vouch.voucher_key)
        })
    }

    /// Every member some held vouch names (current, expired-but-unswept or withdrawn): the
    /// candidates to try [`Self::admission`] on.
    pub fn members(&self) -> BTreeSet<NodeId> {
        self.vouches.keys().map(|(_, member)| *member).collect()
    }

    pub fn admission(
        &self,
        member: NodeId,
        local: &BTreeMap<NodeId, LocalApproval>,
        revoked: &BTreeSet<NodeId>,
        now_ms: u64,
    ) -> Option<Admission> {
        self.admission_within(
            member,
            local,
            revoked,
            now_ms,
            MAX_VOUCH_CHAIN,
            &mut Vec::new(),
        )
    }

    fn admission_within(
        &self,
        member: NodeId,
        local: &BTreeMap<NodeId, LocalApproval>,
        revoked: &BTreeSet<NodeId>,
        now_ms: u64,
        budget: usize,
        path: &mut Vec<NodeId>,
    ) -> Option<Admission> {
        if revoked.contains(&member) || path.contains(&member) {
            return None;
        }
        if let Some(approval) = local.get(&member) {
            return Some(Admission {
                key: approval.key,
                router: approval.router,
                chain: 0,
            });
        }
        if budget == 0 {
            return None;
        }
        path.push(member);
        let mut found: Vec<Admission> = Vec::new();
        for vouch in self.vouches.values() {
            if vouch.member != member || vouch.withdrawn || vouch.expires_at_ms <= now_ms {
                continue;
            }
            let Some(voucher) =
                self.admission_within(vouch.voucher, local, revoked, now_ms, budget - 1, path)
            else {
                continue;
            };
            if voucher.key != vouch.voucher_key {
                continue;
            }
            found.push(Admission {
                key: vouch.member_key,
                router: vouch.router,
                chain: voucher.chain + 1,
            });
        }
        path.pop();
        let first = found.first()?.key;
        if found.iter().any(|admission| admission.key != first) {
            return None;
        }
        found
            .into_iter()
            .min_by_key(|admission| (admission.chain, !admission.router))
    }
}

/// Map a reported capability claim to the domain type, marked as reported by the network.
pub fn reported<T>(value: Option<T>) -> Option<crate::Sourced<T>> {
    value.map(|value| crate::Sourced::new(value, CapabilitySource::Discovered))
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;
    use crate::{LinkQuality, connect_nap_stars};

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    fn segment(value: u8) -> SegmentId {
        SegmentId::from_bytes([value; 16])
    }

    fn prefix(third: u8) -> IpPrefix {
        IpPrefix {
            address: IpAddr::V4(Ipv4Addr::new(10, 7, third, 0)),
            prefix_len: 24,
        }
    }

    fn capabilities(hub: Option<u16>) -> NodeCapabilities {
        NodeCapabilities {
            adapter_usable: reported(Some(true)),
            nap: reported(Some(hub.is_some())),
            panu: reported(Some(true)),
            routing: reported(Some(true)),
            connection_policy_ceiling: reported(hub),
            ..NodeCapabilities::default()
        }
    }

    fn report(origin: u8, hub: Option<u16>) -> MemberReport {
        MemberReport {
            origin: node(origin),
            sequence: 1,
            expires_at_ms: 60_000,
            capabilities: capabilities(hub),
            hosted_segment: None,
            uplink: None,
            links: BTreeMap::new(),
            candidates: BTreeMap::new(),
        }
    }

    fn sees(report: &mut MemberReport, peer: u8, cost: u32) {
        report.candidates.insert(
            node(peer),
            CandidateLink {
                path_cost: cost,
                quality: Some(LinkQuality::new(60)),
                stable: true,
            },
        );
    }

    #[test]
    fn reports_move_forward_only() {
        let mut store = ReportStore::default();
        let mut first = report(1, None);
        first.sequence = 5;
        assert_eq!(
            store.accept(first.clone(), 0).unwrap(),
            ReportOutcome::Stored
        );
        assert_eq!(
            store.accept(first.clone(), 1).unwrap(),
            ReportOutcome::Duplicate
        );
        // The same record relayed later has a later receipt-based expiry: still a duplicate, and
        // the held expiry stays, so a relay cannot keep a silent origin's record alive.
        let mut relayed = first.clone();
        relayed.expires_at_ms += 30_000;
        assert_eq!(store.accept(relayed, 2).unwrap(), ReportOutcome::Duplicate);
        assert_eq!(
            store.current(0).next().unwrap().expires_at_ms,
            first.expires_at_ms
        );
        let mut equivocation = first.clone();
        sees(&mut equivocation, 2, 10);
        assert!(store.accept(equivocation, 2).is_err());
        let mut replay = first.clone();
        replay.sequence = 4;
        assert!(store.accept(replay, 3).is_err());
        let mut expired = first.clone();
        expired.sequence = 6;
        expired.expires_at_ms = 10;
        assert!(store.accept(expired, 10).is_err());
        let mut newer = first;
        newer.sequence = 6;
        assert_eq!(store.accept(newer, 4).unwrap(), ReportOutcome::Stored);
        // Expiry removes the origin; its links then leave the graph.
        assert_eq!(store.expire(60_000), BTreeSet::from([node(1)]));
        assert_eq!(store.current(0).count(), 0);
        // A replay of an expired record gets a fresh lifetime when received, but its sequence is
        // no newer than the last one accepted, so it is refused. A newer one is accepted.
        let mut replayed = report(1, None);
        replayed.sequence = 6;
        replayed.expires_at_ms = 120_000;
        assert!(store.accept(replayed.clone(), 60_000).is_err());
        replayed.sequence = 7;
        assert_eq!(
            store.accept(replayed, 60_000).unwrap(),
            ReportOutcome::Stored
        );
        // Forgetting an origin (revocation) clears its floor.
        assert!(store.forget(node(1)));
        let mut fresh = report(1, None);
        fresh.sequence = 1;
        fresh.expires_at_ms = 120_000;
        assert_eq!(store.accept(fresh, 60_000).unwrap(), ReportOutcome::Stored);
        // The store is bounded.
        let mut full = ReportStore::default();
        for index in 0..MAX_STORED_MEMBERS {
            let mut member = report(1, None);
            let mut id = [0_u8; 16];
            id[..8].copy_from_slice(&(index as u64 + 1).to_be_bytes());
            member.origin = NodeId::from_bytes(id);
            full.accept(member, 0).unwrap();
        }
        assert!(full.accept(report(200, None), 0).is_err());
    }

    #[test]
    fn only_bilateral_candidate_edges_reach_the_planner() {
        let mut hub = report(1, Some(2));
        let mut client = report(2, None);
        let mut liar = report(3, None);
        sees(&mut hub, 2, 10);
        sees(&mut client, 1, 12);
        // The liar claims to see the hub, which does not list it; and names a non-member.
        sees(&mut liar, 1, 1);
        sees(&mut liar, 9, 1);
        let inputs = build_policy_inputs([&hub, &client, &liar]).unwrap();
        assert_eq!(
            inputs.candidates[&node(1)]
                .neighbors
                .keys()
                .collect::<Vec<_>>(),
            vec![&node(2)]
        );
        assert!(inputs.candidates[&node(3)].neighbors.is_empty());
        let plan = connect_nap_stars(&inputs, &BTreeSet::new()).unwrap();
        assert_eq!(plan.selection.unserved, BTreeSet::from([node(3)]));
    }

    /// Hub 1 hosts segment 9 with client 2; hub 3 hosts segment 8 and has its uplink to hub 1.
    fn two_hubs() -> Vec<MemberReport> {
        let mut hub = report(1, Some(3));
        hub.hosted_segment = Some((segment(9), prefix(1)));
        let mut client = report(2, None);
        client.uplink = Some(node(1));
        let mut child = report(3, Some(3));
        child.hosted_segment = Some((segment(8), prefix(2)));
        child.uplink = Some(node(1));
        for (from, to, cost) in [(1, 2, 10), (2, 1, 12), (1, 3, 20), (3, 1, 25)] {
            let (reports, peer) = ([&mut hub, &mut client, &mut child], to);
            let report = reports
                .into_iter()
                .find(|r| r.origin == node(from))
                .unwrap();
            sees(report, peer, cost);
            report
                .links
                .insert(node(peer), (segment(9), LinkHealth::Healthy));
        }
        vec![hub, client, child]
    }

    #[test]
    fn links_enter_the_graph_only_when_both_ends_and_the_attachment_agree() {
        let reports = two_hubs();
        let topology = build_reported_topology(&reports).unwrap();
        let links: Vec<&PanLink> = topology.graph.links().map(|(_, link)| link).collect();
        assert_eq!(links.len(), 2);
        assert!(links.iter().all(|link| link.nap == node(1)));
        let to_client = links.iter().find(|link| link.panu == node(2)).unwrap();
        assert_eq!(to_client.cost, 12);
        assert_eq!(topology.prefixes.len(), 2);
        assert!(topology.graph.is_directly_reachable(node(2), node(1)));

        // One end only: the client stops listing the link.
        let mut one_sided = two_hubs();
        one_sided[1].links.clear();
        let graph = build_reported_topology(&one_sided).unwrap().graph;
        assert!(graph.links().all(|(_, link)| link.panu != node(2)));

        // The client names another uplink: not attached to this hub, so no link.
        let mut detached = two_hubs();
        detached[1].uplink = Some(node(3));
        let graph = build_reported_topology(&detached).unwrap().graph;
        assert!(graph.links().all(|(_, link)| link.panu != node(2)));

        // The worse end's health wins.
        let mut degraded = two_hubs();
        degraded[1]
            .links
            .insert(node(1), (segment(9), LinkHealth::Degraded));
        let graph = build_reported_topology(&degraded).unwrap().graph;
        let link = graph
            .links()
            .find(|(_, link)| link.panu == node(2))
            .unwrap()
            .1;
        assert_eq!(link.health, LinkHealth::Degraded);
    }

    #[test]
    fn conflicting_segment_claims_drop_every_claimant() {
        // Hub 3 also claims segment 9: neither claim counts, so no link on it.
        let mut same_segment = two_hubs();
        same_segment[2].hosted_segment = Some((segment(9), prefix(2)));
        let topology = build_reported_topology(&same_segment).unwrap();
        assert!(topology.graph.links().next().is_none());
        assert!(topology.prefixes.is_empty());
        // Hub 3 claims hub 1's prefix for its own segment: both segments are dropped.
        let mut same_prefix = two_hubs();
        same_prefix[2].hosted_segment = Some((segment(8), prefix(1)));
        let topology = build_reported_topology(&same_prefix).unwrap();
        assert!(topology.prefixes.is_empty());
        assert!(topology.graph.links().next().is_none());
    }

    fn approval(key: u8, router: bool) -> LocalApproval {
        LocalApproval {
            key: [key; 32],
            router,
        }
    }

    fn vouch(voucher: u8, member: u8, sequence: u64) -> MemberVouch {
        MemberVouch {
            voucher: node(voucher),
            voucher_key: [voucher; 32],
            member: node(member),
            member_key: [member; 32],
            sequence,
            expires_at_ms: 60_000,
            router: false,
            withdrawn: false,
        }
    }

    #[test]
    fn vouch_chains_admit_within_their_bounds() {
        // This hub approved host 1 itself. Host 1 vouches for host 2, host 2 for host 3, host 3
        // for client 4, and client 4 for client 5.
        let local = BTreeMap::from([(node(1), approval(1, true))]);
        let mut store = VouchStore::default();
        for (voucher, member) in [(1, 2), (2, 3), (3, 4), (4, 5)] {
            store.accept(vouch(voucher, member, 1), 0).unwrap();
        }
        let none = BTreeSet::new();
        let admitted = |store: &VouchStore, member, revoked: &BTreeSet<NodeId>, now| {
            store.admission(node(member), &local, revoked, now)
        };
        assert_eq!(admitted(&store, 1, &none, 0).unwrap().chain, 0);
        assert_eq!(admitted(&store, 2, &none, 0).unwrap().key, [2; 32]);
        assert_eq!(admitted(&store, 4, &none, 0).unwrap().chain, 3);
        // Four vouches back to a local approval is past the bound.
        assert_eq!(admitted(&store, 5, &none, 0), None);
        // A local revocation overrides a vouch and breaks every chain through the revoked node.
        let revoked = BTreeSet::from([node(2)]);
        assert_eq!(admitted(&store, 2, &revoked, 0), None);
        assert_eq!(admitted(&store, 3, &revoked, 0), None);
        // Expiry and withdrawal end a vouch; an older vouch cannot be replayed over a withdrawal.
        assert_eq!(admitted(&store, 2, &none, 60_000), None);
        let mut withdrawal = vouch(1, 2, 2);
        withdrawal.withdrawn = true;
        store.accept(withdrawal.clone(), 1).unwrap();
        assert_eq!(admitted(&store, 2, &none, 1), None);
        assert!(store.accept(vouch(1, 2, 1), 2).is_err());
        // A relayed copy of the withdrawal, with a later expiry, is a duplicate.
        let mut relayed = withdrawal;
        relayed.expires_at_ms += 30_000;
        assert_eq!(store.accept(relayed, 3).unwrap(), ReportOutcome::Duplicate);
        // After the withdrawal expires, the old vouch still cannot be replayed.
        store.expire(60_000);
        let mut replay = vouch(1, 2, 1);
        replay.expires_at_ms = 120_000;
        assert!(store.accept(replay, 60_000).is_err());
    }

    #[test]
    fn a_vouch_counts_only_under_the_vouchers_admitted_key_and_disagreement_fails_closed() {
        let local = BTreeMap::from([(node(1), approval(1, false)), (node(6), approval(6, false))]);
        let none = BTreeSet::new();
        // Signed under a key that is not host 1's pinned key (say, before a key change).
        let mut stale = VouchStore::default();
        let mut old_key = vouch(1, 2, 1);
        old_key.voucher_key = [0xee; 32];
        stale.accept(old_key, 0).unwrap();
        assert_eq!(stale.admission(node(2), &local, &none, 0), None);
        // Two approved hosts vouch for member 2 with different keys: refused.
        let mut split = VouchStore::default();
        split.accept(vouch(1, 2, 1), 0).unwrap();
        let mut other_key = vouch(6, 2, 1);
        other_key.member_key = [0x99; 32];
        split.accept(other_key, 0).unwrap();
        assert_eq!(split.admission(node(2), &local, &none, 0), None);
        // A cycle with no local approval admits nobody.
        let mut cycle = VouchStore::default();
        cycle.accept(vouch(7, 8, 1), 0).unwrap();
        cycle.accept(vouch(8, 7, 1), 0).unwrap();
        assert_eq!(cycle.admission(node(7), &local, &none, 0), None);
        // Self vouches are refused outright.
        assert!(cycle.accept(vouch(7, 7, 1), 0).is_err());
    }

    #[test]
    fn router_approval_travels_with_the_vouch() {
        let local = BTreeMap::from([(node(1), approval(1, true))]);
        let mut store = VouchStore::default();
        let mut router = vouch(1, 2, 1);
        router.router = true;
        store.accept(router, 0).unwrap();
        store.accept(vouch(1, 3, 1), 0).unwrap();
        let none = BTreeSet::new();
        assert!(store.admission(node(2), &local, &none, 0).unwrap().router);
        assert!(!store.admission(node(3), &local, &none, 0).unwrap().router);
    }

    /// P9-004 answer 4: a router approval is carried network-wide. A member this node approved
    /// itself (without the flag) is still a router when an admitted voucher's vouch for the same
    /// key carries it; a revoked or wrong-key voucher, a withdrawn vouch or a different member
    /// key does not make it one.
    #[test]
    fn a_router_flag_from_any_admitted_voucher_counts() {
        let none = BTreeSet::new();
        // This node approved 1 and 2 itself, neither as a router. 2 approves 1 as a router.
        let local = BTreeMap::from([(node(1), approval(1, false)), (node(2), approval(2, false))]);
        let mut store = VouchStore::default();
        assert!(!store.router_approved(node(1), &local, &none, 0));
        let mut flag = vouch(2, 1, 1);
        flag.router = true;
        store.accept(flag.clone(), 0).unwrap();
        assert!(store.router_approved(node(1), &local, &none, 0));
        assert!(!store.router_approved(node(2), &local, &none, 0));
        // Revoking the voucher, or the member, ends it.
        assert!(!store.router_approved(node(1), &local, &BTreeSet::from([node(2)]), 0));
        assert!(!store.router_approved(node(1), &local, &BTreeSet::from([node(1)]), 0));
        // A vouch for another key than the one this node admitted does not count.
        let mut other = VouchStore::default();
        let mut wrong_key = flag.clone();
        wrong_key.member_key = [9; 32];
        other.accept(wrong_key, 0).unwrap();
        assert!(!other.router_approved(node(1), &local, &none, 0));
        // Nor does a vouch from a voucher this node does not admit.
        let mut stranger = VouchStore::default();
        let mut from_stranger = vouch(7, 1, 1);
        from_stranger.router = true;
        stranger.accept(from_stranger, 0).unwrap();
        assert!(!stranger.router_approved(node(1), &local, &none, 0));
        // Self-promotion: 1 vouches for a key 8 it holds, and 8 approves 1 as a router. 8 is
        // admitted only through 1, so it cannot make 1 a router.
        let mut promoted = VouchStore::default();
        promoted.accept(vouch(1, 8, 1), 0).unwrap();
        let mut by_own_key = vouch(8, 1, 1);
        by_own_key.router = true;
        promoted.accept(by_own_key, 0).unwrap();
        assert!(promoted.admission(node(8), &local, &none, 0).is_some());
        assert!(!promoted.router_approved(node(1), &local, &none, 0));
        // A withdrawal replaces the flag.
        let mut withdrawn = flag;
        withdrawn.sequence = 2;
        withdrawn.withdrawn = true;
        store.accept(withdrawn, 1).unwrap();
        assert!(!store.router_approved(node(1), &local, &none, 1));
    }
}
