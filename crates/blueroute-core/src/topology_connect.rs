//! P9-004 stage T1: join the stars `select_nap_hubs` proposes into a connected topology, and
//! project a plan onto one node (docs/P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md, D3 and D4).
//!
//! `select_nap_hubs` never makes a hub a client of another hub, so on its own it yields separate
//! stars. This stage adds **uplinks**: a hub attaches as a PANU client to one other hub, forming a
//! spanning tree over the hubs. An uplink is an ordinary client of its parent's star, so the
//! existing diff and executor handle it unchanged. Every node computes the same tree from the same
//! inputs. Like the rest of the topology core, this plans only: it authenticates nobody and
//! touches no radio or route.
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    CandidateLink, CoreError, ErrorKind, NapLink, NapSelection, NodeId, TopologyPolicyInputs,
    select_nap_hubs,
};

/// A selection whose stars are joined by uplinks where the candidate graph allows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConnectedNapPlan {
    /// The stars, with each uplink listed as a client of its parent hub's star.
    pub selection: NapSelection,
    /// The hub-to-hub links among the star links: `hub` is the parent, `client` the child hub.
    pub uplinks: BTreeSet<NapLink>,
    /// Served nodes grouped by connectivity, in order of each group's smallest NodeId. More than
    /// one group means the candidate graph (or router approval) does not join them; they are
    /// reported, never bridged by guesswork.
    pub partitions: Vec<BTreeSet<NodeId>>,
}

fn reciprocal(inputs: &TopologyPolicyInputs, a: NodeId, b: NodeId) -> Option<CandidateLink> {
    let forward = inputs.candidates.get(&a)?.neighbors.get(&b)?;
    let reverse = inputs.candidates.get(&b)?.neighbors.get(&a)?;
    Some(CandidateLink {
        path_cost: forward.path_cost.max(reverse.path_cost),
        quality: None,
        stable: forward.stable && reverse.stable,
    })
}

fn ceiling(inputs: &TopologyPolicyInputs, hub: NodeId) -> usize {
    inputs
        .candidates
        .get(&hub)
        .and_then(|candidate| candidate.capabilities.connection_policy_ceiling.as_ref())
        .map_or(0, |ceiling| usize::from(ceiling.value))
}

fn find(parents: &mut BTreeMap<NodeId, NodeId>, node: NodeId) -> NodeId {
    let mut root = node;
    while let Some(parent) = parents.get(&root).copied().filter(|parent| *parent != root) {
        root = parent;
    }
    parents.insert(node, root);
    root
}

