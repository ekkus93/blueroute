//! One read of everything the four pages show, like the desktop app's snapshot: status, networks,
//! devices, a joined client's link and diagnostics. Only status is required; any other read that
//! fails shows as not reported, never as a made-up empty or healthy value.
use blueroute_client::{BlueRouteClient, ClientError, ClientErrorKind};
use blueroute_core::Reachability;
use blueroute_protocol::platform_check::PlatformCheck;
use blueroute_protocol::{
    ClientLinkState, Command, DaemonStatus, DiagnosticSnapshot, NetworkSummary, NodeSummary,
    Response,
};
use futures_lite::future::zip;

/// At most this many devices are kept and listed.
pub(crate) const MAX_DEVICES: usize = 32;

#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    pub(crate) status: DaemonStatus,
    pub(crate) networks: Vec<NetworkSummary>,
    /// This computer first, then the others; `None` when the list could not be read.
    pub(crate) devices: Option<Vec<NodeSummary>>,
    pub(crate) link: Option<ClientLinkState>,
    pub(crate) diagnostics: Option<DiagnosticSnapshot>,
}

impl Snapshot {
    pub(crate) fn platform(&self) -> PlatformCheck {
        PlatformCheck::from_status(&self.status)
    }

    pub(crate) fn current_network(&self) -> Option<&NetworkSummary> {
        let id = self.status.current_network?;
        self.networks.iter().find(|network| network.id == id)
    }

    pub(crate) fn devices(&self) -> &[NodeSummary] {
        self.devices.as_deref().unwrap_or_default()
    }

    pub(crate) fn local_device(&self) -> Option<&NodeSummary> {
        self.devices()
            .iter()
            .find(|node| node.reachability == Reachability::Local)
    }

    pub(crate) fn fingerprint(&self) -> Option<&str> {
        self.diagnostics
            .as_ref()?
            .local_control_tls_spki_sha256
            .as_deref()
    }

    /// A retry is offered only when the joined client's reconnect loop stopped.
    pub(crate) fn can_retry(&self) -> bool {
        matches!(
            self.link,
            Some(ClientLinkState::GaveUp { .. } | ClientLinkState::NeedsAttention { .. })
        )
    }
}

/// Why nothing could be read, in plain words.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Failure {
    pub(crate) title: String,
    pub(crate) help: String,
}

impl Failure {
    fn new(title: &str, help: &str) -> Self {
        Self {
            title: title.to_owned(),
            help: help.to_owned(),
        }
    }

    pub(crate) fn from_error(error: &ClientError) -> Self {
        if let ClientError::IncompatibleVersion { client, server } = error {
            return Self {
                title: "BlueRoute's service is a different version from this program".to_owned(),
                help: format!(
                    "Update both to the same version (service API {server}, this program \
                     {client})."
                ),
            };
        }
        match error.kind() {
            ClientErrorKind::Unavailable => Self::new(
                "BlueRoute's background service is not running",
                "Start the BlueRoute service (for example, restart your computer or ask your \
                 administrator). This page updates by itself once it is back.",
            ),
            ClientErrorKind::Authorization => Self::new(
                "Your account is not allowed to use BlueRoute",
                "Ask your administrator to allow your account, then try again.",
            ),
            _ => Self::new(
                "BlueRoute hit a problem talking to its background service",
                "Try again in a moment. If it keeps happening, check the BlueRoute service logs.",
            ),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum View {
    Loading,
    Ready(Box<Snapshot>),
    Failed(Failure),
}

/// This computer first, then the others, at most `MAX_DEVICES`.
pub(crate) fn ordered(mut nodes: Vec<NodeSummary>) -> Vec<NodeSummary> {
    nodes.sort_by_key(|node| node.reachability != Reachability::Local);
    nodes.truncate(MAX_DEVICES);
    nodes
}

/// Read everything through a fresh version-checked client, which recovers after a daemon
/// restart without replaying any change.
pub(crate) async fn fetch() -> View {
    let client = match BlueRouteClient::connect().await {
        Ok(client) => client,
        Err(error) => return View::Failed(Failure::from_error(&error)),
    };
    let status = match client.status().await {
        Ok(status) => status,
        Err(error) => return View::Failed(Failure::from_error(&error)),
    };
    // Independent reads, sent together; each checks the daemon's owner on its own.
    let ((networks, devices), (link, diagnostics)) = zip(
        zip(
            client.request(&Command::ListNetworks),
            client.request(&Command::ListNodes),
        ),
        zip(
            client.request(&Command::GetClientLink),
            client.request(&Command::GetDiagnostics),
        ),
    )
    .await;
    let networks = match networks {
        Ok(Response::Networks(networks)) => networks,
        _ => Vec::new(),
    };
    let devices = match devices {
        Ok(Response::Nodes(nodes)) => Some(ordered(nodes)),
        _ => None,
    };
    let link = match link {
        Ok(Response::ClientLink(link)) => link,
        _ => None,
    };
    let diagnostics = match diagnostics {
        Ok(Response::Diagnostics(snapshot)) => Some(*snapshot),
        _ => None,
    };
    View::Ready(Box::new(Snapshot {
        status,
        networks,
        devices,
        link,
        diagnostics,
    }))
}

#[cfg(test)]
pub(crate) mod fixtures {
    use blueroute_core::{
        CapabilitySource, DisplayName, HealthLevel, NetworkBackend, NetworkId, NodeCapabilities,
        NodeId, Sourced,
    };
    use blueroute_protocol::ApiVersion;

    use super::*;

    pub(crate) fn node(byte: u8, label: &str, reachability: Reachability) -> NodeSummary {
        NodeSummary {
            id: NodeId::from_bytes([byte; 16]),
            name: DisplayName::new(label).unwrap(),
            reachability,
            reported: None,
        }
    }

    pub(crate) fn observed<T>(value: T) -> Option<Sourced<T>> {
        Some(Sourced {
            value,
            source: CapabilitySource::Discovered,
        })
    }

    /// A healthy computer that can host, with no network.
    pub(crate) fn ready() -> Snapshot {
        let capabilities = NodeCapabilities {
            adapter_usable: observed(true),
            panu: observed(true),
            nap: observed(true),
            network_backend: observed(NetworkBackend::NetworkManager),
            ..NodeCapabilities::default()
        };
        Snapshot {
            status: DaemonStatus {
                api_version: ApiVersion::CURRENT,
                local_node: Some(NodeId::from_bytes([1; 16])),
                current_network: None,
                health: HealthLevel::Healthy,
                capabilities,
            },
            networks: Vec::new(),
            devices: Some(vec![node(1, "home-pc", Reachability::Local)]),
            link: None,
            diagnostics: None,
        }
    }

    /// `ready()` hosting "Rig" with lab-pc connected.
    pub(crate) fn hosting() -> Snapshot {
        let mut snapshot = ready();
        let id = NetworkId::from_bytes([9; 16]);
        snapshot.status.current_network = Some(id);
        snapshot.networks = vec![NetworkSummary {
            id,
            name: DisplayName::new("Rig").unwrap(),
            member_count: 2,
        }];
        snapshot.devices = Some(vec![
            node(1, "home-pc", Reachability::Local),
            node(2, "lab-pc", Reachability::DirectLink),
        ]);
        snapshot
    }
}
