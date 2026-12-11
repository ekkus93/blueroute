//! Styled content for each view, built from daemon records only. Wording follows the desktop
//! app: plain words in the default view, identifiers only under Diagnostics. Actions are shell
//! commands, because a full-screen terminal cannot host the password prompt they need
//! (maintainer decision, 2026-11-12).
use blueroute_client::ClientErrorKind;
use blueroute_core::{HealthLevel, NetworkId, Reachability};
use blueroute_protocol::{ClientLinkState, DaemonStatus, NetworkSummary, NodeSummary};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};

use crate::diagnostics::safe_field;

pub(crate) const ACCENT: Color = Color::Cyan;
pub(crate) const GOOD: Color = Color::Green;
pub(crate) const WARN: Color = Color::Yellow;
pub(crate) const BAD: Color = Color::Red;
pub(crate) const MUTED: Color = Color::DarkGray;

/// At most this many devices are listed on the Network view; the Devices view lists them all.
const DEVICE_PREVIEW: usize = 4;
const MAX_ROWS: usize = 32;
/// Width of the label column in "label  value" rows.
const LABEL: usize = 14;

fn muted(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(MUTED))
}

fn heading(text: &str) -> Line<'static> {
    Line::from(Span::styled(
        text.to_owned(),
        Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
    ))
}

/// "  Label         blueroute …": the command stands out so it can be copied.
fn command(label: &str, command: &str) -> Line<'static> {
    Line::from(vec![
        Span::raw("  "),
        muted(format!("{label:<LABEL$}")),
        Span::styled(command.to_owned(), Style::new().fg(ACCENT)),
    ])
}

fn row(label: &str, value: Vec<Span<'static>>) -> Line<'static> {
    let mut spans = vec![Span::raw("  "), muted(format!("{label:<LABEL$}"))];
    spans.extend(value);
    Line::from(spans)
}

fn name(value: &impl ToString) -> String {
    safe_field(&value.to_string())
}

pub(crate) fn health_text(health: HealthLevel) -> &'static str {
    match health {
        HealthLevel::Healthy => "Working well",
        HealthLevel::Degraded => "Working, with problems",
        HealthLevel::Reconnecting => "Reconnecting…",
        HealthLevel::Error => "Not working",
    }
}

pub(crate) fn health_color(health: HealthLevel) -> Color {
    match health {
        HealthLevel::Healthy => GOOD,
        HealthLevel::Degraded | HealthLevel::Reconnecting => WARN,
        HealthLevel::Error => BAD,
    }
}

fn health(health: HealthLevel) -> Vec<Span<'static>> {
    let color = health_color(health);
    vec![
        Span::styled("● ", Style::new().fg(color)),
        Span::styled(health_text(health), Style::new().fg(color)),
    ]
}

fn device_count(count: u32) -> String {
    if count == 1 {
        "1 device".to_owned()
    } else {
        format!("{count} devices")
    }
}

fn reachability_text(reachability: Reachability) -> &'static str {
    match reachability {
        Reachability::Local => "This computer",
        Reachability::DirectLink => "Connected directly",
        Reachability::SamePanSegment => "Connected nearby",
        Reachability::Routed => "Connected through another device",
        Reachability::Unreachable => "Not reachable right now",
    }
}

fn reachability_color(reachability: Reachability) -> Color {
    match reachability {
        Reachability::Local => ACCENT,
        Reachability::DirectLink | Reachability::SamePanSegment | Reachability::Routed => GOOD,
        Reachability::Unreachable => MUTED,
    }
}

fn device_line(node: &NodeSummary) -> Line<'static> {
    let color = reachability_color(node.reachability);
    let dot = if node.reachability == Reachability::Unreachable {
        "○ "
    } else {
        "● "
    };
    Line::from(vec![
        Span::raw("  "),
        Span::styled(dot, Style::new().fg(color)),
        Span::styled(
            format!("{:<24} ", name(&node.name)),
            Style::new().add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            reachability_text(node.reachability),
            Style::new().fg(if node.reachability == Reachability::Local {
                MUTED
            } else {
                color
            }),
        ),
        // That computer's own claim from its authenticated Hello, shown as such.
        muted(node.reported.as_ref().map_or_else(String::new, |facts| {
            format!(
                "  · reports BlueRoute {}",
                safe_field(&facts.software_version)
            )
        })),
    ])
}

