//! TUI state and drawing, kept free of I/O so every key, signal and size is testable with
//! Ratatui's `TestBackend`. Methods return whether the daemon should be re-read; the caller sends
//! that request to the loader thread and starts any request the user confirmed.
use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::PathBuf;

use blueroute_core::{DisplayName, NodeId, Reachability};
use blueroute_protocol::NodeSummary;
use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Tabs, Wrap};

use crate::Screen;
use crate::actions::{Action, Finished, Problem};
use crate::pages::{
    self, ACCENT, BAD, GOOD, MUTED, Page, PageContext, Target, WARN, device_details,
};
use crate::snapshot::{Snapshot, View};
use crate::watch::Signal;

/// Below this size the layout cannot fit, so only a short notice is drawn.
const MIN_WIDTH: u16 = 40;
const MIN_HEIGHT: u16 = 10;
/// Width used to list a page's targets before the first draw.
const DEFAULT_WIDTH: u16 = 80;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Link {
    #[default]
    Unknown,
    Connected,
    Disconnected,
}

/// What a typed name is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Purpose {
    Create,
    Rename,
}

impl Purpose {
    fn title(self) -> &'static str {
        match self {
            Self::Create => " Start a network ",
            Self::Rename => " Rename this computer ",
        }
    }

    fn field(self) -> &'static str {
        match self {
            Self::Create => "Network name",
            Self::Rename => "New name",
        }
    }

    fn confirm(self) -> &'static str {
        match self {
            Self::Create => "Start network",
            Self::Rename => "Rename",
        }
    }
}

/// A window over the page; it takes every key until closed.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Overlay {
    Help,
    /// A request that did not happen, and why; it stays until closed.
    Problem(Problem),
    Details(NodeId),
    ConfirmLeave,
    Input {
        purpose: Purpose,
        text: String,
        /// The current name, for rename: an unchanged name is not sent.
        original: String,
        error: Option<&'static str>,
    },
}

/// The line under the page: a request running, or how the last one ended.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Status {
    /// A request is running; `bundle` when it is saving a support bundle.
    Busy {
        text: String,
        bundle: bool,
    },
    Done(String),
    Failed(String),
}

pub(crate) struct App {
    screen: Screen,
    view: View,
    /// A read is in flight, so a burst of signals sends one request.
    loading: bool,
    /// A signal or finished request arrived during that read, so what it returns may predate it:
    /// one trailing read starts when it completes (see `on_loaded`).
    again: bool,
    link: Link,
    overlay: Option<Overlay>,
    /// The focused target on each page, by identity so a refresh keeps it.
    focus: [Option<Target>; 4],
    expanded: BTreeSet<Target>,
    status: Option<Status>,
    /// A request the user confirmed, for the caller to start (see `take_action`).
    queued: Option<Action>,
    saved_bundle: Option<String>,
    bundle_folder: Option<PathBuf>,
    quit: bool,
    /// First page line shown, and whether the next draw should bring the focus into view.
    top: Cell<u16>,
    follow: Cell<bool>,
    /// The page area at the last draw.
    page_width: Cell<u16>,
    page_height: Cell<u16>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::Network,
            view: View::Loading,
            loading: false,
            again: false,
            link: Link::Unknown,
            overlay: None,
            focus: Default::default(),
            expanded: BTreeSet::new(),
            status: None,
            queued: None,
            saved_bundle: None,
            bundle_folder: crate::actions::bundle_folder(),
            quit: false,
            top: Cell::new(0),
            follow: Cell::new(true),
            page_width: Cell::new(DEFAULT_WIDTH),
            page_height: Cell::new(20),
        }
    }
}

fn index(screen: Screen) -> usize {
    Screen::ALL
        .iter()
        .position(|candidate| *candidate == screen)
        .unwrap_or(0)
}

impl App {
    pub(crate) fn should_quit(&self) -> bool {
        self.quit
    }

    pub(crate) fn start(&mut self) -> bool {
        self.request()
    }

    /// Ask for a fresh read unless one is already running.
    fn request(&mut self) -> bool {
        if self.loading {
            self.again = true;
            false
        } else {
            self.loading = true;
            true
        }
    }

    fn snapshot(&self) -> Option<&Snapshot> {
        match &self.view {
            View::Ready(snapshot) => Some(snapshot),
            _ => None,
        }
    }

    fn page(&self, screen: Screen, columns: u16, focus: Option<&Target>) -> Page {
        pages::build(
            screen,
            &PageContext {
                view: &self.view,
                lost_contact: self.link == Link::Disconnected,
                focus,
                expanded: &self.expanded,
                saving_bundle: self.saving_bundle(),
                saved_bundle: self.saved_bundle.as_deref(),
            },
            columns,
        )
    }

    fn targets_on(&self, screen: Screen) -> Vec<Target> {
        self.page(screen, self.page_width.get(), None)
            .targets
            .into_iter()
            .map(|(target, _)| target)
            .collect()
    }