/// Select hubs, then join them. A hub-to-hub edge is eligible only when both hubs claim routing,
/// both are in `approved_routers` (a hub with an uplink forwards for others, and transit needs an
/// explicit router approval, P8-005 answer 2), both can join a PAN, and both ends list the edge.
///
/// The tree is a minimum spanning tree over eligible edges (cost: the worse end's path cost, ties
/// by NodeId), rooted in each component at the hub `select_nap_hubs` chose first. An uplink takes
/// a slot of its parent's ceiling ahead of ordinary clients: displaced clients move to another
/// hub with a free slot and a reciprocal edge (cheapest first, ties by NodeId) or become unserved.
/// A parent whose whole ceiling is taken by child hubs accepts no further children; the edge is
/// skipped and that subtree stays a separate partition. A degree-bounded optimal tree is not
/// attempted in v1.
pub fn connect_nap_stars(
    inputs: &TopologyPolicyInputs,
    approved_routers: &BTreeSet<NodeId>,
) -> Result<ConnectedNapPlan, CoreError> {
    let mut selection = select_nap_hubs(inputs)?;
    let hubs: Vec<NodeId> = selection.stars.iter().map(|star| star.hub).collect();
    // `select_nap_hubs` can take a hub-capable node as a client of an earlier star and then still
    // choose it as a hub, joining two stars by accident and without router approval. Only the
    // uplinks chosen below may join stars, so drop those incidental hub-as-client links first.
    let hub_set: BTreeSet<NodeId> = hubs.iter().copied().collect();
    for star in &mut selection.stars {
        star.clients.retain(|client| !hub_set.contains(client));
    }
    let eligible = |hub: NodeId| {
        let candidate = &inputs.candidates[&hub];
        approved_routers.contains(&hub)
            && candidate.capabilities.can_route() == Some(true)
            && candidate.capabilities.can_join_pan() == Some(true)
    };

    // Kruskal over eligible, reciprocal hub-to-hub edges.
    let mut edges = Vec::new();
    for (index, a) in hubs.iter().enumerate() {
        for b in &hubs[index + 1..] {
            if eligible(*a)
                && eligible(*b)
                && let Some(link) = reciprocal(inputs, *a, *b)
            {
                edges.push((link.path_cost, (*a).min(*b), (*a).max(*b)));
            }
        }
    }
    edges.sort();
    let mut sets: BTreeMap<NodeId, NodeId> = hubs.iter().map(|hub| (*hub, *hub)).collect();
    let mut tree: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
    for (_, a, b) in edges {
        let (root_a, root_b) = (find(&mut sets, a), find(&mut sets, b));
        if root_a != root_b {
            sets.insert(root_a, root_b);
            tree.entry(a).or_default().insert(b);
            tree.entry(b).or_default().insert(a);
        }
    }

    // Orient each component from its root, giving child hubs their parent's slots first.
    let mut children: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    let mut visited = BTreeSet::new();
    let mut uplinks = BTreeSet::new();
    for root in &hubs {
        if !visited.insert(*root) {
            continue;
        }
        let mut queue = std::collections::VecDeque::from([*root]);
        while let Some(parent) = queue.pop_front() {
            for child in tree.get(&parent).into_iter().flatten() {
                if visited.contains(child) {
                    continue;
                }
                let taken = children.get(&parent).map_or(0, Vec::len);
                if taken >= ceiling(inputs, parent) {
                    // No slot left for another child hub; it starts its own partition.
                    continue;
                }
                visited.insert(*child);
                children.entry(parent).or_default().push(*child);
                uplinks.insert(NapLink {
                    hub: parent,
                    client: *child,
                });
                queue.push_back(*child);
            }
        }
    }

    // Make room for the uplinks, displacing each parent's lowest-ranked ordinary clients.
    let mut displaced = Vec::new();
    for star in &mut selection.stars {
        let hub_children = children.remove(&star.hub).unwrap_or_default();
        let room = ceiling(inputs, star.hub).saturating_sub(hub_children.len());
        while star.clients.len() > room {
            displaced.extend(star.clients.pop());
        }
        star.clients.extend(hub_children);
    }
    displaced.sort();
    for client in displaced {
        let mut best: Option<(u32, NodeId, usize)> = None;
        for (index, star) in selection.stars.iter().enumerate() {
            if star.clients.len() >= ceiling(inputs, star.hub) {
                continue;
            }
            if let Some(link) = reciprocal(inputs, star.hub, client)
                && best.is_none_or(|(cost, hub, _)| (link.path_cost, star.hub) < (cost, hub))
            {
                best = Some((link.path_cost, star.hub, index));
            }
        }
        match best {
            Some((_, _, index)) => selection.stars[index].clients.push(client),
            None => {
                selection.unserved.insert(client);
            }
        }
    }

    // Group the served nodes by the stars their uplinks join.
    let mut groups: BTreeMap<NodeId, NodeId> = hubs.iter().map(|hub| (*hub, *hub)).collect();
    for link in &uplinks {
        let (root_a, root_b) = (find(&mut groups, link.hub), find(&mut groups, link.client));
        if root_a != root_b {
            groups.insert(root_a, root_b);
        }
    }
    let mut partitions: BTreeMap<NodeId, BTreeSet<NodeId>> = BTreeMap::new();
    for star in &selection.stars {
        let root = find(&mut groups, star.hub);
        let group = partitions.entry(root).or_default();
        group.insert(star.hub);
        group.extend(star.clients.iter().copied());
    }
    let mut partitions: Vec<BTreeSet<NodeId>> = partitions.into_values().collect();
    partitions.sort_by_key(|group| group.first().copied());
    let plan = ConnectedNapPlan {
        selection,
        uplinks,
        partitions,
    };
    // The joined plan must still be a plan the diff accepts.
    crate::diff_nap_topology(inputs, &empty(inputs), &plan.selection)?;
    Ok(plan)
}

fn empty(inputs: &TopologyPolicyInputs) -> NapSelection {
    NapSelection {
        stars: Vec::new(),
        unserved: inputs.candidates.keys().copied().collect(),
    }
}

/// One node's part of a plan (D4): the clients it hosts, and the hub it attaches to as a PANU
/// client (an ordinary client's hub, or a hub's uplink parent).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LocalNapPart {
    pub hosted: BTreeSet<NodeId>,
    pub attached_to: Option<NodeId>,
    /// Whether the node hosts a star (P9-004 T6e2b), with or without clients.
    pub hub: bool,
}

