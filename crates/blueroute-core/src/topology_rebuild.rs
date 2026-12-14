//! P9-006: the per-network gate between a freshly selected NAP plan and the running one.
//!
//! `select_nap_hubs` is recomputed from current observations, and those are noisy: link quality,
//! path cost and stability flags move from one sample to the next, and the selection can move
//! with them. This gate decides whether a different proposal is worth a rebuild:
//!
//! - **hysteresis:** the proposal must cost at least `min_cost_improvement` less than the running
//!   plan (`nap_selection_cost`), so a small metric change keeps the known-good plan;
//! - **stability thresholds:** a running plan is kept for at least `min_dwell_ms` after a change,
//!   and a better proposal must stay the same for `min_proposal_persistence_ms`, so metrics that
//!   bounce between two proposals never apply either;
//! - **failure backoff:** after a failed rebuild, the next attempt waits `retry_base_ms`, doubling
//!   per consecutive failure up to `retry_max_ms`;
//! - **known-good preference:** the running plan stays unless it stops being realizable (then a
//!   replacement is applied at once, still within the failure backoff) or a proposal is clearly
//!   and persistently better.
//!
//! Inputs must already be authenticated, locally observed facts. This module decides; it never
//! touches BlueZ or routes.
use std::collections::BTreeSet;

use crate::{
    CoreError, ErrorKind, NapLink, NapSelection, NodeId, TopologyChangeDecision,
    TopologyChangeObservation, TopologyPolicyInputs, TopologyStabilityPolicy,
    decide_topology_change,
};

/// Added to a plan's cost for every candidate it leaves unserved, so serving one more node always
/// outweighs any difference in path costs.
pub const UNSERVED_NODE_COST: u64 = 1 << 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TopologyRebuildPolicy {
    pub stability: TopologyStabilityPolicy,
    /// How long a different, better proposal must stay the same before it is applied. Zero
    /// applies it as soon as hysteresis, dwell and backoff allow.
    pub min_proposal_persistence_ms: u64,
}

fn links(selection: &NapSelection) -> BTreeSet<NapLink> {
    selection
        .stars
        .iter()
        .flat_map(|star| {
            star.clients.iter().map(|client| NapLink {
                hub: star.hub,
                client: *client,
            })
        })
        .collect()
}

/// The cost of running `selection` on the current observations: for each link, the worse of
/// its two ends' path costs, plus `UNSERVED_NODE_COST` per candidate the plan leaves out. `None`
/// when the plan can no longer be realized: a hub that cannot host or has no usable adapter, a
/// client that cannot join, a link without an observed edge in both directions, a hub over its
/// ceiling, a node hosting twice or attached twice, or a node that is not a candidate at all.
pub fn nap_selection_cost(inputs: &TopologyPolicyInputs, selection: &NapSelection) -> Option<u64> {
    let usable = |id: &NodeId| {
        inputs.candidates.get(id).filter(|candidate| {
            candidate
                .capabilities
                .adapter_usable
                .as_ref()
                .is_some_and(|usable| usable.value)
        })
    };
    // A node may host one star and be the client of one other (a hub's uplink), but never host
    // twice or attach twice.
    let (mut hubs, mut clients) = (BTreeSet::new(), BTreeSet::new());
    let mut cost = 0_u64;
    for star in &selection.stars {
        let hub = usable(&star.hub)?;
        let ceiling = hub.capabilities.connection_policy_ceiling.as_ref()?.value;
        if hub.capabilities.can_host_pan() != Some(true)
            || star.clients.len() > usize::from(ceiling)
            || !hubs.insert(star.hub)
        {
            return None;
        }
        for client_id in &star.clients {
            let client = usable(client_id)?;
            if client.capabilities.can_join_pan() != Some(true)
                || *client_id == star.hub
                || !clients.insert(*client_id)
            {
                return None;
            }
            let forward = hub.neighbors.get(client_id)?;
            let reverse = client.neighbors.get(&star.hub)?;
            cost = cost.saturating_add(u64::from(forward.path_cost.max(reverse.path_cost)));
        }
    }
    let unserved = inputs
        .candidates
        .keys()
        .filter(|id| !hubs.contains(id) && !clients.contains(id))
        .count();
    Some(cost.saturating_add(UNSERVED_NODE_COST.saturating_mul(unserved as u64)))
}