    /// The focused target, falling back to the page's first one.
    fn focused(&self) -> Option<Target> {
        let targets = self.targets_on(self.screen);
        self.focus[index(self.screen)]
            .clone()
            .filter(|target| targets.contains(target))
            .or_else(|| targets.first().cloned())
    }

    fn move_focus(&mut self, forward: bool) {
        let targets = self.targets_on(self.screen);
        if targets.is_empty() {
            return;
        }
        let current = self
            .focused()
            .and_then(|focus| targets.iter().position(|target| *target == focus));
        let next = match (current, forward) {
            (None, _) => 0,
            (Some(at), true) => (at + 1).min(targets.len() - 1),
            (Some(at), false) => at.saturating_sub(1),
        };
        self.focus[index(self.screen)] = Some(targets[next].clone());
        self.follow.set(true);
    }

    fn select(&mut self, screen: Screen) -> bool {
        if screen != self.screen {
            self.screen = screen;
            self.top.set(0);
            self.follow.set(true);
        }
        // Every visit re-reads the daemon.
        self.request()
    }

    fn step(&mut self, forward: bool) -> bool {
        let count = Screen::ALL.len();
        let at = index(self.screen);
        let next = if forward {
            (at + 1) % count
        } else {
            (at + count - 1) % count
        };
        self.select(Screen::ALL[next])
    }

    fn scroll_by(&self, lines: i32) {
        let page = self.page(self.screen, self.page_width.get(), None);
        let max = u16::try_from(page.lines.len())
            .unwrap_or(u16::MAX)
            .saturating_sub(self.page_height.get());
        let top = i32::from(self.top.get()) + lines;
        self.top
            .set(u16::try_from(top.max(0)).unwrap_or(u16::MAX).min(max));
        self.follow.set(false);
    }

