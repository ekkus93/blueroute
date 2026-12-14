//! "Diagnose" (P12-010), the same findings and wording as the desktop app's `diagnose.ts`: only
//! conditions the daemon actually reported produce findings; causes it cannot observe are
//! general tips, never findings.
use blueroute_core::{HealthLevel, Reachability};
use blueroute_protocol::ClientLinkState;
use blueroute_protocol::platform_check::PlatformIssue;

use crate::diagnostics::safe_field;
use crate::snapshot::View;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Finding {
    pub(crate) title: String,
    pub(crate) help: String,
}

fn finding(title: impl Into<String>, help: impl Into<String>) -> Finding {
    Finding {
        title: title.into(),
        help: help.into(),
    }
}

pub(crate) const GENERAL_TIPS: [(&str, &str); 3] = [
    (
        "Network addresses clash with another connection",
        "If starting a network says its addresses are already in use, another connection on this \
         computer (such as a VPN or a virtual machine network) uses the same private range. \
         Disconnect or change that connection and try again. BlueRoute never changes connections \
         it does not own.",
    ),
    (
        "A device reached through another device stopped responding",
        "The device in between may have left or moved out of range. Bring it back, or move \
         closer.",
    ),
    (
        "Bluetooth driver or firmware problems",
        "Some Bluetooth adapters behave badly with certain drivers or firmware. Update your \
         system and firmware, try another adapter, and tell us the adapter model if the problem \
         stays.",
    ),
];

