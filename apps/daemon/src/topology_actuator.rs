//! P9-004 T6d: carrying out the per-node operator's steps (D4, D5, D10), behind its own switch.
//!
//! [`TopologyActuator`] runs one [`LocalNapOperator`] against a [`LocalNapBackend`]. Each tick
//! it observes the node's links and NAP allow-list, lets the operator decide, narrows the
//! allow-list to what the adopted plan permits, then executes the steps one at a time. After
//! every step it observes again and checks that exactly the expected change happened; at the
//! first error or mismatch it stops and reports a failure, so the operator drops its plan and
//! replans from observed state behind the failure backoff. Requested state is never trusted.
//!
//! Off unless the build has `experimental-join`, topology records are on, and
//! `BLUEROUTE_TOPOLOGY_ACT=1`. Nothing constructs one in production yet: the Linux backend
//! needs a way to find a hub's radio from its node (T6d2).

use std::collections::BTreeSet;

use blueroute_core::{
    CoreError, ErrorKind, LocalNapOperator, LocalNapPart, LocalNapStep, NapSelection, NodeId,
    OperatorDecision, OperatorTick, TopologyPolicyInputs,
};

/// Environment switch for acting on the plan; needs topology records too.
pub const TOPOLOGY_ACT_ENV: &str = "BLUEROUTE_TOPOLOGY_ACT";

/// Whether this build and environment turn acting on.
pub fn acting_requested() -> bool {
    crate::topology_exchange::sending_requested()
        && std::env::var_os(TOPOLOGY_ACT_ENV).is_some_and(|value| value == "1")
}

/// What a backend observes: the node's links, and the clients its NAP currently admits.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LocalNapObservation {
    pub links: LocalNapPart,
    pub admitted: BTreeSet<NodeId>,
}

/// The node's own radio links. Implementations report independently observed state from
/// `observe`, never what was last requested.
pub trait LocalNapBackend {
    fn observe(&mut self) -> Result<LocalNapObservation, CoreError>;
    /// Add `client` to this NAP's allow-list.
    fn admit(&mut self, client: NodeId) -> Result<(), CoreError>;
    /// Remove `client` from this NAP's allow-list (it is not linked).
    fn withdraw(&mut self, client: NodeId) -> Result<(), CoreError>;
    /// End `client`'s link to this NAP.
    fn release(&mut self, client: NodeId) -> Result<(), CoreError>;
    /// Connect to `hub` as its PAN client.
    fn attach(&mut self, hub: NodeId) -> Result<(), CoreError>;
    /// Leave `hub`.
    fn detach(&mut self, hub: NodeId) -> Result<(), CoreError>;
}

fn mismatch(what: &'static str) -> CoreError {
    CoreError::new(ErrorKind::InvalidState, what)
}

/// Execute `steps` in order, observing after each and requiring exactly its effect. Stops at the
/// first failure; returns the last observation on success.
pub fn execute_local_steps(
    steps: &[LocalNapStep],
    start: LocalNapObservation,
    backend: &mut dyn LocalNapBackend,
) -> Result<LocalNapObservation, CoreError> {
    let mut observed = start;
    for step in steps {
        let mut expected = observed.clone();
        match *step {
            LocalNapStep::Admit(client) => {
                if !expected.admitted.insert(client) {
                    continue;
                }
                backend.admit(client)?;
            }
            LocalNapStep::Release(client) => {
                if !expected.links.hosted.remove(&client) {
                    return Err(mismatch("the client to release is not linked here"));
                }
                expected.admitted.remove(&client);
                backend.release(client)?;
                if observed.admitted.contains(&client) {
                    backend.withdraw(client)?;
                }
            }
            LocalNapStep::Detach(hub) => {
                if expected.links.attached_to != Some(hub) {
                    return Err(mismatch("this node is not attached to the hub to leave"));
                }
                expected.links.attached_to = None;
                backend.detach(hub)?;
            }
            LocalNapStep::Attach(hub) => {
                if expected.links.attached_to.is_some() {
                    return Err(mismatch("this node is still attached to another hub"));
                }
                expected.links.attached_to = Some(hub);
                backend.attach(hub)?;
            }
        }
        observed = backend.observe()?;
        if observed != expected {
            return Err(mismatch(
                "the observed links differ from the step's expected effect",
            ));
        }
    }
    Ok(observed)
}