    pub(crate) fn on_key(&mut self, key: KeyEvent) -> bool {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return false;
        }
        if let Some(overlay) = self.overlay.take() {
            self.overlay = self.on_overlay_key(overlay, key);
            return false;
        }
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                false
            }
            KeyCode::Char('1' | 'n') => self.select(Screen::Network),
            KeyCode::Char('2' | 'd') => self.select(Screen::Devices),
            KeyCode::Char('3' | 'g') => self.select(Screen::Diagnose),
            KeyCode::Char('4' | 's') => self.select(Screen::Settings),
            KeyCode::Right => self.step(true),
            KeyCode::Left => self.step(false),
            KeyCode::Char('r') => self.request(),
            KeyCode::Char('h' | '?') => {
                self.overlay = Some(Overlay::Help);
                false
            }
            KeyCode::Tab | KeyCode::Down | KeyCode::Char('j') => {
                self.move_focus(true);
                false
            }
            KeyCode::BackTab | KeyCode::Up | KeyCode::Char('k') => {
                self.move_focus(false);
                false
            }
            KeyCode::Enter | KeyCode::Char(' ') => match self.focused() {
                Some(target) => self.activate(target),
                None => false,
            },
            KeyCode::PageDown => {
                self.scroll_by(10);
                false
            }
            KeyCode::PageUp => {
                self.scroll_by(-10);
                false
            }
            KeyCode::Home => {
                self.top.set(0);
                self.follow.set(false);
                false
            }
            // Esc clears a finished request's message, and does nothing else.
            KeyCode::Esc => {
                if self.idle() {
                    self.status = None;
                }
                false
            }
            KeyCode::Char(letter) => self.shortcut(letter),
            _ => false,
        }
    }

    /// Letter shortcuts for the buttons, offered only where the button exists.
    fn shortcut(&mut self, letter: char) -> bool {
        let wanted = match letter {
            'l' => Target::Leave,
            'c' => Target::StartNetwork,
            't' => Target::Retry,
            'e' => Target::Rename,
            _ => return false,
        };
        let available = Screen::ALL
            .iter()
            .any(|screen| self.targets_on(*screen).contains(&wanted));
        if available {
            self.activate(wanted)
        } else {
            false
        }
    }

    /// Do what the focused thing does; returns whether to re-read the daemon.
    fn activate(&mut self, target: Target) -> bool {
        match target {
            Target::StartNetwork if self.idle() => {
                self.overlay = Some(Overlay::Input {
                    purpose: Purpose::Create,
                    text: String::new(),
                    original: String::new(),
                    error: None,
                });
                false
            }
            Target::Leave if self.idle() => {
                self.overlay = Some(Overlay::ConfirmLeave);
                false
            }
            Target::Retry => {
                self.start_action(Action::Retry);
                false
            }
            Target::Rename if self.idle() => {
                let current = self
                    .snapshot()
                    .and_then(Snapshot::local_device)
                    .map(|node| node.name.as_str().to_owned())
                    .unwrap_or_default();
                self.overlay = Some(Overlay::Input {
                    purpose: Purpose::Rename,
                    text: current.clone(),
                    original: current,
                    error: None,
                });
                false
            }
            Target::SeeAllDevices => self.select(Screen::Devices),
            Target::Device(id) => {
                self.overlay = Some(Overlay::Details(id));
                false
            }
            Target::CheckAgain => self.request(),
            Target::Tip(_) | Target::TechnicalDetails => {
                if !self.expanded.remove(&target) {
                    self.expanded.insert(target);
                }
                false
            }
            Target::SaveBundle => {
                match self.bundle_folder.clone() {
                    Some(folder) if self.idle() => self.start_action(Action::SaveBundle(folder)),
                    Some(_) => {}
                    None => {
                        self.status = Some(Status::Failed(
                            "No home folder to save into; run `blueroute diagnostics export`"
                                .to_owned(),
                        ));
                    }
                }
                false
            }
            // A request is running: one at a time.
            Target::StartNetwork | Target::Leave | Target::Rename => false,
        }
    }

    /// Handle a key while a window is open; returns the window to keep open, if any.
    fn on_overlay_key(&mut self, overlay: Overlay, key: KeyEvent) -> Option<Overlay> {
        match overlay {
            Overlay::Problem(_) => match key.code {
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char(' ' | 'q') => None,
                _ => Some(overlay),
            },
            Overlay::Help | Overlay::Details(_) => match key.code {
                KeyCode::Char('q') => {
                    self.quit = true;
                    None
                }
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('h' | '?' | ' ') => None,
                _ => Some(overlay),
            },
            Overlay::ConfirmLeave => match key.code {
                KeyCode::Char('y') | KeyCode::Enter => {
                    let name = self
                        .snapshot()
                        .and_then(Snapshot::current_network)
                        .map_or_else(
                            || "the network".to_owned(),
                            |network| network.name.as_str().to_owned(),
                        );
                    self.start_action(Action::Leave(name));
                    None
                }
                KeyCode::Char('n') | KeyCode::Esc => None,
                _ => Some(Overlay::ConfirmLeave),
            },
            Overlay::Input {
                purpose,
                mut text,
                original,
                error,
            } => {
                let keep = |text, error| {
                    Some(Overlay::Input {
                        purpose,
                        text,
                        original: original.clone(),
                        error,
                    })
                };
                match key.code {
                    KeyCode::Esc => None,
                    KeyCode::Enter if purpose == Purpose::Rename && text.trim() == original => {
                        keep(text, Some("That is already its name"))
                    }
                    KeyCode::Enter => match DisplayName::new(text.trim()) {
                        Ok(name) => {
                            self.start_action(match purpose {
                                Purpose::Create => Action::Create(name),
                                Purpose::Rename => Action::Rename(name),
                            });
                            None
                        }
                        Err(_) => {
                            let error = if text.trim().is_empty() {
                                "Type a name first"
                            } else {
                                "Use 1 to 64 characters, without control characters"
                            };
                            keep(text, Some(error))
                        }
                    },
                    KeyCode::Backspace => {
                        text.pop();
                        keep(text, None)
                    }
                    KeyCode::Char(ch) if !ch.is_control() => {
                        if text.chars().count() < DisplayName::MAX_CHARS {
                            text.push(ch);
                        }
                        keep(text, None)
                    }
                    _ => keep(text, error),
                }
            }
        }
    }

    fn idle(&self) -> bool {
        !matches!(self.status, Some(Status::Busy { .. }))
    }

    fn saving_bundle(&self) -> bool {
        matches!(self.status, Some(Status::Busy { bundle: true, .. }))
    }

    /// Queue a request unless one is already running.
    fn start_action(&mut self, action: Action) {
        if self.idle() {
            self.status = Some(Status::Busy {
                text: action.progress(),
                bundle: matches!(action, Action::SaveBundle(_)),
            });
            self.queued = Some(action);
        }
    }

    /// The request to start, if the user just confirmed one.
    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.queued.take()
    }

    /// Show how a request ended and re-read what it may have changed.
    pub(crate) fn on_finished(&mut self, finished: Finished) -> bool {
        if let Some(path) = finished.saved {
            self.saved_bundle = Some(path.display().to_string());
        }
        self.status = Some(match finished.outcome {
            Ok(text) => Status::Done(text),
            Err(problem) => {
                let line = format!("{}: {}", problem.heading, problem.title);
                self.overlay = Some(Overlay::Problem(problem));
                Status::Failed(line)
            }
        });
        self.request()
    }

    pub(crate) fn on_signal(&mut self, signal: Signal) -> bool {
        self.link = match signal {
            Signal::Connected | Signal::Changed => Link::Connected,
            Signal::Disconnected => Link::Disconnected,
        };
        // Re-read: fresh data after a change, or the explanation of what went away.
        self.request()
    }

    /// Show a finished read. True when something changed while it ran, so the caller must start
    /// one more read; any number of such changes make exactly one.
    pub(crate) fn on_loaded(&mut self, view: View) -> bool {
        self.loading = false;
        self.view = view;
        // A device window closes when its device is gone.
        if let Some(Overlay::Details(id)) = &self.overlay
            && self.device(*id).is_none()
        {
            self.overlay = None;
        }
        std::mem::take(&mut self.again) && self.request()
    }

    fn device(&self, id: NodeId) -> Option<&NodeSummary> {
        self.snapshot()?.devices().iter().find(|node| node.id == id)
    }

    /// The footer: how to move and choose, then the keys that always work.
    fn footer_keys(&self) -> Vec<(&'static str, &'static str)> {
        let mut keys = Vec::new();
        if !self.targets_on(self.screen).is_empty() {
            keys.extend([("Tab ↑↓", "move"), ("Enter", "choose")]);
        }
        keys.extend([
            ("←→ 1-4", "pages"),
            ("r", "refresh"),
            ("?", "help"),
            ("q", "quit"),
        ]);
        keys
    }
}

