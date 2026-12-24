#![doc = "Shared BlueRoute protocol and API types."]

pub mod control;
pub mod control_io;
pub mod control_stream;
pub mod handshake;
pub mod peer_pin;
pub mod platform_check;
pub mod session;
pub mod session_activity;
pub mod session_stream;
pub mod session_writer;
pub mod support_bundle;
pub mod topology_record;

use std::fmt;

use blueroute_core::{
    DisplayName, HealthLevel, LinkHealth, LinkId, LinkState, MembershipState, NetworkId,
    NodeCapabilities, NodeId, Reachability, Route,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// Version of the local daemon API contract.
///
/// Major versions are incompatible. Minor versions are additive: a server can
/// serve a client with the same major version and a minor version no newer than
/// the server's own minor version.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct ApiVersion {
    pub major: u16,
    pub minor: u16,
}

impl ApiVersion {
    pub const CURRENT: Self = Self {
        major: 1,
        minor: 14,
    };

    pub const fn new(major: u16, minor: u16) -> Self {
        Self { major, minor }
    }

    pub const fn compatibility_with_server(self, server: Self) -> ApiCompatibility {
        if self.major != server.major || self.minor > server.minor {
            ApiCompatibility::Incompatible
        } else if self.minor == server.minor {
            ApiCompatibility::Exact
        } else {
            ApiCompatibility::Compatible
        }
    }

    pub const fn is_compatible_with_server(self, server: Self) -> bool {
        !matches!(
            self.compatibility_with_server(server),
            ApiCompatibility::Incompatible
        )
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiCompatibility {
    Exact,
    Compatible,
    Incompatible,
}

/// Well-known system D-Bus service name for the v1 daemon API.
pub const DBUS_SERVICE_NAME: &str = "org.blueroute.Service1";

/// D-Bus error name for a request refused because the network's private IPv4 range overlaps one
/// already in use on this computer (API 1.6). Clients classify failures only by exact error names
/// like this one, never by message text.
pub const ADDRESS_CONFLICT_ERROR: &str = "org.blueroute.Error.AddressConflict";
/// D-Bus error name for a `JoinNetwork` refused because the host could not be authenticated:
/// its control key did not match the one recorded for it, or it did not accept this node (API
/// 1.8, RIG-12). It is not a local permission problem, so clients must not suggest PolicyKit.
pub const PEER_AUTHENTICATION_ERROR: &str = "org.blueroute.Error.PeerAuthenticationFailed";
/// D-Bus error name for a host `LeaveNetwork` that was committed but whose cleanup is not
/// finished (C-02). The network is closing and will not be hosted again; repeating the leave
/// finishes the cleanup. An older client reads it as an operational failure with this message.
pub const LEAVE_CLEANUP_PENDING_ERROR: &str = "org.blueroute.Error.LeaveCleanupPending";
/// A host leave that is committed but not yet fully cleaned up (C-02), shown in diagnostics.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ClosingNetwork {
    pub network: NetworkId,
    /// User-safe summary of the last failed cleanup step, if one failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
}
/// A host leave that neither finished nor committed, or a leave record BlueRoute cannot read
/// (CCR-R1), shown in diagnostics. Nothing was announced or closed. While it is set, health is
/// Degraded and create and join are refused; an interrupted leave is undone by the next check.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct UnresolvedLeave {
    /// The network the leave was for; `None` when the record naming it cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<NetworkId>,
    /// User-safe, single-line reason; never a secret.
    pub reason: String,
}
/// Why PolicyKit refused a change (API 1.10). The daemon sends it as a second string after the
/// message in its standard `org.freedesktop.DBus.Error.AccessDenied` reply, so older clients still
/// classify the refusal by name and read the message; newer ones pick their own wording from it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthorizationRefusal {
    /// The password prompt was closed.
    Dismissed,
    /// A password was needed, but no prompt could be shown to this caller.
    NoPrompt,
    /// This session may not make changes at all (remote desktop and SSH under the shipped
    /// policy).
    NotAllowed,
}

impl AuthorizationRefusal {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dismissed => "dismissed",
            Self::NoPrompt => "no_prompt",
            Self::NotAllowed => "not_allowed",
        }
    }

    /// `None` for an unknown code, so a newer daemon's reason never breaks an older client.
    pub fn parse(code: &str) -> Option<Self> {
        [Self::Dismissed, Self::NoPrompt, Self::NotAllowed]
            .into_iter()
            .find(|refusal| refusal.as_str() == code)
    }
}

