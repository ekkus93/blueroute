use std::collections::HashMap;

use blueroute_protocol::{AuthorizationRefusal, Command};
use zbus::message::Header;
use zbus::zvariant::Value;
use zbus::{Connection, Proxy, fdo};

use crate::RequestError;

pub const MODIFY_ACTION_ID: &str = "org.blueroute.modify";
pub const INTERNET_SHARING_ACTION_ID: &str = "org.blueroute.internet-sharing";

const POLICYKIT_SERVICE: &str = "org.freedesktop.PolicyKit1";
const POLICYKIT_PATH: &str = "/org/freedesktop/PolicyKit1/Authority";
const POLICYKIT_INTERFACE: &str = "org.freedesktop.PolicyKit1.Authority";
const ALLOW_USER_INTERACTION: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandAuthorization {
    ReadOnly,
    PolicyKit(&'static str),
}

pub fn command_authorization(command: &Command) -> CommandAuthorization {
    match command {
        Command::GetStatus
        | Command::GetCapabilities
        | Command::ListNetworks
        | Command::ListNodes
        | Command::GetNode { .. }
        | Command::GetClientLink
        | Command::GetDiagnostics => CommandAuthorization::ReadOnly,
        Command::CreateNetwork { .. }
        | Command::JoinNetwork { .. }
        | Command::LeaveNetwork
        | Command::SetDeviceName { .. }
        | Command::StartDiscovery
        | Command::StopDiscovery
        | Command::TrustPeer { .. }
        | Command::ForgetPeer { .. }
        | Command::RecordJoinHost { .. }
        | Command::ClearJoinHost
        | Command::EnrollPeerKey { .. }
        | Command::SetRouterApproval { .. }
        | Command::RetryClientReconnect => CommandAuthorization::PolicyKit(MODIFY_ACTION_ID),
        Command::SetInternetSharing { .. } => {
            CommandAuthorization::PolicyKit(INTERNET_SHARING_ACTION_ID)
        }
    }
}

pub fn command_operation(command: &Command) -> &'static str {
    match command {
        Command::GetStatus => "get_status",
        Command::GetCapabilities => "get_capabilities",
        Command::ListNetworks => "list_networks",
        Command::CreateNetwork { .. } => "create_network",
        Command::JoinNetwork { .. } => "join_network",
        Command::LeaveNetwork => "leave_network",
        Command::ListNodes => "list_nodes",
        Command::GetNode { .. } => "get_node",
        Command::SetDeviceName { .. } => "set_device_name",
        Command::StartDiscovery => "start_discovery",
        Command::StopDiscovery => "stop_discovery",
        Command::TrustPeer { .. } => "trust_peer",
        Command::ForgetPeer { .. } => "forget_peer",
        Command::RecordJoinHost { .. } => "record_join_host",
        Command::ClearJoinHost => "clear_join_host",
        Command::EnrollPeerKey { .. } => "enroll_peer_key",
        Command::SetRouterApproval { .. } => "set_router_approval",
        Command::GetClientLink => "get_client_link",
        Command::RetryClientReconnect => "retry_client_reconnect",
        Command::GetDiagnostics => "get_diagnostics",
        Command::SetInternetSharing { .. } => "set_internet_sharing",
    }
}

pub async fn authorize_command(
    connection: &Connection,
    header: &Header<'_>,
    command: &Command,
) -> Result<(), RequestError> {
    let CommandAuthorization::PolicyKit(action_id) = command_authorization(command) else {
        return Ok(());
    };

    let sender = header.sender().ok_or_else(|| {
        fdo::Error::AccessDenied(
            "BlueRoute cannot authorize a privileged request without a D-Bus sender".into(),
        )
    })?;

    let proxy = Proxy::new(
        connection,
        POLICYKIT_SERVICE,
        POLICYKIT_PATH,
        POLICYKIT_INTERFACE,
    )
    .await
    .map_err(|_| authorization_service_failure(command))?;

    let mut subject_details = HashMap::new();
    subject_details.insert("name", Value::new(sender.as_str()));
    let subject = ("system-bus-name", subject_details);
    let details: HashMap<&str, &str> = HashMap::new();

    let result: (bool, bool, HashMap<String, String>) = proxy
        .call(
            "CheckAuthorization",
            &(subject, action_id, details, ALLOW_USER_INTERACTION, ""),
        )
        .await
        .map_err(|_| authorization_service_failure(command))?;

    if result.0 {
        Ok(())
    } else {
        let refusal = refusal(result.1, &result.2);
        Err(RequestError::Refused {
            message: denial_message(command, refusal),
            refusal,
        })
    }
}