/// The service connection, shown at the right of the title bar while it is fine.
fn link_badge(link: Link) -> Line<'static> {
    match link {
        Link::Unknown => Line::from(Span::styled(" ◌ Connecting… ", Style::new().fg(MUTED))),
        Link::Connected => Line::from(vec![
            Span::styled(" ● ", Style::new().fg(GOOD)),
            Span::styled("Live ", Style::new().fg(MUTED)),
        ]),
        Link::Disconnected => Line::default(),
    }
}

/// Shown across the top while contact is lost, so a retained view is not taken as current
/// (WATCH-3). Fits the 40-column minimum.
const LOST: &str = "⚠ Reconnecting… view may be out of date";

const KEYS_HELP: [(&str, &str); 8] = [
    ("Tab, ↑↓", "move between buttons and rows"),
    ("Enter, Space", "choose"),
    ("←→, 1-4", "change page"),
    ("l c t e", "leave, start, retry, rename"),
    ("PgUp PgDn", "scroll"),
    ("r", "refresh"),
    ("Esc", "close a window or a message"),
    ("q, Ctrl-C", "quit"),
];

/// What each page is for, shown in its help window.
fn about(screen: Screen) -> &'static str {
    match screen {
        Screen::Network => {
            "BlueRoute lets nearby Linux computers share a small private network over Bluetooth, \
             with no Wi-Fi or router needed. One computer starts a network and the others join \
             it. Joining from this app is coming soon; for now, use the blueroute command."
        }
        Screen::Devices => {
            "The computers in your network and how each one is reached. Choose one for its \
             details."
        }
        Screen::Diagnose => {
            "What BlueRoute noticed, other things to try, and a support bundle: a file to attach \
             to a bug report, with IDs, names, Bluetooth addresses and keys replaced. Read it \
             before you share it."
        }
        Screen::Settings => {
            "The name is only what people see; this computer's identity never changes, so \
             networks and trusted devices are not affected by a rename. The connection limit is \
             how many computers can connect at once while this computer runs a network: a \
             setting, not a measured Bluetooth limit."
        }
    }
}

fn rounded() -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(MUTED))
}

fn key_spans(keys: &[(&str, &str)]) -> Line<'static> {
    let mut spans = vec![Span::raw(" ")];
    for (index, (key, action)) in keys.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(
            (*key).to_owned(),
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {action}"), Style::new().fg(MUTED)));
    }
    Line::from(spans)
}