/// A joined client's link to its host, and whether a retry command is worth offering.
fn client_link(link: &ClientLinkState) -> (Vec<Span<'static>>, bool) {
    let (color, text, retry) = match link {
        ClientLinkState::Connecting { .. } => (WARN, "Connecting…".to_owned(), false),
        ClientLinkState::Waiting {
            retry_in_seconds, ..
        } => (
            WARN,
            format!("Not reached; trying again in {retry_in_seconds} s"),
            false,
        ),
        ClientLinkState::Established => (GOOD, "Connected".to_owned(), false),
        ClientLinkState::NeedsAttention { reason } => {
            (BAD, format!("Not connected: {}", safe_field(reason)), true)
        }
        ClientLinkState::GaveUp { .. } => (BAD, "Stopped trying to reach it".to_owned(), true),
    };
    (
        vec![
            Span::styled("● ", Style::new().fg(color)),
            Span::styled(text, Style::new().fg(color)),
        ],
        retry,
    )
}

fn check(value: Option<bool>, yes: &str, no: &str, unknown: &str) -> Line<'static> {
    let (mark, color, text) = match value {
        Some(true) => ("✓ ", GOOD, yes),
        Some(false) => ("✗ ", BAD, no),
        None => ("? ", MUTED, unknown),
    };
    Line::from(vec![
        Span::raw("  "),
        Span::styled(mark, Style::new().fg(color).add_modifier(Modifier::BOLD)),
        Span::raw(text.to_owned()),
    ])
}

/// The Network view: the current network, or what is needed to start one.
pub(crate) fn network(
    status: &DaemonStatus,
    networks: &[NetworkSummary],
    nodes: Option<&[NodeSummary]>,
    link: Option<&ClientLinkState>,
) -> Text<'static> {
    let mut lines = Vec::new();
    let current = status
        .current_network
        .map(|id| (id, networks.iter().find(|network| network.id == id)));
    match current {
        Some((id, summary)) => in_network(&mut lines, status, id, summary, nodes, link),
        None => outside_network(&mut lines, status, networks),
    }
    Text::from(lines)
}

fn in_network(
    lines: &mut Vec<Line<'static>>,
    status: &DaemonStatus,
    id: NetworkId,
    summary: Option<&NetworkSummary>,
    nodes: Option<&[NodeSummary]>,
    link: Option<&ClientLinkState>,
) {
    lines.push(Line::from(muted("YOUR NETWORK")));
    let title = summary.map_or_else(|| format!("Network {id}"), |network| name(&network.name));
    lines.push(Line::from(Span::styled(
        title,
        Style::new().add_modifier(Modifier::BOLD),
    )));
    let mut chips = health(status.health);
    // Prefer the live device list; the recorded member count is only a fallback.
    let connected = match nodes {
        Some(nodes) => Some(
            nodes
                .iter()
                .filter(|node| {
                    !matches!(
                        node.reachability,
                        Reachability::Local | Reachability::Unreachable
                    )
                })
                .count(),
        ),
        None => summary.map(|network| network.member_count as usize),
    };
    if let Some(count) = connected {
        chips.push(muted("   ·   "));
        chips.push(Span::raw(format!("{count} connected")));
    }
    lines.push(Line::from(chips));
    lines.push(Line::default());

    let mut retry = false;
    if let Some(link) = link {
        lines.push(heading("Connection to the host"));
        let (spans, offer_retry) = client_link(link);
        lines.push(Line::from([vec![Span::raw("  ")], spans].concat()));
        retry = offer_retry;
        lines.push(Line::default());
    }

    lines.push(heading("Devices"));
    match nodes {
        None => lines.push(Line::from(vec![Span::raw("  "), muted("Not reported")])),
        Some([]) => lines.push(Line::from(vec![Span::raw("  "), muted("None yet")])),
        Some(nodes) => {
            lines.extend(nodes.iter().take(DEVICE_PREVIEW).map(device_line));
            if nodes.len() > DEVICE_PREVIEW {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    muted(format!(
                        "+{} more on the Devices view (2)",
                        nodes.len() - DEVICE_PREVIEW
                    )),
                ]));
            }
        }
    }
    lines.push(Line::default());

    lines.push(heading("Commands"));
    if retry {
        lines.push(command("Try again", "blueroute network reconnect"));
    }
    lines.push(command("Leave", "blueroute network leave"));
}