/// Which refusal PolicyKit's answer is: it reports a closed password prompt as
/// `polkit.dismissed`; a refusal that still needed a password means no prompt could be shown
/// (typically SSH, with no password agent); any other refusal means this caller may not make
/// changes at all, which the shipped policy never does but a local rule can.
fn refusal(is_challenge: bool, details: &HashMap<String, String>) -> AuthorizationRefusal {
    if details.get("polkit.dismissed").map(String::as_str) == Some("true") {
        AuthorizationRefusal::Dismissed
    } else if is_challenge {
        AuthorizationRefusal::NoPrompt
    } else {
        AuthorizationRefusal::NotAllowed
    }
}

/// The refusal in words, for logs and for clients older than API 1.10 (newer ones word it from
/// the refusal code). Display only: clients classify by the error name.
fn denial_message(command: &Command, refusal: AuthorizationRefusal) -> String {
    let operation = command_operation(command);
    match refusal {
        AuthorizationRefusal::Dismissed => format!(
            "authorization dismissed for BlueRoute operation {operation}: the password prompt \
             was closed, so nothing was changed"
        ),
        AuthorizationRefusal::NoPrompt => format!(
            "authorization denied for BlueRoute operation {operation}: an administrator \
             password is needed, but no password prompt could be shown here; make the change \
             with sudo instead"
        ),
        AuthorizationRefusal::NotAllowed => format!(
            "authorization denied for BlueRoute operation {operation}: this account or session \
             is not allowed to make BlueRoute changes; ask an administrator"
        ),
    }
}

fn authorization_service_failure(command: &Command) -> fdo::Error {
    fdo::Error::AccessDenied(format!(
        "authorization unavailable; refusing privileged BlueRoute operation {}",
        command_operation(command)
    ))
}

#[cfg(test)]
mod tests {
    use blueroute_core::{DisplayName, NetworkId, NodeId};

    use super::*;

    #[test]
    fn a_refusal_says_whether_the_prompt_was_closed_missing_or_not_allowed() {
        let mut dismissed = HashMap::new();
        dismissed.insert("polkit.dismissed".to_owned(), "true".to_owned());
        assert_eq!(refusal(true, &dismissed), AuthorizationRefusal::Dismissed);
        assert_eq!(refusal(false, &dismissed), AuthorizationRefusal::Dismissed);
        assert_eq!(
            refusal(true, &HashMap::new()),
            AuthorizationRefusal::NoPrompt
        );
        assert_eq!(
            refusal(false, &HashMap::new()),
            AuthorizationRefusal::NotAllowed
        );

        let text = denial_message(&Command::LeaveNetwork, AuthorizationRefusal::Dismissed);
        assert!(text.contains("leave_network") && text.contains("prompt was closed"));
        let text = denial_message(&Command::LeaveNetwork, AuthorizationRefusal::NoPrompt);
        assert!(text.contains("no password prompt could be shown"), "{text}");
        let text = denial_message(
            &Command::RetryClientReconnect,
            AuthorizationRefusal::NotAllowed,
        );
        assert!(text.contains("not allowed") && text.contains("administrator"));
        assert!(text.starts_with("authorization denied for BlueRoute operation"));
    }

    #[test]
    fn command_policy_is_explicit_for_every_current_operation() {
        let read_only = [
            Command::GetStatus,
            Command::GetCapabilities,
            Command::ListNetworks,
            Command::ListNodes,
            Command::GetNode {
                node: NodeId::from_bytes([1; 16]),
            },
            Command::GetDiagnostics,
        ];
        for command in read_only {
            assert_eq!(
                command_authorization(&command),
                CommandAuthorization::ReadOnly
            );
        }

        let mutations = [
            Command::CreateNetwork {
                name: DisplayName::new("Authorized network").unwrap(),
            },
            Command::JoinNetwork {
                network: NetworkId::from_bytes([2; 16]),
            },
            Command::LeaveNetwork,
            Command::SetDeviceName {
                name: DisplayName::new("Authorized node").unwrap(),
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
            Command::RetryClientReconnect,
        ];
        for command in mutations {
            assert_eq!(
                command_authorization(&command),
                CommandAuthorization::PolicyKit(MODIFY_ACTION_ID)
            );
        }

        assert_eq!(
            command_authorization(&Command::SetInternetSharing { enabled: true }),
            CommandAuthorization::PolicyKit(INTERNET_SHARING_ACTION_ID)
        );
    }
}