/// One network's rebuild gate. The daemon keeps one per network and serializes calls to it.
#[derive(Clone, Debug)]
pub struct TopologyRebuildGate {
    policy: TopologyRebuildPolicy,
    last_change_ms: u64,
    consecutive_failures: u32,
    last_failure_ms: Option<u64>,
    /// The better proposal waiting out its persistence time, and when it was first seen.
    pending: Option<(BTreeSet<NapLink>, u64)>,
}

impl TopologyRebuildGate {
    /// A gate whose running plan was put in place at `now_ms`.
    pub fn new(policy: TopologyRebuildPolicy, now_ms: u64) -> Result<Self, CoreError> {
        let gate = Self {
            policy,
            last_change_ms: now_ms,
            consecutive_failures: 0,
            last_failure_ms: None,
            pending: None,
        };
        // Validate the policy now rather than on the first proposal.
        decide_topology_change(
            policy.stability,
            TopologyChangeObservation {
                now_ms,
                last_change_ms: now_ms,
                current_viable: true,
                proposed_viable: true,
                current_cost: 0,
                proposed_cost: 0,
                consecutive_failures: 0,
                last_failure_ms: None,
            },
        )?;
        Ok(gate)
    }

    pub const fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    /// Whether to replace `active` with `proposed` now. `Apply` is a decision only: the caller
    /// executes the plan and then reports `applied` or `failed`.
    pub fn decide(
        &mut self,
        inputs: &TopologyPolicyInputs,
        active: &NapSelection,
        proposed: &NapSelection,
        now_ms: u64,
    ) -> Result<TopologyChangeDecision, CoreError> {
        self.check_clock(now_ms)?;
        let proposed_links = links(proposed);
        if proposed_links == links(active) {
            self.pending = None;
            return Ok(TopologyChangeDecision::KeepCurrent);
        }
        let current = nap_selection_cost(inputs, active);
        let Some(proposed_cost) = nap_selection_cost(inputs, proposed) else {
            self.pending = None;
            return Ok(TopologyChangeDecision::NoViableProposal);
        };
        let decision = decide_topology_change(
            self.policy.stability,
            TopologyChangeObservation {
                now_ms,
                last_change_ms: self.last_change_ms,
                current_viable: current.is_some(),
                proposed_viable: true,
                current_cost: current.unwrap_or(u64::MAX),
                proposed_cost,
                consecutive_failures: self.consecutive_failures,
                last_failure_ms: self.last_failure_ms,
            },
        )?;
        if decision == TopologyChangeDecision::KeepCurrent {
            // Noise below the threshold also restarts any persistence wait.
            self.pending = None;
            return Ok(decision);
        }
        if current.is_none() {
            // The running plan cannot be realized: replace it without waiting for persistence;
            // the failure backoff above still applies.
            self.pending = None;
            return Ok(decision);
        }
        let first_seen = match &self.pending {
            Some((links, since)) if *links == proposed_links => *since,
            _ => {
                self.pending = Some((proposed_links, now_ms));
                now_ms
            }
        };
        let settled = first_seen.saturating_add(self.policy.min_proposal_persistence_ms);
        Ok(match decision {
            TopologyChangeDecision::Apply if now_ms < settled => {
                TopologyChangeDecision::DeferUntil(settled)
            }
            TopologyChangeDecision::DeferUntil(deadline) => {
                TopologyChangeDecision::DeferUntil(deadline.max(settled))
            }
            other => other,
        })
    }

    /// The decided plan is now running.
    pub fn applied(&mut self, now_ms: u64) -> Result<(), CoreError> {
        self.check_clock(now_ms)?;
        self.last_change_ms = now_ms;
        self.consecutive_failures = 0;
        self.last_failure_ms = None;
        self.pending = None;
        Ok(())
    }

    /// Executing the decided plan failed; the next attempt backs off.
    pub fn failed(&mut self, now_ms: u64) -> Result<(), CoreError> {
        self.check_clock(now_ms)?;
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        self.last_failure_ms = Some(now_ms);
        self.pending = None;
        Ok(())
    }