/// One node's operator and backend.
pub struct TopologyActuator<B> {
    operator: LocalNapOperator,
    backend: B,
}

impl<B: LocalNapBackend> TopologyActuator<B> {
    /// `None` unless acting is switched on: nothing changes links otherwise.
    pub fn new_if_enabled(operator: LocalNapOperator, backend: B) -> Option<Self> {
        acting_requested().then(|| Self::new(operator, backend))
    }

    fn new(operator: LocalNapOperator, backend: B) -> Self {
        Self { operator, backend }
    }

    pub fn operator(&self) -> &LocalNapOperator {
        &self.operator
    }

    /// One tick: observe, decide, narrow the allow-list, execute, report.
    pub fn tick(
        &mut self,
        inputs: &TopologyPolicyInputs,
        proposed: &NapSelection,
        active_network: &NapSelection,
        moved_up: &dyn Fn(NodeId) -> bool,
        now_ms: u64,
    ) -> Result<OperatorDecision, CoreError> {
        let observed = self.backend.observe()?;
        let decision = self.operator.tick(&OperatorTick {
            inputs,
            proposed,
            active_network,
            active_local: &observed.links,
            moved_up,
            now_ms,
        })?;
        let outstanding = !decision.steps.is_empty();
        let result = self.narrow_and_execute(&decision.steps, observed);
        if outstanding {
            self.operator.report(result.is_ok(), now_ms)?;
        }
        result.map(|_| decision)
    }