/// Project `plan` onto `node`. Fails if the plan attaches the node to two hubs or lists it as a
/// hub twice: a projection never hides an inconsistent plan.
pub fn local_nap_part(plan: &NapSelection, node: NodeId) -> Result<LocalNapPart, CoreError> {
    let mut part = LocalNapPart::default();
    let mut hosting = false;
    for star in &plan.stars {
        if star.hub == node {
            if hosting {
                return Err(invalid("node is listed as a hub twice"));
            }
            hosting = true;
            part.hub = true;
            part.hosted = star.clients.iter().copied().collect();
        }
        if star.clients.contains(&node) {
            if part.attached_to.is_some() {
                return Err(invalid("node is attached to two hubs"));
            }
            part.attached_to = Some(star.hub);
        }
    }
    Ok(part)
}

/// A change one node makes to its own links.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalNapStep {
    /// Accept this client at the local NAP (admission allow-list; the client connects).
    Admit(NodeId),
    /// Leave the hub the node is attached to.
    Detach(NodeId),
    /// Connect PANU to this hub.
    Attach(NodeId),
    /// Disconnect this client from the local NAP.
    Release(NodeId),
    /// Start hosting a star (T6e2b): a segment, a NAP and a control listener of its own.
    StartHosting,
    /// Stop hosting, once no client is linked here any more.
    StopHosting,
}

/// The ordered local steps from `active` to `desired`, plus the clients whose release waits.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LocalNapDiff {
    pub steps: Vec<LocalNapStep>,
    /// Clients no longer assigned here that keep their link until `may_release` allows it, so a
    /// moving client is not cut off before its new hub has it (D4).
    pub waiting_release: BTreeSet<NodeId>,
}

/// A node that becomes a hub starts hosting first. Admissions come next (they only widen the
/// allow-list), then the node's own move: a client has one attachment, so it detaches before it
/// attaches (break-before-make). Clients assigned away are released last, and only when
/// `may_release` says their new link is up or the wait is over. A node that stops being a hub
/// stops hosting only after every client it held is released. A link is formed only when both
/// ends' plans contain it, because the hub admits only the clients its own plan assigns (D5).
pub fn diff_local_nap(
    active: &LocalNapPart,
    desired: &LocalNapPart,
    may_release: impl Fn(NodeId) -> bool,
) -> LocalNapDiff {
    let mut diff = LocalNapDiff::default();
    if desired.hub && !active.hub {
        diff.steps.push(LocalNapStep::StartHosting);
    }
    for client in desired.hosted.difference(&active.hosted) {
        diff.steps.push(LocalNapStep::Admit(*client));
    }
    if active.attached_to != desired.attached_to {
        if let Some(hub) = active.attached_to {
            diff.steps.push(LocalNapStep::Detach(hub));
        }
        if let Some(hub) = desired.attached_to {
            diff.steps.push(LocalNapStep::Attach(hub));
        }
    }
    for client in active.hosted.difference(&desired.hosted) {
        if may_release(*client) {
            diff.steps.push(LocalNapStep::Release(*client));
        } else {
            diff.waiting_release.insert(*client);
        }
    }
    if active.hub && !desired.hub && diff.waiting_release.is_empty() {
        diff.steps.push(LocalNapStep::StopHosting);
    }
    diff
}