pub(crate) fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        frame.render_widget(
            Paragraph::new("Terminal too small for BlueRoute; enlarge it or press q.")
                .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }
    let lost = app.link == Link::Disconnected;
    let [tabs, banner, body, status, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(u16::from(lost)),
        Constraint::Min(3),
        Constraint::Length(u16::from(app.status.is_some())),
        Constraint::Length(1),
    ])
    .areas(area);

    let titles = Screen::ALL.iter().enumerate().map(|(index, screen)| {
        Line::from(vec![
            Span::styled(format!("{} ", index + 1), Style::new().fg(MUTED)),
            Span::raw(screen.title()),
        ])
    });
    let mut title_bar = rounded()
        .title(Span::styled(
            " ◆ BlueRoute ",
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
        .title_top(link_badge(app.link).right_aligned());
    if app.loading {
        title_bar = title_bar.title_bottom(
            Line::from(Span::styled(" refreshing… ", Style::new().fg(MUTED))).right_aligned(),
        );
    }
    frame.render_widget(
        Tabs::new(titles)
            .select(index(app.screen))
            .divider(Span::styled("│", Style::new().fg(MUTED)))
            .highlight_style(
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT)
                    .add_modifier(Modifier::BOLD),
            )
            .block(title_bar),
        tabs,
    );
    if lost {
        frame.render_widget(
            Paragraph::new(LOST).style(
                Style::new()
                    .fg(Color::Black)
                    .bg(WARN)
                    .add_modifier(Modifier::BOLD),
            ),
            banner,
        );
    }

    // The page, scrolled so the focused thing stays in view after it moves.
    app.page_width.set(body.width);
    app.page_height.set(body.height);
    let focus = app.focused();
    let page = app.page(app.screen, body.width, focus.as_ref());
    let height = body.height;
    let lines = u16::try_from(page.lines.len()).unwrap_or(u16::MAX);
    let mut top = app.top.get().min(lines.saturating_sub(height));
    if app.follow.get() {
        let line = page
            .targets
            .iter()
            .find(|(target, _)| Some(target) == focus.as_ref())
            .map(|(_, line)| u16::try_from(*line).unwrap_or(u16::MAX));
        if let Some(line) = line {
            if line < top.saturating_add(1) {
                top = line.saturating_sub(1);
            } else if line.saturating_add(2) > top.saturating_add(height) {
                top = line.saturating_add(2).saturating_sub(height);
            }
        }
        app.follow.set(false);
    }
    app.top.set(top);
    frame.render_widget(Paragraph::new(page.lines).scroll((top, 0)), body);

    if let Some(line) = &app.status {
        let (mark, color, text) = match line {
            Status::Busy { text, .. } => ("◌ ", ACCENT, text),
            Status::Done(text) => ("✓ ", GOOD, text),
            Status::Failed(text) => ("✗ ", BAD, text),
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!(" {mark}"),
                    Style::new().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(text.clone(), Style::new().fg(color)),
            ])),
            status,
        );
    }
    frame.render_widget(Paragraph::new(key_spans(&app.footer_keys())), footer);

    if let Some(overlay) = &app.overlay {
        draw_overlay(frame, app, overlay, area);
    }
}

