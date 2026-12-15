//! P9-004 T6b: the per-node operator (design D4, D5, D10). Pure: it decides, never acts.
//!
//! Every node computes the network's plan from the same verified records (D1) and runs one of
//! these for its own part. Each tick it asks the node's [`TopologyRebuildGate`] whether to adopt
//! the newly computed plan, projects the adopted plan onto the node, and returns the ordered
//! local steps (admit, detach, attach, release) that move the observed local links towards it.
//! The caller executes them, re-observes, and reports the outcome; a failure drops the adopted
//! plan, so the next tick replans from what is observed, behind the gate's failure backoff.
//!
//! Nothing is adopted until the gate applies a plan; until then the operator leaves every link as
//! it is. A link forms only when both ends adopted plans containing it, because a hub admits
//! only the clients its own adopted plan assigns (D5); the gate's proposal persistence must
//! cover at least two record refreshes ([`MIN_AGREEMENT_PERSISTENCE_MS`]) so both ends have seen
//! the same records before either acts.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    CoreError, ErrorKind, LocalNapPart, LocalNapStep, NapSelection, NodeId, TopologyChangeDecision,
    TopologyPolicyInputs, TopologyRebuildGate, TopologyRebuildPolicy, diff_local_nap,
    local_nap_part,
};

/// The least proposal persistence the operator accepts: two 20 s record refreshes and a margin
/// (D5), so a plan is acted on only after both ends of every link have had its records.
pub const MIN_AGREEMENT_PERSISTENCE_MS: u64 = 45_000;

/// How long a hub keeps a client its adopted plan assigned elsewhere when the client's new link
/// is not seen, before releasing it anyway (D4).
pub const RELEASE_WAIT_MS: u64 = 60_000;

/// What one tick decided.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperatorDecision {
    /// The gate's verdict on the newly computed plan.
    pub gate: TopologyChangeDecision,
    /// The local steps to execute now, in order. Empty means nothing to do.
    pub steps: Vec<LocalNapStep>,
    /// Clients assigned away that keep their link for now.
    pub waiting_release: BTreeSet<NodeId>,
}

/// What a tick looks at.
pub struct OperatorTick<'a> {
    pub inputs: &'a TopologyPolicyInputs,
    /// The plan just computed from the verified records (the connected selection).
    pub proposed: &'a NapSelection,
    /// The links the records show as up across the network: the baseline before any adoption.
    pub active_network: &'a NapSelection,
    /// This node's own links, as observed locally.
    pub active_local: &'a LocalNapPart,
    /// Whether a client this node hosts already shows its link to its newly assigned hub.
    pub moved_up: &'a dyn Fn(NodeId) -> bool,
    pub now_ms: u64,
}

/// One node's operator: its rebuild gate, the plan it adopted, and the releases it is holding.
#[derive(Debug)]
pub struct LocalNapOperator {
    node: NodeId,
    gate: TopologyRebuildGate,
    adopted: Option<NapSelection>,
    /// Clients assigned away, and since when, while their link is kept.
    release_since: BTreeMap<NodeId, u64>,
    /// Whether this node's hosting role is fixed (the network's first host, whose role is
    /// durable): the operator then never starts or stops hosting.
    hosting_fixed: bool,
    /// Steps were returned and not yet reported: `Some(true)` when they came from adopting a new
    /// plan, `Some(false)` when they continue one already adopted.
    outstanding: Option<bool>,
}

