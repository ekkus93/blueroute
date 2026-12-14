//! The four pages, laid out like the desktop app (Network, Devices, Diagnose, Settings): cards
//! with a title, plain-language rows and status badges, and buttons the focus moves between.
//! A page is built as full-width lines so it scrolls as one; each focusable thing records the
//! line it sits on. Wording follows the desktop app; identifiers stay in device details and the
//! Diagnose page's technical details.
use std::collections::BTreeSet;

use blueroute_core::{CapabilitySource, HealthLevel, NodeId, Reachability};
use blueroute_protocol::platform_check::{ActionAvailability, PlatformIssue};
use blueroute_protocol::{ClientLinkState, NodeSummary};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::Screen;
use crate::diagnose::{GENERAL_TIPS, diagnose};
use crate::diagnostics::{format_diagnostics, safe_field};
use crate::snapshot::{Snapshot, View};

pub(crate) const ACCENT: Color = Color::Cyan;
pub(crate) const GOOD: Color = Color::Green;
pub(crate) const WARN: Color = Color::Yellow;
pub(crate) const BAD: Color = Color::Red;
pub(crate) const MUTED: Color = Color::DarkGray;
/// Background of the focused row.
const FOCUS_ROW: Color = Color::Indexed(236);

/// Devices shown on the Network page; "See all" opens the rest.
const DEVICE_PREVIEW: usize = 4;

/// Something on a page the focus can rest on and Enter activates.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Target {
    StartNetwork,
    Leave,
    Retry,
    SeeAllDevices,
    Device(NodeId),
    CheckAgain,
    Tip(usize),
    SaveBundle,
    TechnicalDetails,
    Rename,
}

/// What a page needs besides the daemon's view.
pub(crate) struct PageContext<'a> {
    pub(crate) view: &'a View,
    pub(crate) lost_contact: bool,
    pub(crate) focus: Option<&'a Target>,
    /// Expanded disclosures (tips, technical details).
    pub(crate) expanded: &'a BTreeSet<Target>,
    pub(crate) saving_bundle: bool,
    pub(crate) saved_bundle: Option<&'a str>,
}

pub(crate) struct Page {
    pub(crate) lines: Vec<Line<'static>>,
    /// Focusable things in reading order, with the line each starts on.
    pub(crate) targets: Vec<(Target, usize)>,
}

// --- badges and wording -------------------------------------------------------------------

fn health_text(health: HealthLevel) -> &'static str {
    match health {
        HealthLevel::Healthy => "Working well",
        HealthLevel::Degraded => "Working, with problems",
        HealthLevel::Reconnecting => "Reconnecting…",
        HealthLevel::Error => "Not working",
    }
}

fn health_color(health: HealthLevel) -> Color {
    match health {
        HealthLevel::Healthy => GOOD,
        HealthLevel::Degraded | HealthLevel::Reconnecting => WARN,
        HealthLevel::Error => BAD,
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
        Reachability::Unreachable => WARN,
    }
}

/// "● Working well": a coloured dot and its words.
fn badge(text: impl Into<String>, color: Color) -> Vec<Span<'static>> {
    vec![
        Span::styled("● ", Style::new().fg(color)),
        Span::styled(text.into(), Style::new().fg(color)),
    ]
}

fn muted(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().fg(MUTED))
}

fn bold(text: impl Into<String>) -> Span<'static> {
    Span::styled(text.into(), Style::new().add_modifier(Modifier::BOLD))
}

/// The network's member count, or "not reported" when the daemon gave none: never a guessed zero
/// (P11-002).
fn device_count(count: Option<u32>) -> String {
    match count {
        Some(1) => "1 device".to_owned(),
        Some(count) => format!("{count} devices"),
        None => "devices not reported".to_owned(),
    }
}

fn issue_text(issue: PlatformIssue) -> &'static str {
    match issue {
        PlatformIssue::AdapterMissingOrDisabled => {
            "Bluetooth is turned off or no Bluetooth adapter was found. Turn Bluetooth on, or plug \
             in an adapter."
        }
        PlatformIssue::AdapterUnverified => {
            "BlueRoute could not yet confirm that Bluetooth is working on this computer."
        }
        PlatformIssue::PanClientUnsupported => {
            "This computer's Bluetooth cannot join a BlueRoute network."
        }
        PlatformIssue::PanHostUnsupported => {
            "This computer's Bluetooth cannot start a BlueRoute network."
        }
        PlatformIssue::PanClientUnverified => {
            "BlueRoute has not yet confirmed that this computer can join a network."
        }
        PlatformIssue::PanHostUnverified => {
            "BlueRoute has not yet confirmed that this computer can start a network."
        }
        PlatformIssue::NetworkBackendUnsupported => {
            "The network manager on this computer is not one BlueRoute can use yet."
        }
        PlatformIssue::NetworkBackendUnverified => {
            "BlueRoute has not yet confirmed which network manager this computer uses."
        }
        PlatformIssue::DaemonDegraded => {
            "The BlueRoute background service is running but reports a problem."
        }
        PlatformIssue::DaemonHealthUnknown => {
            "The BlueRoute background service has not reported its health yet."
        }
        PlatformIssue::ProductionJoinUnavailable => {
            "Joining a network from this app is not available yet. This is a planned feature."
        }
    }
}

