#![doc = "Hardware-independent BlueRoute domain logic."]

mod addressing;
mod capability;
mod config;
mod error;
mod forwarding_policy;
mod health;
mod hub_addressing;
mod id;
mod membership;
mod nap_admission;
mod nap_admission_ledger;
mod nap_admission_scope;
mod neighbor;
mod route;
mod route_executor;
mod route_planner;
mod route_reconciliation;
mod route_recovery;
mod secret;
mod segment_allocator;
mod segment_routes;
mod topology;
mod topology_connect;
mod topology_executor;
mod topology_loss;
mod topology_operator;
mod topology_plan;
mod topology_policy;
mod topology_rebuild;
mod topology_recovery;
mod topology_recovery_flow;
mod topology_reports;
mod topology_stability;

pub use addressing::{Ipv4StarAddressPlan, ensure_ipv4_segment_available, normalized_ipv4_prefix};
pub use capability::{
    CapabilitySource, LinkQuality, NetworkBackend, NodeCapabilities, PowerState, Sourced,
};
pub use config::{
    BackendPreference, ConfigVersion, DaemonConfig, GatewayPolicy, Ipv4AddressPool, TopologyPolicy,
};
pub use error::{CoreError, ErrorKind};
pub use forwarding_policy::desired_ipv4_forwarding;
pub use health::{HealthComponent, HealthLevel, NodeHealth};
pub use hub_addressing::{
    StarAddresses, choose_hub_segment, client_address, colliding_client, hub_address,
    hub_must_yield, hub_segment_of, star_addresses,
};
pub use id::{DisplayName, LinkId, NetworkId, NodeId, SegmentId};
pub use membership::{
    MembershipRegistry, MembershipRole, MembershipState, NetworkMembership, PeerMembership,
};
pub use nap_admission::{NapAdmissionDecision, plan_nap_client_admission};
pub use nap_admission_ledger::{NapAdmissionLedger, NapAdmissionTicket};
pub use nap_admission_scope::{NapPlanScope, NetworkNapAdmission, NetworkNapTicket};
pub use neighbor::{
    CANDIDATE_LIFETIME_MS, CandidateObservation, CandidateSource, MAX_CANDIDATES,
    NeighborObservations,
};
pub use route::{IpPrefix, Route, RouteDestination, RouteOwner};
pub use route_executor::{
    OwnedRouteOperator, RouteChange, RouteExecutionReport, execute_route_reconciliation,
};
pub use route_planner::{DEGRADED_LINK_COST_PENALTY, desired_node_routes};
pub use route_reconciliation::{RouteReconciliationPlan, plan_route_reconciliation};
pub use route_recovery::reconcile_observed_topology_routes;
pub use secret::Secret;
pub use segment_allocator::{MAX_PREFIX_PROBES, MAX_RESERVED_PAN_SEGMENTS, SegmentIpv4Allocator};
pub use segment_routes::{
    SegmentRoute, forwarding_segments, plan_segment_routes, segment_forwarding,
};
pub use topology::{LinkHealth, LinkState, PanLink, PanSegment, Reachability, TopologyGraph};
pub use topology_connect::{
    ConnectedNapPlan, LocalNapDiff, LocalNapPart, LocalNapStep, connect_nap_stars, diff_local_nap,
    local_nap_part,
};
pub use topology_executor::{NapExecutionReport, NapTopologyOperator, execute_nap_plan};
pub use topology_loss::HubLossTracker;
pub use topology_operator::{
    LocalNapOperator, MIN_AGREEMENT_PERSISTENCE_MS, OperatorDecision, OperatorTick, RELEASE_WAIT_MS,
};
pub use topology_plan::{NapLink, NapPlanDiff, NapPlanStep, diff_nap_topology};
pub use topology_policy::{
    CandidateLink, NapAssignment, NapSelection, TopologyCandidate, TopologyPolicyInputs,
    select_nap_hubs,
};
pub use topology_rebuild::{
    TopologyRebuildGate, TopologyRebuildPolicy, UNSERVED_NODE_COST, nap_selection_cost,
};
pub use topology_recovery::{HubLossRecoveryPlan, plan_hub_loss_recovery};
pub use topology_recovery_flow::{
    HubLossRecoveryExecution, HubRecoveryRetryState, execute_confirmed_hub_loss_recovery,
    execute_confirmed_hub_loss_recovery_with_backoff,
};
pub use topology_reports::{
    Admission, KeyDigest, LocalApproval, MAX_STORED_MEMBERS, MAX_STORED_VOUCHES, MAX_VOUCH_CHAIN,
    MemberReport, MemberVouch, ReportOutcome, ReportStore, ReportedTopology, UNREPORTED_LINK_COST,
    VouchStore, build_policy_inputs, build_reported_topology, reported,
};
pub use topology_stability::{
    TopologyChangeDecision, TopologyChangeObservation, TopologyStabilityPolicy,
    decide_topology_change,
};

/// The human-readable project name.
pub const PROJECT_NAME: &str = "BlueRoute";