impl LocalNapOperator {
    pub fn new(
        node: NodeId,
        policy: TopologyRebuildPolicy,
        now_ms: u64,
    ) -> Result<Self, CoreError> {
        if node == NodeId::from_bytes([0; 16]) {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "the operator needs this node's identity",
            ));
        }
        if policy.min_proposal_persistence_ms < MIN_AGREEMENT_PERSISTENCE_MS {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "proposal persistence must cover two record refreshes (at least 45 s)",
            ));
        }
        Ok(Self {
            node,
            gate: TopologyRebuildGate::new(policy, now_ms)?,
            adopted: None,
            release_since: BTreeMap::new(),
            hosting_fixed: false,
            outstanding: None,
        })
    }

    /// Keep this node's hosting role as observed (T6e2b): for the network's first host, whose
    /// role is durable and never handed to the plan.
    pub fn with_fixed_hosting_role(mut self) -> Self {
        self.hosting_fixed = true;
        self
    }

    /// The plan this node acts on, once the gate applied one.
    pub fn adopted(&self) -> Option<&NapSelection> {
        self.adopted.as_ref()
    }

    /// The hub this node may connect to as a client (T6c): the one its adopted plan attaches it
    /// to. `None` before any adoption, so a client never dials a hub on a proposal alone.
    pub fn assigned_hub(&self) -> Result<Option<NodeId>, CoreError> {
        match &self.adopted {
            Some(plan) => Ok(local_nap_part(plan, self.node)?.attached_to),
            None => Ok(None),
        }
    }

    /// The clients this node's NAP may accept (T6c, D5): the ones its adopted plan assigns
    /// here, plus those `active` shows still linked while their release waits. Before any
    /// adoption, exactly the clients already linked: nothing new is admitted on a proposal.
    pub fn admissible_clients(&self, active: &LocalNapPart) -> Result<BTreeSet<NodeId>, CoreError> {
        let mut allowed = active.hosted.clone();
        if let Some(plan) = &self.adopted {
            allowed.extend(local_nap_part(plan, self.node)?.hosted);
        }
        Ok(allowed)
    }

    /// The clients whose control sessions this node refuses (rig 2026-12-15): the ones its
    /// adopted plan attaches to another hub, unless `active` shows them still linked here while
    /// their release waits. Nobody before any adoption, and nobody the plan does not mention, so
    /// a member with no current record can still open the session its records travel over.
    pub fn assigned_elsewhere(&self, active: &LocalNapPart) -> BTreeSet<NodeId> {
        let Some(plan) = &self.adopted else {
            return BTreeSet::new();
        };
        plan.stars
            .iter()
            .filter(|star| star.hub != self.node)
            .flat_map(|star| star.clients.iter().copied())
            .filter(|client| *client != self.node && !active.hosted.contains(client))
            .collect()
    }

    /// Decide this tick's steps. Refused while earlier steps are unreported.
    pub fn tick(&mut self, tick: &OperatorTick<'_>) -> Result<OperatorDecision, CoreError> {
        if self.outstanding.is_some() {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "the previous steps have not been reported",
            ));
        }
        let baseline = self.adopted.as_ref().unwrap_or(tick.active_network);
        let gate = self
            .gate
            .decide(tick.inputs, baseline, tick.proposed, tick.now_ms)?;
        let adopting = gate == TopologyChangeDecision::Apply;
        let target = if adopting {
            Some(tick.proposed)
        } else {
            self.adopted.as_ref()
        };
        let Some(target) = target else {
            // Nothing adopted yet: leave every link as it is.
            self.release_since.clear();
            return Ok(OperatorDecision {
                gate,
                steps: Vec::new(),
                waiting_release: BTreeSet::new(),
            });
        };
        // A projection fails on an inconsistent plan; nothing is adopted from one.
        let mut desired = local_nap_part(target, self.node)?;
        if self.hosting_fixed {
            desired.hub = tick.active_local.hub;
        }
        let assigned_away: BTreeSet<NodeId> = tick
            .active_local
            .hosted
            .difference(&desired.hosted)
            .copied()
            .collect();
        self.release_since
            .retain(|client, _| assigned_away.contains(client));
        for client in &assigned_away {
            self.release_since.entry(*client).or_insert(tick.now_ms);
        }
        let since = &self.release_since;
        let now_ms = tick.now_ms;
        let diff = diff_local_nap(tick.active_local, &desired, |client| {
            (tick.moved_up)(client)
                || since
                    .get(&client)
                    .is_some_and(|start| now_ms.saturating_sub(*start) >= RELEASE_WAIT_MS)
        });
        if adopting {
            self.adopted = Some(tick.proposed.clone());
        }
        if !diff.steps.is_empty() {
            self.outstanding = Some(adopting);
        } else if adopting {
            // Adopted with nothing to do here: the change is complete for this node.
            self.gate.applied(tick.now_ms)?;
        }
        Ok(OperatorDecision {
            gate,
            steps: diff.steps,
            waiting_release: diff.waiting_release,
        })
    }

    /// Report the outcome of the last returned steps, after re-observing. A failure drops the
    /// adopted plan, so the next tick replans from the observed links behind the failure backoff.
    pub fn report(&mut self, succeeded: bool, now_ms: u64) -> Result<(), CoreError> {
        let Some(adopting) = self.outstanding.take() else {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "no steps are waiting for a report",
            ));
        };
        if succeeded {
            if adopting {
                self.gate.applied(now_ms)?;
            }
        } else {
            self.gate.failed(now_ms)?;
            self.adopted = None;
            self.release_since.clear();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        CandidateLink, CapabilitySource, LinkQuality, NapAssignment, NodeCapabilities, Sourced,
        TopologyCandidate, TopologyStabilityPolicy,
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
            min_proposal_persistence_ms: MIN_AGREEMENT_PERSISTENCE_MS,
        }
    }

    /// Hubs 1 and 2 (ceiling 4); clients 3 and 4 see both hubs; costs set by the caller.
    fn inputs(costs: &[(u8, u8, u32)]) -> TopologyPolicyInputs {
        let candidate = |value: u8, hub: bool| TopologyCandidate {
            id: node(value),
            capabilities: NodeCapabilities {
                adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
                nap: Some(Sourced::new(hub, CapabilitySource::Measured)),
                panu: Some(Sourced::new(true, CapabilitySource::Measured)),
                connection_policy_ceiling: hub.then(|| Sourced::new(4, CapabilitySource::Measured)),
                ..NodeCapabilities::default()
            },
            neighbors: BTreeMap::new(),
            currently_hosting: hub,
            gateway_preferred: false,
        };
        let mut inputs = TopologyPolicyInputs::default();
        for (value, hub) in [(1, true), (2, true), (3, false), (4, false)] {
            inputs.candidates.insert(node(value), candidate(value, hub));
        }
        for (a, b, cost) in costs {
            for (from, to) in [(*a, *b), (*b, *a)] {
                inputs
                    .candidates
                    .get_mut(&node(from))
                    .unwrap()
                    .neighbors
                    .insert(
                        node(to),
                        CandidateLink {
                            path_cost: *cost,
                            quality: Some(LinkQuality::new(200)),
                            stable: true,
                        },
                    );
            }
        }
        inputs
    }

    fn plan(stars: &[(u8, &[u8])]) -> NapSelection {
        NapSelection {
            stars: stars
                .iter()
                .map(|(hub, clients)| NapAssignment {
                    hub: node(*hub),
                    clients: clients.iter().map(|client| node(*client)).collect(),
                })
                .collect(),
            unserved: BTreeSet::new(),
        }
    }

    /// A node hosting `hosted` (a hub when `attached_to` is `None`) or attached to a hub.
    fn part(hosted: &[u8], attached_to: Option<u8>) -> LocalNapPart {
        LocalNapPart {
            hosted: hosted.iter().map(|client| node(*client)).collect(),
            attached_to: attached_to.map(node),
            hub: attached_to.is_none(),
        }
    }

    struct Run {
        operator: LocalNapOperator,
        inputs: TopologyPolicyInputs,
    }

    impl Run {
        fn new(me: u8, costs: &[(u8, u8, u32)]) -> Self {
            Self {
                operator: LocalNapOperator::new(node(me), policy(), 0).unwrap(),
                inputs: inputs(costs),
            }
        }

        fn tick(
            &mut self,
            proposed: &NapSelection,
            active_network: &NapSelection,
            active_local: &LocalNapPart,
            moved_up: bool,
            now_ms: u64,
        ) -> OperatorDecision {
            let moved = move |_: NodeId| moved_up;
            self.operator
                .tick(&OperatorTick {
                    inputs: &self.inputs,
                    proposed,
                    active_network,
                    active_local,
                    moved_up: &moved,
                    now_ms,
                })
                .unwrap()
        }
    }

    /// Client 3 sees hub 2 much better than hub 1. Nothing moves until the better plan has
    /// persisted for the agreement time; then the client leaves hub 1 before joining hub 2.
    #[test]
    fn a_client_moves_only_after_agreement_and_breaks_before_it_makes() {
        let mut run = Run::new(3, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        let active = plan(&[(1, &[3, 4])]);
        let better = plan(&[(1, &[4]), (2, &[3])]);
        let local = part(&[], Some(1));
        let first = run.tick(&better, &active, &local, false, 20_000);
        // T6c: no hub to dial before adoption.
        assert_eq!(run.operator.assigned_hub().unwrap(), None);
        assert!(matches!(first.gate, TopologyChangeDecision::DeferUntil(_)));
        assert!(first.steps.is_empty());
        let early = run.tick(&better, &active, &local, false, 20_000 + 44_999);
        assert!(early.steps.is_empty());
        let moved = run.tick(&better, &active, &local, false, 20_000 + 45_000);
        assert_eq!(moved.gate, TopologyChangeDecision::Apply);
        assert_eq!(
            moved.steps,
            vec![LocalNapStep::Detach(node(1)), LocalNapStep::Attach(node(2))]
        );
        // Ticking again before reporting is refused.
        assert!(
            run.operator
                .tick(&OperatorTick {
                    inputs: &run.inputs,
                    proposed: &better,
                    active_network: &active,
                    active_local: &local,
                    moved_up: &|_| false,
                    now_ms: 66_000,
                })
                .is_err()
        );
        run.operator.report(true, 66_000).unwrap();
        assert_eq!(run.operator.assigned_hub().unwrap(), Some(node(2)));
        // Once observed on hub 2, the adopted plan holds and nothing more is done.
        let settled = run.tick(&better, &better, &part(&[], Some(2)), false, 70_000);
        assert!(settled.steps.is_empty());
        assert_eq!(run.operator.adopted(), Some(&better));
    }

    /// Hub 1 keeps client 3 until 3's new link shows up, or until the release wait runs out; it
    /// admits nobody its plan does not assign.
    #[test]
    fn a_hub_releases_a_moved_client_only_once_it_is_up_elsewhere_or_the_wait_ends() {
        let mut run = Run::new(1, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        let active = plan(&[(1, &[3, 4])]);
        let better = plan(&[(1, &[4]), (2, &[3])]);
        let hosting = part(&[3, 4], None);
        run.tick(&better, &active, &hosting, false, 20_000);
        let adopted = run.tick(&better, &active, &hosting, false, 65_000);
        assert_eq!(adopted.gate, TopologyChangeDecision::Apply);
        assert!(adopted.steps.is_empty());
        assert_eq!(adopted.waiting_release, BTreeSet::from([node(3)]));
        // T6c: while 3's release waits it may stay; nobody unassigned is admitted.
        assert_eq!(
            run.operator.admissible_clients(&hosting).unwrap(),
            BTreeSet::from([node(3), node(4)])
        );
        assert_eq!(
            run.operator.admissible_clients(&part(&[4], None)).unwrap(),
            BTreeSet::from([node(4)])
        );
        // Sessions: 3 is assigned to hub 2, so its session is refused here once it is no
        // longer linked here; while it is, it may keep one.
        assert!(run.operator.assigned_elsewhere(&hosting).is_empty());
        assert_eq!(
            run.operator.assigned_elsewhere(&part(&[4], None)),
            BTreeSet::from([node(3)])
        );
        assert_eq!(run.operator.assigned_hub().unwrap(), None);
        // Within the wait and with 3 not yet seen on hub 2: still kept.
        let kept = run.tick(
            &better,
            &active,
            &hosting,
            false,
            65_000 + RELEASE_WAIT_MS - 1,
        );
        assert!(kept.steps.is_empty());
        // 3 shows up on hub 2: released.
        let released = run.tick(&better, &active, &hosting, true, 66_000);
        assert_eq!(released.steps, vec![LocalNapStep::Release(node(3))]);
        run.operator.report(true, 66_000).unwrap();
        // Or the wait runs out without it.
        let mut waited = Run::new(1, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        waited.tick(&better, &active, &hosting, false, 20_000);
        waited.tick(&better, &active, &hosting, false, 65_000);
        let expired = waited.tick(&better, &active, &hosting, false, 65_000 + RELEASE_WAIT_MS);
        assert_eq!(expired.steps, vec![LocalNapStep::Release(node(3))]);
    }

    /// A hub admits a newly assigned client at once on adoption (admission only widens the
    /// allow-list) and before any release.
    #[test]
    fn admissions_come_first_and_follow_only_the_adopted_plan() {
        let mut run = Run::new(2, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        let active = plan(&[(1, &[3, 4])]);
        let better = plan(&[(1, &[4]), (2, &[3])]);
        let idle = part(&[], None);
        assert!(
            run.tick(&better, &active, &idle, false, 20_000)
                .steps
                .is_empty()
        );
        // T6c: a proposal alone admits nobody, and refuses no session either.
        assert!(run.operator.admissible_clients(&idle).unwrap().is_empty());
        assert!(run.operator.assigned_elsewhere(&idle).is_empty());
        let adopted = run.tick(&better, &active, &idle, false, 65_000);
        assert_eq!(adopted.steps, vec![LocalNapStep::Admit(node(3))]);
        assert_eq!(
            run.operator.admissible_clients(&idle).unwrap(),
            BTreeSet::from([node(3)])
        );
        // Hub 2's plan puts 4 on hub 1: refused here. Hub 2 itself never refuses itself.
        assert_eq!(
            run.operator.assigned_elsewhere(&idle),
            BTreeSet::from([node(4)])
        );
    }

    /// T6e2b: member 2, today a client of hub 1, that the plan makes a hub starts hosting on
    /// adoption, admits its client, then leaves hub 1. The network's first host keeps its role
    /// whatever the plan says: with a fixed role it never stops hosting.
    #[test]
    fn a_promoted_member_starts_hosting_and_a_fixed_host_never_stops() {
        let mut member = Run::new(2, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        let active = plan(&[(1, &[2, 3, 4])]);
        let promoted = plan(&[(1, &[4]), (2, &[3])]);
        let on_hub = part(&[], Some(1));
        let mut steps = Vec::new();
        for now in [20_000, 65_000] {
            let decision = member.tick(&promoted, &active, &on_hub, false, now);
            if !decision.steps.is_empty() {
                member.operator.report(true, now).unwrap();
                steps = decision.steps;
                break;
            }
        }
        assert_eq!(
            steps,
            vec![
                LocalNapStep::StartHosting,
                LocalNapStep::Admit(node(3)),
                LocalNapStep::Detach(node(1))
            ]
        );

        let demoting = plan(&[(2, &[1, 3, 4])]);
        let hosting = part(&[], None);
        let steps_over = |run: &mut Run| {
            let mut all = Vec::new();
            for now in [20_000, 65_000, 130_000] {
                let decision = run.tick(&demoting, &plan(&[(1, &[])]), &hosting, false, now);
                if !decision.steps.is_empty() {
                    run.operator.report(true, now).unwrap();
                }
                all.extend(decision.steps);
            }
            all
        };
        let mut fixed = Run::new(1, &[(1, 2, 50), (2, 3, 50), (2, 4, 50)]);
        fixed.operator = LocalNapOperator::new(node(1), policy(), 0)
            .unwrap()
            .with_fixed_hosting_role();
        let steps = steps_over(&mut fixed);
        assert!(!steps.contains(&LocalNapStep::StopHosting), "{steps:?}");
        // Without the fixed role the same plan stops hosting.
        let mut free = Run::new(1, &[(1, 2, 50), (2, 3, 50), (2, 4, 50)]);
        let steps = steps_over(&mut free);
        assert!(steps.contains(&LocalNapStep::StopHosting), "{steps:?}");
    }

    /// A failure drops the adopted plan; the next attempt waits out the failure backoff, then
    /// replans from what is observed.
    #[test]
    fn a_failed_attempt_replans_behind_the_backoff() {
        let mut run = Run::new(3, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        let active = plan(&[(1, &[3, 4])]);
        let better = plan(&[(1, &[4]), (2, &[3])]);
        let local = part(&[], Some(1));
        run.tick(&better, &active, &local, false, 20_000);
        assert_eq!(
            run.tick(&better, &active, &local, false, 65_000)
                .steps
                .len(),
            2
        );
        run.operator.report(false, 65_000).unwrap();
        assert_eq!(run.operator.adopted(), None);
        // After a failure the client may dial no hub until a plan is adopted again.
        assert_eq!(run.operator.assigned_hub().unwrap(), None);
        let backing_off = run.tick(&better, &active, &local, false, 65_500);
        assert!(backing_off.steps.is_empty());
        assert!(matches!(
            backing_off.gate,
            TopologyChangeDecision::DeferUntil(_)
        ));
        // Reporting with nothing outstanding is refused.
        assert!(run.operator.report(true, 65_600).is_err());
    }

    /// A proposal that keeps changing never settles, so nothing is ever done (D10, P9-006).
    #[test]
    fn a_flapping_proposal_never_moves_anything() {
        let mut run = Run::new(3, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        let active = plan(&[(1, &[3, 4])]);
        let flips = [plan(&[(1, &[4]), (2, &[3])]), plan(&[(2, &[3, 4])])];
        let local = part(&[], Some(1));
        for step in 0..40_u64 {
            let decision = run.tick(
                &flips[(step % 2) as usize],
                &active,
                &local,
                false,
                step * 20_000,
            );
            assert!(decision.steps.is_empty(), "step {step}: {decision:?}");
        }
        assert_eq!(run.operator.adopted(), None);
    }

    #[test]
    fn short_persistence_and_inconsistent_plans_are_refused() {
        let mut short = policy();
        short.min_proposal_persistence_ms = MIN_AGREEMENT_PERSISTENCE_MS - 1;
        assert!(LocalNapOperator::new(node(3), short, 0).is_err());
        assert!(LocalNapOperator::new(NodeId::from_bytes([0; 16]), policy(), 0).is_err());
        // A plan that attaches this node to two hubs is never projected or adopted.
        let mut run = Run::new(3, &[(1, 3, 400), (2, 3, 50), (1, 4, 50)]);
        let active = plan(&[(1, &[3, 4])]);
        let broken = plan(&[(1, &[3]), (2, &[3])]);
        let local = part(&[], Some(1));
        let moved = |_: NodeId| false;
        for now_ms in [20_000, 65_000, 120_000] {
            let result = run.operator.tick(&OperatorTick {
                inputs: &run.inputs,
                proposed: &broken,
                active_network: &active,
                active_local: &local,
                moved_up: &moved,
                now_ms,
            });
            assert!(result.is_err() || result.unwrap().steps.is_empty());
        }
        assert_ne!(run.operator.adopted(), Some(&broken));
    }
}