fn availability(value: ActionAvailability) -> Vec<Span<'static>> {
    match value {
        ActionAvailability::PrerequisitesObserved => badge("Ready", GOOD),
        ActionAvailability::Blocked => badge("Not available on this computer", BAD),
        ActionAvailability::Unknown => badge("Checking…", MUTED),
    }
}

/// A joined client's link, as the desktop app's badge and detail.
fn link_badge(link: &ClientLinkState) -> (Vec<Span<'static>>, Option<String>) {
    match link {
        ClientLinkState::Connecting { .. } => (badge("Connecting", ACCENT), None),
        ClientLinkState::Waiting {
            retry_in_seconds, ..
        } => (
            badge("Retrying", ACCENT),
            Some(format!(
                "Could not reach the computer that runs this network. Trying again in \
                 {retry_in_seconds} seconds."
            )),
        ),
        ClientLinkState::Established => (badge("Connected", GOOD), None),
        ClientLinkState::NeedsAttention { reason }
            if reason == blueroute_protocol::HOST_CLOSED_NETWORK_REASON =>
        {
            (
                badge("Network closed", WARN),
                Some(
                    "The computer that runs this network closed it. Choose \"Leave this \
                     network\" to finish."
                        .to_owned(),
                ),
            )
        }
        ClientLinkState::NeedsAttention { reason } => (
            badge("Needs attention", WARN),
            Some(format!("Not connected: {}", safe_field(reason))),
        ),
        ClientLinkState::GaveUp { .. } => (
            badge("Stopped trying", BAD),
            Some(
                "Could not reach the computer that runs this network, so BlueRoute stopped \
                 trying. You are still part of the network."
                    .to_owned(),
            ),
        ),
    }
}

fn limit_source(source: &CapabilitySource) -> &'static str {
    match source {
        CapabilitySource::ConservativeDefault => "BlueRoute's cautious default",
        CapabilitySource::Configured => "set by your administrator",
        CapabilitySource::Measured => "measured on this computer",
        CapabilitySource::Discovered => "reported by this computer's Bluetooth",
    }
}

// --- layout ---------------------------------------------------------------------------------

/// One piece of a card.
enum Item {
    /// Wrapped text.
    Text(Vec<Span<'static>>),
    /// A label on the left and a badge on the right, optionally focusable.
    Row {
        target: Option<Target>,
        label: Vec<Span<'static>>,
        trailing: Vec<Span<'static>>,
    },
    /// Buttons side by side; `None` is shown but cannot be chosen.
    Buttons(Vec<(Option<Target>, String)>),
    /// A disclosure: its title is focusable; its body shows when expanded.
    Disclosure {
        target: Target,
        title: String,
        body: Vec<Vec<Span<'static>>>,
    },
    Blank,
}

struct Builder<'a> {
    /// Width of the text inside a card's borders and padding.
    inner: usize,
    focus: Option<&'a Target>,
    expanded: &'a BTreeSet<Target>,
    lines: Vec<Line<'static>>,
    targets: Vec<(Target, usize)>,
}

