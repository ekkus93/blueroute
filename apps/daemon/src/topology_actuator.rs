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

use std::collections::{BTreeMap, BTreeSet};

use blueroute_core::{
    CoreError, ErrorKind, IpPrefix, LocalNapOperator, LocalNapPart, LocalNapStep, NapSelection,
    NodeId, OperatorDecision, OperatorTick, TopologyPolicyInputs,
};
use blueroute_linux::{BNEP_ROLE_NAP, RadioLinks};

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
    /// Start hosting a star of this node's own (T6e2b). A backend that cannot refuses.
    fn start_hosting(&mut self) -> Result<(), CoreError> {
        Err(hosting_unavailable())
    }
    /// Stop hosting; no client is linked here any more.
    fn stop_hosting(&mut self) -> Result<(), CoreError> {
        Err(hosting_unavailable())
    }
    /// The plan the operator has adopted, given before any step runs (T6d3c3b).
    fn adopted(&mut self, _plan: Option<&NapSelection>) {}
}

/// How a member client moves between hubs (P9-004 T6d3c3b, decision (a)): the reconnector
/// carries out the whole move, so the client's link has one owner. Both calls return once the
/// link is observed in its new state, or fail after a bound.
pub trait ClientMoves: Send {
    /// Leave `hub`: the link is dropped and not brought back until `join` (or a bounded wait,
    /// after which the client reconnects to the network's first host).
    fn leave(&mut self, hub: NodeId) -> Result<(), CoreError>;
    /// Join `hub` as the adopted `plan` assigns, through the unambiguous `radios`.
    fn join(
        &mut self,
        hub: NodeId,
        plan: &NapSelection,
        radios: &BTreeMap<NodeId, [u8; 6]>,
    ) -> Result<(), CoreError>;
}