    fn check_clock(&self, now_ms: u64) -> Result<(), CoreError> {
        if now_ms < self.last_change_ms || self.last_failure_ms.is_some_and(|at| now_ms < at) {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "topology rebuild clock went backwards",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::{
        CandidateLink, CapabilitySource, LinkQuality, NapAssignment, NodeCapabilities, Sourced,
        TopologyCandidate, select_nap_hubs,
    };

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    fn policy() -> TopologyRebuildPolicy {
        TopologyRebuildPolicy {
            stability: TopologyStabilityPolicy {
                min_dwell_ms: 10_000,
                min_cost_improvement: 20,
                retry_base_ms: 1_000,
                retry_max_ms: 8_000,
            },
            min_proposal_persistence_ms: 5_000,
        }
    }

    fn candidate(value: u8, hub: Option<u16>, hosting: bool) -> TopologyCandidate {
        TopologyCandidate {
            id: node(value),
            capabilities: NodeCapabilities {
                adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
                nap: Some(Sourced::new(hub.is_some(), CapabilitySource::Measured)),
                panu: Some(Sourced::new(true, CapabilitySource::Measured)),
                connection_policy_ceiling: hub
                    .map(|ceiling| Sourced::new(ceiling, CapabilitySource::Measured)),
                ..NodeCapabilities::default()
            },
            neighbors: BTreeMap::new(),
            currently_hosting: hosting,
            gateway_preferred: false,
        }
    }

    fn link(inputs: &mut TopologyPolicyInputs, a: u8, b: u8, cost: u32, quality: u8) {
        for (from, to) in [(a, b), (b, a)] {
            inputs
                .candidates
                .get_mut(&node(from))
                .unwrap()
                .neighbors
                .insert(
                    node(to),
                    CandidateLink {
                        path_cost: cost,
                        quality: Some(LinkQuality::new(quality)),
                        stable: true,
                    },
                );
        }
    }

    /// Hub 1 (ceiling 2, hosting) and hub 2 (ceiling 2) with clients 3, 4 and 5, every client
    /// reachable from both hubs. Each hub can serve two, so the choice of who goes where follows
    /// the metrics.
    fn mesh(costs: [u32; 6], qualities: [u8; 6]) -> TopologyPolicyInputs {
        let mut inputs = TopologyPolicyInputs {
            candidates: BTreeMap::from([
                (node(1), candidate(1, Some(2), true)),
                (node(2), candidate(2, Some(2), false)),
                (node(3), candidate(3, None, false)),
                (node(4), candidate(4, None, false)),
                (node(5), candidate(5, None, false)),
            ]),
        };
        let pairs = [(1, 3), (1, 4), (1, 5), (2, 3), (2, 4), (2, 5)];
        for (index, (hub, client)) in pairs.into_iter().enumerate() {
            link(&mut inputs, hub, client, costs[index], qualities[index]);
        }
        inputs
    }

    struct Rng(u64);

    impl Rng {
        fn below(&mut self, bound: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % bound
        }
    }

    /// One sample a second for an hour, with every link's cost within ±8 of 100 and its quality
    /// anywhere in 40..=80. Returns how many samples proposed a different plan and how many
    /// rebuilds the gate allowed.
    fn noisy_hour(policy: TopologyRebuildPolicy) -> (u32, u32) {
        let base_costs = [100_u32; 6];
        let mut active = select_nap_hubs(&mesh(base_costs, [60; 6])).unwrap();
        let mut gate = TopologyRebuildGate::new(policy, 0).unwrap();
        let mut rng = Rng(0x5eed_1234_abcd_ef01);
        let (mut different_proposals, mut rebuilds) = (0, 0);
        for second in 1..=3_600_u64 {
            let now_ms = second * 1_000;
            let costs = base_costs.map(|cost| cost - 8 + rng.below(17) as u32);
            let qualities = [0; 6].map(|_: u8| 40 + rng.below(41) as u8);
            let inputs = mesh(costs, qualities);
            let proposed = select_nap_hubs(&inputs).unwrap();
            if links(&proposed) != links(&active) {
                different_proposals += 1;
            }
            if gate.decide(&inputs, &active, &proposed, now_ms).unwrap()
                == TopologyChangeDecision::Apply
            {
                active = proposed;
                gate.applied(now_ms).unwrap();
                rebuilds += 1;
            }
        }
        (different_proposals, rebuilds)
    }

    /// The acceptance: metrics that jitter on every sample keep changing what `select_nap_hubs`
    /// proposes, but never trigger a rebuild while no proposal is clearly and persistently better.
    /// Hysteresis and persistence each hold the plan on their own; without them it churns.
    #[test]
    fn noisy_metrics_do_not_trigger_continuous_rebuild() {
        let with = |improvement, persistence| TopologyRebuildPolicy {
            stability: TopologyStabilityPolicy {
                min_cost_improvement: improvement,
                ..policy().stability
            },
            min_proposal_persistence_ms: persistence,
        };
        let (different, rebuilds) = noisy_hour(policy());
        // The noise really moves the selection, so the gate is what holds the plan.
        assert!(different > 1_000, "only {different} different proposals");
        assert_eq!(rebuilds, 0, "default policy");
        // Three links, each moving at most 16: a threshold above 48 is never crossed by noise.
        assert_eq!(noisy_hour(with(49, 0)).1, 0, "hysteresis alone");
        assert_eq!(noisy_hour(with(1, 5_000)).1, 0, "persistence alone");
        let churn = noisy_hour(with(1, 0)).1;
        assert!(churn > 100, "without either only {churn} rebuilds");
    }

    /// A real, lasting improvement is applied once, after dwell and persistence, and the plan
    /// does not flap back when the metrics wobble afterwards.
    #[test]
    fn a_lasting_improvement_is_applied_once_and_then_held() {
        let start = mesh([100; 6], [60; 6]);
        let mut active = select_nap_hubs(&start).unwrap();
        let mut gate = TopologyRebuildGate::new(policy(), 0).unwrap();
        // Client 3 becomes expensive through hub 1 and cheap through hub 2.
        let better = mesh([400, 100, 100, 40, 100, 100], [60; 6]);
        let proposed = select_nap_hubs(&better).unwrap();
        assert_ne!(links(&proposed), links(&active));
        let mut applied_at = None;
        for second in 1..=30_u64 {
            let now_ms = second * 1_000;
            if gate.decide(&better, &active, &proposed, now_ms).unwrap()
                == TopologyChangeDecision::Apply
            {
                applied_at = Some(now_ms);
                active = proposed.clone();
                gate.applied(now_ms).unwrap();
                break;
            }
        }
        // Dwell (10 s from the start) outlasts persistence (5 s from first sight at 1 s).
        assert_eq!(applied_at, Some(10_000));
        // Wobble around the new plan: it is held.
        let mut rng = Rng(42);
        for second in 11..=600_u64 {
            let costs = [400, 100, 100, 40, 100, 100].map(|cost| cost - 5 + rng.below(11) as u32);
            let inputs = mesh(costs, [60; 6].map(|q: u8| q - 10 + rng.below(21) as u8));
            let proposed = select_nap_hubs(&inputs).unwrap();
            assert_ne!(
                gate.decide(&inputs, &active, &proposed, second * 1_000)
                    .unwrap(),
                TopologyChangeDecision::Apply,
                "flapped at {second} s"
            );
        }
    }

    /// Two better proposals that alternate never settle, so neither is applied.
    #[test]
    fn alternating_better_proposals_never_settle() {
        let start = mesh([100; 6], [60; 6]);
        let active = select_nap_hubs(&start).unwrap();
        let mut gate = TopologyRebuildGate::new(policy(), 0).unwrap();
        let one = mesh([400, 100, 100, 40, 100, 100], [60; 6]);
        let two = mesh([100, 400, 100, 100, 40, 100], [60; 6]);
        let (first, second) = (
            select_nap_hubs(&one).unwrap(),
            select_nap_hubs(&two).unwrap(),
        );
        assert_ne!(links(&first), links(&second));
        for tick in 1..=120_u64 {
            let (inputs, proposed) = if tick % 2 == 0 {
                (&one, &first)
            } else {
                (&two, &second)
            };
            assert!(matches!(
                gate.decide(inputs, &active, proposed, tick * 1_000)
                    .unwrap(),
                TopologyChangeDecision::DeferUntil(_)
            ));
        }
    }

    /// A running plan that can no longer be realized is replaced at once, without dwell or
    /// persistence; failed replacements back off 1, 2, 4, 8, 8 seconds.
    #[test]
    fn a_broken_plan_is_replaced_at_once_and_failures_back_off() {
        let start = mesh([100; 6], [60; 6]);
        let active = select_nap_hubs(&start).unwrap();
        let mut gate = TopologyRebuildGate::new(policy(), 0).unwrap();
        // Hub 1's adapter goes: its star cannot run any more.
        let mut broken = start.clone();
        broken
            .candidates
            .get_mut(&node(1))
            .unwrap()
            .capabilities
            .adapter_usable = Some(Sourced::new(false, CapabilitySource::Measured));
        assert_eq!(nap_selection_cost(&broken, &active), None);
        let proposed = select_nap_hubs(&broken).unwrap();
        assert_eq!(
            gate.decide(&broken, &active, &proposed, 500).unwrap(),
            TopologyChangeDecision::Apply,
            "no dwell or persistence for a broken plan"
        );
        let mut now = 500;
        for expected_wait in [1_000, 2_000, 4_000, 8_000, 8_000] {
            gate.failed(now).unwrap();
            assert_eq!(
                gate.decide(&broken, &active, &proposed, now).unwrap(),
                TopologyChangeDecision::DeferUntil(now + expected_wait)
            );
            now += expected_wait;
            assert_eq!(
                gate.decide(&broken, &active, &proposed, now).unwrap(),
                TopologyChangeDecision::Apply
            );
        }
        assert_eq!(gate.consecutive_failures(), 5);
        gate.applied(now).unwrap();
        assert_eq!(gate.consecutive_failures(), 0);
    }

    /// Serving one more node outweighs any path cost; an unrealizable proposal is never applied.
    #[test]
    fn coverage_dominates_cost_and_unrealizable_proposals_are_refused() {
        let inputs = mesh([100; 6], [60; 6]);
        let full = select_nap_hubs(&inputs).unwrap();
        assert!(full.unserved.is_empty());
        let partial = NapSelection {
            stars: vec![NapAssignment {
                hub: node(1),
                clients: vec![node(3)],
            }],
            unserved: BTreeSet::new(),
        };
        let full_cost = nap_selection_cost(&inputs, &full).unwrap();
        let partial_cost = nap_selection_cost(&inputs, &partial).unwrap();
        assert!(partial_cost > full_cost + UNSERVED_NODE_COST * 2);
        // Over the ceiling, a node twice, or a client without a reverse edge: not realizable.
        let over = NapSelection {
            stars: vec![NapAssignment {
                hub: node(1),
                clients: vec![node(3), node(4), node(5)],
            }],
            unserved: BTreeSet::new(),
        };
        let twice = NapSelection {
            stars: vec![
                NapAssignment {
                    hub: node(1),
                    clients: vec![node(3)],
                },
                NapAssignment {
                    hub: node(2),
                    clients: vec![node(3)],
                },
            ],
            unserved: BTreeSet::new(),
        };
        let mut one_way = inputs.clone();
        one_way
            .candidates
            .get_mut(&node(3))
            .unwrap()
            .neighbors
            .remove(&node(1));
        assert_eq!(nap_selection_cost(&inputs, &over), None);
        assert_eq!(nap_selection_cost(&inputs, &twice), None);
        assert_eq!(nap_selection_cost(&one_way, &partial), None);
        let mut gate = TopologyRebuildGate::new(policy(), 0).unwrap();
        assert_eq!(
            gate.decide(&inputs, &full, &over, 60_000).unwrap(),
            TopologyChangeDecision::NoViableProposal
        );
    }

    #[test]
    fn invalid_policies_and_backwards_clocks_are_refused() {
        let mut bad = policy();
        bad.stability.min_cost_improvement = 0;
        assert!(TopologyRebuildGate::new(bad, 0).is_err());
        let mut gate = TopologyRebuildGate::new(policy(), 5_000).unwrap();
        assert!(gate.applied(4_999).is_err());
        assert!(gate.failed(4_999).is_err());
        let inputs = mesh([100; 6], [60; 6]);
        let active = select_nap_hubs(&inputs).unwrap();
        let other = select_nap_hubs(&mesh([400, 100, 100, 40, 100, 100], [60; 6])).unwrap();
        assert!(gate.decide(&inputs, &active, &other, 4_000).is_err());
    }
}