fn width(spans: &[Span<'_>]) -> usize {
    spans.iter().map(Span::width).sum()
}

/// Greedy word wrap that keeps each word's style; a word longer than the width is split.
/// Leading spaces become a hanging indent repeated on every line.
fn wrap(mut spans: Vec<Span<'static>>, max: usize) -> Vec<Vec<Span<'static>>> {
    let indent = spans.first().map_or(0, |span| {
        span.content.chars().take_while(|ch| *ch == ' ').count()
    });
    if indent > 0 && indent < max {
        let first = spans.remove(0);
        let rest: String = first.content.chars().skip(indent).collect();
        if !rest.is_empty() {
            spans.insert(0, Span::styled(rest, first.style));
        }
        return wrap_words(spans, max - indent)
            .into_iter()
            .map(|line| {
                let mut indented = vec![Span::raw(" ".repeat(indent))];
                indented.extend(line);
                indented
            })
            .collect();
    }
    wrap_words(spans, max)
}

fn wrap_words(spans: Vec<Span<'static>>, max: usize) -> Vec<Vec<Span<'static>>> {
    let max = max.max(1);
    let mut lines = vec![Vec::new()];
    let mut used = 0;
    for span in spans {
        let style = span.style;
        for (index, word) in span.content.split(' ').enumerate() {
            let space = index > 0;
            let mut word: String = word.to_owned();
            loop {
                let word_width = Span::raw(word.as_str()).width();
                let gap = usize::from(space && used > 0);
                if used + gap + word_width <= max {
                    let line = lines.last_mut().expect("at least one line");
                    if gap == 1 {
                        line.push(Span::styled(" ", style));
                    }
                    line.push(Span::styled(word.clone(), style));
                    used += gap + word_width;
                    break;
                }
                if used > 0 {
                    lines.push(Vec::new());
                    used = 0;
                    continue;
                }
                // Longer than a whole line: split it.
                let head: String = word.chars().take(max).collect();
                let rest: String = word.chars().skip(max).collect();
                lines
                    .last_mut()
                    .expect("at least one line")
                    .push(Span::styled(head, style));
                lines.push(Vec::new());
                word = rest;
            }
        }
    }
    if lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

impl Builder<'_> {
    fn focused(&self, target: &Target) -> bool {
        self.focus == Some(target)
    }

    fn border(&self, left: &str, title: Option<&str>, right: &str) -> Line<'static> {
        let style = Style::new().fg(MUTED);
        let total = self.inner + 2;
        match title {
            Some(title) => {
                let title = format!(" {title} ");
                let fill = total.saturating_sub(1 + Span::raw(title.as_str()).width());
                Line::from(vec![
                    Span::styled(format!("{left}─"), style),
                    Span::styled(title, Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)),
                    Span::styled(format!("{}{right}", "─".repeat(fill)), style),
                ])
            }
            None => Line::from(Span::styled(
                format!("{left}{}{right}", "─".repeat(total)),
                style,
            )),
        }
    }

    /// One content line inside the card's borders, padded to the full width.
    fn content(&mut self, mut spans: Vec<Span<'static>>, background: Option<Color>) {
        let pad = self.inner.saturating_sub(width(&spans));
        spans.push(Span::raw(" ".repeat(pad)));
        if let Some(color) = background {
            spans = spans
                .into_iter()
                .map(|span| {
                    let style = span.style.bg(color);
                    span.style(style)
                })
                .collect();
        }
        let edge = Span::styled("│", Style::new().fg(MUTED));
        let mut line = vec![edge.clone(), Span::raw(" ")];
        line.extend(spans);
        line.extend([Span::raw(" "), edge]);
        self.lines.push(Line::from(line));
    }

    fn card(&mut self, title: &str, items: Vec<Item>) {
        self.lines.push(self.border("╭", Some(title), "╮"));
        for item in items {
            self.item(item);
        }
        self.lines.push(self.border("╰", None, "╯"));
    }

    fn item(&mut self, item: Item) {
        match item {
            Item::Blank => self.content(Vec::new(), None),
            Item::Text(spans) => {
                for line in wrap(spans, self.inner) {
                    self.content(line, None);
                }
            }
            Item::Row {
                target,
                label,
                trailing,
            } => {
                let focused = target.as_ref().is_some_and(|target| self.focused(target));
                let marker = if target.is_some() {
                    Span::styled(
                        if focused { "▸ " } else { "  " },
                        Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
                    )
                } else {
                    Span::raw("")
                };
                let mut spans = vec![marker];
                spans.extend(label);
                let gap = self
                    .inner
                    .saturating_sub(width(&spans) + width(&trailing))
                    .max(2);
                spans.push(Span::raw(" ".repeat(gap)));
                spans.extend(trailing);
                if let Some(target) = target {
                    self.targets.push((target, self.lines.len()));
                }
                // A row too wide for the card wraps rather than spilling past the border.
                let rows = if width(&spans) <= self.inner {
                    vec![spans]
                } else {
                    wrap(spans, self.inner)
                };
                for row in rows {
                    self.content(row, focused.then_some(FOCUS_ROW));
                }
            }
            Item::Buttons(buttons) => {
                let mut spans = Vec::new();
                for (index, (target, label)) in buttons.into_iter().enumerate() {
                    if index > 0 {
                        spans.push(Span::raw("  "));
                    }
                    let style = match &target {
                        None => Style::new().fg(MUTED),
                        Some(target) if self.focused(target) => Style::new()
                            .fg(Color::Black)
                            .bg(ACCENT)
                            .add_modifier(Modifier::BOLD),
                        Some(_) => Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
                    };
                    spans.push(Span::styled(format!("[ {label} ]"), style));
                    if let Some(target) = target {
                        self.targets.push((target, self.lines.len()));
                    }
                }
                self.content(spans, None);
            }
            Item::Disclosure {
                target,
                title,
                body,
            } => {
                let open = self.expanded.contains(&target);
                let label = vec![bold(title)];
                let arrow = vec![muted(if open { "▴" } else { "▾" })];
                self.item(Item::Row {
                    target: Some(target),
                    label,
                    trailing: arrow,
                });
                if open {
                    for paragraph in body {
                        let mut indented = vec![Span::raw("  ")];
                        indented.extend(paragraph);
                        for line in wrap(indented, self.inner) {
                            self.content(line, None);
                        }
                    }
                }
            }
        }
    }
}

// --- pages ----------------------------------------------------------------------------------

/// Build `screen` at `columns` wide (the whole body area).
pub(crate) fn build(screen: Screen, context: &PageContext<'_>, columns: u16) -> Page {
    let mut builder = Builder {
        inner: usize::from(columns).saturating_sub(4).max(10),
        focus: context.focus,
        expanded: context.expanded,
        lines: Vec::new(),
        targets: Vec::new(),
    };
    match (screen, context.view) {
        (Screen::Diagnose, _) => diagnose_page(&mut builder, context),
        (_, View::Loading) => {
            builder.card(screen.title(), vec![Item::Text(vec![muted("Loading…")])])
        }
        (_, View::Failed(failure)) => builder.card(
            screen.title(),
            vec![
                Item::Text(vec![Span::styled(
                    failure.title.clone(),
                    Style::new().fg(WARN).add_modifier(Modifier::BOLD),
                )]),
                Item::Text(vec![Span::raw(failure.help.clone())]),
            ],
        ),
        (Screen::Network, View::Ready(snapshot)) => network_page(&mut builder, snapshot),
        (Screen::Devices, View::Ready(snapshot)) => devices_page(&mut builder, snapshot),
        (Screen::Settings, View::Ready(snapshot)) => settings_page(&mut builder, snapshot),
    }
    Page {
        lines: builder.lines,
        targets: builder.targets,
    }
}

fn device_row(node: &NodeSummary) -> Item {
    let local = node.reachability == Reachability::Local;
    let dot = if node.reachability == Reachability::Unreachable {
        "○ "
    } else {
        "● "
    };
    let mut label = vec![
        Span::styled(dot, Style::new().fg(reachability_color(node.reachability))),
        bold(safe_field(node.name.as_str())),
    ];
    if local {
        label.push(muted("  This computer"));
    }
    let trailing = if local {
        Vec::new()
    } else {
        badge(
            reachability_text(node.reachability),
            reachability_color(node.reachability),
        )
    };
    Item::Row {
        target: Some(Target::Device(node.id)),
        label,
        trailing,
    }
}

fn network_page(builder: &mut Builder<'_>, snapshot: &Snapshot) {
    let health = snapshot.status.health;
    let Some((name, member_count)) = snapshot
        .current_network()
        .map(|network| (network.name.clone(), Some(network.member_count)))
        .or_else(|| {
            // In a network whose record could not be read: still show it, by ID, with no count.
            snapshot.status.current_network.map(|id| {
                let name = blueroute_core::DisplayName::new(format!("Network {id}"))
                    .unwrap_or_else(|_| blueroute_core::DisplayName::new("Network").unwrap());
                (name, None)
            })
        })
    else {
        return not_in_network(builder, snapshot);
    };

    let mut chips = badge(health_text(health), health_color(health));
    chips.push(Span::raw("   "));
    chips.extend(badge(device_count(member_count), MUTED));
    builder.card(
        "Your network",
        vec![
            Item::Text(vec![Span::styled(
                safe_field(name.as_str()),
                Style::new().add_modifier(Modifier::BOLD).fg(Color::White),
            )]),
            Item::Text(chips),
            Item::Blank,
            Item::Buttons(vec![(Some(Target::Leave), "Leave this network".to_owned())]),
        ],
    );

    if let Some(link) = &snapshot.link {
        let (badge, detail) = link_badge(link);
        let mut items = vec![Item::Text(badge)];
        if let Some(detail) = detail {
            items.push(Item::Text(vec![muted(detail)]));
        }
        if snapshot.can_retry() {
            items.push(Item::Blank);
            items.push(Item::Buttons(vec![(
                Some(Target::Retry),
                "Try connecting again".to_owned(),
            )]));
        }
        builder.card("Connection to the host", items);
    }

    let mut items = device_items(snapshot, "No other devices are shown yet.", DEVICE_PREVIEW);
    items.push(Item::Blank);
    items.push(Item::Buttons(vec![(
        Some(Target::SeeAllDevices),
        "See all".to_owned(),
    )]));
    builder.card("Devices", items);
}

fn not_in_network(builder: &mut Builder<'_>, snapshot: &Snapshot) {
    let platform = snapshot.platform();
    let can_create = platform.create == ActionAvailability::PrerequisitesObserved;
    builder.card(
        "Get started",
        vec![
            Item::Text(vec![Span::styled(
                "No network yet",
                Style::new().add_modifier(Modifier::BOLD).fg(Color::White),
            )]),
            Item::Blank,
            Item::Buttons(vec![
                (
                    can_create.then_some(Target::StartNetwork),
                    "Start a network".to_owned(),
                ),
                (None, "Join a nearby network".to_owned()),
            ]),
        ],
    );

    let adapter = match snapshot
        .status
        .capabilities
        .adapter_usable
        .as_ref()
        .map(|fact| fact.value)
    {
        None => badge("Not confirmed yet", MUTED),
        Some(true) => badge("On", GOOD),
        Some(false) => badge("Off or missing", BAD),
    };
    let health = snapshot.status.health;
    let row = |label: &str, trailing| Item::Row {
        target: None,
        label: vec![Span::raw(label.to_owned())],
        trailing,
    };
    let mut items = vec![
        row("Bluetooth", adapter),
        row("Start a network", availability(platform.create)),
        row("Join a network", badge("Coming soon", MUTED)),
        row(
            "BlueRoute service",
            badge(health_text(health), health_color(health)),
        ),
    ];
    let issues: Vec<PlatformIssue> = platform
        .issues
        .into_iter()
        .filter(|issue| *issue != PlatformIssue::ProductionJoinUnavailable)
        .collect();
    if !issues.is_empty() {
        items.push(Item::Blank);
        for issue in issues {
            items.push(Item::Text(vec![Span::styled(
                format!("⚠ {}", issue_text(issue)),
                Style::new().fg(WARN),
            )]));
        }
    }
    builder.card("This computer", items);
}

fn devices_page(builder: &mut Builder<'_>, snapshot: &Snapshot) {
    let items = device_items(snapshot, "No other devices yet", usize::MAX);
    builder.card("Devices", items);
}

/// Up to `limit` device rows, or why there are none.
fn device_items(snapshot: &Snapshot, empty: &'static str, limit: usize) -> Vec<Item> {
    match &snapshot.devices {
        None => vec![Item::Text(vec![muted("Not reported")])],
        Some(devices) if devices.is_empty() => vec![Item::Text(vec![muted(empty)])],
        Some(devices) => devices.iter().take(limit).map(device_row).collect(),
    }
}

fn diagnose_page(builder: &mut Builder<'_>, context: &PageContext<'_>) {
    let findings = diagnose(context.view, context.lost_contact);
    let mut items = Vec::new();
    if matches!(context.view, View::Loading) {
        items.push(Item::Text(vec![muted("Checking…")]));
    } else if findings.is_empty() {
        items.push(Item::Text(vec![Span::styled(
            "✓ No problems found",
            Style::new().fg(GOOD).add_modifier(Modifier::BOLD),
        )]));
        items.push(Item::Text(vec![muted(
            "BlueRoute has not reported any problems.",
        )]));
    } else {
        for (index, finding) in findings.into_iter().enumerate() {
            if index > 0 {
                items.push(Item::Blank);
            }
            items.push(Item::Text(vec![Span::styled(
                format!("⚠ {}.", finding.title),
                Style::new().fg(WARN).add_modifier(Modifier::BOLD),
            )]));
            items.push(Item::Text(vec![Span::raw("  "), muted(finding.help)]));
        }
    }
    items.push(Item::Blank);
    items.push(Item::Buttons(vec![(
        Some(Target::CheckAgain),
        "Check again".to_owned(),
    )]));
    builder.card("What BlueRoute noticed", items);

    let tips = GENERAL_TIPS
        .iter()
        .enumerate()
        .map(|(index, (title, help))| Item::Disclosure {
            target: Target::Tip(index),
            title: (*title).to_owned(),
            body: vec![vec![muted(*help)]],
        })
        .collect();
    builder.card("Other things to try", tips);

    let mut bundle = vec![Item::Text(vec![muted(
        "A file to attach to a bug report, with IDs, names, addresses and keys replaced. Read \
         it before you share it.",
    )])];
    if let Some(path) = context.saved_bundle {
        bundle.push(Item::Text(vec![
            muted("Saved  "),
            Span::raw(safe_field(path)),
        ]));
    }
    bundle.push(Item::Blank);
    bundle.push(Item::Buttons(vec![(
        (!context.saving_bundle).then_some(Target::SaveBundle),
        if context.saving_bundle {
            "Saving…"
        } else {
            "Save to Downloads"
        }
        .to_owned(),
    )]));
    builder.card("Support bundle", bundle);

    if let View::Ready(snapshot) = context.view {
        builder.card(
            "Technical details",
            vec![Item::Disclosure {
                target: Target::TechnicalDetails,
                title: "Show technical details".to_owned(),
                body: technical(snapshot),
            }],
        );
    }
}

fn tri(value: Option<bool>) -> &'static str {
    match value {
        None => "not confirmed yet",
        Some(true) => "yes",
        Some(false) => "no",
    }
}