fn hosting_unavailable() -> CoreError {
    CoreError::new(
        ErrorKind::CapabilityUnavailable,
        "this node cannot change whether it hosts a star",
    )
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
            LocalNapStep::StartHosting => {
                if expected.links.hub {
                    return Err(mismatch("this node already hosts a star"));
                }
                expected.links.hub = true;
                backend.start_hosting()?;
            }
            LocalNapStep::StopHosting => {
                if !expected.links.hub || !expected.links.hosted.is_empty() {
                    return Err(mismatch("this node still has clients, or hosts nothing"));
                }
                expected.links.hub = false;
                expected.admitted.clear();
                backend.stop_hosting()?;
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

/// Where each member's radio is, from the radio address hints in verified records (T6d2a).
pub type RadioDirectory = Box<dyn Fn() -> BTreeMap<NodeId, [u8; 6]> + Send>;

/// A member's own hosting (T6e2c2): its NAP, bridge and address on a segment of its own.
pub trait MemberHosting: Send {
    /// Host with `host` as this node's address: the `.1` of its chosen segment.
    fn start(&mut self, host: IpPrefix) -> Result<(), CoreError>;
    /// Stop hosting and remove what `start` set up.
    fn stop(&mut self) -> Result<(), CoreError>;
    /// The address this node hosts with now, observed; `None` when it does not host.
    fn hosting(&mut self) -> Result<Option<IpPrefix>, CoreError>;
}

/// [`MemberHosting`] over the daemon's network operations (T6e2c3b): the host's own setup and
/// teardown, at a member hub's address, under the same transition guard as create and leave.
pub struct OperationsMemberHosting<O: ?Sized> {
    operations: std::sync::Arc<O>,
    network: blueroute_core::NetworkId,
}

impl<O: crate::NetworkOperations + ?Sized> OperationsMemberHosting<O> {
    pub fn new(operations: std::sync::Arc<O>, network: blueroute_core::NetworkId) -> Self {
        Self {
            operations,
            network,
        }
    }
}

impl<O: crate::NetworkOperations + ?Sized> MemberHosting for OperationsMemberHosting<O> {
    fn start(&mut self, host: IpPrefix) -> Result<(), CoreError> {
        futures_lite::future::block_on(self.operations.start_member_hub(self.network, host))
    }

    fn stop(&mut self) -> Result<(), CoreError> {
        futures_lite::future::block_on(self.operations.stop_member_hub(self.network))
    }

    fn hosting(&mut self) -> Result<Option<IpPrefix>, CoreError> {
        Ok(self.operations.member_hub_address(self.network))
    }
}

/// What a member choosing its segment must avoid: other hubs' announced segments from
/// verified records, and this host's own routes and addresses.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SegmentInputs {
    pub hubs: BTreeMap<NodeId, IpPrefix>,
    pub foreign: Vec<IpPrefix>,
}

/// Where [`SegmentInputs`] come from: read fresh each time a member starts hosting.
pub type SegmentSource = Box<dyn FnMut() -> Result<SegmentInputs, CoreError> + Send>;

/// A member that can become a hub (T6e2c2). It takes the allocator's choice for its own
/// segment id, avoiding the bootstrap segment, every other hub's segment and its own foreign
/// prefixes, and hosts at that segment's `.1`. It never chooses the bootstrap segment.
pub struct MemberHub {
    network: blueroute_core::NetworkId,
    node: NodeId,
    pool: blueroute_core::Ipv4AddressPool,
    hosting: Box<dyn MemberHosting>,
    segments: SegmentSource,
}

impl MemberHub {
    pub fn new(
        network: blueroute_core::NetworkId,
        node: NodeId,
        pool: blueroute_core::Ipv4AddressPool,
        hosting: Box<dyn MemberHosting>,
        segments: SegmentSource,
    ) -> Self {
        Self {
            network,
            node,
            pool,
            hosting,
            segments,
        }
    }

    fn start(&mut self) -> Result<(), CoreError> {
        let inputs = (self.segments)()?;
        let others = inputs
            .hubs
            .iter()
            .filter(|(hub, _)| **hub != self.node)
            .map(|(_, prefix)| *prefix);
        let segment = blueroute_core::choose_hub_segment(
            self.network,
            crate::topology_exchange::segment_id(self.network, self.node),
            self.pool,
            others,
            inputs.foreign,
        )?;
        self.hosting.start(blueroute_core::hub_address(segment)?)
    }

    /// Whether this node hosts now; an address the plan does not allow fails closed.
    fn observe(&mut self) -> Result<bool, CoreError> {
        match self.hosting.hosting()? {
            None => Ok(false),
            Some(host) => {
                blueroute_core::hub_segment_of(self.network, self.pool, host)?;
                Ok(true)
            }
        }
    }
}

/// [`LocalNapBackend`] over this node's radio (T6d2b). Members are found by the radio address
/// hints in their verified records. An address two members claim names neither, so a member
/// cannot pass off another's link as its own. The NAP allow-list is held here.
pub struct RadioNapBackend<L> {
    links: L,
    directory: RadioDirectory,
    admitted: BTreeSet<NodeId>,
    /// The NAP admission this allow-list is enforced through (T6d3a), once attached.
    scope: Option<blueroute_core::NapPlanScope>,
    /// Whether this node hosts a star as the network's first host, a role it cannot change.
    hosting: bool,
    /// A member's own hosting, which the plan can start and stop (T6e2c2).
    member_hub: Option<MemberHub>,
    /// A member client's moves between hubs (T6d3c3b), and the plan they follow.
    moves: Option<Box<dyn ClientMoves>>,
    plan: Option<NapSelection>,
}

impl<L: RadioLinks> RadioNapBackend<L> {
    pub fn new(links: L, directory: RadioDirectory) -> Self {
        Self {
            links,
            directory,
            admitted: BTreeSet::new(),
            scope: None,
            hosting: false,
            member_hub: None,
            moves: None,
            plan: None,
        }
    }

    /// This member client moves between hubs through `moves` instead of linking the radio
    /// itself (T6d3c3b).
    pub fn with_client_moves(mut self, moves: Box<dyn ClientMoves>) -> Self {
        self.moves = Some(moves);
        self
    }

    /// This member can host a segment of its own when its plan makes it a hub (T6e2c2).
    pub fn with_member_hub(mut self, hub: MemberHub) -> Self {
        self.member_hub = Some(hub);
        self
    }

    /// This node hosts a star (the network's first host): observations say so.
    pub fn hosting(mut self) -> Self {
        self.hosting = true;
        self
    }

    /// Enforce this backend's allow-list through `scope`, the hub NAP's admission (T6d3a). From
    /// the first observation on, the NAP refuses a reservation for any client not on it.
    pub fn with_plan_scope(mut self, scope: blueroute_core::NapPlanScope) -> Self {
        self.scope = Some(scope);
        self
    }

    fn publish(&self) -> Result<(), CoreError> {
        match &self.scope {
            Some(scope) => scope.restrict(self.admitted.clone()),
            None => Ok(()),
        }
    }

    /// The directory with every address claimed more than once removed, both ways.
    fn resolved(&self) -> (BTreeMap<NodeId, [u8; 6]>, BTreeMap<[u8; 6], NodeId>) {
        let directory = (self.directory)();
        let mut claims: BTreeMap<[u8; 6], Vec<NodeId>> = BTreeMap::new();
        for (node, address) in &directory {
            claims.entry(*address).or_default().push(*node);
        }
        let reverse: BTreeMap<[u8; 6], NodeId> = claims
            .into_iter()
            .filter_map(|(address, nodes)| (nodes.len() == 1).then(|| (address, nodes[0])))
            .collect();
        let forward = reverse
            .iter()
            .map(|(address, node)| (*node, *address))
            .collect();
        (forward, reverse)
    }

    fn address_of(&self, node: NodeId) -> Result<[u8; 6], CoreError> {
        self.resolved().0.get(&node).copied().ok_or_else(|| {
            CoreError::new(
                ErrorKind::PanFailure,
                "no verified record gives that member's radio address unambiguously",
            )
        })
    }
}

impl<L: RadioLinks> LocalNapBackend for RadioNapBackend<L> {
    fn observe(&mut self) -> Result<LocalNapObservation, CoreError> {
        let (_, reverse) = self.resolved();
        let ports = self.links.bridge_ports()?;
        let sessions = self.links.sessions()?;
        let mut links = LocalNapPart::default();
        let mut uplinks = BTreeSet::new();
        for session in &sessions {
            let bridged = ports.contains(&session.interface);
            if session.role == BNEP_ROLE_NAP {
                // A client of this network's NAP. One no record names is not a member's link;
                // it is left to the host's own admission checks.
                if bridged && let Some(node) = reverse.get(&session.peer) {
                    links.hosted.insert(*node);
                }
            } else if !bridged {
                // This node's own PANU link: it must lead to a member's hub.
                let node = reverse.get(&session.peer).ok_or_else(|| {
                    CoreError::new(
                        ErrorKind::InvalidState,
                        "this node is attached to a device no verified record names",
                    )
                })?;
                uplinks.insert(*node);
            }
        }
        if uplinks.len() > 1 {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "this node is attached to more than one hub",
            ));
        }
        links.attached_to = uplinks.into_iter().next();
        links.hub = match self.member_hub.as_mut() {
            Some(hub) => self.hosting || hub.observe()?,
            None => self.hosting,
        };
        self.publish()?;
        Ok(LocalNapObservation {
            links,
            admitted: self.admitted.clone(),
        })
    }

    fn admit(&mut self, client: NodeId) -> Result<(), CoreError> {
        self.admitted.insert(client);
        self.publish()
    }

    fn withdraw(&mut self, client: NodeId) -> Result<(), CoreError> {
        self.admitted.remove(&client);
        self.publish()
    }

    fn release(&mut self, client: NodeId) -> Result<(), CoreError> {
        let address = self.address_of(client)?;
        self.links.release_client(address)
    }

    fn attach(&mut self, hub: NodeId) -> Result<(), CoreError> {
        let radios = self.resolved().0;
        if let Some(moves) = self.moves.as_mut() {
            let plan = self
                .plan
                .as_ref()
                .ok_or_else(|| mismatch("no adopted plan to join a hub by"))?;
            return moves.join(hub, plan, &radios);
        }
        let address = self.address_of(hub)?;
        self.links.connect_panu(address)
    }

    fn detach(&mut self, hub: NodeId) -> Result<(), CoreError> {
        if let Some(moves) = self.moves.as_mut() {
            return moves.leave(hub);
        }
        let address = self.address_of(hub)?;
        self.links.disconnect_panu(address)
    }

    fn adopted(&mut self, plan: Option<&NapSelection>) {
        self.plan = plan.cloned();
    }

    fn start_hosting(&mut self) -> Result<(), CoreError> {
        match self.member_hub.as_mut() {
            Some(hub) if !self.hosting => hub.start(),
            _ => Err(hosting_unavailable()),
        }
    }

    fn stop_hosting(&mut self) -> Result<(), CoreError> {
        let Some(hub) = self.member_hub.as_mut().filter(|_| !self.hosting) else {
            return Err(hosting_unavailable());
        };
        hub.hosting.stop()?;
        self.admitted.clear();
        self.publish()
    }
}

/// The rebuild policy a hub acts with (hardware-test defaults, T6d3b): proposal persistence at
/// the agreement minimum, two minutes' dwell between changes, and failure backoff from 30 s up
/// to 10 minutes.
pub const ACTING_POLICY: blueroute_core::TopologyRebuildPolicy =
    blueroute_core::TopologyRebuildPolicy {
        stability: blueroute_core::TopologyStabilityPolicy {
            min_dwell_ms: 120_000,
            min_cost_improvement: 20,
            retry_base_ms: 30_000,
            retry_max_ms: 600_000,
        },
        min_proposal_persistence_ms: blueroute_core::MIN_AGREEMENT_PERSISTENCE_MS,
    };

/// A running host's actuator over its own radio, for the network it was built for.
pub struct HostActuator {
    network: blueroute_core::NetworkId,
    inner: TopologyActuator<RadioNapBackend<blueroute_linux::LinuxRadioLinks>>,
    /// The clients its adopted plan lets this NAP admit (T6d3d), restricted from the first tick.
    scope: blueroute_core::NapPlanScope,
}

/// Whether `client` may hold a control session on this host's NAP for `network` (P9-004
/// T6d3d, design D5). With no actuator (acting off, or not built yet) nothing is restricted,
/// as before acting. An actuator for `network` admits only the clients its adopted plan
/// permits; one built for another network restricts nothing here, and is rebuilt on its next
/// tick. An unreadable scope refuses.
pub fn plan_admits(
    actuator: Option<(blueroute_core::NetworkId, &blueroute_core::NapPlanScope)>,
    network: blueroute_core::NetworkId,
    client: NodeId,
) -> Result<(), &'static str> {
    let Some((_, scope)) = actuator.filter(|(built_for, _)| *built_for == network) else {
        return Ok(());
    };
    match scope.permitted() {
        Ok(None) => Ok(()),
        Ok(Some(clients)) if clients.contains(&client) => Ok(()),
        Ok(Some(_)) => Err("this hub's adopted plan does not assign that client here"),
        Err(_) => Err("this hub's plan admission is unreadable"),
    }
}