fn window(title: &str) -> Block<'static> {
    rounded()
        .border_style(Style::new().fg(ACCENT))
        .title(Span::styled(
            title.to_owned(),
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
        .padding(ratatui::widgets::Padding::horizontal(1))
}

/// A dialog's buttons: cancel (Esc), and the highlighted one Enter chooses.
fn buttons(cancel: &str, confirm: Option<&str>) -> Line<'static> {
    let mut spans = vec![
        Span::styled(
            format!("[ {cancel} ]"),
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Esc", Style::new().fg(MUTED)),
    ];
    if let Some(confirm) = confirm {
        spans.push(Span::raw("    "));
        spans.push(Span::styled(
            format!("[ {confirm} ]"),
            Style::new()
                .fg(Color::Black)
                .bg(ACCENT)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(" Enter", Style::new().fg(MUTED)));
    }
    Line::from(spans)
}

fn draw_overlay(frame: &mut Frame, app: &App, overlay: &Overlay, area: Rect) {
    let (title, lines, width) = match overlay {
        Overlay::Problem(problem) => {
            let mut lines = vec![
                Line::from(Span::styled(
                    problem.title.clone(),
                    Style::new().fg(BAD).add_modifier(Modifier::BOLD),
                )),
                Line::default(),
            ];
            lines.extend(
                problem
                    .help
                    .split('\n')
                    .map(|part| Line::from(part.to_owned())),
            );
            lines.push(Line::default());
            lines.push(buttons("Close", None));
            (format!(" {} ", problem.heading), lines, 72)
        }
        Overlay::Help => {
            let mut lines: Vec<Line> = vec![Line::from(about(app.screen)), Line::default()];
            lines.extend(KEYS_HELP.iter().map(|(key, action)| {
                Line::from(vec![
                    Span::styled(
                        format!("{key:<14}"),
                        Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(*action),
                ])
            }));
            (format!(" {} ", app.screen.title()), lines, 66)
        }
        Overlay::Details(id) => {
            let Some(node) = app.device(*id) else {
                return;
            };
            let fingerprint = app.snapshot().and_then(Snapshot::fingerprint);
            let mut lines = device_details(node, fingerprint);
            lines.push(Line::default());
            lines.push(buttons("Close", None));
            let wide = node.reachability == Reachability::Local && fingerprint.is_some();
            (" Device ".to_owned(), lines, if wide { 92 } else { 66 })
        }
        Overlay::ConfirmLeave => (
            " Leave this network? ".to_owned(),
            vec![
                Line::from("Other devices lose their connection through this computer."),
                Line::default(),
                buttons("Cancel", Some("Yes, leave")),
            ],
            66,
        ),
        Overlay::Input {
            purpose,
            text,
            original,
            error,
        } => {
            let unchanged = *purpose == Purpose::Rename && text.trim() == original;
            let mut lines = vec![
                Line::from(Span::styled(purpose.field(), Style::new().fg(MUTED))),
                Line::from(vec![
                    Span::styled(
                        crate::diagnostics::safe_field(text),
                        Style::new().add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("█", Style::new().fg(ACCENT)),
                ]),
                Line::default(),
            ];
            if let Some(error) = error {
                lines.push(Line::from(Span::styled(*error, Style::new().fg(BAD))));
            }
            lines.push(buttons("Cancel", (!unchanged).then_some(purpose.confirm())));
            (purpose.title().to_owned(), lines, 60)
        }
    };
    let inner = usize::from(width.min(area.width).saturating_sub(4).max(1));
    let rows: usize = lines
        .iter()
        .map(|line| line.width().max(1).div_ceil(inner))
        .sum();
    let height = u16::try_from(rows + 2).unwrap_or(u16::MAX);
    let popup = centered(area, width, height);
    frame.render_widget(Clear, popup);
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(window(&title)),
        popup,
    );
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::snapshot::Failure;
    use crate::snapshot::fixtures::{hosting, node, ready};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn render(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..buffer.area.height {
            for x in 0..buffer.area.width {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        text
    }

    fn loaded(snapshot: Snapshot) -> App {
        let mut app = App::default();
        app.start();
        app.on_loaded(View::Ready(Box::new(snapshot)));
        app
    }

    fn type_text(app: &mut App, text: &str) {
        for ch in text.chars() {
            app.on_key(key(KeyCode::Char(ch)));
        }
    }

    #[test]
    fn it_starts_by_reading_and_shows_the_network_page_when_it_arrives() {
        let mut app = App::default();
        assert!(app.start());
        assert!(!app.request(), "one read at a time");
        let text = render(&app, 100, 24);
        assert!(text.contains("Loading…") && text.contains("Connecting…"));
        app.on_loaded(View::Ready(Box::new(hosting())));
        let text = render(&app, 100, 24);
        assert!(text.contains("Your network") && text.contains("Rig"));
        for title in ["1 Network", "2 Devices", "3 Diagnose", "4 Settings"] {
            assert!(text.contains(title), "{title}");
        }
        assert!(text.contains("Tab ↑↓ move") && text.contains("Enter choose"));
    }

    #[test]
    fn tab_moves_between_buttons_and_enter_chooses() {
        let mut app = loaded(hosting());
        // The first button has the focus.
        assert_eq!(app.focused(), Some(Target::Leave));
        app.on_key(key(KeyCode::Enter));
        assert!(render(&app, 100, 24).contains("Leave this network?"));
        app.on_key(key(KeyCode::Esc));
        assert_eq!(app.take_action(), None);
        // Down to lab-pc's row and its details.
        app.on_key(key(KeyCode::Tab));
        app.on_key(key(KeyCode::Down));
        app.on_key(key(KeyCode::Enter));
        let text = render(&app, 100, 30);
        assert!(
            text.contains(" Device ") && text.contains("● Online"),
            "{text}"
        );
        app.on_key(key(KeyCode::Esc));
        // "See all" goes to the Devices page.
        app.on_key(key(KeyCode::Down));
        assert_eq!(app.focused(), Some(Target::SeeAllDevices));
        app.loading = false;
        assert!(app.on_key(key(KeyCode::Enter)));
        assert_eq!(app.screen, Screen::Devices);
    }

    // CCR-R2-03: the window shown for a pending leave, as rendered, claims the commit only.
    #[test]
    fn a_pending_leave_window_says_committed_and_never_that_computers_were_told() {
        let mut app = loaded(hosting());
        app.on_key(key(KeyCode::Char('l')));
        app.on_key(key(KeyCode::Char('y')));
        let leave = app.take_action().unwrap();
        app.on_finished(
            leave.failure_for_tests(blueroute_client::ClientErrorKind::LeaveCleanupPending),
        );
        let text = render(&app, 100, 30);
        assert!(text.contains("cleanup is not finished"), "{text}");
        assert!(text.contains("committed"), "{text}");
        assert!(!text.contains("told"), "{text}");
    }

    #[test]
    fn leave_asks_first_runs_once_and_reports_how_it_ended() {
        let mut app = loaded(hosting());
        app.on_key(key(KeyCode::Char('l')));
        app.on_key(key(KeyCode::Char('n')));
        assert_eq!(app.take_action(), None);
        app.on_key(key(KeyCode::Char('l')));
        app.on_key(key(KeyCode::Char('y')));
        assert_eq!(app.take_action(), Some(Action::Leave("Rig".to_owned())));
        assert!(render(&app, 100, 24).contains("Leaving… a password window may open"));
        // One request at a time.
        app.on_key(key(KeyCode::Char('l')));
        assert!(app.overlay.is_none() && app.take_action().is_none());
        app.on_finished(Finished::failed(
            "Could not leave the network",
            "Not allowed",
            "Run the app as an administrator with `sudo blueroute-tui`.",
        ));
        // The reason stays in a window until it is closed, then in the status line.
        let text = render(&app, 100, 24);
        assert!(text.contains(" Could not leave the network "), "{text}");
        assert!(text.contains("sudo blueroute-tui") && text.contains("[ Close ]"));
        assert!(
            !app.on_key(key(KeyCode::Char('2'))),
            "the window takes the keys"
        );
        app.on_key(key(KeyCode::Enter));
        let text = render(&app, 100, 24);
        assert!(!text.contains("[ Close ]"));
        assert!(text.contains("✗ Could not leave the network: Not allowed"));
        app.on_key(key(KeyCode::Esc));
        assert!(!render(&app, 100, 24).contains("Not allowed"));
    }

    #[test]
    fn start_a_network_takes_a_checked_name() {
        let mut app = loaded(ready());
        assert_eq!(app.focused(), Some(Target::StartNetwork));
        app.on_key(key(KeyCode::Char('l')));
        assert!(app.overlay.is_none(), "nothing to leave");
        app.on_key(key(KeyCode::Enter));
        let text = render(&app, 100, 24);
        assert!(text.contains("Start a network") && text.contains("Network name"));
        app.on_key(key(KeyCode::Enter));
        assert!(render(&app, 100, 24).contains("Type a name first"));
        // Typed letters go to the name, not to pages or quit.
        type_text(&mut app, "  Lab q2x");
        app.on_key(key(KeyCode::Backspace));
        assert!(!app.should_quit() && app.screen == Screen::Network);
        assert!(render(&app, 100, 24).contains("Lab q2█"));
        app.on_key(key(KeyCode::Enter));
        assert_eq!(
            app.take_action(),
            Some(Action::Create(DisplayName::new("Lab q2").unwrap()))
        );
        app.on_finished(Finished {
            outcome: Ok("The network “Lab q2” was created.".to_owned()),
            saved: None,
        });
        assert!(render(&app, 100, 24).contains("✓ The network “Lab q2” was created."));
    }

    #[test]
    fn rename_lives_in_settings_and_needs_a_new_name() {
        let mut app = loaded(hosting());
        app.on_key(key(KeyCode::Char('4')));
        let text = render(&app, 100, 24);
        assert!(
            text.contains("This computer") && text.contains("[ Rename ]"),
            "{text}"
        );
        app.on_key(key(KeyCode::Enter));
        assert!(render(&app, 100, 24).contains("home-pc█"));
        app.on_key(key(KeyCode::Enter));
        assert!(render(&app, 100, 24).contains("already its name"));
        app.on_key(key(KeyCode::Backspace));
        type_text(&mut app, "i");
        app.on_key(key(KeyCode::Enter));
        assert_eq!(
            app.take_action(),
            Some(Action::Rename(DisplayName::new("home-pi").unwrap()))
        );
    }

    #[test]
    fn diagnose_expands_tips_and_saves_one_bundle_at_a_time() {
        let mut app = loaded(ready());
        app.bundle_folder = Some(PathBuf::from("/home/me/Downloads"));
        app.on_key(key(KeyCode::Char('3')));
        assert_eq!(app.focused(), Some(Target::CheckAgain));
        app.on_key(key(KeyCode::Tab));
        app.on_key(key(KeyCode::Enter));
        assert!(render(&app, 100, 40).contains("If starting a network says"));
        for _ in 0..3 {
            app.on_key(key(KeyCode::Tab));
        }
        assert_eq!(app.focused(), Some(Target::SaveBundle));
        app.on_key(key(KeyCode::Enter));
        assert_eq!(
            app.take_action(),
            Some(Action::SaveBundle(PathBuf::from("/home/me/Downloads")))
        );
        assert!(render(&app, 100, 40).contains("[ Saving… ]"));
        app.on_finished(Finished {
            outcome: Ok("Support bundle saved".to_owned()),
            saved: Some(PathBuf::from("/home/me/Downloads/b.json")),
        });
        let text = render(&app, 100, 40);
        assert!(text.contains("/home/me/Downloads/b.json") && text.contains("✓ Support"));
    }

    #[test]
    fn the_focus_survives_a_refresh_and_a_vanished_device_closes_its_window() {
        let mut app = loaded(hosting());
        app.on_key(key(KeyCode::Char('2')));
        app.on_key(key(KeyCode::Down));
        let lab_pc = Target::Device(NodeId::from_bytes([2; 16]));
        assert_eq!(app.focused(), Some(lab_pc.clone()));
        let mut more = hosting();
        more.devices = Some(vec![
            node(1, "home-pc", Reachability::Local),
            node(4, "another", Reachability::DirectLink),
            node(2, "lab-pc", Reachability::DirectLink),
        ]);
        app.on_loaded(View::Ready(Box::new(more)));
        assert_eq!(app.focused(), Some(lab_pc));
        app.on_key(key(KeyCode::Enter));
        app.on_loaded(View::Ready(Box::new(ready())));
        assert!(app.overlay.is_none());
    }

    /// What the loader thread does: finish the one running read and report whether the caller
    /// must start another.
    fn finish_read(app: &mut App, view: View) -> bool {
        app.on_loaded(view)
    }

    #[test]
    fn a_signal_during_a_read_causes_one_trailing_read() {
        let mut app = App::default();
        assert!(app.start());
        assert!(!app.on_signal(Signal::Changed), "no parallel load");
        assert!(
            finish_read(&mut app, View::Ready(Box::new(hosting()))),
            "trailing read"
        );
        assert!(
            !finish_read(&mut app, View::Ready(Box::new(hosting()))),
            "only one"
        );
        assert!(
            app.on_signal(Signal::Changed),
            "idle again, so a signal reads at once"
        );
    }

    #[test]
    fn a_burst_of_signals_coalesces_into_one_trailing_read() {
        let mut app = loaded(hosting());
        assert!(app.on_signal(Signal::Changed));
        for signal in [
            Signal::Changed,
            Signal::Changed,
            Signal::Disconnected,
            Signal::Connected,
        ] {
            assert!(!app.on_signal(signal), "no parallel load");
        }
        assert!(finish_read(&mut app, View::Ready(Box::new(ready()))));
        assert!(app.loading, "the trailing read is the one in flight");
        assert!(!finish_read(&mut app, View::Ready(Box::new(ready()))));
        assert!(!app.loading);
    }

    #[test]
    fn an_owner_replacement_during_the_first_read_refreshes_what_it_shows() {
        let mut app = App::default();
        assert!(app.start());
        app.on_signal(Signal::Disconnected);
        app.on_signal(Signal::Connected);
        assert!(finish_read(
            &mut app,
            View::Failed(Failure {
                title: "old owner".to_owned(),
                help: String::new(),
            })
        ));
        assert!(!finish_read(&mut app, View::Ready(Box::new(hosting()))));
        assert!(render(&app, 100, 24).contains("Your network"));
    }

    #[test]
    fn a_finished_request_during_a_read_also_gets_a_trailing_read() {
        let mut app = loaded(hosting());
        assert!(app.on_signal(Signal::Changed));
        assert!(!app.on_finished(Finished::failed("a", "b", "c")));
        assert!(finish_read(&mut app, View::Ready(Box::new(hosting()))));
    }

    #[test]
    fn signals_drive_the_banner_and_a_failure_shows_on_the_page() {
        let mut app = loaded(hosting());
        app.loading = false;
        assert!(app.on_signal(Signal::Connected));
        assert!(render(&app, 100, 24).contains("● Live"));
        assert!(!app.on_signal(Signal::Changed), "a read is already running");
        app.on_signal(Signal::Disconnected);
        app.on_loaded(View::Failed(Failure {
            title: "BlueRoute's background service is not running".to_owned(),
            help: "Start it.".to_owned(),
        }));
        let text = render(&app, 100, 24);
        assert!(text.contains(LOST) && text.contains("is not running"));
        assert!(render(&app, MIN_WIDTH, MIN_HEIGHT).contains(LOST));
    }

    #[test]
    fn help_explains_the_page_and_keys_and_esc_or_q_close_or_quit() {
        let mut app = loaded(hosting());
        app.on_key(key(KeyCode::Char('?')));
        let text = render(&app, 100, 30);
        assert!(
            text.contains("BlueRoute lets nearby") && text.contains("change page"),
            "{text}"
        );
        assert!(
            !app.on_key(key(KeyCode::Char('2'))),
            "pages do not change under help"
        );
        app.on_key(key(KeyCode::Esc));
        app.on_key(key(KeyCode::Esc));
        assert!(!app.should_quit());
        app.on_key(key(KeyCode::Char('q')));
        assert!(app.should_quit());
        let mut app = App::default();
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit());
    }

    #[test]
    fn pages_switch_with_arrows_and_wrap_around() {
        let mut app = loaded(hosting());
        app.loading = false;
        assert!(app.on_key(key(KeyCode::Right)));
        assert_eq!(app.screen, Screen::Devices);
        app.loading = false;
        app.on_key(key(KeyCode::Left));
        app.loading = false;
        app.on_key(key(KeyCode::Left));
        assert_eq!(app.screen, Screen::Settings);
    }

    #[test]
    fn a_long_page_scrolls_to_keep_the_focus_in_view_and_small_terminals_are_explained() {
        let mut app = loaded(ready());
        app.bundle_folder = Some(PathBuf::from("/tmp"));
        app.on_key(key(KeyCode::Char('3')));
        app.on_key(key(KeyCode::Tab));
        app.on_key(key(KeyCode::Enter));
        for _ in 0..4 {
            app.on_key(key(KeyCode::Tab));
        }
        assert_eq!(app.focused(), Some(Target::TechnicalDetails));
        let text = render(&app, 80, 14);
        assert!(text.contains("Show technical details"), "{text}");
        assert!(render(&app, 20, 5).contains("too small"));
    }
}