fn technical(snapshot: &Snapshot) -> Vec<Vec<Span<'static>>> {
    let caps = &snapshot.status.capabilities;
    let pair = |label: &str, value: String| vec![muted(format!("{label}: ")), Span::raw(value)];
    let mut lines = vec![
        pair(
            "This computer's ID",
            snapshot
                .status
                .local_node
                .map_or_else(|| "not assigned".to_owned(), |id| id.to_string()),
        ),
        pair(
            "Current network ID",
            snapshot
                .status
                .current_network
                .map_or_else(|| "none".to_owned(), |id| id.to_string()),
        ),
        pair(
            "Bluetooth adapter",
            tri(caps.adapter_usable.as_ref().map(|fact| fact.value)).to_owned(),
        ),
        pair("Can start a network", tri(caps.can_host_pan()).to_owned()),
        pair("Can join a network", tri(caps.can_join_pan()).to_owned()),
    ];
    for node in snapshot.devices() {
        lines.push(pair(&safe_field(node.name.as_str()), node.id.to_string()));
    }
    if let Some(diagnostics) = &snapshot.diagnostics {
        lines.push(Vec::new());
        lines.extend(
            format_diagnostics(diagnostics)
                .lines()
                .map(|line| vec![Span::raw(line.to_owned())]),
        );
    }
    lines
}

