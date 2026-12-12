//! Styled content for each view, built from daemon records only. Wording follows the desktop
//! app: plain words in the default view, identifiers only in a device's details and under
//! Diagnostics. Actions are single keys (see `actions`); the trust commands the desktop app does
//! not offer either stay shell commands.
use blueroute_client::{ClientError, ClientErrorKind};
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

/// "  l   Leave this network": a key the view acts on.
fn key_hint(key: &str, text: &str) -> Line<'static> {
    Line::from(vec![
        Span::raw("  "),
        Span::styled(
            format!("{key:<6}"),
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::raw(text.to_owned()),
    ])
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

fn device_line(node: &NodeSummary, selected: bool) -> Line<'static> {
    let color = reachability_color(node.reachability);
    let dot = if node.reachability == Reachability::Unreachable {
        "○ "
    } else {
        "● "
    };
    let line = Line::from(vec![
        Span::styled(
            if selected { "▸ " } else { "  " },
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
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
    ]);
    if selected {
        line.style(Style::new().bg(Color::Indexed(236)))
    } else {
        line
    }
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

/// What the Network view's keys may act on: in a network or not, and whether a retry is useful.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct NetworkFacts {
    pub(crate) in_network: bool,
    pub(crate) retry: bool,
}

pub(crate) fn network_facts(status: &DaemonStatus, link: Option<&ClientLinkState>) -> NetworkFacts {
    let in_network = status.current_network.is_some();
    NetworkFacts {
        in_network,
        retry: in_network && link.is_some_and(|link| client_link(link).1),
    }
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
            lines.extend(
                nodes
                    .iter()
                    .take(DEVICE_PREVIEW)
                    .map(|node| device_line(node, false)),
            );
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

    lines.push(heading("Actions"));
    if retry {
        lines.push(key_hint("t", "Try connecting again"));
    }
    lines.push(key_hint("l", "Leave this network"));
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

    lines.push(heading("Actions"));
    lines.push(key_hint("c", "Start a network"));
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

/// This computer first, then the others; the Devices view lists and selects in this order.
pub(crate) fn ordered_devices(mut nodes: Vec<NodeSummary>) -> Vec<NodeSummary> {
    nodes.sort_by_key(|node| node.reachability != Reachability::Local);
    nodes.truncate(MAX_ROWS);
    nodes
}

/// The Devices view over `ordered_devices`, with the selected row marked.
pub(crate) fn devices(ordered: &[NodeSummary], selected: usize) -> Text<'static> {
    let mut lines = Vec::new();
    if ordered.is_empty() {
        lines.push(Line::from(vec![Span::raw("  "), muted("None yet")]));
    } else {
        lines.extend(
            ordered
                .iter()
                .enumerate()
                .map(|(index, node)| device_line(node, index == selected)),
        );
    }
    lines.push(Line::default());
    lines.push(heading("Actions"));
    lines.push(key_hint("Enter", "Details of the selected device"));
    lines.push(key_hint("e", "Rename this computer"));
    lines.push(Line::default());
    lines.push(heading("In a shell"));
    lines.push(command(
        "Admit one",
        "blueroute peer enroll NODE_ID FINGERPRINT",
    ));
    lines.push(command("Remove one", "blueroute peer forget NODE_ID"));
    Text::from(lines)
}

fn yes_no(value: Option<bool>) -> Span<'static> {
    match value {
        Some(true) => Span::styled("yes", Style::new().fg(GOOD)),
        Some(false) => Span::raw("no"),
        None => muted("not reported"),
    }
}

/// One device in full: how it is reached, what it reports about itself, and its identifiers.
/// For this computer, the key fingerprint another computer's owner compares when enrolling it.
pub(crate) fn device_details(node: &NodeSummary, fingerprint: Option<&str>) -> Text<'static> {
    let local = node.reachability == Reachability::Local;
    let color = reachability_color(node.reachability);
    let mut lines = vec![
        Line::from(Span::styled(
            name(&node.name),
            Style::new().add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled("● ", Style::new().fg(color)),
            Span::styled(reachability_text(node.reachability), Style::new().fg(color)),
        ]),
        Line::default(),
    ];
    if let Some(facts) = &node.reported {
        lines.push(heading("It reports"));
        lines.push(row(
            "BlueRoute",
            vec![Span::raw(safe_field(&facts.software_version))],
        ));
        lines.push(row(
            "Can host",
            vec![yes_no(facts.capabilities.can_host_pan())],
        ));
        lines.push(row(
            "Can join",
            vec![yes_no(facts.capabilities.can_join_pan())],
        ));
        lines.push(Line::default());
    }
    lines.push(heading("Technical details"));
    lines.push(row("Device ID", vec![Span::raw(node.id.to_string())]));
    if local {
        let value = fingerprint.map_or_else(
            || muted("not reported"),
            |print| Span::raw(safe_field(print)),
        );
        lines.push(row("Key", vec![value]));
        lines.push(Line::from(vec![
            Span::raw("  "),
            muted("Another computer's owner compares this key before admitting this one."),
        ]));
    }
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