/// Well-known root object path for the v1 daemon API.
pub const DBUS_OBJECT_PATH: &str = "/org/blueroute/Service1";
/// Well-known D-Bus interface for the v1 daemon API.
pub const DBUS_INTERFACE_NAME: &str = "org.blueroute.Service1";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NetworkSummary {
    pub id: NetworkId,
    pub name: DisplayName,
    pub member_count: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NodeSummary {
    pub id: NodeId,
    pub name: DisplayName,
    pub reachability: Reachability,
    /// What this computer said about itself in the Hello of its live authenticated control
    /// session (API 1.9). `None` for this computer and when no such session is up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported: Option<ReportedFacts>,
}

/// Another computer's own claims from its Hello, received over a mutually authenticated control
/// session (API 1.9). Authentication proves who sent them, not that they are true: they are shown
/// for information and never used to decide anything.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ReportedFacts {
    pub software_version: String,
    pub capabilities: NodeCapabilities,
}

impl From<&control::HelloFacts> for ReportedFacts {
    fn from(facts: &control::HelloFacts) -> Self {
        Self {
            software_version: facts.software_version.clone(),
            capabilities: facts.capabilities.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DaemonStatus {
    pub api_version: ApiVersion,
    pub local_node: Option<NodeId>,
    pub current_network: Option<NetworkId>,
    pub health: HealthLevel,
    pub capabilities: NodeCapabilities,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticSnapshot {
    pub api_version: ApiVersion,
    pub health: HealthLevel,
    pub current_network: Option<NetworkId>,
    pub visible_nodes: u32,
    pub capabilities: NodeCapabilities,
    /// Public local TLS key fingerprint for independent out-of-band comparison.
    /// This display-only value does not authorize a remote peer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_control_tls_spki_sha256: Option<String>,
    #[serde(default)]
    pub system: Option<SystemDiagnosticMetadata>,
    #[serde(default)]
    pub observed_peers: Option<Vec<NodeSummary>>,
    #[serde(default)]
    pub interfaces: Option<Vec<DiagnosticInterface>>,
    #[serde(default)]
    pub routes: Option<Vec<Route>>,
    #[serde(default)]
    pub topology: Option<DiagnosticTopology>,
    /// Hosting only (API 1.4): peers with a live control session on this host, each one
    /// authenticated by its pinned TLS key, the exporter-bound Hello and current durable approval
    /// (rechecked about once a second, so a `ForgetPeer` or a leave ends a live session and drops
    /// it from this list within about a second). `None` when this daemon runs no host control
    /// worker.
    /// This counts control sessions, not observed PANU links, and is not a radio capacity.
    #[serde(default)]
    pub authenticated_control_peers: Option<Vec<NodeId>>,
    #[serde(default)]
    pub recent_errors: Vec<DiagnosticFailure>,
    /// API 1.11: the latest authenticated control sessions starting (`Active`) and ending
    /// (`Disconnected`), oldest first and at most 16, the same sessions `topology` draws as links.
    /// `None` when this daemon runs no control worker. Kept in memory only: a restarted daemon
    /// starts with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recent_link_transitions: Option<Vec<DiagnosticLinkTransition>>,
    /// API 1.12 (P9-004 T5c): the multi-hub plan this node computes from the verified topology
    /// records it holds. Read-only: it is the proposal, never the adopted plan (only a hardware-test
    /// build with acting on adopts and acts on a plan). `None` when no verified record is held
    /// (or without a control worker).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposed_topology: Option<DiagnosticProposedTopology>,
    /// Set while a committed host leave is still being cleaned up (C-02). Additive and
    /// optional: an older reader ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing_network: Option<ClosingNetwork>,
    /// Set while a host leave is unresolved before its commit, or a leave record cannot be read
    /// (CCR-R1). Additive and optional: an older reader ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresolved_leave: Option<UnresolvedLeave>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SystemDiagnosticMetadata {
    pub daemon_version: String,
    pub platform: String,
    pub kernel_release: Option<String>,
    pub bluez_version: Option<String>,
    pub network_backend_version: Option<String>,
    pub adapters: Vec<DiagnosticAdapter>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticAdapter {
    pub id: String,
    pub powered: bool,
    pub address: Option<String>,
    pub driver: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticInterface {
    pub name: String,
    pub addresses: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticTopology {
    pub nodes: Vec<NodeSummary>,
    pub links: Vec<DiagnosticTopologyLink>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticTopologyLink {
    pub id: String,
    pub left: NodeId,
    pub right: NodeId,
    pub state: LinkState,
    pub health: LinkHealth,
}

/// One authenticated control session with `peer` starting or ending (API 1.11). It says when the
/// link `topology` shows came or went, not why, and nothing about radio quality.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticLinkTransition {
    pub timestamp_unix_ms: u64,
    pub peer: NodeId,
    pub state: LinkState,
}

/// The plan a node computes from verified topology records (API 1.12, P9-004 T5c). Every node
/// computes its own from what it holds; two nodes showing the same `inputs_digest` planned from
/// the same facts. It is a proposal only: no link, route or membership follows from it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticProposedTopology {
    /// SHA-256 (lowercase hex) of the verified records planned from, without their sequences and
    /// lifetimes, in NodeId order: unchanged while the facts are.
    pub inputs_digest: String,
    /// The origins of the verified records held, sorted.
    pub reporting: Vec<NodeId>,
    /// Chosen hubs, in selection order.
    pub hubs: Vec<NodeId>,
    /// Each planned star link, hub-to-hub uplinks included.
    pub links: Vec<DiagnosticPlannedLink>,
    /// The planned hub-to-hub uplinks (`hub` is the parent). Empty until a router is approved.
    pub uplinks: Vec<DiagnosticPlannedLink>,
    /// API 1.13: the reporting members this node holds a router approval for, its own or
    /// carried by a vouch chain. Only these may carry an uplink.
    #[serde(default)]
    pub routers: Vec<NodeId>,
    /// Reporting nodes the plan cannot serve.
    pub unserved: Vec<NodeId>,
    /// Served nodes grouped by connectivity; more than one group means parts of the network the
    /// plan cannot join.
    pub partitions: Vec<Vec<NodeId>>,
    /// Why no plan could be computed from the records, if so; the lists are then empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_error: Option<String>,
    /// API 1.14: this node's own hub, when that hub reports an uplink to another hub but this
    /// node holds no router approval for it. The host's approval reaches a client of a member hub
    /// only through that hub, which never counts, so it must enrol the approving host's key
    /// itself to route beyond the hub (SPEC, router approval). Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncounted_router_hub: Option<NodeId>,
}

impl DiagnosticProposedTopology {
    /// The heading every front end shows above [`Self::summary_lines`].
    pub const HEADING: &'static str =
        "Proposed topology (from verified records; a proposal, not the adopted plan)";

    /// Plain-text lines for the CLI and TUI, each list cut at 16 entries.
    pub fn summary_lines(&self) -> Vec<String> {
        const SHOWN: usize = 16;
        fn list<T>(items: &[T], show: impl Fn(&T) -> String) -> String {
            if items.is_empty() {
                return "none".to_owned();
            }
            let mut text: Vec<String> = items.iter().take(SHOWN).map(show).collect();
            if items.len() > SHOWN {
                text.push(format!("... {} more", items.len() - SHOWN));
            }
            text.join(", ")
        }
        let link = |link: &DiagnosticPlannedLink| format!("{} -> {}", link.client, link.hub);
        let mut lines = vec![
            format!("inputs digest: {}", self.inputs_digest),
            format!(
                "records from {}: {}",
                self.reporting.len(),
                list(&self.reporting, ToString::to_string)
            ),
        ];
        if let Some(error) = &self.plan_error {
            lines.push(format!("no plan: {error}"));
            return lines;
        }
        lines.push(format!("hubs: {}", list(&self.hubs, ToString::to_string)));
        lines.push(format!(
            "links (client -> hub): {}",
            list(&self.links, link)
        ));
        lines.push(format!(
            "routers: {}",
            list(&self.routers, ToString::to_string)
        ));
        lines.push(if self.uplinks.is_empty() {
            "uplinks: none (no router approved)".to_owned()
        } else {
            format!("uplinks (child -> parent): {}", list(&self.uplinks, link))
        });
        lines.push(format!(
            "unserved: {}",
            list(&self.unserved, ToString::to_string)
        ));
        lines.push(format!("partitions: {}", self.partitions.len()));
        for group in self.partitions.iter().take(SHOWN) {
            lines.push(format!("  {}", list(group, ToString::to_string)));
        }
        if let Some(hub) = self.uncounted_router_hub {
            lines.push(format!(
                "note: this node's hub {hub} reports an uplink to another hub, but this node holds \
                 no router approval for it. Enrol the approving host's key here (peer enroll) to \
                 route beyond that hub."
            ));
        }
        lines
    }
}

/// One planned link: `client` attaches to `hub`'s segment.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticPlannedLink {
    pub hub: NodeId,
    pub client: NodeId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct DiagnosticFailure {
    pub timestamp_unix_ms: u64,
    pub operation: String,
    pub failure_class: String,
}

/// Semantic local-daemon operations shared by all front ends.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Command {
    GetStatus,
    GetCapabilities,
    ListNetworks,
    CreateNetwork {
        name: DisplayName,
    },
    JoinNetwork {
        network: NetworkId,
    },
    LeaveNetwork,
    ListNodes,
    GetNode {
        node: NodeId,
    },
    SetDeviceName {
        name: DisplayName,
    },
    StartDiscovery,
    StopDiscovery,
    TrustPeer {
        node: NodeId,
    },
    ForgetPeer {
        node: NodeId,
    },
    GetDiagnostics,
    /// Record the single host the operator confirmed out of band for a future join. This is
    /// not membership and does not enable joining. `fingerprint` is canonical lowercase
    /// SPKI SHA-256 hex, validated by the daemon.
    RecordJoinHost {
        network: NetworkId,
        node: NodeId,
        fingerprint: String,
    },
    /// Forget the recorded join host.
    ClearJoinHost,
    /// API 1.5 (P7-003): on a node in a network, trust `node` and pin its control key, typed by
    /// the operator from that peer's own `peer local-key` (obtained out of band). The peer still
    /// proves possession of the key with mutual TLS at its first connection. `fingerprint` is
    /// canonical lowercase SPKI SHA-256 hex. A different existing pin for the node is refused.
    EnrollPeerKey {
        node: NodeId,
        fingerprint: String,
    },
    /// API 1.13 (P9-004 T6a): approve `node`, a member this node approved and pinned itself, as
    /// a router (a hub that may carry an uplink between stars), or withdraw that approval. It is
    /// carried network-wide as the router flag of this host's vouch for the member. Only
    /// `experimental-join` builds with topology records accept it; others refuse it with
    /// `CapabilityUnavailable`.
    SetRouterApproval {
        node: NodeId,
        approved: bool,
    },
    /// Read-only: what the joined-client reconnector is doing, if this node is a joined client.
    GetClientLink,
    /// Ask a joined client whose reconnection stopped to try again. It never changes
    /// membership and is refused when this node is not a joined client or is already trying.
    RetryClientReconnect,
    /// Reserved for the future gateway phase. Current daemons must reject it.
    SetInternetSharing {
        enabled: bool,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Response {
    Ack,
    Status(DaemonStatus),
    Capabilities(NodeCapabilities),
    Networks(Vec<NetworkSummary>),
    Nodes(Vec<NodeSummary>),
    Node(Option<NodeSummary>),
    Diagnostics(Box<DiagnosticSnapshot>),
    /// `None` when this node is not a joined client.
    ClientLink(Option<ClientLinkState>),
}

/// The `NeedsAttention` reason of a joined client whose host closed the network (P7-006). Front
/// ends recognise it and offer leaving instead of reconnecting; older ones show it as written.
pub const HOST_CLOSED_NETWORK_REASON: &str = "the host closed this network";

/// What reconnecting a restarted joined client is doing (P6-009). `reason` is a user-safe
/// message, never a raw diagnostic.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ClientLinkState {
    /// An attempt is running.
    Connecting { attempt: u32 },
    /// The last attempt failed; the next one starts in `retry_in_seconds`.
    Waiting { attempt: u32, retry_in_seconds: u64 },
    /// The authenticated control session is up.
    Established,
    /// Something needs a person; no further attempts are made until it is fixed.
    NeedsAttention { reason: String },
    /// The attempt budget is spent. Membership is intact; use `RetryClientReconnect`.
    GaveUp { attempts: u32 },
}

/// State-change events published by the daemon to local clients.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Event {
    NetworkDiscovered(NetworkSummary),
    NetworkLost(NetworkId),
    NodeChanged(NodeSummary),
    NodeDisconnected(NodeId),
    CapabilitiesChanged {
        node: NodeId,
        capabilities: NodeCapabilities,
    },
    MembershipChanged {
        network: NetworkId,
        state: MembershipState,
    },
    LinkChanged {
        link: LinkId,
        state: LinkState,
        health: LinkHealth,
    },
    TopologyChanged {
        network: NetworkId,
    },
    RouteChanged(Route),
    HealthChanged(HealthLevel),
    AuthorizationFailed {
        operation: String,
    },
    InternetAvailabilityChanged {
        available: bool,
    },
    /// Reserved for the future gateway phase.
    GatewayAvailabilityChanged {
        node: NodeId,
        available: bool,
    },
}

/// Stable error boundary for malformed local protocol payloads.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProtocolCodecError {
    message: String,
}

impl ProtocolCodecError {
    fn from_json(error: serde_json::Error) -> Self {
        Self {
            message: error.to_string(),
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ProtocolCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ProtocolCodecError {}

fn encode_json<T: Serialize>(value: &T) -> Result<String, ProtocolCodecError> {
    serde_json::to_string(value).map_err(ProtocolCodecError::from_json)
}

fn decode_json<T: DeserializeOwned>(payload: &str) -> Result<T, ProtocolCodecError> {
    serde_json::from_str(payload).map_err(ProtocolCodecError::from_json)
}

/// Encode one command using the stable compact JSON representation.
pub fn encode_command(command: &Command) -> Result<String, ProtocolCodecError> {
    encode_json(command)
}

/// Decode one command, rejecting malformed payloads and invalid domain values.
pub fn decode_command(payload: &str) -> Result<Command, ProtocolCodecError> {
    decode_json(payload)
}

/// Encode one daemon response using the stable compact JSON representation.
pub fn encode_response(response: &Response) -> Result<String, ProtocolCodecError> {
    encode_json(response)
}

/// Decode one daemon response.
pub fn decode_response(payload: &str) -> Result<Response, ProtocolCodecError> {
    decode_json(payload)
}

/// Encode one daemon event using the stable compact JSON representation.
pub fn encode_event(event: &Event) -> Result<String, ProtocolCodecError> {
    encode_json(event)
}

/// Decode one daemon event.
pub fn decode_event(payload: &str) -> Result<Event, ProtocolCodecError> {
    decode_json(payload)
}

/// The D-Bus signal (API 1.7) the daemon emits after any change a client could observe in its
/// snapshots: a committed request, or a worker observation such as health, capabilities,
/// authenticated peers or the joined client's link. Its only argument is a `u64` revision that
/// increases with every emission of one daemon process; it carries no state. Signals are
/// coalesced, so one signal can stand for several changes and an occasional signal may change
/// nothing visible. A receiver rereads whatever it shows. Clients older than 1.7 never match it.
pub const STATE_CHANGED_SIGNAL: &str = "StateChanged";

/// The human-readable project name.
pub const PROJECT_NAME: &str = "BlueRoute";

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use blueroute_core::{
        CapabilitySource, NetworkId, NodeId, RouteDestination, RouteOwner, Sourced,
    };

    use super::*;

    fn capabilities() -> NodeCapabilities {
        NodeCapabilities {
            adapter_usable: Some(Sourced::new(true, CapabilitySource::Discovered)),
            panu: Some(Sourced::new(true, CapabilitySource::Measured)),
            nap: Some(Sourced::new(false, CapabilitySource::Measured)),
            routing: Some(Sourced::new(true, CapabilitySource::Configured)),
            connection_policy_ceiling: Some(Sourced::new(4, CapabilitySource::ConservativeDefault)),
            ..NodeCapabilities::default()
        }
    }

    fn node_summary(value: u8) -> NodeSummary {
        NodeSummary {
            id: NodeId::from_bytes([value; 16]),
            name: DisplayName::new(format!("Node {value}")).unwrap(),
            reachability: Reachability::DirectLink,
            reported: None,
        }
    }

    /// API 1.12: the proposed plan round-trips; an older reader's snapshot without it decodes
    /// as `None`; the summary cuts long lists and states a plan error instead of empty lists.
    #[test]
    fn proposed_topology_summary_round_trip_and_absence() {
        let ids: Vec<NodeId> = (1..=20).map(|n| NodeId::from_bytes([n; 16])).collect();
        let proposed = DiagnosticProposedTopology {
            inputs_digest: "1f".repeat(32),
            reporting: ids.clone(),
            hubs: vec![ids[0]],
            links: ids[1..]
                .iter()
                .map(|client| DiagnosticPlannedLink {
                    hub: ids[0],
                    client: *client,
                })
                .collect(),
            uplinks: Vec::new(),
            routers: Vec::new(),
            unserved: Vec::new(),
            partitions: vec![ids.clone()],
            plan_error: None,
            uncounted_router_hub: None,
        };
        let json = serde_json::to_string(&proposed).unwrap();
        assert!(!json.contains("plan_error"));
        assert!(!json.contains("uncounted_router_hub"));
        assert_eq!(
            serde_json::from_str::<DiagnosticProposedTopology>(&json).unwrap(),
            proposed
        );
        let lines = proposed.summary_lines();
        assert!(lines[1].starts_with("records from 20: "));
        assert!(lines[1].ends_with("... 4 more"));
        assert!(lines.contains(&"uplinks: none (no router approved)".to_owned()));
        assert!(!lines.iter().any(|line| line.starts_with("note:")));
        // API 1.14: a hub this node cannot count as a router is named in a note, and the field
        // round-trips; a snapshot from a 1.13 server, without it, decodes as absent.
        let noted = DiagnosticProposedTopology {
            uncounted_router_hub: Some(ids[1]),
            ..proposed.clone()
        };
        let json = serde_json::to_string(&noted).unwrap();
        assert_eq!(
            serde_json::from_str::<DiagnosticProposedTopology>(&json).unwrap(),
            noted
        );
        let note = noted.summary_lines().pop().unwrap();
        assert!(note.starts_with(&format!("note: this node's hub {} ", ids[1])));
        assert!(note.contains("peer enroll"));
        let failed = DiagnosticProposedTopology {
            plan_error: Some("invalid topology inputs".to_owned()),
            hubs: Vec::new(),
            links: Vec::new(),
            partitions: Vec::new(),
            ..proposed
        };
        let lines = failed.summary_lines();
        assert_eq!(lines.last().unwrap(), "no plan: invalid topology inputs");
        assert!(!lines.iter().any(|line| line.starts_with("hubs")));
    }
    #[test]
    fn exact_api_versions_are_compatible() {
        assert_eq!(
            ApiVersion::CURRENT.compatibility_with_server(ApiVersion::CURRENT),
            ApiCompatibility::Exact
        );
    }

    #[test]
    fn older_minor_client_is_compatible_with_newer_server() {
        let client = ApiVersion::new(1, 2);
        let server = ApiVersion::new(1, 5);
        assert_eq!(
            client.compatibility_with_server(server),
            ApiCompatibility::Compatible
        );
        assert!(client.is_compatible_with_server(server));
    }

    #[test]
    fn newer_minor_client_is_rejected_by_older_server() {
        let client = ApiVersion::new(1, 5);
        let server = ApiVersion::new(1, 2);
        assert_eq!(
            client.compatibility_with_server(server),
            ApiCompatibility::Incompatible
        );
    }

    #[test]
    fn different_major_versions_are_incompatible() {
        assert!(!ApiVersion::new(1, 9).is_compatible_with_server(ApiVersion::new(2, 0)));
    }

    #[test]
    fn display_is_stable() {
        assert_eq!(ApiVersion::new(12, 34).to_string(), "12.34");
    }

    #[test]
    fn ordering_is_lexicographic_by_major_then_minor() {
        assert_eq!(
            ApiVersion::new(1, 9).cmp(&ApiVersion::new(2, 0)),
            Ordering::Less
        );
    }

    #[test]
    fn dbus_names_are_versioned() {
        assert!(DBUS_SERVICE_NAME.ends_with("Service1"));
        assert!(DBUS_OBJECT_PATH.ends_with("Service1"));
        assert!(DBUS_INTERFACE_NAME.ends_with("Service1"));
    }

    #[test]
    fn commands_keep_friendly_names_separate_from_ids() {
        let name = DisplayName::new("Lab network").unwrap();
        let command = Command::CreateNetwork { name: name.clone() };
        assert_eq!(command, Command::CreateNetwork { name });
    }

    #[test]
    fn command_codec_is_deterministic_and_round_trips_every_variant() {
        let commands = vec![
            Command::GetStatus,
            Command::GetCapabilities,
            Command::ListNetworks,
            Command::CreateNetwork {
                name: DisplayName::new("Lab network").unwrap(),
            },
            Command::JoinNetwork {
                network: NetworkId::from_bytes([1; 16]),
            },
            Command::LeaveNetwork,
            Command::ListNodes,
            Command::GetNode {
                node: NodeId::from_bytes([2; 16]),
            },
            Command::SetDeviceName {
                name: DisplayName::new("Blue laptop").unwrap(),
            },
            Command::StartDiscovery,
            Command::StopDiscovery,
            Command::TrustPeer {
                node: NodeId::from_bytes([3; 16]),
            },
            Command::ForgetPeer {
                node: NodeId::from_bytes([4; 16]),
            },
            Command::RecordJoinHost {
                network: NetworkId::from_bytes([5; 16]),
                node: NodeId::from_bytes([6; 16]),
                fingerprint: "07".repeat(32),
            },
            Command::ClearJoinHost,
            Command::EnrollPeerKey {
                node: NodeId::from_bytes([8; 16]),
                fingerprint: "09".repeat(32),
            },
            Command::SetRouterApproval {
                node: NodeId::from_bytes([8; 16]),
                approved: true,
            },
            Command::GetClientLink,
            Command::RetryClientReconnect,
            Command::GetDiagnostics,
            Command::SetInternetSharing { enabled: false },
        ];

        for command in commands {
            let first = encode_command(&command).unwrap();
            let second = encode_command(&command).unwrap();
            assert_eq!(first, second);
            assert_eq!(decode_command(&first).unwrap(), command);
        }

        assert_eq!(
            encode_command(&Command::CreateNetwork {
                name: DisplayName::new("Lab network").unwrap(),
            })
            .unwrap(),
            r#"{"type":"create_network","data":{"name":"Lab network"}}"#
        );
    }

    #[test]
    fn response_codec_is_deterministic_and_round_trips_representative_payloads() {
        let status = DaemonStatus {
            api_version: ApiVersion::CURRENT,
            local_node: Some(NodeId::from_bytes([5; 16])),
            current_network: Some(NetworkId::from_bytes([6; 16])),
            health: HealthLevel::Healthy,
            capabilities: capabilities(),
        };
        let diagnostics = DiagnosticSnapshot {
            api_version: ApiVersion::CURRENT,
            health: HealthLevel::Degraded,
            current_network: None,
            visible_nodes: 2,
            capabilities: capabilities(),
            local_control_tls_spki_sha256: None,
            system: None,
            observed_peers: None,
            interfaces: None,
            routes: None,
            topology: None,
            recent_link_transitions: None,
            proposed_topology: None,
            authenticated_control_peers: None,
            recent_errors: Vec::new(),
            closing_network: None,
            unresolved_leave: None,
        };
        let responses = vec![
            Response::Ack,
            Response::Status(status),
            Response::Capabilities(capabilities()),
            Response::Networks(vec![NetworkSummary {
                id: NetworkId::from_bytes([7; 16]),
                name: DisplayName::new("Lab").unwrap(),
                member_count: 2,
            }]),
            Response::Nodes(vec![node_summary(8)]),
            Response::Node(Some(node_summary(9))),
            Response::Node(None),
            Response::Diagnostics(Box::new(diagnostics)),
            Response::ClientLink(None),
            Response::ClientLink(Some(ClientLinkState::Established)),
            Response::ClientLink(Some(ClientLinkState::Waiting {
                attempt: 2,
                retry_in_seconds: 4,
            })),
            Response::ClientLink(Some(ClientLinkState::NeedsAttention {
                reason: "the host key did not match".into(),
            })),
            Response::ClientLink(Some(ClientLinkState::GaveUp { attempts: 8 })),
        ];

        for response in responses {
            let first = encode_response(&response).unwrap();
            assert_eq!(first, encode_response(&response).unwrap());
            assert_eq!(decode_response(&first).unwrap(), response);
        }
    }

    #[test]
    fn diagnostics_fields_are_additive_for_api_1_0_clients() {
        assert_eq!(
            ApiVersion::new(1, 0).compatibility_with_server(ApiVersion::CURRENT),
            ApiCompatibility::Compatible
        );
        let snapshot = DiagnosticSnapshot {
            api_version: ApiVersion::CURRENT,
            health: HealthLevel::Healthy,
            current_network: None,
            visible_nodes: 1,
            capabilities: capabilities(),
            local_control_tls_spki_sha256: None,
            system: None,
            observed_peers: None,
            interfaces: None,
            routes: None,
            topology: None,
            recent_link_transitions: None,
            proposed_topology: None,
            authenticated_control_peers: None,
            recent_errors: Vec::new(),
            closing_network: None,
            unresolved_leave: None,
        };
        let mut value = serde_json::to_value(&snapshot).unwrap();
        for field in [
            "local_control_tls_spki_sha256",
            "system",
            "observed_peers",
            "interfaces",
            "routes",
            "topology",
            "recent_errors",
        ] {
            value.as_object_mut().unwrap().remove(field);
        }
        let decoded: DiagnosticSnapshot = serde_json::from_value(value).unwrap();
        assert_eq!(decoded, snapshot);
    }

    #[test]
    fn event_codec_is_deterministic_and_round_trips_representative_payloads() {
        let route = Route {
            destination: RouteDestination::Internet,
            next_hop: NodeId::from_bytes([10; 16]),
            cost: 10,
            owner: RouteOwner::BlueRouteNetwork(NetworkId::from_bytes([11; 16])),
        };
        let events = vec![
            Event::NetworkDiscovered(NetworkSummary {
                id: NetworkId::from_bytes([12; 16]),
                name: DisplayName::new("Nearby").unwrap(),
                member_count: 3,
            }),
            Event::NetworkLost(NetworkId::from_bytes([13; 16])),
            Event::NodeChanged(node_summary(14)),
            Event::NodeDisconnected(NodeId::from_bytes([15; 16])),
            Event::CapabilitiesChanged {
                node: NodeId::from_bytes([16; 16]),
                capabilities: capabilities(),
            },
            Event::MembershipChanged {
                network: NetworkId::from_bytes([17; 16]),
                state: MembershipState::Member,
            },
            Event::LinkChanged {
                link: LinkId::from_bytes([18; 16]),
                state: LinkState::Active,
                health: LinkHealth::Healthy,
            },
            Event::TopologyChanged {
                network: NetworkId::from_bytes([19; 16]),
            },
            Event::RouteChanged(route),
            Event::HealthChanged(HealthLevel::Reconnecting),
            Event::AuthorizationFailed {
                operation: "create_network".into(),
            },
            Event::InternetAvailabilityChanged { available: false },
            Event::GatewayAvailabilityChanged {
                node: NodeId::from_bytes([20; 16]),
                available: false,
            },
        ];

        for event in events {
            let first = encode_event(&event).unwrap();
            assert_eq!(first, encode_event(&event).unwrap());
            assert_eq!(decode_event(&first).unwrap(), event);
        }
    }

    #[test]
    fn malformed_payloads_and_invalid_domain_values_fail_closed() {
        assert!(decode_command("not-json").is_err());
        assert!(decode_command(r#"{"type":"unknown"}"#).is_err());
        assert!(decode_command(r#"{"type":"create_network","data":{"name":"   "}}"#).is_err());
        assert!(decode_event(r#"{"type":"network_lost","data":"not-an-id"}"#).is_err());
    }

    #[test]
    fn capability_events_are_structurally_deterministic() {
        let capabilities = NodeCapabilities {
            panu: Some(Sourced::new(true, CapabilitySource::Measured)),
            ..NodeCapabilities::default()
        };
        let first = Event::CapabilitiesChanged {
            node: NodeId::from_bytes([4; 16]),
            capabilities: capabilities.clone(),
        };
        let second = Event::CapabilitiesChanged {
            node: NodeId::from_bytes([4; 16]),
            capabilities,
        };
        assert_eq!(first, second);
    }

    #[test]
    fn route_events_are_structurally_deterministic() {
        let route = Route {
            destination: RouteDestination::Internet,
            next_hop: NodeId::from_bytes([2; 16]),
            cost: 10,
            owner: RouteOwner::BlueRouteNetwork(NetworkId::from_bytes([3; 16])),
        };
        assert_eq!(
            Event::RouteChanged(route.clone()),
            Event::RouteChanged(route)
        );
    }

    #[test]
    fn internet_sharing_command_is_reserved_in_protocol() {
        assert_eq!(
            Command::SetInternetSharing { enabled: false },
            Command::SetInternetSharing { enabled: false }
        );
    }
}