fn outside_network(
    lines: &mut Vec<Line<'static>>,
    status: &DaemonStatus,
    networks: &[NetworkSummary],
) {
    let capabilities = &status.capabilities;
    lines.push(Line::from(Span::styled(
        "No network yet",
        Style::new().add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(health(status.health)));
    lines.push(Line::default());

    lines.push(heading("This computer"));
    lines.push(check(
        capabilities.adapter_usable.as_ref().map(|fact| fact.value),
        "Bluetooth is on",
        "Bluetooth is off or missing",
        "Checking Bluetooth…",
    ));
    lines.push(check(
        capabilities.can_host_pan(),
        "Can start a network",
        "Cannot start a network",
        "Checking whether it can start a network…",
    ));
    lines.push(Line::default());

    lines.push(heading("Commands"));
    lines.push(command("Start", "blueroute network create NAME"));
    lines.push(row("Join", vec![muted("not available yet")]));

    if !networks.is_empty() {
        lines.push(Line::default());
        lines.push(heading("Remembered networks"));
        for network in networks.iter().take(MAX_ROWS) {
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::raw(name(&network.name)),
                muted(format!("  ·  {}", device_count(network.member_count))),
            ]));
        }
        if networks.len() > MAX_ROWS {
            lines.push(Line::from(vec![
                Span::raw("  "),
                muted(format!("+{} more", networks.len() - MAX_ROWS)),
            ]));
        }
    }
}

/// The Devices view: this computer, then the others, each with how it is reached.
pub(crate) fn devices(nodes: &[NodeSummary]) -> Text<'static> {
    let mut lines = Vec::new();
    let mut ordered: Vec<&NodeSummary> = nodes.iter().collect();
    ordered.sort_by_key(|node| node.reachability != Reachability::Local);
    if ordered.is_empty() {
        lines.push(Line::from(vec![Span::raw("  "), muted("None yet")]));
    } else {
        lines.extend(ordered.iter().take(MAX_ROWS).map(|node| device_line(node)));
        if ordered.len() > MAX_ROWS {
            lines.push(Line::from(vec![
                Span::raw("  "),
                muted(format!("+{} more", ordered.len() - MAX_ROWS)),
            ]));
        }
    }
    lines.push(Line::default());
    lines.push(heading("Commands"));
    lines.push(command("This computer", "blueroute peer local-key"));
    lines.push(command(
        "Admit one",
        "blueroute peer enroll NODE_ID FINGERPRINT",
    ));
    lines.push(command("Remove one", "blueroute peer forget NODE_ID"));
    Text::from(lines)
}

/// Diagnostics stay technical; top-level labels are set off so the sections are easy to scan.
pub(crate) fn diagnostics(plain: &str) -> Text<'static> {
    Text::from(
        plain
            .lines()
            .map(|line| match line.split_once(": ") {
                Some((label, value)) if !line.starts_with(' ') => Line::from(vec![
                    Span::styled(
                        format!("{label}: "),
                        Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(value.to_owned()),
                ]),
                _ if !line.starts_with(' ') && line.ends_with(':') => heading(line),
                _ => Line::from(line.to_owned()),
            })
            .collect::<Vec<_>>(),
    )
}

