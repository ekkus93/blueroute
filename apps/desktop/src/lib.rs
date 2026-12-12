//! Typed desktop-to-daemon boundary.
//!
//! The Tauri command layer exposes these narrow operations without granting web content raw
//! D-Bus access or arbitrary daemon command dispatch. Everything is a read-only snapshot except
//! `create_network`, `leave_network`, `retry_client_reconnect` and `set_device_name`, the only
//! mutations, which the daemon still authorizes through PolicyKit. `export_support_bundle` reads
//! only, then writes one new, private file the user asked for; web content never names the path.
mod watch;

pub use blueroute_protocol::platform_check::{ActionAvailability, PlatformCheck, PlatformIssue};
pub use watch::{DaemonSignal, reconnect_delay, watch_daemon};

use blueroute_client::support_bundle::{collect_redacted, save_new_in};
use blueroute_client::{BlueRouteClient, ClientError, ClientErrorKind};
use blueroute_core::{DisplayName, HealthLevel, NetworkId, NodeId, Sourced};
use blueroute_protocol::{
    AuthorizationRefusal, ClientLinkState, Command, DaemonStatus, NetworkSummary, NodeSummary,
    Response,
};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DesktopError {
    DaemonUnavailable,
    PermissionDenied,
    Unsupported,
    Operational,
    UnexpectedResponse,
    /// The requested name was rejected locally before contacting the daemon.
    InvalidName,
    /// The network's address range is already used on this computer (typed daemon error).
    AddressConflict,
    /// A join's host could not be authenticated (typed daemon error, API 1.8).
    PeerAuthentication,
    /// A host leave is committed but its cleanup is not finished (typed daemon error, C-02).
    LeaveCleanupPending,
    /// The support bundle could not be written to a new file.
    ExportFailed,
    /// PolicyKit refused because the password window was closed (API 1.10).
    AuthorizationDismissed,
    /// PolicyKit needed a password but could not show a password window (API 1.10).
    NoPasswordPrompt,
    /// PolicyKit refused because this session may not make changes, as for remote desktop and
    /// SSH (API 1.10).
    SessionNotAllowed,
}

impl From<ClientErrorKind> for DesktopError {
    fn from(kind: ClientErrorKind) -> Self {
        match kind {
            ClientErrorKind::Unavailable => Self::DaemonUnavailable,
            ClientErrorKind::Authorization => Self::PermissionDenied,
            ClientErrorKind::Unsupported => Self::Unsupported,
            ClientErrorKind::Operational => Self::Operational,
            ClientErrorKind::AddressConflict => Self::AddressConflict,
            ClientErrorKind::PeerAuthentication => Self::PeerAuthentication,
            ClientErrorKind::LeaveCleanupPending => Self::LeaveCleanupPending,
        }
    }
}