/// Findings for the current view, most fundamental first. Empty means nothing was reported.
pub(crate) fn diagnose(view: &View, lost_contact: bool) -> Vec<Finding> {
    let mut findings = Vec::new();
    let snapshot = match view {
        View::Failed(failure) => {
            findings.push(finding(&failure.title, &failure.help));
            return findings;
        }
        View::Loading => None,
        View::Ready(snapshot) => Some(snapshot),
    };
    if lost_contact {
        findings.push(finding(
            "Lost contact with the BlueRoute service",
            "The app is trying to reconnect by itself. What you see may be out of date until it \
             does.",
        ));
    }
    let Some(snapshot) = snapshot else {
        return findings;
    };

    let issues = snapshot.platform().issues;
    let has = |issue| issues.contains(&issue);
    if has(PlatformIssue::AdapterMissingOrDisabled) {
        findings.push(finding(
            "Bluetooth is off or missing",
            "Turn Bluetooth on in your system settings, or plug in a Bluetooth adapter.",
        ));
    }
    if has(PlatformIssue::PanHostUnsupported) || has(PlatformIssue::PanClientUnsupported) {
        findings.push(finding(
            "This computer's Bluetooth lacks a needed network feature",
            "Starting or joining a network needs Bluetooth personal-area-network support, which \
             this adapter or driver does not offer. Try another adapter.",
        ));
    }
    if has(PlatformIssue::NetworkBackendUnsupported) {
        findings.push(finding(
            "The network manager is not supported",
            "BlueRoute currently works with NetworkManager. Install and enable it to use \
             BlueRoute.",
        ));
    }
    let unverified = [
        PlatformIssue::AdapterUnverified,
        PlatformIssue::PanClientUnverified,
        PlatformIssue::PanHostUnverified,
        PlatformIssue::NetworkBackendUnverified,
        PlatformIssue::DaemonHealthUnknown,
    ];
    if unverified.into_iter().any(has) {
        findings.push(finding(
            "BlueRoute is still checking this computer",
            "Some abilities have not been confirmed yet. Wait a moment; this page updates by \
             itself.",
        ));
    }
    match snapshot.status.health {
        HealthLevel::Reconnecting => findings.push(finding(
            "BlueRoute is reconnecting",
            "Devices may look out of date for a moment while connections are re-established.",
        )),
        HealthLevel::Degraded | HealthLevel::Error => findings.push(finding(
            "The BlueRoute service reports a problem",
            "Check the BlueRoute service logs. Starting or joining a network may be unavailable \
             until it recovers.",
        )),
        HealthLevel::Healthy => {}
    }
    match &snapshot.link {
        Some(ClientLinkState::GaveUp { .. }) => findings.push(finding(
            "This computer stopped trying to reach the computer that runs the network",
            "Make sure that computer is on and in range, then choose \"Try connecting again\" on \
             the Network page. You are still part of the network.",
        )),
        Some(ClientLinkState::NeedsAttention { reason })
            if reason == blueroute_protocol::HOST_CLOSED_NETWORK_REASON =>
        {
            findings.push(finding(
                "The computer that runs the network closed it",
                "Choose \"Leave this network\" on the Network page to remove it from this \
                 computer.",
            ))
        }
        Some(ClientLinkState::NeedsAttention { reason }) => findings.push(finding(
            "The connection to the computer that runs the network needs attention",
            format!(
                "{}. Fix that, then choose \"Try connecting again\" on the Network page.",
                safe_field(reason)
            ),
        )),
        _ => {}
    }
    let unreachable: Vec<String> = snapshot
        .devices()
        .iter()
        .filter(|node| node.reachability == Reachability::Unreachable)
        .map(|node| safe_field(node.name.as_str()))
        .collect();
    if !unreachable.is_empty() {
        findings.push(finding(
            format!("{} can't be reached right now", unreachable.join(", ")),
            "Make sure the device is switched on, has Bluetooth enabled and is within range, then \
             wait a moment.",
        ));
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::Failure;
    use crate::snapshot::fixtures::{hosting, node, ready};

    #[test]
    fn a_healthy_ready_computer_has_no_findings() {
        assert!(diagnose(&View::Ready(Box::new(ready())), false).is_empty());
        assert!(diagnose(&View::Loading, false).is_empty());
    }

    #[test]
    fn reported_conditions_become_findings_in_order() {
        let mut snapshot = hosting();
        snapshot.status.capabilities.adapter_usable = crate::snapshot::fixtures::observed(false);
        snapshot.status.health = HealthLevel::Error;
        snapshot.devices = Some(vec![
            node(1, "home-pc", Reachability::Local),
            node(2, "lab-pc", Reachability::Unreachable),
        ]);
        snapshot.link = Some(ClientLinkState::NeedsAttention {
            reason: "no powered Bluetooth adapter".to_owned(),
        });
        let titles: Vec<String> = diagnose(&View::Ready(Box::new(snapshot)), true)
            .into_iter()
            .map(|finding| finding.title)
            .collect();
        assert_eq!(
            titles,
            [
                "Lost contact with the BlueRoute service",
                "Bluetooth is off or missing",
                "The BlueRoute service reports a problem",
                "The connection to the computer that runs the network needs attention",
                "lab-pc can't be reached right now",
            ]
        );
    }

    /// The desktop app's diagnosis source, which this module copies word for word.
    const DESKTOP: &str = include_str!("../../desktop/ui/src/diagnose.ts");

    #[test]
    fn findings_and_tips_use_the_desktop_apps_exact_words() {
        use crate::snapshot::fixtures::{observed, ready};
        use blueroute_core::NetworkBackend;

        let mut broken = hosting();
        broken.status.capabilities.adapter_usable = observed(false);
        broken.status.health = HealthLevel::Error;
        broken.devices = Some(vec![node(2, "lab-pc", Reachability::Unreachable)]);
        broken.link = Some(ClientLinkState::NeedsAttention {
            reason: "REASON".to_owned(),
        });
        let mut unsupported = ready();
        unsupported.status.capabilities.nap = observed(false);
        unsupported.status.capabilities.network_backend = observed(NetworkBackend::SystemdNetworkd);
        unsupported.status.health = HealthLevel::Reconnecting;
        unsupported.link = Some(ClientLinkState::GaveUp { attempts: 25 });
        let mut unchecked = ready();
        unchecked.status.capabilities = Default::default();
        let mut closed = ready();
        closed.link = Some(ClientLinkState::NeedsAttention {
            reason: blueroute_protocol::HOST_CLOSED_NETWORK_REASON.to_owned(),
        });

        let mut titles = Vec::new();
        for (snapshot, lost_contact) in [
            (broken, true),
            (unsupported, false),
            (unchecked, false),
            (closed, false),
        ] {
            for found in diagnose(&View::Ready(Box::new(snapshot)), lost_contact) {
                // Text built from reported values is checked by its fixed part.
                let title = found.title.replace("lab-pc", "");
                let help = found.help.replace("REASON", "");
                assert!(
                    DESKTOP.contains(&title),
                    "title not in diagnose.ts: {title:?}"
                );
                assert!(DESKTOP.contains(&help), "help not in diagnose.ts: {help:?}");
                titles.push(found.title);
            }
        }
        assert_eq!(
            titles.len(),
            11,
            "every finding is exercised once: {titles:?}"
        );
        for (title, help) in GENERAL_TIPS {
            assert!(
                DESKTOP.contains(title) && DESKTOP.contains(help),
                "{title:?}"
            );
        }

        // The other way round: every fixed finding title in the desktop app exists here too
        // (read-failure titles live with the snapshot's failures).
        let here = [include_str!("diagnose.rs"), include_str!("snapshot.rs")].concat();
        for line in DESKTOP.lines() {
            let Some(title) = line.trim().strip_prefix("title: \"") else {
                continue;
            };
            let title = title.trim_end_matches(['"', ',']);
            // Deliberate: the TUI names both API versions when the service is a different
            // version, instead of the desktop's general "do not match" for an unexpected answer.
            if title == "The app and the background service do not match" {
                continue;
            }
            assert!(
                here.contains(title),
                "desktop finding missing from the TUI: {title:?}"
            );
        }
    }

    #[test]
    fn a_read_failure_is_the_only_finding() {
        let failure = Failure {
            title: "BlueRoute's background service is not running".to_owned(),
            help: "Start it.".to_owned(),
        };
        let findings = diagnose(&View::Failed(failure), true);
        assert_eq!(findings.len(), 1);
        assert_eq!(
            findings[0].title,
            "BlueRoute's background service is not running"
        );
    }
}
