//! What the TUI can do: the desktop app's four changes (start, leave, retry the host link,
//! rename this computer) and saving a support bundle. Each change is one fixed daemon command;
//! the daemon enforces PolicyKit, whose password window comes from the desktop session's own
//! agent, so the full-screen terminal never has to host a prompt (maintainer decision,
//! 2026-12-11, replacing the read-only decision of 2026-11-12). Without an agent (for example
//! over SSH) PolicyKit refuses, and the TUI says which command to run with `sudo` instead.
use std::io;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::SystemTime;

use blueroute_client::support_bundle::{collect_redacted, save_new_in};
use blueroute_client::{BlueRouteClient, ClientError, ClientErrorKind};
use blueroute_core::DisplayName;
use blueroute_protocol::{Command, Response};

use crate::diagnostics::safe_field;

/// Longest daemon message shown in the status line.
const MAX_REASON: usize = 120;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    Create(DisplayName),
    /// Leave the network with this (display) name.
    Leave(String),
    Retry,
    Rename(DisplayName),
    /// Save a redacted support bundle in this folder.
    SaveBundle(PathBuf),
}

/// How a request ended, as one line for the status bar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Finished {
    pub(crate) outcome: Result<String, String>,
    /// Where a support bundle was written.
    pub(crate) saved: Option<PathBuf>,
}

impl Finished {
    pub(crate) fn failed(text: String) -> Self {
        Self {
            outcome: Err(text),
            saved: None,
        }
    }
}

/// Downloads, or the home folder, like the desktop app.
pub(crate) fn bundle_folder() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let downloads = home.join("Downloads");
    Some(if downloads.is_dir() { downloads } else { home })
}

fn quoted(name: &DisplayName) -> String {
    format!("“{}”", safe_field(name.as_str()))
}

impl Action {
    fn command(&self) -> Option<Command> {
        Some(match self {
            Self::Create(name) => Command::CreateNetwork { name: name.clone() },
            Self::Leave(_) => Command::LeaveNetwork,
            Self::Retry => Command::RetryClientReconnect,
            Self::Rename(name) => Command::SetDeviceName { name: name.clone() },
            Self::SaveBundle(_) => return None,
        })
    }

    /// Shown while the request is running.
    pub(crate) fn progress(&self) -> String {
        let doing = match self {
            Self::Create(_) => "Starting…",
            Self::Leave(_) => "Leaving…",
            Self::Retry => "Connecting…",
            Self::Rename(_) => "Renaming…",
            Self::SaveBundle(_) => return "Saving…".to_owned(),
        };
        format!("{doing} a password window may open")
    }

    fn done(&self) -> String {
        match self {
            Self::Create(name) => format!("The network {} was created.", quoted(name)),
            Self::Leave(name) => format!("You left “{}”.", safe_field(name)),
            Self::Retry => "Trying to reach the computer that runs this network.".to_owned(),
            Self::Rename(name) => format!("This computer is now {}.", quoted(name)),
            Self::SaveBundle(_) => "Support bundle saved".to_owned(),
        }
    }

    /// The same change from a shell, for when no password window can be shown.
    fn shell(&self) -> String {
        let name = |name: &DisplayName| safe_field(name.as_str()).replace('\'', "");
        match self {
            Self::Create(value) => format!("sudo blueroute network create '{}'", name(value)),
            Self::Leave(_) => "sudo blueroute network leave".to_owned(),
            Self::Retry => "sudo blueroute network reconnect".to_owned(),
            Self::Rename(value) => format!("sudo blueroute node set-name '{}'", name(value)),
            Self::SaveBundle(_) => "blueroute diagnostics export".to_owned(),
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
                "BlueRoute's background service did not answer; nothing was changed".to_owned()
            }
            ClientErrorKind::AddressConflict => "This network's addresses are already in use on \
                                                 this computer, for example by a VPN"
                .to_owned(),
            ClientErrorKind::Unsupported => "This computer does not support that yet".to_owned(),
            ClientErrorKind::PeerAuthentication => {
                "The other computer could not be verified".to_owned()
            }
            ClientErrorKind::Operational => match reason {
                Some(reason) => format!("Something went wrong: {reason}"),
                None => "Something went wrong. Try again in a moment".to_owned(),
            },
        }
    }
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
    let client = BlueRouteClient::connect().await;
    if let Action::SaveBundle(folder) = action {
        let Ok(client) = client else {
            return Finished::failed(
                "BlueRoute's background service did not answer; nothing was saved".to_owned(),
            );
        };
        let bundle = collect_redacted(&client, "blueroute-tui", env!("CARGO_PKG_VERSION")).await;
        return match save_new_in(folder, &bundle, SystemTime::now()) {
            Ok(path) => Finished {
                outcome: Ok(action.done()),
                saved: Some(path),
            },
            Err(_) => Finished::failed(
                "The support bundle could not be saved. Check that the folder exists and has \
                 free space"
                    .to_owned(),
            ),
        };
    }
    let Some(command) = action.command() else {
        return Finished::failed("Nothing to do".to_owned());
    };
    let result = match client {
        Ok(client) => client.request(&command).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(Response::Ack) => Finished {
            outcome: Ok(action.done()),
            saved: None,
        },
        Ok(_) => Finished::failed("BlueRoute's service gave an unexpected answer".to_owned()),
        Err(error) => Finished::failed(action.failure(error.kind(), reason(&error))),
    }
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
    fn each_change_is_one_fixed_command_and_saving_is_local() {
        assert_eq!(
            Action::Create(named("Lab")).command(),
            Some(Command::CreateNetwork { name: named("Lab") })
        );
        assert_eq!(
            Action::Leave("Lab".to_owned()).command(),
            Some(Command::LeaveNetwork)
        );
        assert_eq!(Action::Retry.command(), Some(Command::RetryClientReconnect));
        assert_eq!(
            Action::Rename(named("kawa")).command(),
            Some(Command::SetDeviceName {
                name: named("kawa")
            })
        );
        assert_eq!(Action::SaveBundle(PathBuf::from("/tmp")).command(), None);
    }

    #[test]
    fn wording_matches_the_desktop_app_and_a_refusal_names_the_sudo_command() {
        assert_eq!(
            Action::Create(named("Lab")).done(),
            "The network “Lab” was created."
        );
        assert_eq!(Action::Leave("Rig".to_owned()).done(), "You left “Rig”.");
        assert_eq!(
            Action::Rename(named("kawa")).done(),
            "This computer is now “kawa”."
        );
        let text = Action::Leave("Rig".to_owned()).failure(ClientErrorKind::Authorization, None);
        assert!(text.contains("sudo blueroute network leave"), "{text}");
        let text = Action::Rename(named("Bob's PC")).failure(ClientErrorKind::Authorization, None);
        assert!(
            text.contains("sudo blueroute node set-name 'Bobs PC'"),
            "{text}"
        );
        let text = Action::Retry.failure(
            ClientErrorKind::Operational,
            Some("not a joined client".to_owned()),
        );
        assert!(text.ends_with("not a joined client"));
        assert!(Action::Retry.progress().contains("password window"));
        assert!(
            !Action::SaveBundle(PathBuf::new())
                .progress()
                .contains("password")
        );
    }
}