impl HostActuator {
    /// The network it was built for and the admission scope its plan maintains (T6d3d).
    pub fn plan_scope(&self) -> (blueroute_core::NetworkId, &blueroute_core::NapPlanScope) {
        (self.network, &self.scope)
    }
}

fn adapter_name(adapter: &blueroute_linux::AdapterHandle) -> &str {
    adapter.as_str().rsplit('/').next().unwrap_or_default()
}

/// One actuator tick on a running host (T6d3b), called by the control worker after a record
/// refresh. Builds the actuator for this network's radio on first use or after the network
/// changed; a failure to build or tick is logged and retried on the next refresh.
pub fn tick_host_actuator(
    slot: &mut Option<HostActuator>,
    radio: crate::HostingRadio,
    exchange: std::sync::Arc<crate::topology_exchange::TopologyExchange>,
    node: NodeId,
    now_ms: u64,
) {
    let network = radio.network;
    tick_host_actuator_with(slot, network, exchange, node, now_ms, move || {
        blueroute_linux::LinuxRadioLinks::new(
            radio.bluez.clone(),
            adapter_name(&radio.adapter),
            radio.bridge.clone(),
        )
    });
}

/// [`tick_host_actuator`] with the radio links built by `links`, called only when the actuator
/// must be (re)built. Tests pass links over a stand-in kernel (T6d3e).
pub(crate) fn tick_host_actuator_with(
    slot: &mut Option<HostActuator>,
    network: blueroute_core::NetworkId,
    exchange: std::sync::Arc<crate::topology_exchange::TopologyExchange>,
    node: NodeId,
    now_ms: u64,
    links: impl FnOnce() -> Result<blueroute_linux::LinuxRadioLinks, CoreError>,
) {
    let report = |event: &str, error: &CoreError| {
        eprintln!(
            "{}",
            serde_json::json!({
                "component": "topology_actuator",
                "event": event,
                "outcome": "failed",
                "failure_class": format!("{:?}", error.kind()),
            })
        );
    };
    if slot.as_ref().is_none_or(|host| host.network != network) {
        let built = links().and_then(|links| {
            let directory_source = exchange.clone();
            let directory: RadioDirectory =
                Box::new(move || directory_source.radio_directory(crate::unix_time_ms()));
            // The network's first host: its role is durable, never handed to the plan.
            let operator =
                LocalNapOperator::new(node, ACTING_POLICY, now_ms)?.with_fixed_hosting_role();
            // T6d3d: the control worker admits sessions through this scope.
            let scope = blueroute_core::NapPlanScope::default();
            Ok((
                TopologyActuator::new(
                    operator,
                    RadioNapBackend::new(links, directory)
                        .hosting()
                        .with_plan_scope(scope.clone()),
                ),
                scope,
            ))
        });
        match built {
            Ok((inner, scope)) => {
                *slot = Some(HostActuator {
                    network,
                    inner,
                    scope,
                });
            }
            Err(error) => {
                *slot = None;
                report("build", &error);
                return;
            }
        }
    }
    let Some(host) = slot.as_mut() else {
        return;
    };
    let Some(view) = exchange.planning_view(now_ms) else {
        return;
    };
    let moved_up = |client: NodeId| view.uplinks.get(&client).is_some_and(|hub| *hub != node);
    if let Err(error) = host.inner.tick(
        &view.inputs,
        &view.proposed,
        &view.active,
        &moved_up,
        now_ms,
    ) {
        report("tick", &error);
    }
}

/// What a joined member needs to act on its plan (T6e2c3c): set only in an `experimental-join`
/// build with both switches on. The network operations, reconnector and trust arrive after
/// startup builds them; until all three are set the member does not act.
pub struct MemberActing {
    pub operations: std::sync::OnceLock<std::sync::Arc<dyn crate::NetworkOperations>>,
    pub exchange: std::sync::Arc<crate::topology_exchange::TopologyExchange>,
    pub pool: blueroute_core::Ipv4AddressPool,
    /// This node.
    pub node: NodeId,
    /// The client link's owner, which carries out every move between hubs (T6d3c3b).
    pub reconnector: std::sync::OnceLock<std::sync::Arc<crate::ClientReconnector>>,
    /// The keys this node expects of members: a direct pin or a vouch.
    pub trust: std::sync::OnceLock<std::sync::Arc<crate::DurablePeerTrustOperations>>,
    /// The peer board the control worker admits sessions through (T6d3d).
    pub peers: crate::AuthenticatedControlPeers,
}

/// How long one move between hubs may take before its step fails (T6d3c3b2).
pub const MOVE_LIMIT: std::time::Duration = std::time::Duration::from_secs(60);

/// Run a joined member's actuator on its own thread (T6d3c3b2): a move ends the control
/// session, so the actuator cannot tick inside it. Every [`MEMBER_TICK_INTERVAL`] it acts for
/// the network this node is a joined client of, and for nothing while it is not one.
pub fn spawn_member_acting(
    acting: std::sync::Arc<MemberActing>,
) -> Result<std::thread::JoinHandle<()>, CoreError> {
    std::thread::Builder::new()
        .name("blueroute-member-actuator".to_owned())
        .spawn(move || {
            let mut slot = None;
            loop {
                std::thread::sleep(MEMBER_TICK_INTERVAL);
                let network = acting
                    .reconnector
                    .get()
                    .and_then(|reconnector| reconnector.joined_network());
                match network {
                    Some(network) => tick_member_actuator(
                        &mut slot,
                        &acting,
                        network,
                        acting.node,
                        crate::unix_time_ms(),
                    ),
                    None => slot = None,
                }
                publish_member_scope(&acting.peers, &slot);
            }
        })
        .map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::Internal,
                "failed to start the member actuator",
                error.to_string(),
            )
        })
}

/// A member's actuator, for the network it was built for.
pub struct MemberActuator {
    network: blueroute_core::NetworkId,
    inner: TopologyActuator<RadioNapBackend<blueroute_linux::LinuxRadioLinks>>,
    /// The clients its plan lets this member hub's NAP admit, restricted from the first tick.
    scope: blueroute_core::NapPlanScope,
}

/// Publish the member actuator's allow-list on the peer board, or clear it with no actuator
/// (P9-004 T6d3d for member hubs). The control worker admits a member hub's sessions through
/// it, as it admits the first host's through the host actuator's.
pub fn publish_member_scope(
    peers: &crate::AuthenticatedControlPeers,
    slot: &Option<MemberActuator>,
) {
    peers.publish_member_plan_scope(
        slot.as_ref()
            .map(|member| (member.network, member.scope.clone())),
    );
}