fn invalid(message: &'static str) -> CoreError {
    CoreError::new(ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CapabilitySource, NodeCapabilities, Sourced, TopologyCandidate};

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    /// `hub` is the NAP ceiling (None: client only); every node can join and claims routing.
    fn candidate(value: u8, hub: Option<u16>) -> TopologyCandidate {
        TopologyCandidate {
            id: node(value),
            capabilities: NodeCapabilities {
                adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
                nap: Some(Sourced::new(hub.is_some(), CapabilitySource::Measured)),
                panu: Some(Sourced::new(true, CapabilitySource::Measured)),
                routing: Some(Sourced::new(true, CapabilitySource::Measured)),
                connection_policy_ceiling: hub.map(|n| Sourced::new(n, CapabilitySource::Measured)),
                ..NodeCapabilities::default()
            },
            neighbors: BTreeMap::new(),
            currently_hosting: false,
            gateway_preferred: false,
        }
    }

    fn inputs(nodes: &[(u8, Option<u16>)], edges: &[(u8, u8, u32)]) -> TopologyPolicyInputs {
        let mut inputs = TopologyPolicyInputs {
            candidates: nodes
                .iter()
                .map(|(id, hub)| (node(*id), candidate(*id, *hub)))
                .collect(),
        };
        for (a, b, cost) in edges {
            for (from, to) in [(a, b), (b, a)] {
                inputs
                    .candidates
                    .get_mut(&node(*from))
                    .unwrap()
                    .neighbors
                    .insert(
                        node(*to),
                        CandidateLink {
                            path_cost: *cost,
                            quality: None,
                            stable: true,
                        },
                    );
            }
        }
        inputs
    }

    fn routers(ids: &[u8]) -> BTreeSet<NodeId> {
        ids.iter().map(|id| node(*id)).collect()
    }

    fn nodes(ids: &[u8]) -> BTreeSet<NodeId> {
        routers(ids)
    }

    /// Hubs 1 and 2 out of range of each other's clients: 3 and 4 hear only hub 1, 5 and 6 only
    /// hub 2, and the hubs hear each other.
    fn two_stars() -> TopologyPolicyInputs {
        inputs(
            &[
                (1, Some(3)),
                (2, Some(3)),
                (3, None),
                (4, None),
                (5, None),
                (6, None),
            ],
            &[(1, 3, 10), (1, 4, 10), (2, 5, 10), (2, 6, 10), (1, 2, 20)],
        )
    }

    #[test]
    fn incidental_hub_as_client_links_from_selection_are_not_uplinks() {
        // Selection alone takes hub 2 as a client of hub 1 and then makes it a hub too.
        let selection = select_nap_hubs(&two_stars()).unwrap();
        assert_eq!(selection.stars.len(), 2);
        assert!(selection.stars[0].clients.contains(&node(2)));
        // Without router approval that link is removed, not kept as an unapproved uplink.
        let selection = connect_nap_stars(&two_stars(), &routers(&[]))
            .unwrap()
            .selection;
        assert!(selection.stars.iter().all(|star| {
            star.clients
                .iter()
                .all(|client| *client != node(1) && *client != node(2))
        }));
    }

    #[test]
    fn approved_routers_join_the_stars_with_one_uplink() {
        let inputs = two_stars();
        let plan = connect_nap_stars(&inputs, &routers(&[1, 2])).unwrap();
        assert_eq!(plan.uplinks.len(), 1);
        let uplink = *plan.uplinks.first().unwrap();
        assert_eq!(nodes(&[1, 2]), BTreeSet::from([uplink.hub, uplink.client]));
        assert_eq!(plan.partitions, vec![nodes(&[1, 2, 3, 4, 5, 6])]);
        assert!(plan.selection.unserved.is_empty());
        // The child hub is an ordinary client of its parent's star.
        let parent = plan
            .selection
            .stars
            .iter()
            .find(|star| star.hub == uplink.hub)
            .unwrap();
        assert!(parent.clients.contains(&uplink.client));
        // The rebuild gate can price it: a hub that is also one uplink's client is realizable.
        assert!(crate::nap_selection_cost(&inputs, &plan.selection).is_some());
    }

    #[test]
    fn without_router_approval_or_a_routing_claim_the_stars_stay_apart() {
        let inputs = two_stars();
        for approved in [routers(&[1]), routers(&[])] {
            let plan = connect_nap_stars(&inputs, &approved).unwrap();
            assert!(plan.uplinks.is_empty());
            assert_eq!(plan.partitions, vec![nodes(&[1, 3, 4]), nodes(&[2, 5, 6])]);
        }
        let mut no_claim = inputs.clone();
        no_claim
            .candidates
            .get_mut(&node(2))
            .unwrap()
            .capabilities
            .routing = Some(Sourced::new(false, CapabilitySource::Measured));
        assert!(
            connect_nap_stars(&no_claim, &routers(&[1, 2]))
                .unwrap()
                .uplinks
                .is_empty()
        );
    }

    #[test]
    fn a_one_sided_hub_edge_is_not_an_uplink() {
        let mut inputs = two_stars();
        inputs
            .candidates
            .get_mut(&node(2))
            .unwrap()
            .neighbors
            .remove(&node(1));
        let plan = connect_nap_stars(&inputs, &routers(&[1, 2])).unwrap();
        assert!(plan.uplinks.is_empty());
        assert_eq!(plan.partitions.len(), 2);
    }

    #[test]
    fn three_hubs_form_the_cheapest_tree() {
        // Hubs 1, 2, 3 in a triangle; 1-3 is expensive, so the tree is 1-2 and 2-3.
        let inputs = inputs(
            &[
                (1, Some(2)),
                (2, Some(2)),
                (3, Some(2)),
                (4, None),
                (5, None),
                (6, None),
            ],
            &[
                (1, 4, 10),
                (2, 5, 10),
                (3, 6, 10),
                (1, 2, 20),
                (2, 3, 20),
                (1, 3, 90),
            ],
        );
        let plan = connect_nap_stars(&inputs, &routers(&[1, 2, 3])).unwrap();
        let pairs: BTreeSet<BTreeSet<NodeId>> = plan
            .uplinks
            .iter()
            .map(|link| BTreeSet::from([link.hub, link.client]))
            .collect();
        assert_eq!(pairs, BTreeSet::from([nodes(&[1, 2]), nodes(&[2, 3])]));
        assert_eq!(plan.partitions, vec![nodes(&[1, 2, 3, 4, 5, 6])]);
    }

    #[test]
    fn an_uplink_takes_a_slot_and_the_displaced_client_moves_or_is_unserved() {
        // Hub 1 (ceiling 2) serves 3 and 4; the uplink needs one of its slots. Client 4 also hears
        // hub 2, which has room, so it moves there.
        let mut graph = inputs(
            &[(1, Some(2)), (2, Some(2)), (3, None), (4, None), (5, None)],
            &[(1, 3, 10), (1, 4, 11), (2, 4, 30), (2, 5, 10), (1, 2, 20)],
        );
        // Equal coverage: the hosting hub 1 is chosen first and is the root, so the uplink takes a
        // slot at hub 1.
        graph
            .candidates
            .get_mut(&node(1))
            .unwrap()
            .currently_hosting = true;
        let plan = connect_nap_stars(&graph, &routers(&[1, 2])).unwrap();
        assert!(plan.uplinks.contains(&NapLink {
            hub: node(1),
            client: node(2)
        }));
        let star = |hub| {
            plan.selection
                .stars
                .iter()
                .find(|star| star.hub == node(hub))
                .unwrap()
                .clients
                .iter()
                .copied()
                .collect::<BTreeSet<_>>()
        };
        assert_eq!(star(1), nodes(&[2, 3]));
        assert_eq!(star(2), nodes(&[4, 5]));
        assert!(plan.selection.unserved.is_empty());
        // Without the alternative edge the displaced client is reported unserved.
        let mut only_one = graph.clone();
        for (a, b) in [(2, 4), (4, 2)] {
            only_one
                .candidates
                .get_mut(&node(a))
                .unwrap()
                .neighbors
                .remove(&node(b));
        }
        let plan = connect_nap_stars(&only_one, &routers(&[1, 2])).unwrap();
        assert_eq!(plan.selection.unserved, nodes(&[4]));
    }

    #[test]
    fn a_parent_full_of_child_hubs_leaves_the_next_one_apart() {
        // Hub 1 (ceiling 1) can take one child hub; hubs 2 and 3 hear only hub 1.
        let mut graph = inputs(
            &[
                (1, Some(1)),
                (2, Some(1)),
                (3, Some(1)),
                (4, None),
                (5, None),
                (6, None),
            ],
            &[(1, 4, 10), (2, 5, 10), (3, 6, 10), (1, 2, 20), (1, 3, 21)],
        );
        graph
            .candidates
            .get_mut(&node(1))
            .unwrap()
            .currently_hosting = true;
        let plan = connect_nap_stars(&graph, &routers(&[1, 2, 3])).unwrap();
        assert_eq!(
            plan.uplinks,
            BTreeSet::from([NapLink {
                hub: node(1),
                client: node(2)
            }])
        );
        // Client 4 lost its slot to hub 2 and has no other hub.
        assert_eq!(plan.selection.unserved, nodes(&[4]));
        assert_eq!(plan.partitions, vec![nodes(&[1, 2, 5]), nodes(&[3, 6])]);
    }

    #[test]
    fn every_node_projects_the_same_plan_consistently() {
        let inputs = inputs(
            &[
                (1, Some(2)),
                (2, Some(2)),
                (3, Some(2)),
                (4, None),
                (5, None),
                (6, None),
            ],
            &[(1, 4, 10), (2, 5, 10), (3, 6, 10), (1, 2, 20), (2, 3, 20)],
        );
        // Each node computes the plan itself; all must agree.
        let plans: Vec<ConnectedNapPlan> = (1..=6)
            .map(|_| connect_nap_stars(&inputs, &routers(&[1, 2, 3])).unwrap())
            .collect();
        assert!(plans.windows(2).all(|pair| pair[0] == pair[1]));
        let plan = &plans[0].selection;
        let mut links = BTreeSet::new();
        for id in 1..=6 {
            let part = local_nap_part(plan, node(id)).unwrap();
            for client in &part.hosted {
                // The client's own projection names this hub: both ends agree on every link.
                assert_eq!(
                    local_nap_part(plan, *client).unwrap().attached_to,
                    Some(node(id))
                );
                links.insert(NapLink {
                    hub: node(id),
                    client: *client,
                });
            }
        }
        let planned: BTreeSet<NapLink> = plan
            .stars
            .iter()
            .flat_map(|star| {
                star.clients.iter().map(|client| NapLink {
                    hub: star.hub,
                    client: *client,
                })
            })
            .collect();
        assert_eq!(links, planned);
    }

    #[test]
    fn local_steps_admit_first_detach_before_attach_and_release_last() {
        let active = LocalNapPart {
            hosted: nodes(&[3, 4]),
            attached_to: Some(node(1)),
            hub: true,
        };
        let desired = LocalNapPart {
            hosted: nodes(&[4, 5]),
            attached_to: Some(node(2)),
            hub: true,
        };
        let diff = diff_local_nap(&active, &desired, |_| true);
        assert_eq!(
            diff.steps,
            vec![
                LocalNapStep::Admit(node(5)),
                LocalNapStep::Detach(node(1)),
                LocalNapStep::Attach(node(2)),
                LocalNapStep::Release(node(3)),
            ]
        );
        // A client assigned away keeps its link until its release is allowed.
        let held = diff_local_nap(&active, &desired, |_| false);
        assert!(!held.steps.contains(&LocalNapStep::Release(node(3))));
        assert_eq!(held.waiting_release, nodes(&[3]));
        // No change, no steps.
        assert_eq!(
            diff_local_nap(&active, &active, |_| true),
            LocalNapDiff::default()
        );
    }

    /// T6e2b: a node that becomes a hub starts hosting before it admits anyone; one that stops
    /// being a hub stops hosting only once every client it held is released.
    #[test]
    fn hosting_starts_first_and_stops_only_when_empty() {
        let client = LocalNapPart {
            attached_to: Some(node(1)),
            ..LocalNapPart::default()
        };
        let promoted = LocalNapPart {
            hosted: nodes(&[5]),
            attached_to: Some(node(1)),
            hub: true,
        };
        assert_eq!(
            diff_local_nap(&client, &promoted, |_| true).steps,
            vec![LocalNapStep::StartHosting, LocalNapStep::Admit(node(5))]
        );
        // A hub with no clients yet is still a hub.
        let bare = LocalNapPart {
            hub: true,
            ..client.clone()
        };
        assert_eq!(
            diff_local_nap(&client, &bare, |_| true).steps,
            vec![LocalNapStep::StartHosting]
        );
        // Demoted while client 5 is still linked: release it first, then stop hosting.
        assert_eq!(
            diff_local_nap(&promoted, &client, |_| true).steps,
            vec![LocalNapStep::Release(node(5)), LocalNapStep::StopHosting]
        );
        // While 5's release waits, hosting goes on.
        let waiting = diff_local_nap(&promoted, &client, |_| false);
        assert!(waiting.steps.is_empty());
        assert_eq!(waiting.waiting_release, nodes(&[5]));
        // The projection marks a hub even when its star is empty.
        let plan = NapSelection {
            stars: vec![crate::NapAssignment {
                hub: node(2),
                clients: Vec::new(),
            }],
            unserved: BTreeSet::new(),
        };
        assert!(local_nap_part(&plan, node(2)).unwrap().hub);
        assert!(!local_nap_part(&plan, node(3)).unwrap().hub);
    }

    #[test]
    fn inconsistent_plans_are_not_projected() {
        let twice = NapSelection {
            stars: vec![
                crate::NapAssignment {
                    hub: node(1),
                    clients: vec![node(3)],
                },
                crate::NapAssignment {
                    hub: node(2),
                    clients: vec![node(3)],
                },
            ],
            unserved: BTreeSet::new(),
        };
        assert!(local_nap_part(&twice, node(3)).is_err());
        let hub_twice = NapSelection {
            stars: vec![
                crate::NapAssignment {
                    hub: node(1),
                    clients: vec![node(3)],
                },
                crate::NapAssignment {
                    hub: node(1),
                    clients: vec![node(4)],
                },
            ],
            unserved: BTreeSet::new(),
        };
        assert!(local_nap_part(&hub_twice, node(1)).is_err());
    }
}