fn settings_page(builder: &mut Builder<'_>, snapshot: &Snapshot) {
    let name = snapshot.local_device().map_or_else(
        || muted("Name not reported yet"),
        |node| bold(safe_field(node.name.as_str())),
    );
    builder.card(
        "This computer",
        vec![
            Item::Text(vec![name]),
            Item::Blank,
            Item::Buttons(vec![(Some(Target::Rename), "Rename".to_owned())]),
        ],
    );

    let limit = match &snapshot.status.capabilities.connection_policy_ceiling {
        None => vec![Item::Text(vec![bold("Not reported")])],
        Some(fact) => vec![
            Item::Text(vec![bold(fact.value.to_string())]),
            Item::Text(badge(limit_source(&fact.source), MUTED)),
        ],
    };
    builder.card("Connection limit", limit);

    let current = snapshot.status.current_network;
    let items = if snapshot.networks.is_empty() {
        vec![Item::Text(vec![muted("No remembered networks")])]
    } else {
        snapshot
            .networks
            .iter()
            .map(|network| Item::Row {
                target: None,
                label: vec![Span::raw(safe_field(network.name.as_str()))],
                trailing: if Some(network.id) == current {
                    badge("Current", GOOD)
                } else {
                    Vec::new()
                },
            })
            .collect()
    };
    builder.card("Remembered networks", items);
}