    /// D5 when acting: the NAP admits only what the adopted plan allows (or what is still
    /// linked), withdrawn before any step runs; then the steps.
    fn narrow_and_execute(
        &mut self,
        steps: &[LocalNapStep],
        mut observed: LocalNapObservation,
    ) -> Result<LocalNapObservation, CoreError> {
        let allowed = self.operator.admissible_clients(&observed.links)?;
        let excess: Vec<NodeId> = observed.admitted.difference(&allowed).copied().collect();
        if !excess.is_empty() {
            for client in &excess {
                self.backend.withdraw(*client)?;
            }
            let mut expected = observed.clone();
            for client in &excess {
                expected.admitted.remove(client);
            }
            observed = self.backend.observe()?;
            if observed != expected {
                return Err(mismatch("the NAP allow-list did not narrow as requested"));
            }
        }
        execute_local_steps(steps, observed, &mut self.backend)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use blueroute_core::{
        CandidateLink, CapabilitySource, LinkQuality, MIN_AGREEMENT_PERSISTENCE_MS, NapAssignment,
        NodeCapabilities, Sourced, TopologyCandidate, TopologyRebuildPolicy,
        TopologyStabilityPolicy,
    };

    use super::*;

    fn node(value: u8) -> NodeId {
        NodeId::from_bytes([value; 16])
    }

    /// A stand-in radio: applies requests to its state unless told to fail or to ignore them.
    #[derive(Default)]
    struct StandIn {
        state: LocalNapObservation,
        calls: Vec<String>,
        fail_on: Option<&'static str>,
        ignore: Option<&'static str>,
    }

    impl StandIn {
        fn act(&mut self, name: &'static str, apply: impl FnOnce(&mut LocalNapObservation)) {
            self.calls.push(name.to_owned());
            if self.ignore != Some(name) {
                apply(&mut self.state);
            }
        }

        fn check(&self, name: &'static str) -> Result<(), CoreError> {
            if self.fail_on == Some(name) {
                return Err(CoreError::new(ErrorKind::PanFailure, "stand-in failure"));
            }
            Ok(())
        }
    }

    impl LocalNapBackend for StandIn {
        fn observe(&mut self) -> Result<LocalNapObservation, CoreError> {
            Ok(self.state.clone())
        }
        fn admit(&mut self, client: NodeId) -> Result<(), CoreError> {
            self.check("admit")?;
            self.act("admit", |state| {
                state.admitted.insert(client);
            });
            Ok(())
        }
        fn withdraw(&mut self, client: NodeId) -> Result<(), CoreError> {
            self.check("withdraw")?;
            self.act("withdraw", |state| {
                state.admitted.remove(&client);
            });
            Ok(())
        }
        fn release(&mut self, client: NodeId) -> Result<(), CoreError> {
            self.check("release")?;
            self.act("release", |state| {
                state.links.hosted.remove(&client);
            });
            Ok(())
        }
        fn attach(&mut self, hub: NodeId) -> Result<(), CoreError> {
            self.check("attach")?;
            self.act("attach", |state| state.links.attached_to = Some(hub));
            Ok(())
        }
        fn detach(&mut self, _hub: NodeId) -> Result<(), CoreError> {
            self.check("detach")?;
            self.act("detach", |state| state.links.attached_to = None);
            Ok(())
        }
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

    /// Hubs 1 and 2, clients 3 and 4; client 3 sees hub 2 far better than hub 1.
    fn inputs() -> TopologyPolicyInputs {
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
        for (a, b, cost) in [(1, 3, 400), (2, 3, 50), (1, 4, 50)] {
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

    fn actuator(me: u8, state: LocalNapObservation) -> TopologyActuator<StandIn> {
        TopologyActuator::new(
            LocalNapOperator::new(node(me), policy(), 0).unwrap(),
            StandIn {
                state,
                ..StandIn::default()
            },
        )
    }

    fn on_hub(hub: u8) -> LocalNapObservation {
        LocalNapObservation {
            links: LocalNapPart {
                hosted: BTreeSet::new(),
                attached_to: Some(node(hub)),
            },
            admitted: BTreeSet::new(),
        }
    }

    fn hosting(clients: &[u8]) -> LocalNapObservation {
        let clients: BTreeSet<NodeId> = clients.iter().map(|client| node(*client)).collect();
        LocalNapObservation {
            links: LocalNapPart {
                hosted: clients.clone(),
                attached_to: None,
            },
            admitted: clients,
        }
    }

    /// Client 3 moves from hub 1 to hub 2 once the plan is adopted: detach, then attach, each
    /// checked against a fresh observation. Before adoption nothing is touched.
    #[test]
    fn a_client_moves_through_the_backend_only_after_adoption() {
        let (inputs, active, better) = (
            inputs(),
            plan(&[(1, &[3, 4])]),
            plan(&[(1, &[4]), (2, &[3])]),
        );
        let mut actuator = actuator(3, on_hub(1));
        actuator
            .tick(&inputs, &better, &active, &|_| false, 20_000)
            .unwrap();
        assert!(actuator.backend.calls.is_empty());
        actuator
            .tick(&inputs, &better, &active, &|_| false, 65_000)
            .unwrap();
        assert_eq!(actuator.backend.calls, vec!["detach", "attach"]);
        assert_eq!(actuator.backend.state.links.attached_to, Some(node(2)));
        // Settled: the next tick does nothing.
        actuator
            .tick(&inputs, &better, &better, &|_| false, 70_000)
            .unwrap();
        assert_eq!(actuator.backend.calls.len(), 2);
    }

    /// The old hub withdraws admission of anyone outside its adopted plan before any step,
    /// keeps the moving client until its new link shows, then releases it.
    #[test]
    fn a_hub_narrows_its_allow_list_and_releases_once_the_client_has_moved() {
        let (inputs, active, better) = (
            inputs(),
            plan(&[(1, &[3, 4])]),
            plan(&[(1, &[4]), (2, &[3])]),
        );
        let mut state = hosting(&[3, 4]);
        // A stale admission for a node that is not linked and not in any plan here.
        state.admitted.insert(node(9));
        let mut actuator = actuator(1, state);
        actuator
            .tick(&inputs, &better, &active, &|_| false, 20_000)
            .unwrap();
        // Before adoption the allow-list is already only what is linked.
        assert_eq!(actuator.backend.calls, vec!["withdraw"]);
        actuator
            .tick(&inputs, &better, &active, &|_| false, 65_000)
            .unwrap();
        assert_eq!(actuator.backend.calls, vec!["withdraw"]);
        actuator
            .tick(&inputs, &better, &active, &|_| true, 66_000)
            .unwrap();
        assert_eq!(
            actuator.backend.calls,
            vec!["withdraw", "release", "withdraw"]
        );
        assert_eq!(actuator.backend.state, hosting(&[4]));
    }

    /// The new hub admits the client it is assigned, and nobody else.
    #[test]
    fn a_hub_admits_only_its_assigned_client() {
        let (inputs, active, better) = (
            inputs(),
            plan(&[(1, &[3, 4])]),
            plan(&[(1, &[4]), (2, &[3])]),
        );
        let mut actuator = actuator(2, hosting(&[]));
        actuator
            .tick(&inputs, &better, &active, &|_| false, 20_000)
            .unwrap();
        actuator
            .tick(&inputs, &better, &active, &|_| false, 65_000)
            .unwrap();
        assert_eq!(actuator.backend.calls, vec!["admit"]);
        assert_eq!(actuator.backend.state.admitted, BTreeSet::from([node(3)]));
    }

    /// A backend that fails, or claims success without the change, stops the run at that step;
    /// the operator drops its plan and backs off before trying again.
    #[test]
    fn a_failed_or_unobserved_step_stops_and_backs_off() {
        let (inputs, active, better) = (
            inputs(),
            plan(&[(1, &[3, 4])]),
            plan(&[(1, &[4]), (2, &[3])]),
        );
        for (fail_on, ignore) in [(Some("detach"), None), (None, Some("attach"))] {
            let mut actuator = actuator(3, on_hub(1));
            actuator.backend.fail_on = fail_on;
            actuator.backend.ignore = ignore;
            actuator
                .tick(&inputs, &better, &active, &|_| false, 20_000)
                .unwrap();
            assert!(
                actuator
                    .tick(&inputs, &better, &active, &|_| false, 65_000)
                    .is_err()
            );
            let calls = actuator.backend.calls.len();
            assert!(
                fail_on.is_none() || calls == 0,
                "nothing after a failed detach"
            );
            assert_eq!(actuator.operator().adopted(), None);
            // Within the backoff nothing is attempted.
            actuator.backend.fail_on = None;
            actuator.backend.ignore = None;
            actuator
                .tick(&inputs, &better, &active, &|_| false, 65_500)
                .unwrap();
            assert_eq!(actuator.backend.calls.len(), calls);
        }
    }

    /// Steps never run against state they do not match.
    #[test]
    fn steps_that_do_not_match_the_observation_are_refused() {
        let mut backend = StandIn {
            state: on_hub(1),
            ..StandIn::default()
        };
        let start = backend.state.clone();
        assert!(
            execute_local_steps(
                &[LocalNapStep::Detach(node(2))],
                start.clone(),
                &mut backend
            )
            .is_err()
        );
        assert!(
            execute_local_steps(
                &[LocalNapStep::Attach(node(2))],
                start.clone(),
                &mut backend
            )
            .is_err()
        );
        assert!(
            execute_local_steps(&[LocalNapStep::Release(node(4))], start, &mut backend).is_err()
        );
        assert!(backend.calls.is_empty());
    }

    #[test]
    fn acting_is_off_without_the_switch() {
        // The variable is never set in the test environment.
        assert!(std::env::var_os(TOPOLOGY_ACT_ENV).is_none());
        assert!(!acting_requested());
        assert!(
            TopologyActuator::new_if_enabled(
                LocalNapOperator::new(node(3), policy(), 0).unwrap(),
                StandIn::default(),
            )
            .is_none()
        );
    }
}