/// Why a view could not be read, and what to do.
pub(crate) fn offline(kind: ClientErrorKind) -> Text<'static> {
    let (title, help) = match kind {
        ClientErrorKind::Unavailable => (
            "BlueRoute's background service is not running",
            "Start blueroute.service; this view updates by itself, or press r to retry.",
        ),
        ClientErrorKind::Authorization => (
            "You do not have permission to read BlueRoute's state",
            "Ask your administrator to allow your account to use BlueRoute.",
        ),
        ClientErrorKind::Unsupported => (
            "The service does not support this view",
            "Update BlueRoute so the service and this program are the same version.",
        ),
        ClientErrorKind::AddressConflict => (
            "This network's addresses are already in use on this computer",
            "Another connection, such as a VPN, uses the same range (see `ip -4 route`).",
        ),
        ClientErrorKind::PeerAuthentication => (
            "The other computer could not be verified",
            "Compare its key with the one you recorded.",
        ),
        ClientErrorKind::Operational => (
            "Something went wrong reading BlueRoute's state",
            "Run `blueroute diagnostics show` for details, or press r to retry.",
        ),
    };
    unexpected_or(title, help)
}

/// A one-off problem with a title and a line of help.
pub(crate) fn unexpected_or(title: &str, help: &str) -> Text<'static> {
    Text::from(vec![
        Line::from(Span::styled(
            title.to_owned(),
            Style::new().fg(WARN).add_modifier(Modifier::BOLD),
        )),
        Line::from(help.to_owned()),
    ])
}