/// How often a member's actuator ticks: often enough for the operator's timers, rarely enough
/// that observing the radio costs little.
pub const MEMBER_TICK_INTERVAL: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether a member hosting at `own` must stop and choose again (T6e2c3c): another hub's
/// verified record holds an overlapping segment and wins by `hub_must_yield`. Every node
/// reaches the same answer from the same records. An unreadable prefix yields (fail closed).
pub fn member_must_yield(
    network: blueroute_core::NetworkId,
    pool: blueroute_core::Ipv4AddressPool,
    node: NodeId,
    own: Option<IpPrefix>,
    hubs: &BTreeMap<NodeId, IpPrefix>,
) -> bool {
    own.is_some_and(|own| {
        blueroute_core::hub_must_yield(network, pool, node, own, hubs).unwrap_or(true)
    })
}

/// Stop this member's hosting when another hub's segment outranks it; `true` when it yielded.
/// The caller then drops its actuator, so the next one replans from what it observes.
pub fn yield_if_outranked(
    operations: &dyn crate::NetworkOperations,
    network: blueroute_core::NetworkId,
    pool: blueroute_core::Ipv4AddressPool,
    node: NodeId,
    hubs: &BTreeMap<NodeId, IpPrefix>,
) -> Result<bool, CoreError> {
    let own = operations.member_hub_address(network);
    if !member_must_yield(network, pool, node, own, hubs) {
        return Ok(false);
    }
    futures_lite::future::block_on(operations.stop_member_hub(network))?;
    Ok(true)
}

/// One tick of a joined member's actuator (T6e2c3c). A member hub that must yield stops
/// hosting first and replans from scratch; the next start chooses past the winning segment.
/// Errors are reported and never end the member's control session.
pub fn tick_member_actuator(
    slot: &mut Option<MemberActuator>,
    acting: &MemberActing,
    network: blueroute_core::NetworkId,
    node: NodeId,
    now_ms: u64,
) {
    let report = |event: &str, error: &CoreError| {
        eprintln!(
            "{}",
            serde_json::json!({
                "component": "member_actuator",
                "event": event,
                "outcome": "failed",
                "failure_class": format!("{:?}", error.kind()),
            })
        );
    };
    let (Some(operations), Some(reconnector), Some(trust)) = (
        acting.operations.get(),
        acting.reconnector.get(),
        acting.trust.get(),
    ) else {
        return;
    };
    let hubs = acting.exchange.hub_segments(now_ms);
    match yield_if_outranked(operations.as_ref(), network, acting.pool, node, &hubs) {
        Ok(false) => {}
        Ok(true) => {
            *slot = None;
            return;
        }
        Err(error) => {
            *slot = None;
            report("yield", &error);
            return;
        }
    }
    if slot.as_ref().is_none_or(|member| member.network != network) {
        let built = futures_lite::future::block_on(operations.member_radio(network))
            .and_then(|radio| {
                radio.ok_or_else(|| {
                    CoreError::new(ErrorKind::CapabilityUnavailable, "this node has no radio")
                })
            })
            .and_then(|radio| {
                let links = blueroute_linux::LinuxRadioLinks::new(
                    radio.bluez.clone(),
                    adapter_name(&radio.adapter),
                    radio.bridge.clone(),
                )?;
                let directory_source = acting.exchange.clone();
                let directory: RadioDirectory =
                    Box::new(move || directory_source.radio_directory(crate::unix_time_ms()));
                let segments_source = acting.exchange.clone();
                // Foreign prefixes are left to the host setup, which refuses a segment that
                // collides with an active route (and so fails the step closed).
                let segments: SegmentSource = Box::new(move || {
                    Ok(SegmentInputs {
                        hubs: segments_source.hub_segments(crate::unix_time_ms()),
                        foreign: Vec::new(),
                    })
                });
                let hub = MemberHub::new(
                    network,
                    node,
                    acting.pool,
                    Box::new(OperationsMemberHosting::new(operations.clone(), network)),
                    segments,
                );
                let operator = LocalNapOperator::new(node, ACTING_POLICY, now_ms)?;
                // T6d3c3b: every move between hubs goes through the client link's owner.
                let segments_source = acting.exchange.clone();
                let trust = trust.clone();
                let moves = crate::ReconnectorMoves::new(
                    reconnector.clone(),
                    crate::MoveInputs {
                        network,
                        pool: acting.pool,
                        hub_segments: Box::new(move || {
                            segments_source.hub_segments(crate::unix_time_ms())
                        }),
                        pin_for: Box::new(move |member| trust.control_pin_for(network, member)),
                        limit: MOVE_LIMIT,
                    },
                );
                // T6d3d: the control worker admits this member hub's sessions through it.
                let scope = blueroute_core::NapPlanScope::default();
                Ok((
                    TopologyActuator::new(
                        operator,
                        RadioNapBackend::new(links, directory)
                            .with_member_hub(hub)
                            .with_client_moves(Box::new(moves))
                            .with_plan_scope(scope.clone()),
                    ),
                    scope,
                ))
            });
        match built {
            Ok((inner, scope)) => {
                *slot = Some(MemberActuator {
                    network,
                    inner,
                    scope,
                })
            }
            Err(error) => {
                *slot = None;
                report("build", &error);
                return;
            }
        }
    }
    let Some(member) = slot.as_mut() else {
        return;
    };
    let Some(view) = acting.exchange.planning_view(now_ms) else {
        return;
    };
    let moved_up = |client: NodeId| view.uplinks.get(&client).is_some_and(|hub| *hub != node);
    if let Err(error) = member.inner.tick(
        &view.inputs,
        &view.proposed,
        &view.active,
        &moved_up,
        now_ms,
    ) {
        report("tick", &error);
    }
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

    /// D5 when acting: the NAP admits exactly what the adopted plan allows that is linked or
    /// assigned, adjusted before any step runs; then the steps.
    fn narrow_and_execute(
        &mut self,
        steps: &[LocalNapStep],
        mut observed: LocalNapObservation,
    ) -> Result<LocalNapObservation, CoreError> {
        self.backend.adopted(self.operator.adopted());
        let allowed = self.operator.admissible_clients(&observed.links)?;
        // Clients already linked and still permitted keep their place (a reconnecting control
        // session must be able to reserve again); everyone else permitted waits for an Admit.
        let keep: Vec<NodeId> = observed
            .links
            .hosted
            .intersection(&allowed)
            .filter(|client| !observed.admitted.contains(client))
            .copied()
            .collect();
        let excess: Vec<NodeId> = observed.admitted.difference(&allowed).copied().collect();
        if !keep.is_empty() || !excess.is_empty() {
            let mut expected = observed.clone();
            for client in &keep {
                self.backend.admit(*client)?;
                expected.admitted.insert(*client);
            }
            for client in &excess {
                self.backend.withdraw(*client)?;
                expected.admitted.remove(client);
            }
            observed = self.backend.observe()?;
            if observed != expected {
                return Err(mismatch("the NAP allow-list did not change as requested"));
            }
        }
        execute_local_steps(steps, observed, &mut self.backend)
    }
}