/// A device in full, like the desktop app's device window.
pub(crate) fn device_details(node: &NodeSummary, fingerprint: Option<&str>) -> Vec<Line<'static>> {
    let local = node.reachability == Reachability::Local;
    let online = node.reachability != Reachability::Unreachable;
    let mut lines = vec![
        Line::from(bold(safe_field(node.name.as_str()))),
        Line::from(if local {
            badge("This computer", ACCENT)
        } else if online {
            badge("Online", GOOD)
        } else {
            badge("Offline", WARN)
        }),
        Line::default(),
    ];
    let pair =
        |label: &str, value: Span<'static>| Line::from(vec![muted(format!("{label:<22}")), value]);
    if !local {
        lines.push(pair(
            "Connection",
            Span::raw(reachability_text(node.reachability)),
        ));
        lines.push(Line::default());
    }
    lines.push(Line::from(Span::styled(
        "Technical details",
        Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
    )));
    lines.push(pair("Device ID", Span::raw(node.id.to_string())));
    if local && let Some(print) = fingerprint {
        lines.push(pair("Key fingerprint", Span::raw(safe_field(print))));
    }
    if !local && let Some(facts) = &node.reported {
        let reported = |value: Option<bool>| {
            Span::raw(match value {
                None => "Not reported",
                Some(true) => "Yes",
                Some(false) => "No",
            })
        };
        let caps = &facts.capabilities;
        lines.push(pair(
            "BlueRoute version",
            Span::raw(safe_field(&facts.software_version)),
        ));
        lines.push(pair(
            "Bluetooth adapter",
            reported(caps.adapter_usable.as_ref().map(|fact| fact.value)),
        ));
        lines.push(pair("Can start a network", reported(caps.can_host_pan())));
        lines.push(pair("Can join a network", reported(caps.can_join_pan())));
        lines.push(Line::from(muted("Reported by this device.")));
    }
    lines
}