/// Why a view could not be read: a service of another version is told apart from a stopped one.
pub(crate) fn failed(error: &ClientError) -> Text<'static> {
    match error {
        ClientError::IncompatibleVersion { client, server } => unexpected_or(
            "BlueRoute's service is a different version from this program",
            &format!(
                "Update both together (service API {server}, this program {client}); press r to \
                 retry."
            ),
        ),
        _ => offline(error.kind()),
    }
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
        assert!(text.contains("l     Leave this network"), "{text}");
        // A host has no link to a host, and nothing to retry.
        assert!(!text.contains("Connection to the host"));
        assert!(!text.contains("Try connecting again") && !text.contains("Start a network"));
        let facts = network_facts(&status(Some(id), HealthLevel::Healthy), None);
        assert_eq!(
            facts,
            NetworkFacts {
                in_network: true,
                retry: false
            }
        );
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
        assert!(!up.contains("Try connecting again"));
        assert!(up.contains("Not reported"));
        let waiting = joined(ClientLinkState::Waiting {
            attempt: 2,
            retry_in_seconds: 4,
        });
        assert!(waiting.contains("trying again in 4 s") && !waiting.contains("Try connecting"));
        let stuck = joined(ClientLinkState::NeedsAttention {
            reason: "no powered Bluetooth adapter\u{1b}[31m".to_owned(),
        });
        assert!(stuck.contains("Not connected: no powered Bluetooth adapter"));
        assert!(!stuck.contains('\u{1b}'), "terminal controls are escaped");
        assert!(stuck.contains("t     Try connecting again"));
        assert!(joined(ClientLinkState::GaveUp { attempts: 8 }).contains("Try connecting again"));
        let facts = network_facts(
            &status(Some(id), HealthLevel::Degraded),
            Some(&ClientLinkState::GaveUp { attempts: 8 }),
        );
        assert!(facts.in_network && facts.retry);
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
        assert!(text.contains("c     Start a network"));
        assert!(!network_facts(&ready, None).in_network);
        assert!(text.contains("Join") && text.contains("not available yet"));
        assert!(text.contains("Remembered networks") && text.contains("Local Lab"));
        assert!(!text.contains("Leave this network"));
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
    fn devices_list_this_computer_first_mark_the_selection_and_offer_actions() {
        let ordered = ordered_devices(vec![
            node(2, "droog3", Reachability::Unreachable),
            node(1, "kawa", Reachability::Local),
        ]);
        let text = plain(&devices(&ordered, 1));
        let kawa = text.find("kawa").unwrap();
        assert!(kawa < text.find("droog3").unwrap(), "{text}");
        assert!(text.contains("▸ ○ droog3") && text.contains("Not reachable right now"));
        assert!(
            text.contains("  ● kawa"),
            "only the selected row is marked: {text}"
        );
        assert!(text.contains("Enter Details") && text.contains("e     Rename this computer"));
        assert!(text.contains("blueroute peer enroll NODE_ID FINGERPRINT"));
        assert!(text.contains("blueroute peer forget NODE_ID"));
        assert!(plain(&devices(&[], 0)).contains("None yet"));
        assert!(!text.contains("reports BlueRoute"));

        // Another computer's own claimed version is shown, labelled as its report.
        let mut host = node(3, "Device 03030303", Reachability::DirectLink);
        host.reported = Some(blueroute_protocol::ReportedFacts {
            software_version: "0.2.0".to_owned(),
            capabilities: NodeCapabilities::default(),
        });
        let text = plain(&devices(
            &[node(1, "kawa", Reachability::Local), host.clone()],
            0,
        ));
        assert!(
            text.contains("Connected directly  · reports BlueRoute 0.2.0"),
            "{text}"
        );
        assert_eq!(
            ordered_devices(
                (0..40)
                    .map(|n| node(n, "d", Reachability::DirectLink))
                    .collect()
            )
            .len(),
            MAX_ROWS
        );

        // Details: the other computer's own report and its full identifier, but no key.
        let details = plain(&device_details(&host, Some("ab")));
        assert!(details.contains("It reports") && details.contains("BlueRoute     0.2.0"));
        assert!(details.contains("Can host      not reported"), "{details}");
        assert!(details.contains(&NodeId::from_bytes([3; 16]).to_string()));
        assert!(!details.contains("Key"));
    }

    #[test]
    fn this_computers_details_show_its_key_for_comparison() {
        let kawa = node(1, "kawa", Reachability::Local);
        let print = "cd".repeat(32);
        let details = plain(&device_details(&kawa, Some(&print)));
        assert!(details.contains("This computer"));
        assert!(
            details.contains(&format!("Key           {print}")),
            "{details}"
        );
        assert!(!details.contains("It reports"));
        assert!(plain(&device_details(&kawa, None)).contains("Key           not reported"));
    }

    #[test]
    fn a_service_of_another_version_is_not_called_stopped() {
        let text = plain(&failed(&ClientError::IncompatibleVersion {
            client: ApiVersion { major: 1, minor: 9 },
            server: ApiVersion { major: 1, minor: 8 },
        }));
        assert!(text.contains("different version"), "{text}");
        assert!(text.contains("service API 1.8, this program 1.9"));
        assert!(!text.contains("not running"));
    }

    #[test]
    fn diagnostics_keep_their_text_and_offline_views_say_what_to_do() {
        let text = diagnostics("API: 1.8\nLocal capabilities:\n  Host: yes");
        assert_eq!(plain(&text), "API: 1.8\nLocal capabilities:\n  Host: yes");
        assert!(plain(&offline(ClientErrorKind::Unavailable)).contains("press r to retry"));
    }
}