#[cfg(test)]
mod host_bus_tests;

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
        fn start_hosting(&mut self) -> Result<(), CoreError> {
            self.check("start_hosting")?;
            self.act("start_hosting", |state| state.links.hub = true);
            Ok(())
        }
        fn stop_hosting(&mut self) -> Result<(), CoreError> {
            self.check("stop_hosting")?;
            self.act("stop_hosting", |state| {
                state.links.hub = false;
                state.admitted.clear();
            });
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
                hub: false,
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
                hub: true,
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

    /// T6e2b: member 2, a client of hub 1, that the plan makes a hub starts hosting, admits its
    /// client and leaves hub 1, each checked by observation. When a later plan demotes it, it
    /// releases its client once it has moved and only then stops hosting. Stopping while a
    /// client is still linked is refused.
    #[test]
    fn a_member_is_promoted_and_demoted_through_the_backend() {
        let (inputs, active) = (inputs(), plan(&[(1, &[2, 3, 4])]));
        let promoted = plan(&[(1, &[4]), (2, &[3])]);
        let mut actuator = actuator(2, on_hub(1));
        for now in [20_000, 65_000] {
            actuator
                .tick(&inputs, &promoted, &active, &|_| false, now)
                .unwrap();
        }
        assert_eq!(
            actuator.backend.calls,
            vec!["start_hosting", "admit", "detach"]
        );
        assert!(actuator.backend.state.links.hub);
        // Client 3 connects; later the plan moves it back to hub 1 and demotes node 2.
        actuator.backend.state.links.hosted.insert(node(3));
        // Client 3's link to node 2 has degraded badly, so hub 1 is now the better plan.
        let mut later = inputs.clone();
        for (from, to) in [(2, 3), (3, 2)] {
            later
                .candidates
                .get_mut(&node(from))
                .unwrap()
                .neighbors
                .get_mut(&node(to))
                .unwrap()
                .path_cost = 2_000;
        }
        // Node 2 can reach hub 1 well.
        for (from, to) in [(1, 2), (2, 1)] {
            later
                .candidates
                .get_mut(&node(from))
                .unwrap()
                .neighbors
                .insert(
                    node(to),
                    CandidateLink {
                        path_cost: 50,
                        quality: Some(LinkQuality::new(200)),
                        stable: true,
                    },
                );
        }
        let demoted = plan(&[(1, &[2, 3, 4])]);
        actuator.backend.calls.clear();
        for now in [200_000, 260_000, 330_000] {
            actuator
                .tick(&later, &demoted, &promoted, &|_| true, now)
                .unwrap();
        }
        assert_eq!(
            actuator.backend.calls,
            vec!["attach", "release", "withdraw", "stop_hosting"],
            "{:?}",
            actuator.backend.state
        );
        assert!(!actuator.backend.state.links.hub);
        let mut backend = StandIn {
            state: hosting(&[3]),
            ..StandIn::default()
        };
        let start = backend.state.clone();
        assert!(execute_local_steps(&[LocalNapStep::StopHosting], start, &mut backend).is_err());
        assert!(backend.calls.is_empty());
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

    /// A stand-in radio at the kernel/BlueZ level: sessions change as connects and releases
    /// would change them.
    #[derive(Default)]
    struct StandInLinks {
        sessions: std::sync::Mutex<Vec<blueroute_linux::BnepSession>>,
        calls: std::sync::Mutex<Vec<String>>,
    }

    fn session(interface: &str, peer: u8, role: u16) -> blueroute_linux::BnepSession {
        blueroute_linux::BnepSession {
            interface: interface.to_owned(),
            peer: [0x02, 0, 0, 0, 0, peer],
            role,
        }
    }

    const PANU: u16 = 0x1115;

    impl RadioLinks for StandInLinks {
        fn sessions(&self) -> Result<Vec<blueroute_linux::BnepSession>, CoreError> {
            Ok(self.sessions.lock().unwrap().clone())
        }
        fn bridge_ports(&self) -> Result<Vec<String>, CoreError> {
            Ok(vec!["bnep0".to_owned(), "bnep1".to_owned()])
        }
        fn connect_panu(&self, hub: [u8; 6]) -> Result<(), CoreError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("connect {}", hub[5]));
            self.sessions
                .lock()
                .unwrap()
                .push(session("bnep9", hub[5], PANU));
            Ok(())
        }
        fn disconnect_panu(&self, hub: [u8; 6]) -> Result<(), CoreError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("disconnect {}", hub[5]));
            self.sessions
                .lock()
                .unwrap()
                .retain(|s| !(s.peer == hub && s.role == PANU));
            Ok(())
        }
        fn release_client(&self, client: [u8; 6]) -> Result<(), CoreError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("release {}", client[5]));
            self.sessions.lock().unwrap().retain(|s| s.peer != client);
            Ok(())
        }
    }

    /// Every node in 1..=4 at address 02:00:00:00:00:0N, plus whatever `extra` claims.
    fn directory(extra: &[(u8, u8)]) -> RadioDirectory {
        let mut map: BTreeMap<NodeId, [u8; 6]> = (1..=4)
            .map(|value| (node(value), [0x02, 0, 0, 0, 0, value]))
            .collect();
        for (value, address) in extra {
            map.insert(node(*value), [0x02, 0, 0, 0, 0, *address]);
        }
        Box::new(move || map.clone())
    }

    type MoveLog = std::sync::Arc<std::sync::Mutex<Vec<String>>>;

    struct RecordedMoves(MoveLog);

    impl ClientMoves for RecordedMoves {
        fn leave(&mut self, hub: NodeId) -> Result<(), CoreError> {
            self.0.lock().unwrap().push(format!("leave {hub:?}"));
            Ok(())
        }
        fn join(
            &mut self,
            hub: NodeId,
            plan: &NapSelection,
            radios: &BTreeMap<NodeId, [u8; 6]>,
        ) -> Result<(), CoreError> {
            let named: Vec<u8> = radios.values().map(|address| address[5]).collect();
            self.0.lock().unwrap().push(format!(
                "join {hub:?} stars={} radios={named:?}",
                plan.stars.len()
            ));
            Ok(())
        }
    }

    /// T6d3c3b: with client moves, attach and detach go through them, never the radio; a join
    /// needs an adopted plan and sees only unambiguous radio hints.
    #[test]
    fn a_member_client_moves_through_its_moves_not_the_radio() {
        let log = MoveLog::default();
        // Node 9 claims node 4's address: neither is passed on.
        let mut backend = RadioNapBackend::new(StandInLinks::default(), directory(&[(9, 4)]))
            .with_client_moves(Box::new(RecordedMoves(log.clone())));
        assert!(backend.attach(node(2)).is_err());
        let plan = NapSelection {
            stars: vec![blueroute_core::NapAssignment {
                hub: node(2),
                clients: vec![node(3)],
            }],
            unserved: BTreeSet::new(),
        };
        backend.adopted(Some(&plan));
        backend.attach(node(2)).unwrap();
        backend.detach(node(2)).unwrap();
        backend.adopted(None);
        assert!(backend.attach(node(2)).is_err());
        assert_eq!(
            *log.lock().unwrap(),
            vec![
                format!("join {:?} stars=1 radios=[1, 2, 3]", node(2)),
                format!("leave {:?}", node(2)),
            ]
        );
        assert!(backend.links.calls.lock().unwrap().is_empty());
    }

    /// Links are told apart by role and bridge, and named by the verified hints; an unnamed NAP
    /// client is not counted, and an address claimed twice names nobody.
    #[test]
    fn the_radio_backend_names_links_only_through_unambiguous_hints() {
        let links = StandInLinks::default();
        *links.sessions.lock().unwrap() = vec![
            session("bnep0", 3, BNEP_ROLE_NAP),
            session("bnep1", 7, BNEP_ROLE_NAP),
            session("bnep5", 4, BNEP_ROLE_NAP),
            session("bnep9", 1, PANU),
        ];
        let mut backend = RadioNapBackend::new(links, directory(&[]));
        let observed = backend.observe().unwrap();
        assert_eq!(observed.links.hosted, BTreeSet::from([node(3)]));
        assert_eq!(observed.links.attached_to, Some(node(1)));
        // Node 9 claims node 3's address: neither is named any more.
        let links = StandInLinks::default();
        *links.sessions.lock().unwrap() = vec![session("bnep0", 3, BNEP_ROLE_NAP)];
        let mut backend = RadioNapBackend::new(links, directory(&[(9, 3)]));
        assert!(backend.observe().unwrap().links.hosted.is_empty());
        assert!(backend.release(node(3)).is_err());
        assert!(backend.links.calls.lock().unwrap().is_empty());
        // Attached to a device no record names, or to two hubs: refused.
        for uplinks in [
            vec![session("bnep9", 8, PANU)],
            vec![session("bnep8", 1, PANU), session("bnep9", 2, PANU)],
        ] {
            let links = StandInLinks::default();
            *links.sessions.lock().unwrap() = uplinks;
            assert!(
                RadioNapBackend::new(links, directory(&[]))
                    .observe()
                    .is_err()
            );
        }
    }

    /// End to end over the stand-in radio: client 3 leaves hub 1 and joins hub 2 at the
    /// addresses their records give, and hub 1 releases it at its address once it has moved.
    /// A stand-in for a member's hosting: records each request and what it hosts with.
    #[derive(Clone, Default)]
    struct StandInHosting {
        host: std::sync::Arc<std::sync::Mutex<Option<IpPrefix>>>,
        calls: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl MemberHosting for StandInHosting {
        fn start(&mut self, host: IpPrefix) -> Result<(), CoreError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("start {:?}", host.address));
            *self.host.lock().unwrap() = Some(host);
            Ok(())
        }
        fn stop(&mut self) -> Result<(), CoreError> {
            self.calls.lock().unwrap().push("stop".into());
            *self.host.lock().unwrap() = None;
            Ok(())
        }
        fn hosting(&mut self) -> Result<Option<IpPrefix>, CoreError> {
            Ok(*self.host.lock().unwrap())
        }
    }

    fn prefix(octets: [u8; 4], len: u8) -> IpPrefix {
        IpPrefix::new(std::net::IpAddr::V4(octets.into()), len).unwrap()
    }

    /// T6e2c2: a member starts hosting at the `.1` of the segment the allocator gives its own
    /// segment id, past the bootstrap segment, every other hub's announced segment and its own
    /// foreign prefixes. Its observation then shows it as a hub; stopping clears its NAP
    /// allow-list. Its own earlier announcement is not something it must avoid.
    #[test]
    fn a_member_hosts_its_own_segment_past_every_other_hub() {
        let network = blueroute_core::NetworkId::from_bytes([0x5a; 16]);
        let pool = blueroute_core::Ipv4AddressPool::default();
        let bootstrap = blueroute_core::Ipv4StarAddressPlan::for_network(network, pool)
            .unwrap()
            .segment;
        let mine = crate::topology_exchange::segment_id(network, node(2));
        // The segment it would take with nothing else held: make another hub hold it.
        let first_choice = blueroute_core::choose_hub_segment(network, mine, pool, [], []).unwrap();
        let foreign = prefix([10, 201, 200, 0], 24);
        let expected = blueroute_core::choose_hub_segment(
            network,
            mine,
            pool,
            [bootstrap, first_choice],
            [foreign],
        )
        .unwrap();
        for held in [bootstrap, first_choice, foreign] {
            assert!(
                blueroute_core::ensure_ipv4_segment_available(expected, [held]).is_ok(),
                "{expected:?} overlaps {held:?}"
            );
        }
        // Its own earlier announcement of that very segment must not push it elsewhere.
        let inputs = SegmentInputs {
            hubs: [
                (node(1), bootstrap),
                (node(9), first_choice),
                (node(2), expected),
            ]
            .into(),
            foreign: vec![foreign],
        };
        let hosting = StandInHosting::default();
        let source = inputs.clone();
        let hub = MemberHub::new(
            network,
            node(2),
            pool,
            Box::new(hosting.clone()),
            Box::new(move || Ok(source.clone())),
        );
        let mut backend =
            RadioNapBackend::new(StandInLinks::default(), directory(&[])).with_member_hub(hub);
        assert!(!backend.observe().unwrap().links.hub);
        backend.start_hosting().unwrap();
        let host = blueroute_core::hub_address(expected).unwrap();
        assert_eq!(
            *hosting.calls.lock().unwrap(),
            vec![format!("start {:?}", host.address)]
        );
        assert!(backend.observe().unwrap().links.hub);
        backend.admit(node(3)).unwrap();
        backend.stop_hosting().unwrap();
        let after = backend.observe().unwrap();
        assert!(!after.links.hub);
        assert!(after.admitted.is_empty());
    }

    /// The network's first host never starts or stops a member's hosting, a backend without a
    /// member hub refuses both, and a hosting address the plan does not allow fails closed.
    #[test]
    fn hosting_changes_are_refused_where_they_do_not_belong() {
        let network = blueroute_core::NetworkId::from_bytes([0x5a; 16]);
        let pool = blueroute_core::Ipv4AddressPool::default();
        let hub = |hosting: StandInHosting| {
            MemberHub::new(
                network,
                node(2),
                pool,
                Box::new(hosting),
                Box::new(|| Ok(SegmentInputs::default())),
            )
        };
        let mut first = RadioNapBackend::new(StandInLinks::default(), directory(&[]))
            .hosting()
            .with_member_hub(hub(StandInHosting::default()));
        assert!(first.start_hosting().is_err());
        assert!(first.stop_hosting().is_err());
        let mut plain = RadioNapBackend::new(StandInLinks::default(), directory(&[]));
        assert!(plain.start_hosting().is_err());
        assert!(plain.stop_hosting().is_err());
        let wrong = StandInHosting::default();
        *wrong.host.lock().unwrap() = Some(prefix([10, 201, 91, 7], 24));
        let mut lying = RadioNapBackend::new(StandInLinks::default(), directory(&[]))
            .with_member_hub(hub(wrong));
        assert!(lying.observe().is_err());
    }

    #[test]
    fn the_actuator_moves_a_client_over_the_radio_backend() {
        let (inputs, active, better) = (
            inputs(),
            plan(&[(1, &[3, 4])]),
            plan(&[(1, &[4]), (2, &[3])]),
        );
        let client_links = StandInLinks::default();
        *client_links.sessions.lock().unwrap() = vec![session("bnep9", 1, PANU)];
        let mut client = TopologyActuator::new(
            LocalNapOperator::new(node(3), policy(), 0).unwrap(),
            RadioNapBackend::new(client_links, directory(&[])),
        );
        client
            .tick(&inputs, &better, &active, &|_| false, 20_000)
            .unwrap();
        client
            .tick(&inputs, &better, &active, &|_| false, 65_000)
            .unwrap();
        assert_eq!(
            *client.backend.links.calls.lock().unwrap(),
            vec!["disconnect 1", "connect 2"]
        );

        let hub_links = StandInLinks::default();
        *hub_links.sessions.lock().unwrap() = vec![
            session("bnep0", 3, BNEP_ROLE_NAP),
            session("bnep1", 4, BNEP_ROLE_NAP),
        ];
        let mut hub = TopologyActuator::new(
            LocalNapOperator::new(node(1), policy(), 0).unwrap(),
            RadioNapBackend::new(hub_links, directory(&[])).hosting(),
        );
        hub.backend.admitted = BTreeSet::from([node(3), node(4)]);
        hub.tick(&inputs, &better, &active, &|_| false, 20_000)
            .unwrap();
        hub.tick(&inputs, &better, &active, &|_| false, 65_000)
            .unwrap();
        assert!(hub.backend.links.calls.lock().unwrap().is_empty());
        hub.tick(&inputs, &better, &active, &|_| true, 66_000)
            .unwrap();
        assert_eq!(*hub.backend.links.calls.lock().unwrap(), vec!["release 3"]);
        assert_eq!(hub.backend.admitted, BTreeSet::from([node(4)]));
    }

    /// T6d3a: with acting on, the hub's real NAP admission follows the actuator. From the first
    /// tick only its linked clients may reserve; once the plan adopts client 3 here, 3 may too,
    /// and a client no plan assigns here never may.
    #[test]
    fn the_hub_nap_admission_follows_the_adopted_plan() {
        let (inputs, active, better) = (
            inputs(),
            plan(&[(1, &[3, 4])]),
            plan(&[(1, &[4]), (2, &[3])]),
        );
        let caps = NodeCapabilities {
            adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
            nap: Some(Sourced::new(true, CapabilitySource::Measured)),
            connection_policy_ceiling: Some(Sourced::new(4, CapabilitySource::Measured)),
            ..NodeCapabilities::default()
        };
        let admission = blueroute_core::NetworkNapAdmission::new(
            blueroute_core::NetworkId::from_bytes([7; 16]),
            caps.clone(),
        )
        .unwrap();
        // Hub 2 already serves client 4 (say, from before), and nobody else.
        let links = StandInLinks::default();
        *links.sessions.lock().unwrap() = vec![session("bnep0", 4, BNEP_ROLE_NAP)];
        let mut hub = TopologyActuator::new(
            LocalNapOperator::new(node(2), policy(), 0).unwrap(),
            RadioNapBackend::new(links, directory(&[]))
                .hosting()
                .with_plan_scope(admission.plan_scope()),
        );
        // Before the actuator's first tick the NAP is unrestricted.
        assert!(admission.reserve(node(9)).is_ok());
        hub.tick(&inputs, &better, &active, &|_| false, 20_000)
            .unwrap();
        assert!(
            admission.reserve(node(4)).is_ok(),
            "a linked client keeps its place"
        );
        assert!(admission.reserve(node(3)).is_err(), "not adopted yet");
        assert!(admission.reserve(node(9)).is_err());
        hub.tick(&inputs, &better, &active, &|_| false, 65_000)
            .unwrap();
        assert!(admission.reserve(node(3)).is_ok());
        assert!(admission.reserve(node(9)).is_err());

        // A hub with no clients and nothing to admit is restricted from its first tick too.
        let empty = blueroute_core::NetworkNapAdmission::new(
            blueroute_core::NetworkId::from_bytes([8; 16]),
            caps,
        )
        .unwrap();
        let mut idle = TopologyActuator::new(
            LocalNapOperator::new(node(2), policy(), 0).unwrap(),
            RadioNapBackend::new(StandInLinks::default(), directory(&[]))
                .hosting()
                .with_plan_scope(empty.plan_scope()),
        );
        idle.tick(&inputs, &better, &active, &|_| false, 20_000)
            .unwrap();
        assert!(empty.reserve(node(9)).is_err());
    }

    #[test]
    fn the_adapter_name_is_the_last_path_element() {
        let adapter = blueroute_linux::AdapterHandle::new("/org/bluez/hci1").unwrap();
        assert_eq!(adapter_name(&adapter), "hci1");
        assert!(LocalNapOperator::new(node(1), ACTING_POLICY, 0).is_ok());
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

    /// A member's view of the network operations for member actuator tests.
    #[derive(Default)]
    struct MemberOps {
        hosted: std::sync::Mutex<Option<IpPrefix>>,
        stops: std::sync::atomic::AtomicUsize,
        radios: std::sync::atomic::AtomicUsize,
    }

    impl crate::NetworkOperations for MemberOps {
        fn create_network(
            &self,
            _: blueroute_core::DisplayName,
        ) -> crate::NetworkOperationFuture<'_, blueroute_core::NetworkId> {
            Box::pin(async { unreachable!("a member actuator never creates networks") })
        }
        fn leave_network(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("a member actuator never leaves") })
        }
        fn list_networks(
            &self,
        ) -> crate::NetworkOperationFuture<'_, Vec<blueroute_protocol::NetworkSummary>> {
            Box::pin(async { unreachable!("a member actuator never lists networks") })
        }
        fn start_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("a member actuator never discovers") })
        }
        fn stop_discovery(&self) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async { unreachable!("a member actuator never discovers") })
        }
        fn stop_member_hub(
            &self,
            _: blueroute_core::NetworkId,
        ) -> crate::NetworkOperationFuture<'_, ()> {
            Box::pin(async move {
                self.stops.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                *self.hosted.lock().unwrap() = None;
                Ok(())
            })
        }
        fn member_hub_address(&self, _: blueroute_core::NetworkId) -> Option<IpPrefix> {
            *self.hosted.lock().unwrap()
        }
        fn member_radio(
            &self,
            _: blueroute_core::NetworkId,
        ) -> crate::NetworkOperationFuture<'_, Option<crate::HostingRadio>> {
            Box::pin(async move {
                self.radios
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(None)
            })
        }
    }

    /// T6e2c3c: a member hub yields to the bootstrap segment and to an overlapping hub with a
    /// smaller NodeId, and only then stops hosting; otherwise it keeps hosting. A member that
    /// hosts nothing never yields.
    #[test]
    fn a_member_hub_stops_only_when_outranked() {
        let network = blueroute_core::NetworkId::from_bytes([0x5a; 16]);
        let pool = blueroute_core::Ipv4AddressPool::default();
        let bootstrap = blueroute_core::Ipv4StarAddressPlan::for_network(network, pool)
            .unwrap()
            .segment;
        let mine = prefix([10, 201, 91, 1], 24);
        let ops = MemberOps::default();
        let me = node(5);
        let stops = || ops.stops.load(std::sync::atomic::Ordering::SeqCst);
        let check = |hubs: &[(u8, IpPrefix)]| {
            let hubs: BTreeMap<NodeId, IpPrefix> = hubs
                .iter()
                .map(|(id, prefix)| (node(*id), *prefix))
                .collect();
            yield_if_outranked(&ops, network, pool, me, &hubs).unwrap()
        };
        // Hosting nothing: nothing to yield.
        assert!(!check(&[(1, bootstrap), (2, prefix([10, 201, 91, 0], 24))]));
        assert_eq!(stops(), 0);
        *ops.hosted.lock().unwrap() = Some(mine);
        // Its own record, the bootstrap hub and a distinct segment do not outrank it.
        assert!(!check(&[
            (5, prefix([10, 201, 91, 0], 24)),
            (1, bootstrap),
            (9, prefix([10, 201, 92, 0], 24)),
        ]));
        // A larger NodeId on the same segment does not either.
        assert!(!check(&[(9, prefix([10, 201, 91, 0], 24))]));
        assert_eq!(stops(), 0);
        // A smaller NodeId on an overlapping segment does: it stops hosting.
        assert!(check(&[(2, prefix([10, 201, 91, 128], 25))]));
        assert_eq!(stops(), 1);
        assert_eq!(*ops.hosted.lock().unwrap(), None);
    }

    /// A client runtime that is never asked to do anything here.
    struct IdleRuntime;

    impl crate::ClientRuntime for IdleRuntime {
        fn local_node(&self) -> NodeId {
            node(5)
        }
        fn observe(
            &self,
            _network: blueroute_core::NetworkId,
            _hint: Option<blueroute_linux::PeerHandle>,
        ) -> blueroute_linux::BackendFuture<'_, crate::ObservedClient> {
            Box::pin(async { Err(CoreError::new(ErrorKind::Internal, "not expected")) })
        }
        fn lease_segment_free(
            &self,
            _network: blueroute_core::NetworkId,
            _segment: Option<IpPrefix>,
        ) -> blueroute_linux::BackendFuture<'_, bool> {
            Box::pin(async { Err(CoreError::new(ErrorKind::Internal, "not expected")) })
        }
        fn reestablish_panu(
            &self,
            _network: blueroute_core::NetworkId,
            _hint: Option<blueroute_linux::PeerHandle>,
            _segment: Option<IpPrefix>,
        ) -> blueroute_linux::BackendFuture<'_, crate::JoinPanLink> {
            Box::pin(async { Err(CoreError::new(ErrorKind::Internal, "not expected")) })
        }
        fn apply_lease(
            &self,
            _network: blueroute_core::NetworkId,
            _link: &crate::JoinPanLink,
            _segment: Option<IpPrefix>,
        ) -> blueroute_linux::BackendFuture<'_, crate::JoinIpLease> {
            Box::pin(async { Err(CoreError::new(ErrorKind::Internal, "not expected")) })
        }
        fn start_supervisor(
            &self,
            _network: blueroute_core::NetworkId,
            _host: crate::ClientHost,
            _link: crate::JoinPanLink,
            _lease: crate::JoinIpLease,
            _segment: Option<IpPrefix>,
        ) -> blueroute_linux::BackendFuture<'_, ()> {
            Box::pin(async { Err(CoreError::new(ErrorKind::Internal, "not expected")) })
        }
    }

    /// Until startup hands over the network operations, the reconnector and the trust, a
    /// member does not act (T6d3c3b2); without a radio its actuator is not built, and it asks
    /// again on the next tick.
    #[test]
    fn a_member_acts_only_with_its_inputs_and_a_radio() {
        let temp = tempfile::tempdir().unwrap();
        let network = blueroute_core::NetworkId::from_bytes([0x5a; 16]);
        let acting = MemberActing {
            operations: std::sync::OnceLock::new(),
            exchange: std::sync::Arc::new(crate::topology_exchange::TopologyExchange::default()),
            pool: blueroute_core::Ipv4AddressPool::default(),
            node: node(5),
            reconnector: std::sync::OnceLock::new(),
            trust: std::sync::OnceLock::new(),
            peers: crate::AuthenticatedControlPeers::default(),
        };
        let mut slot = None;
        let ops = std::sync::Arc::new(MemberOps::default());
        let shared: std::sync::Arc<dyn crate::NetworkOperations> = ops.clone();
        assert!(acting.operations.set(shared).is_ok());
        tick_member_actuator(&mut slot, &acting, network, node(5), 1_000);
        assert_eq!(ops.radios.load(std::sync::atomic::Ordering::SeqCst), 0);

        let memberships = blueroute_linux::NetworkMembershipStore::new(temp.path().join("m"));
        let pins = crate::PeerPinStore::new(temp.path().join("pins"));
        let reconnector = crate::ClientReconnector::new(
            blueroute_linux::NetworkMembershipStore::new(temp.path().join("m")),
            crate::PeerPinStore::new(temp.path().join("pins")),
            std::sync::Arc::new(crate::ClientRecordStore::new(temp.path().join("client"))),
            std::sync::Arc::new(IdleRuntime),
            std::sync::Arc::new(crate::ControlSupervisors::new()),
            blueroute_core::Ipv4AddressPool::default(),
            crate::ReconnectPolicy::default(),
        );
        assert!(acting.reconnector.set(reconnector).is_ok());
        tick_member_actuator(&mut slot, &acting, network, node(5), 2_000);
        assert_eq!(ops.radios.load(std::sync::atomic::Ordering::SeqCst), 0);
        let trust = crate::DurablePeerTrustOperations::with_peer_pin_store(memberships, pins);
        assert!(acting.trust.set(std::sync::Arc::new(trust)).is_ok());

        tick_member_actuator(&mut slot, &acting, network, node(5), 3_000);
        tick_member_actuator(&mut slot, &acting, network, node(5), 4_000);
        assert!(slot.is_none());
        assert_eq!(ops.radios.load(std::sync::atomic::Ordering::SeqCst), 2);
        assert_eq!(ops.stops.load(std::sync::atomic::Ordering::SeqCst), 0);
        // In no network, the reconnector names none to act for.
        let reconnector = acting.reconnector.get().unwrap();
        assert_eq!(reconnector.joined_network(), None);
    }

    /// T6d3d: with no actuator, or one built for another network, nothing is restricted; one
    /// for this network admits only the clients its plan permits, and nothing before the plan
    /// restricts it.
    #[test]
    fn the_hosts_plan_admits_only_the_clients_it_assigns() {
        let network = blueroute_core::NetworkId::from_bytes([0x5a; 16]);
        let other = blueroute_core::NetworkId::from_bytes([0x5b; 16]);
        let scope = blueroute_core::NapPlanScope::default();
        assert_eq!(plan_admits(None, network, node(3)), Ok(()));
        assert_eq!(
            plan_admits(Some((network, &scope)), network, node(3)),
            Ok(())
        );
        scope.restrict(BTreeSet::from([node(2)])).unwrap();
        assert_eq!(
            plan_admits(Some((network, &scope)), network, node(2)),
            Ok(())
        );
        assert!(plan_admits(Some((network, &scope)), network, node(3)).is_err());
        assert_eq!(plan_admits(Some((other, &scope)), network, node(3)), Ok(()));
        scope.restrict(BTreeSet::new()).unwrap();
        assert!(plan_admits(Some((network, &scope)), network, node(2)).is_err());
    }

    /// T6d3d: the scope the host actuator hands its backend is the one admission reads, and
    /// the backend restricts it on its first observation.
    #[test]
    fn the_backend_restricts_the_scope_admission_reads_from_its_first_observation() {
        let network = blueroute_core::NetworkId::from_bytes([0x5a; 16]);
        let scope = blueroute_core::NapPlanScope::default();
        let mut backend = RadioNapBackend::new(StandInLinks::default(), directory(&[]))
            .hosting()
            .with_plan_scope(scope.clone());
        backend.observe().unwrap();
        assert!(plan_admits(Some((network, &scope)), network, node(3)).is_err());
        backend.admit(node(3)).unwrap();
        assert_eq!(
            plan_admits(Some((network, &scope)), network, node(3)),
            Ok(())
        );
    }
}