/// The text of a view as plain characters, for tests.
#[cfg(test)]
pub(crate) fn plain(text: &Text<'_>) -> String {
    text.lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use blueroute_core::{CapabilitySource, DisplayName, NodeCapabilities, NodeId, Sourced};
    use blueroute_protocol::ApiVersion;

    use super::*;

    fn status(network: Option<NetworkId>, health: HealthLevel) -> DaemonStatus {
        DaemonStatus {
            api_version: ApiVersion::CURRENT,
            local_node: Some(NodeId::from_bytes([7; 16])),
            current_network: network,
            health,
            capabilities: NodeCapabilities::default(),
        }
    }

    fn node(byte: u8, label: &str, reachability: Reachability) -> NodeSummary {
        NodeSummary {
            id: NodeId::from_bytes([byte; 16]),
            name: DisplayName::new(label).unwrap(),
            reachability,
            reported: None,
        }
    }

    fn lab(id: NetworkId) -> NetworkSummary {
        NetworkSummary {
            id,
            name: DisplayName::new("Local Lab").unwrap(),
            member_count: 2,
        }
    }

    #[test]
    fn in_a_network_it_shows_the_name_health_devices_and_how_to_leave() {
        let id = NetworkId::from_bytes([9; 16]);
        let nodes = [
            node(1, "kawa", Reachability::Local),
            node(2, "droog3", Reachability::DirectLink),
        ];
        let text = plain(&network(
            &status(Some(id), HealthLevel::Healthy),
            &[lab(id)],
            Some(&nodes),
            None,
        ));
        assert!(text.contains("Local Lab"), "{text}");
        assert!(
            text.contains("● Working well") && text.contains("1 connected"),
            "{text}"
        );
        assert!(text.contains("droog3") && text.contains("Connected directly"));
        assert!(text.contains("blueroute network leave"));
        // A host has no link to a host, and nothing to retry.
        assert!(!text.contains("Connection to the host"));
        assert!(!text.contains("reconnect") && !text.contains("network create"));
        // Identifiers stay on the Diagnostics view.
        assert!(!text.contains(&id.to_string()));
        assert!(!text.to_lowercase().contains("internet"));
    }

    #[test]
    fn a_joined_client_sees_its_link_and_a_retry_only_when_one_is_needed() {
        let id = NetworkId::from_bytes([9; 16]);
        let joined = |link: ClientLinkState| {
            plain(&network(
                &status(Some(id), HealthLevel::Degraded),
                &[lab(id)],
                None,
                Some(&link),
            ))
        };
        let up = joined(ClientLinkState::Established);
        assert!(up.contains("Connection to the host") && up.contains("● Connected"));
        assert!(!up.contains("network reconnect"));
        assert!(up.contains("Not reported"));
        let waiting = joined(ClientLinkState::Waiting {
            attempt: 2,
            retry_in_seconds: 4,
        });
        assert!(waiting.contains("trying again in 4 s") && !waiting.contains("reconnect"));
        let stuck = joined(ClientLinkState::NeedsAttention {
            reason: "no powered Bluetooth adapter\u{1b}[31m".to_owned(),
        });
        assert!(stuck.contains("Not connected: no powered Bluetooth adapter"));
        assert!(!stuck.contains('\u{1b}'), "terminal controls are escaped");
        assert!(stuck.contains("blueroute network reconnect"));
        assert!(joined(ClientLinkState::GaveUp { attempts: 8 }).contains("network reconnect"));
    }

    #[test]
    fn outside_a_network_it_shows_readiness_how_to_start_and_remembered_networks() {
        let mut ready = status(None, HealthLevel::Healthy);
        ready.capabilities.adapter_usable = Some(Sourced {
            value: true,
            source: CapabilitySource::Discovered,
        });
        let id = NetworkId::from_bytes([9; 16]);
        let text = plain(&network(&ready, &[lab(id)], None, None));
        assert!(text.contains("No network yet"));
        assert!(text.contains("✓ Bluetooth is on"));
        assert!(text.contains("? Checking whether it can start a network"));
        assert!(text.contains("blueroute network create NAME"));
        assert!(text.contains("Join") && text.contains("not available yet"));
        assert!(text.contains("Remembered networks") && text.contains("Local Lab"));
        assert!(!text.contains("network leave"));
        let mut off = status(None, HealthLevel::Error);
        off.capabilities.adapter_usable = Some(Sourced {
            value: false,
            source: CapabilitySource::Discovered,
        });
        let text = plain(&network(&off, &[], None, None));
        assert!(text.contains("✗ Bluetooth is off or missing") && text.contains("Not working"));
        assert!(!text.contains("Remembered networks"));
    }

    #[test]
    fn devices_list_this_computer_first_and_offer_the_trust_commands() {
        let text = plain(&devices(&[
            node(2, "droog3", Reachability::Unreachable),
            node(1, "kawa", Reachability::Local),
        ]));
        let kawa = text.find("kawa").unwrap();
        assert!(kawa < text.find("droog3").unwrap(), "{text}");
        assert!(text.contains("○ droog3") && text.contains("Not reachable right now"));
        assert!(text.contains("blueroute peer local-key"));
        assert!(text.contains("blueroute peer enroll NODE_ID FINGERPRINT"));
        assert!(text.contains("blueroute peer forget NODE_ID"));
        assert!(plain(&devices(&[])).contains("None yet"));
        assert!(!text.contains("reports BlueRoute"));

        // Another computer's own claimed version is shown, labelled as its report.
        let mut host = node(3, "Device 03030303", Reachability::DirectLink);
        host.reported = Some(blueroute_protocol::ReportedFacts {
            software_version: "0.2.0".to_owned(),
            capabilities: NodeCapabilities::default(),
        });
        let text = plain(&devices(&[node(1, "kawa", Reachability::Local), host]));
        assert!(
            text.contains("Connected directly  · reports BlueRoute 0.2.0"),
            "{text}"
        );
    }

    #[test]
    fn diagnostics_keep_their_text_and_offline_views_say_what_to_do() {
        let text = diagnostics("API: 1.8\nLocal capabilities:\n  Host: yes");
        assert_eq!(plain(&text), "API: 1.8\nLocal capabilities:\n  Host: yes");
        assert!(plain(&offline(ClientErrorKind::Unavailable)).contains("press r to retry"));
    }
}
