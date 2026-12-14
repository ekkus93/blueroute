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
use blueroute_protocol::{AuthorizationRefusal, Command, Response};

use crate::diagnostics::{safe_field, safe_text};

/// Longest daemon message shown in the status line.
const MAX_REASON: usize = 300;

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

/// Why a request did not happen: shown in a window that stays until it is closed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Problem {
    /// What could not be done, for example "Could not leave the network".
    pub(crate) heading: String,
    /// Why, in a few words.
    pub(crate) title: String,
    /// What to do about it.
    pub(crate) help: String,
}

/// How a request ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Finished {
    pub(crate) outcome: Result<String, Problem>,
    /// Where a support bundle was written.
    pub(crate) saved: Option<PathBuf>,
}

impl Finished {
    pub(crate) fn failed(heading: &str, title: &str, help: &str) -> Self {
        Self {
            outcome: Err(Problem {
                heading: heading.to_owned(),
                title: title.to_owned(),
                help: help.to_owned(),
            }),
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

    /// What could not be done, as the heading of the problem window.
    fn heading(&self) -> &'static str {
        match self {
            Self::Create(_) => "Could not start the network",
            Self::Leave(_) => "Could not leave the network",
            Self::Retry => "Could not try connecting again",
            Self::Rename(_) => "Could not rename this computer",
            Self::SaveBundle(_) => "Could not save the support bundle",
        }
    }

    fn failure(&self, error: &ClientError) -> Finished {
        self.failure_from(error.kind(), error.authorization_refusal(), reason(error))
    }

    /// The failure shown for a client error of this kind, with no refusal reason.
    #[cfg(test)]
    pub(crate) fn failure_for_tests(&self, kind: ClientErrorKind) -> Finished {
        self.failure_from(kind, None, None)
    }

    fn failure_from(
        &self,
        kind: ClientErrorKind,
        refusal: Option<AuthorizationRefusal>,
        reason: Option<String>,
    ) -> Finished {
        let heading = self.heading();
        // Lead with the one command that makes this change; restarting the app as root is the
        // optional second route.
        let as_admin = format!(
            "Run `{}` in a terminal instead (or quit and start this app with `sudo \
             blueroute-tui`).",
            self.shell()
        );
        match kind {
            ClientErrorKind::Authorization => match refusal {
                Some(AuthorizationRefusal::Dismissed) => Finished::failed(
                    heading,
                    "The password window was closed",
                    "Nothing was changed. Try again and enter your password.",
                ),
                Some(AuthorizationRefusal::NoPrompt) => {
                    Finished::failed(heading, "No password window could open here", &as_admin)
                }
                Some(AuthorizationRefusal::NotAllowed) => Finished::failed(
                    heading,
                    "This account can't make BlueRoute changes",
                    &format!(
                        "Ask an administrator. An administrator can run `{}` in a terminal.",
                        self.shell()
                    ),
                ),
                // A daemon older than API 1.10 does not say why.
                None => Finished::failed(
                    heading,
                    "Not allowed",
                    &format!(
                        "If you closed the password window, try again. Otherwise, {}",
                        lower_first(&as_admin)
                    ),
                ),
            },
            ClientErrorKind::Unavailable => Finished::failed(
                heading,
                "BlueRoute's background service did not answer",
                "Nothing was changed. Start the BlueRoute service, then try again.",
            ),
            ClientErrorKind::AddressConflict => Finished::failed(
                heading,
                "This network's addresses are already in use on this computer",
                "Another connection here, such as a VPN or a virtual machine network, uses the \
                 same private address range. Disconnect or change that connection, then try \
                 again. BlueRoute never changes connections it does not own.",
            ),
            ClientErrorKind::Unsupported => Finished::failed(
                heading,
                "This computer does not support that yet",
                "Open the technical details on the Diagnose page to see what is missing.",
            ),
            ClientErrorKind::LeaveCleanupPending => Finished::failed(
                heading,
                "The network is closing, but cleanup is not finished",
                "The leave is committed, and this computer will not host the network again. \
                 Choose Leave again to finish the cleanup; BlueRoute also retries \
                 automatically. Computers that did not get the closing message see an ordinary \
                 connection loss.",
            ),
            ClientErrorKind::PeerAuthentication => Finished::failed(
                heading,
                "The other computer could not be verified",
                "Its security key did not match the one recorded for it, or it has not accepted \
                 this computer. Check the key on both computers, then try again.",
            ),
            ClientErrorKind::Operational => Finished::failed(
                heading,
                "Something went wrong",
                &reason.map_or_else(
                    || {
                        "Try again in a moment. If it keeps happening, check the BlueRoute \
                         service logs."
                            .to_owned()
                    },
                    |reason| sentence(&reason),
                ),
            ),
        }
    }
}

/// The daemon's own message for an operational refusal, made safe for the terminal.
fn reason(error: &ClientError) -> Option<String> {
    readable(error.remote_message()?)
}

/// The daemon's message as a sentence: its own words after any "… BlueRoute operation x:"
/// prefix, capitalised, made safe for the terminal. Display only; nothing is decided from the
/// text.
fn readable(message: &str) -> Option<String> {
    let words = match message.split_once(": ") {
        Some((prefix, rest)) if prefix.contains("BlueRoute operation") => rest,
        _ => message,
    }
    .trim();
    let mut chars = words.chars();
    let first = chars.next()?;
    Some(safe_text(
        &format!("{}{}", first.to_uppercase(), chars.as_str()),
        MAX_REASON,
    ))
}

/// The text with its first letter in lower case, to continue a sentence.
fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_lowercase().chain(chars).collect()
    })
}

