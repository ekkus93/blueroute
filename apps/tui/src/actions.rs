//! The changes the TUI can make: the same four as the desktop app (create, leave, retry the
//! host link, rename this computer). Each is one fixed daemon command; the daemon enforces
//! PolicyKit, whose password window comes from the desktop session's own agent, so the
//! full-screen terminal never has to host a prompt (maintainer decision, 2026-12-11, replacing
//! the read-only decision of 2026-11-12). Without an agent (for example over SSH) PolicyKit
//! refuses, and the TUI says which command to run with `sudo` instead.
use std::io;
use std::sync::mpsc::Sender;

use blueroute_client::{BlueRouteClient, ClientError, ClientErrorKind};
use blueroute_core::DisplayName;
use blueroute_protocol::{Command, Response};

use crate::diagnostics::safe_field;

/// Longest daemon message shown in the status line.
const MAX_REASON: usize = 120;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    Create(DisplayName),
    Leave,
    Retry,
    Rename(DisplayName),
}

impl Action {
    fn command(&self) -> Command {
        match self {
            Self::Create(name) => Command::CreateNetwork { name: name.clone() },
            Self::Leave => Command::LeaveNetwork,
            Self::Retry => Command::RetryClientReconnect,
            Self::Rename(name) => Command::SetDeviceName { name: name.clone() },
        }
    }

    /// Shown while the request is running.
    pub(crate) fn progress(&self) -> String {
        let doing = match self {
            Self::Create(name) => format!("Starting {}", safe_field(name.as_str())),
            Self::Leave => "Leaving the network".to_owned(),
            Self::Retry => "Asking it to reconnect".to_owned(),
            Self::Rename(_) => "Renaming this computer".to_owned(),
        };
        format!("{doing}… a password window may open")
    }

    fn done(&self) -> String {
        match self {
            Self::Create(name) => format!("Started {}", safe_field(name.as_str())),
            Self::Leave => "Left the network".to_owned(),
            Self::Retry => "Reconnecting to the host".to_owned(),
            Self::Rename(name) => format!("Renamed to {}", safe_field(name.as_str())),
        }
    }

    /// The same change from a shell, for when no password window can be shown.
    fn shell(&self) -> String {
        match self {
            Self::Create(name) => format!(
                "sudo blueroute network create '{}'",
                safe_field(name.as_str()).replace('\'', "")
            ),
            Self::Leave => "sudo blueroute network leave".to_owned(),
            Self::Retry => "sudo blueroute network reconnect".to_owned(),
            Self::Rename(name) => format!(
                "sudo blueroute node set-name '{}'",
                safe_field(name.as_str()).replace('\'', "")
            ),
        }
    }

    fn failure(&self, kind: ClientErrorKind, reason: Option<String>) -> String {
        match kind {
            ClientErrorKind::Authorization => format!(
                "Not allowed. Cancelled the password window? Try again. No window (e.g. over \
                 SSH)? Run: {}",
                self.shell()
            ),
            ClientErrorKind::Unavailable => {
                "BlueRoute's service did not answer; nothing was changed".to_owned()
            }
            ClientErrorKind::AddressConflict => {
                "Its addresses are already used by another connection, such as a VPN".to_owned()
            }
            ClientErrorKind::Unsupported => "This computer cannot do that right now".to_owned(),
            ClientErrorKind::PeerAuthentication => {
                "The other computer could not be verified".to_owned()
            }
            ClientErrorKind::Operational => match reason {
                Some(reason) => format!("BlueRoute could not do that: {reason}"),
                None => "BlueRoute could not do that; see the Diagnostics view".to_owned(),
            },
        }
    }
}

/// How a request ended, as one line for the status bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Finished {
    pub(crate) outcome: Result<String, String>,
}

/// The daemon's own message for an operational refusal, made safe for the terminal.
fn reason(error: &ClientError) -> Option<String> {
    let message = error.remote_message()?;
    let mut text: String = safe_field(message).chars().take(MAX_REASON).collect();
    if message.chars().count() > MAX_REASON {
        text.push('…');
    }
    Some(text)
}

async fn perform(action: &Action) -> Finished {
    let result = match BlueRouteClient::connect().await {
        Ok(client) => client.request(&action.command()).await,
        Err(error) => Err(error),
    };
    let outcome = match result {
        Ok(Response::Ack) => Ok(action.done()),
        Ok(_) => Err("BlueRoute's service gave an unexpected answer".to_owned()),
        Err(error) => Err(action.failure(error.kind(), reason(&error))),
    };
    Finished { outcome }
}

/// Run one request on its own thread so a password window never freezes the screen.
pub(crate) fn spawn(action: Action, results: Sender<Finished>) -> io::Result<()> {
    std::thread::Builder::new()
        .name("blueroute-tui-action".to_owned())
        .spawn(move || {
            let finished = futures_lite::future::block_on(perform(&action));
            let _ = results.send(finished);
        })
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> DisplayName {
        DisplayName::new(name).unwrap()
    }

    #[test]
    fn each_action_is_one_fixed_command() {
        assert_eq!(
            Action::Create(named("Lab")).command(),
            Command::CreateNetwork { name: named("Lab") }
        );
        assert_eq!(Action::Leave.command(), Command::LeaveNetwork);
        assert_eq!(Action::Retry.command(), Command::RetryClientReconnect);
        assert_eq!(
            Action::Rename(named("kawa")).command(),
            Command::SetDeviceName {
                name: named("kawa")
            }
        );
    }

    #[test]
    fn a_refusal_without_a_password_window_names_the_sudo_command() {
        let text = Action::Leave.failure(ClientErrorKind::Authorization, None);
        assert!(text.contains("sudo blueroute network leave"), "{text}");
        let text = Action::Rename(named("Bob's PC")).failure(ClientErrorKind::Authorization, None);
        assert!(
            text.contains("sudo blueroute node set-name 'Bobs PC'"),
            "{text}"
        );
        let text = Action::Create(named("Lab")).failure(ClientErrorKind::AddressConflict, None);
        assert!(text.contains("VPN"));
        let text = Action::Leave.failure(
            ClientErrorKind::Operational,
            Some("not in a network".to_owned()),
        );
        assert!(text.ends_with("not in a network"));
        assert!(Action::Retry.progress().contains("password window"));
    }
}