impl From<&ClientError> for DesktopError {
    /// A PolicyKit refusal says why when the daemon reports it; anything else maps by kind.
    fn from(error: &ClientError) -> Self {
        match error.authorization_refusal() {
            Some(AuthorizationRefusal::Dismissed) => Self::AuthorizationDismissed,
            Some(AuthorizationRefusal::NoPrompt) => Self::NoPasswordPrompt,
            Some(AuthorizationRefusal::NotAllowed) => Self::SessionNotAllowed,
            None => error.kind().into(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DesktopOverview {
    pub local_node: Option<NodeId>,
    pub network: Option<NetworkId>,
    pub health: HealthLevel,
    pub adapter_available: Option<bool>,
    pub can_host: Option<bool>,
    pub can_join: Option<bool>,
    /// Remote membership is deliberately unknown until authenticated observations exist.
    pub authenticated_remote_peers: Option<u32>,
    /// v1 has no production Internet sharing.
    pub internet_sharing_available: bool,
    /// How many computers may connect at once while this computer runs a network, and where
    /// that number comes from. A policy setting, never a measured Bluetooth limit.
    pub client_limit: Option<Sourced<u16>>,
    /// This computer's public key fingerprint, shown for comparing by hand when another computer
    /// enrolls it. Display only: it authorizes nothing. `None` when diagnostics did not report it.
    pub local_key_fingerprint: Option<String>,
}

impl From<DaemonStatus> for DesktopOverview {
    fn from(status: DaemonStatus) -> Self {
        Self {
            local_node: status.local_node,
            network: status.current_network,
            health: status.health,
            adapter_available: status.capabilities.adapter_usable.as_ref().map(|v| v.value),
            can_host: status.capabilities.can_host_pan(),
            can_join: status.capabilities.can_join_pan(),
            authenticated_remote_peers: None,
            internet_sharing_available: false,
            client_limit: status.capabilities.connection_policy_ceiling.clone(),
            local_key_fingerprint: None,
        }
    }
}

/// Validate a user-typed network or device name exactly as the shared domain type does.
fn display_name(raw: &str) -> Result<DisplayName, DesktopError> {
    DisplayName::new(raw.trim()).map_err(|_| DesktopError::InvalidName)
}

/// No caller-provided command is accepted: each method builds its own fixed daemon command.
/// Snapshots are read-only; `create_network`, `leave_network`, `retry_client_reconnect` and
/// `set_device_name` are the only mutations.
pub struct DesktopBridge {
    client: BlueRouteClient,
}

impl DesktopBridge {
    /// Connect through the shared client, including its daemon API-version gate.
    pub async fn connect() -> Result<Self, DesktopError> {
        let client = BlueRouteClient::connect()
            .await
            .map_err(|error| DesktopError::from(&error))?;
        Ok(Self { client })
    }

    /// Use an already version-checked client, for example one on a private test bus. This is
    /// Rust-only: the web content still reaches the bridge only through the fixed Tauri commands.
    pub fn with_client(client: BlueRouteClient) -> Self {
        Self { client }
    }

    /// First-run readiness uses only local, version-gated daemon observations.
    /// This never authorizes a network mutation or trusts a discovered peer.
    pub async fn platform_check(&self) -> Result<PlatformCheck, DesktopError> {
        self.client
            .status()
            .await
            .map(|status| PlatformCheck::from_status(&status))
            .map_err(|error| DesktopError::from(&error))
    }

    /// Create a network hosted by this computer. The daemon enforces PolicyKit authorization,
    /// idempotency and capability checks; this method adds no extra privilege.
    pub async fn create_network(&self, name: &str) -> Result<(), DesktopError> {
        let name = display_name(name)?;
        match self
            .client
            .request(&Command::CreateNetwork { name })
            .await
            .map_err(|error| DesktopError::from(&error))?
        {
            Response::Ack => Ok(()),
            _ => Err(DesktopError::UnexpectedResponse),
        }
    }

    /// Leave the current network. The daemon enforces PolicyKit authorization and only cleans up
    /// resources carrying BlueRoute ownership metadata; this method adds no extra privilege.
    pub async fn leave_network(&self) -> Result<(), DesktopError> {
        match self
            .client
            .request(&Command::LeaveNetwork)
            .await
            .map_err(|error| DesktopError::from(&error))?
        {
            Response::Ack => Ok(()),
            _ => Err(DesktopError::UnexpectedResponse),
        }
    }

    /// Ask a joined client to try reconnecting to its host after it gave up or needed attention.
    /// The daemon enforces PolicyKit authorization and refuses it when this computer is not a
    /// joined client or an attempt is already running; this method adds no extra privilege.
    pub async fn retry_client_reconnect(&self) -> Result<(), DesktopError> {
        match self
            .client
            .request(&Command::RetryClientReconnect)
            .await
            .map_err(|error| DesktopError::from(&error))?
        {
            Response::Ack => Ok(()),
            _ => Err(DesktopError::UnexpectedResponse),
        }
    }

    /// Rename this computer. The name is a label only; the daemon never changes the NodeId. It
    /// is validated locally like a network name before the daemon is contacted, and the daemon
    /// enforces PolicyKit.
    pub async fn set_device_name(&self, name: &str) -> Result<(), DesktopError> {
        let name = display_name(name)?;
        match self
            .client
            .request(&Command::SetDeviceName { name })
            .await
            .map_err(|error| DesktopError::from(&error))?
        {
            Response::Ack => Ok(()),
            _ => Err(DesktopError::UnexpectedResponse),
        }
    }

    /// Read the daemon's state, redact it and write it to a new file in `directory`, readable by
    /// its owner only. The name carries the time; an existing file is never replaced (a number is
    /// added instead). Returns the file written.
    pub async fn export_support_bundle(&self, directory: &Path) -> Result<PathBuf, DesktopError> {
        let bundle =
            collect_redacted(&self.client, "blueroute-desktop", env!("CARGO_PKG_VERSION")).await;
        save_new_in(directory, &bundle, SystemTime::now()).map_err(|_| DesktopError::ExportFailed)
    }

    /// Read-only: the joined client's link to its host, or `None` when this computer is not a
    /// joined client.
    pub async fn client_link(&self) -> Result<Option<ClientLinkState>, DesktopError> {
        match self
            .client
            .request(&Command::GetClientLink)
            .await
            .map_err(|error| DesktopError::from(&error))?
        {
            Response::ClientLink(link) => Ok(link),
            _ => Err(DesktopError::UnexpectedResponse),
        }
    }

    pub async fn overview(&self) -> Result<DesktopOverview, DesktopError> {
        let mut overview = self
            .client
            .status()
            .await
            .map(DesktopOverview::from)
            .map_err(|error| DesktopError::from(&error))?;
        // Optional: a failed diagnostics read only leaves the fingerprint unshown.
        if let Ok(Response::Diagnostics(snapshot)) =
            self.client.request(&Command::GetDiagnostics).await
        {
            overview.local_key_fingerprint = snapshot.local_control_tls_spki_sha256;
        }
        Ok(overview)
    }

    pub async fn networks(&self) -> Result<Vec<NetworkSummary>, DesktopError> {
        let result = self
            .client
            .request(&Command::ListNetworks)
            .await
            .map_err(|error| DesktopError::from(&error))?;
        match result {
            Response::Networks(networks) => Ok(networks),
            _ => Err(DesktopError::UnexpectedResponse),
        }
    }

    pub async fn devices(&self) -> Result<Vec<NodeSummary>, DesktopError> {
        let result = self
            .client
            .request(&Command::ListNodes)
            .await
            .map_err(|error| DesktopError::from(&error))?;
        match result {
            Response::Nodes(nodes) => Ok(nodes),
            _ => Err(DesktopError::UnexpectedResponse),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blueroute_core::{CapabilitySource, NodeCapabilities, Sourced};
    use blueroute_protocol::ApiVersion;

    #[test]
    fn overview_never_promotes_local_health_to_authenticated_membership() {
        let capabilities = NodeCapabilities {
            adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
            ..Default::default()
        };
        let status = DaemonStatus {
            api_version: ApiVersion::CURRENT,
            local_node: Some(NodeId::from_bytes([1; 16])),
            current_network: Some(NetworkId::from_bytes([2; 16])),
            health: HealthLevel::Healthy,
            capabilities,
        };
        let overview = DesktopOverview::from(status);
        assert_eq!(overview.adapter_available, Some(true));
        assert_eq!(overview.authenticated_remote_peers, None);
        assert!(!overview.internet_sharing_available);
        assert_eq!(overview.can_join, None);
    }

    #[test]
    fn errors_are_typed_and_never_leak_raw_daemon_payloads() {
        assert_eq!(
            DesktopError::from(ClientErrorKind::Authorization),
            DesktopError::PermissionDenied
        );
        assert_eq!(
            DesktopError::from(ClientErrorKind::Unavailable),
            DesktopError::DaemonUnavailable
        );
        assert_eq!(
            DesktopError::from(ClientErrorKind::Unsupported),
            DesktopError::Unsupported
        );
        assert_eq!(
            DesktopError::from(ClientErrorKind::Operational),
            DesktopError::Operational
        );
        assert_eq!(
            DesktopError::from(ClientErrorKind::AddressConflict),
            DesktopError::AddressConflict
        );
        assert_eq!(
            serde_json::to_value(DesktopError::AddressConflict).unwrap(),
            "address_conflict"
        );
        assert_eq!(
            DesktopError::from(ClientErrorKind::PeerAuthentication),
            DesktopError::PeerAuthentication
        );
        assert_eq!(
            serde_json::to_value(DesktopError::PeerAuthentication).unwrap(),
            "peer_authentication"
        );
        assert_eq!(
            DesktopError::from(ClientErrorKind::LeaveCleanupPending),
            DesktopError::LeaveCleanupPending
        );
        assert_eq!(
            serde_json::to_value(DesktopError::LeaveCleanupPending).unwrap(),
            "leave_cleanup_pending"
        );
        for (error, code) in [
            (
                DesktopError::AuthorizationDismissed,
                "authorization_dismissed",
            ),
            (DesktopError::NoPasswordPrompt, "no_password_prompt"),
            (DesktopError::SessionNotAllowed, "session_not_allowed"),
        ] {
            assert_eq!(serde_json::to_value(error).unwrap(), code);
        }
    }

    #[test]
    fn display_names_are_trimmed_and_validated_before_any_daemon_call() {
        assert_eq!(display_name("  Workshop ").unwrap().as_str(), "Workshop");
        for bad in ["", "   ", "bad\nname", &"x".repeat(65)] {
            assert_eq!(display_name(bad), Err(DesktopError::InvalidName), "{bad:?}");
        }
    }

    #[test]
    fn frontend_wire_shapes_are_stable_and_expose_no_internet_sharing() {
        let overview = DesktopOverview::from(DaemonStatus {
            api_version: ApiVersion::CURRENT,
            local_node: None,
            current_network: None,
            health: HealthLevel::Healthy,
            capabilities: NodeCapabilities::default(),
        });
        let json = serde_json::to_value(&overview).unwrap();
        assert_eq!(json["health"], "healthy");
        assert_eq!(json["authenticated_remote_peers"], serde_json::Value::Null);
        assert_eq!(json["internet_sharing_available"], false);
        assert_eq!(json["client_limit"], serde_json::Value::Null);
        let capabilities = NodeCapabilities {
            connection_policy_ceiling: Some(Sourced::new(4, CapabilitySource::ConservativeDefault)),
            ..NodeCapabilities::default()
        };
        let limited = DesktopOverview::from(DaemonStatus {
            api_version: ApiVersion::CURRENT,
            local_node: None,
            current_network: None,
            health: HealthLevel::Healthy,
            capabilities,
        });
        assert_eq!(
            serde_json::to_value(&limited).unwrap()["client_limit"],
            serde_json::json!({"value": 4, "source": "conservative_default"})
        );
        assert_eq!(
            serde_json::to_value(DesktopError::DaemonUnavailable).unwrap(),
            "daemon_unavailable"
        );
    }

    /// The UI (`ui/src/daemon.ts`) depends on these exact client-link shapes.
    #[test]
    fn client_link_wire_shapes_match_the_frontend_types() {
        let wire = |link: Option<ClientLinkState>| serde_json::to_value(link).unwrap();
        assert_eq!(wire(None), serde_json::Value::Null);
        assert_eq!(
            wire(Some(ClientLinkState::Established)),
            serde_json::json!({"type": "established"})
        );
        assert_eq!(
            wire(Some(ClientLinkState::Connecting { attempt: 1 })),
            serde_json::json!({"type": "connecting", "data": {"attempt": 1}})
        );
        assert_eq!(
            wire(Some(ClientLinkState::Waiting {
                attempt: 2,
                retry_in_seconds: 4,
            })),
            serde_json::json!({"type": "waiting", "data": {"attempt": 2, "retry_in_seconds": 4}})
        );
        assert_eq!(
            wire(Some(ClientLinkState::NeedsAttention { reason: "r".into() })),
            serde_json::json!({"type": "needs_attention", "data": {"reason": "r"}})
        );
        assert_eq!(
            wire(Some(ClientLinkState::GaveUp { attempts: 8 })),
            serde_json::json!({"type": "gave_up", "data": {"attempts": 8}})
        );
    }
}