/// The text of lines as plain characters, for tests.
#[cfg(test)]
pub(crate) fn plain(lines: &[Line<'_>]) -> String {
    lines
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
    use super::*;
    use crate::snapshot::fixtures::{hosting, node, observed, ready};
    use crate::snapshot::{Failure, Snapshot};

    fn build_page(screen: Screen, view: &View, focus: Option<&Target>) -> Page {
        build(
            screen,
            &PageContext {
                view,
                lost_contact: false,
                focus,
                expanded: &BTreeSet::new(),
                saving_bundle: false,
                saved_bundle: None,
            },
            80,
        )
    }

    fn ready_view(snapshot: Snapshot) -> View {
        View::Ready(Box::new(snapshot))
    }

    fn targets(page: &Page) -> Vec<Target> {
        page.targets
            .iter()
            .map(|(target, _)| target.clone())
            .collect()
    }

    #[test]
    fn every_line_fits_the_width_inside_borders() {
        let view = ready_view(hosting());
        let page = build_page(Screen::Network, &view, Some(&Target::Leave));
        for line in &page.lines {
            assert_eq!(line.width(), 80, "{}", plain(std::slice::from_ref(line)));
        }
        assert!(plain(&page.lines).starts_with("╭─ Your network ─"));
    }

    #[test]
    fn in_a_network_the_page_shows_it_and_offers_leave_and_all_devices() {
        let view = ready_view(hosting());
        let page = build_page(Screen::Network, &view, Some(&Target::Leave));
        let text = plain(&page.lines);
        assert!(
            text.contains("Rig") && text.contains("● Working well"),
            "{text}"
        );
        assert!(text.contains("● 2 devices"));
        assert!(text.contains("[ Leave this network ]") && text.contains("[ See all ]"));
        assert!(text.contains("● lab-pc") && text.contains("Connected directly"));
        assert!(!text.contains("Connection to the host") && !text.contains("Start a network"));
        assert_eq!(
            targets(&page),
            [
                Target::Leave,
                Target::Device(NodeId::from_bytes([1; 16])),
                Target::Device(NodeId::from_bytes([2; 16])),
                Target::SeeAllDevices,
            ]
        );
    }

    #[test]
    fn a_network_whose_record_cannot_be_read_shows_no_guessed_device_count() {
        let mut snapshot = hosting();
        snapshot.networks.clear();
        let page = build_page(Screen::Network, &ready_view(snapshot), Some(&Target::Leave));
        let text = plain(&page.lines);
        assert!(text.contains("● devices not reported"), "{text}");
        assert!(!text.contains("0 devices"), "{text}");
        assert!(text.contains("[ Leave this network ]"), "{text}");
    }

    #[test]
    fn a_joined_client_sees_its_link_and_a_retry_only_after_it_stopped() {
        let mut snapshot = hosting();
        snapshot.link = Some(ClientLinkState::Established);
        let view = ready_view(snapshot.clone());
        let text = plain(&build_page(Screen::Network, &view, None).lines);
        assert!(text.contains("Connection to the host") && text.contains("● Connected"));
        assert!(!text.contains("Try connecting again"));
        snapshot.link = Some(ClientLinkState::GaveUp { attempts: 25 });
        let view = ready_view(snapshot);
        let page = build_page(Screen::Network, &view, None);
        let text = plain(&page.lines);
        assert!(text.contains("● Stopped trying") && text.contains("still part of"));
        assert!(targets(&page).contains(&Target::Retry));
    }

    #[test]
    fn outside_a_network_start_is_offered_only_when_ready() {
        let view = ready_view(ready());
        let page = build_page(Screen::Network, &view, None);
        let text = plain(&page.lines);
        assert!(text.contains("No network yet"));
        assert!(text.contains("[ Start a network ]") && text.contains("[ Join a nearby network ]"));
        assert!(text.contains("Bluetooth") && text.contains("● On"));
        assert!(text.contains("● Ready") && text.contains("● Coming soon"));
        assert_eq!(
            targets(&page),
            [Target::StartNetwork],
            "Join is shown, not offered"
        );

        let mut off = ready();
        off.status.capabilities.adapter_usable = observed(false);
        let view = ready_view(off);
        let page = build_page(Screen::Network, &view, None);
        let text = plain(&page.lines);
        assert!(text.contains("● Off or missing") && text.contains("⚠ Bluetooth is turned off"));
        assert!(targets(&page).is_empty());
        assert!(!text.contains("Joining a network from this app"));
    }

    #[test]
    fn the_focused_button_and_row_are_marked() {
        let view = ready_view(hosting());
        let lab_pc = Target::Device(NodeId::from_bytes([2; 16]));
        let page = build_page(Screen::Devices, &view, Some(&lab_pc));
        let text = plain(&page.lines);
        assert!(text.contains("▸ ● lab-pc"), "{text}");
        assert!(text.contains("  ● home-pc  This computer"));
    }

    #[test]
    fn diagnose_shows_findings_tips_bundle_and_folded_details() {
        let mut snapshot = hosting();
        snapshot.devices = Some(vec![
            node(1, "home-pc", Reachability::Local),
            node(2, "lab-pc", Reachability::Unreachable),
        ]);
        let view = ready_view(snapshot);
        let page = build_page(Screen::Diagnose, &view, None);
        let text = plain(&page.lines);
        assert!(
            text.contains("⚠ lab-pc can't be reached right now."),
            "{text}"
        );
        assert!(text.contains("[ Check again ]") && text.contains("[ Save to Downloads ]"));
        assert!(text.contains("Bluetooth driver or firmware problems"));
        assert!(!text.contains("Update your system"), "tips start folded");
        assert!(!text.contains("This computer's ID"), "details start folded");
        assert_eq!(targets(&page)[0], Target::CheckAgain);

        let mut expanded = BTreeSet::new();
        expanded.insert(Target::Tip(2));
        expanded.insert(Target::TechnicalDetails);
        let page = build(
            Screen::Diagnose,
            &PageContext {
                view: &view,
                lost_contact: false,
                focus: None,
                expanded: &expanded,
                saving_bundle: true,
                saved_bundle: Some("/home/me/Downloads/b.json"),
            },
            80,
        );
        let text = plain(&page.lines);
        assert!(text.contains("Update your system") && text.contains("This computer's ID"));
        assert!(text.contains("[ Saving… ]") && text.contains("/home/me/Downloads/b.json"));
        assert!(
            !targets(&page).contains(&Target::SaveBundle),
            "one save at a time"
        );

        let view = ready_view(ready());
        assert!(plain(&page_lines(Screen::Diagnose, &view)).contains("✓ No problems found"));
    }

    fn page_lines(screen: Screen, view: &View) -> Vec<Line<'static>> {
        build_page(screen, view, None).lines
    }

    #[test]
    fn settings_show_the_name_limit_and_remembered_networks() {
        let mut snapshot = hosting();
        snapshot.status.capabilities.connection_policy_ceiling = Some(blueroute_core::Sourced {
            value: 4,
            source: CapabilitySource::ConservativeDefault,
        });
        let view = ready_view(snapshot);
        let page = build_page(Screen::Settings, &view, None);
        let text = plain(&page.lines);
        assert!(text.contains("home-pc") && text.contains("[ Rename ]"));
        assert!(text.contains("4") && text.contains("BlueRoute's cautious default"));
        assert!(text.contains("Rig") && text.contains("● Current"));
        assert_eq!(targets(&page), [Target::Rename]);
    }

    #[test]
    fn a_failed_read_says_why_on_every_page() {
        let view = View::Failed(Failure {
            title: "BlueRoute's background service is not running".to_owned(),
            help: "Start it.".to_owned(),
        });
        for screen in Screen::ALL {
            assert!(plain(&page_lines(screen, &view)).contains("is not running"));
        }
    }

    #[test]
    fn details_follow_the_desktop_device_window() {
        let print = "cd".repeat(32);
        let home_pc = node(1, "home-pc", Reachability::Local);
        let text = plain(&device_details(&home_pc, Some(&print)));
        assert!(text.contains("● This computer") && text.contains(&print));
        assert!(!text.contains("Connection"));
        let mut host = node(3, "lab-pc", Reachability::DirectLink);
        host.reported = Some(blueroute_protocol::ReportedFacts {
            software_version: "0.2.0".to_owned(),
            capabilities: blueroute_core::NodeCapabilities::default(),
        });
        let text = plain(&device_details(&host, Some(&print)));
        assert!(text.contains("● Online") && text.contains("Connected directly"));
        assert!(text.contains("0.2.0") && text.contains("Reported by this device."));
        assert!(!text.contains(&print), "only this computer's key is shown");
    }

    #[test]
    fn wrapping_keeps_words_and_splits_only_overlong_ones() {
        let lines = wrap(vec![Span::raw("alpha beta gamma")], 11);
        assert_eq!(
            lines
                .iter()
                .map(|line| line.iter().map(|s| s.content.as_ref()).collect::<String>())
                .collect::<Vec<_>>(),
            ["alpha beta", "gamma"]
        );
        let lines = wrap(vec![Span::raw("x".repeat(25))], 10);
        assert_eq!(lines.len(), 3);
        let lines = wrap(vec![Span::raw("  "), Span::raw("one two three")], 9);
        let text: Vec<String> = lines
            .iter()
            .map(|line| line.iter().map(|s| s.content.as_ref()).collect())
            .collect();
        assert_eq!(text, ["  one two", "  three"]);
    }
}