/// End a sentence with one full stop.
fn sentence(text: &str) -> String {
    if text.ends_with(['.', '…', '!', '?']) {
        text.to_owned()
    } else {
        format!("{text}.")
    }
}

async fn perform(action: &Action) -> Finished {
    let client = BlueRouteClient::connect().await;
    if let Action::SaveBundle(folder) = action {
        let Ok(client) = client else {
            return Finished::failed(
                action.heading(),
                "BlueRoute's background service did not answer",
                "Nothing was saved. Start the BlueRoute service, then try again.",
            );
        };
        let bundle = collect_redacted(&client, "blueroute-tui", env!("CARGO_PKG_VERSION")).await;
        return match save_new_in(folder, &bundle, SystemTime::now()) {
            Ok(path) => Finished {
                outcome: Ok(action.done()),
                saved: Some(path),
            },
            Err(_) => Finished::failed(
                action.heading(),
                "The file could not be written",
                "Check that your Downloads folder exists and has free space, then try again.",
            ),
        };
    }
    let Some(command) = action.command() else {
        return Finished::failed(action.heading(), "Nothing to do", "");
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
        Ok(_) => Finished::failed(
            action.heading(),
            "BlueRoute's service gave an unexpected answer",
            "The app and the background service may be different versions. Update both to the \
             same version.",
        ),
        Err(error) => action.failure(&error),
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
            Action::Rename(named("home-pc")).command(),
            Some(Command::SetDeviceName {
                name: named("home-pc")
            })
        );
        assert_eq!(Action::SaveBundle(PathBuf::from("/tmp")).command(), None);
    }

    fn problem(finished: Finished) -> Problem {
        finished.outcome.unwrap_err()
    }

    #[test]
    fn wording_matches_the_desktop_app_and_a_refusal_explains_what_to_do() {
        assert_eq!(
            Action::Create(named("Lab")).done(),
            "The network “Lab” was created."
        );
        assert_eq!(Action::Leave("Rig".to_owned()).done(), "You left “Rig”.");
        assert_eq!(
            Action::Rename(named("home-pc")).done(),
            "This computer is now “home-pc”."
        );
        let leave = Action::Leave("Rig".to_owned());
        let refused = |refusal| {
            problem(leave.failure_from(ClientErrorKind::Authorization, Some(refusal), None))
        };
        let not_allowed = refused(AuthorizationRefusal::NotAllowed);
        assert_eq!(not_allowed.heading, "Could not leave the network");
        assert_eq!(
            not_allowed.title,
            "This account can't make BlueRoute changes"
        );
        assert!(
            not_allowed.help.starts_with("Ask an administrator"),
            "{not_allowed:?}"
        );
        assert!(not_allowed.help.contains("sudo blueroute network leave"));
        let no_prompt = refused(AuthorizationRefusal::NoPrompt);
        assert_eq!(no_prompt.title, "No password window could open here");
        // The one command comes first; restarting the app as root is the optional extra.
        assert!(
            no_prompt
                .help
                .starts_with("Run `sudo blueroute network leave` in a terminal"),
            "{no_prompt:?}"
        );
        assert!(no_prompt.help.contains("sudo blueroute-tui"));
        let dismissed = refused(AuthorizationRefusal::Dismissed);
        assert_eq!(dismissed.title, "The password window was closed");
        assert!(!dismissed.help.contains("sudo"), "{dismissed:?}");
        // An older daemon gives no refusal code: the general advice, still with the commands.
        let refused = problem(Action::Rename(named("Bob's PC")).failure_from(
            ClientErrorKind::Authorization,
            None,
            None,
        ));
        assert_eq!(refused.title, "Not allowed");
        assert!(refused.help.starts_with("If you closed"), "{refused:?}");
        assert!(
            refused
                .help
                .contains("sudo blueroute node set-name 'Bobs PC'")
        );
        let failed = problem(Action::Retry.failure_from(
            ClientErrorKind::Operational,
            None,
            readable("not a joined client"),
        ));
        assert_eq!(failed.help, "Not a joined client.");
        // The whole reason fits: no 120-character cut.
        let long = format!(
            "authorization denied for BlueRoute operation x: {}",
            "a".repeat(200)
        );
        assert_eq!(readable(&long).unwrap(), format!("A{}", "a".repeat(199)));
        assert!(Action::Retry.progress().contains("password window"));
        assert!(
            !Action::SaveBundle(PathBuf::new())
                .progress()
                .contains("password")
        );
    }

    // CCR-R2-03: a pending leave proves the commit and unfinished cleanup, never that the other
    // computers got the closing message.
    #[test]
    fn a_pending_leave_claims_the_commit_and_never_delivery() {
        let leave = Action::Leave("Rig".to_owned());
        let pending = problem(leave.failure_from(ClientErrorKind::LeaveCleanupPending, None, None));
        assert_eq!(pending.heading, "Could not leave the network");
        assert_eq!(
            pending.title,
            "The network is closing, but cleanup is not finished"
        );
        assert!(
            pending.help.starts_with("The leave is committed"),
            "{pending:?}"
        );
        assert!(pending.help.contains("Choose Leave again"));
        assert!(pending.help.contains("retries automatically"));
        assert!(pending.help.contains("did not get the closing message"));
        for claim in ["told", "received", "delivered", "notified"] {
            assert!(!pending.help.contains(claim), "{claim}: {pending:?}");
            assert!(!pending.title.contains(claim), "{claim}: {pending:?}");
        }
    }
}
