//! TUI state and drawing, kept free of I/O so every key, signal and size is testable with
//! Ratatui's `TestBackend`. Methods return the views to (re)load; the caller sends those
//! requests to the loader thread.
use std::collections::{BTreeMap, BTreeSet};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Tabs, Wrap};

use blueroute_core::{DisplayName, Reachability};
use blueroute_protocol::NodeSummary;

use crate::Screen;
use crate::actions::{Action, Finished};
use crate::views::{self, ACCENT, BAD, GOOD, MUTED, NetworkFacts, WARN};
use crate::watch::Signal;

/// Below this size the layout cannot fit, so only a short notice is drawn.
const MIN_WIDTH: u16 = 40;
const MIN_HEIGHT: u16 = 10;

pub(crate) struct Loaded {
    pub(crate) screen: Screen,
    pub(crate) body: Text<'static>,
    pub(crate) facts: Facts,
}

/// The typed records behind a view that its keys act on; empty when the read failed.
#[derive(Default)]
pub(crate) struct Facts {
    pub(crate) network: Option<NetworkFacts>,
    /// The Devices view's rows, in display order.
    pub(crate) devices: Option<Vec<NodeSummary>>,
    pub(crate) fingerprint: Option<String>,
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

    fn prompt(self) -> &'static str {
        match self {
            Self::Create => "Network name",
            Self::Rename => "Name",
        }
    }
}

/// A window over the current view; it takes every key until closed.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Overlay {
    Help,
    Details,
    ConfirmLeave,
    Input {
        purpose: Purpose,
        text: String,
        error: Option<&'static str>,
    },
}

/// The status line under the view: a request running, or how the last one ended.
#[derive(Clone, Debug, Eq, PartialEq)]
enum Status {
    Busy(String),
    Done(String),
    Failed(String),
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Link {
    #[default]
    Unknown,
    Connected,
    Disconnected,
}

pub(crate) struct App {
    screen: Screen,
    bodies: BTreeMap<Screen, Text<'static>>,
    /// Views with a load in flight, so a burst of signals sends one request per view.
    pending: BTreeSet<Screen>,
    link: Link,
    overlay: Option<Overlay>,
    scroll: u16,
    quit: bool,
    network: Option<NetworkFacts>,
    devices: Option<Vec<NodeSummary>>,
    fingerprint: Option<String>,
    selected: usize,
    status: Option<Status>,
    /// A request the user confirmed, for the caller to start (see `take_action`).
    queued: Option<Action>,
}

impl Default for App {
    fn default() -> Self {
        Self {
            screen: Screen::Network,
            bodies: BTreeMap::new(),
            pending: BTreeSet::new(),
            link: Link::Unknown,
            overlay: None,
            scroll: 0,
            quit: false,
            network: None,
            devices: None,
            fingerprint: None,
            selected: 0,
            status: None,
            queued: None,
        }
    }
}

impl App {
    pub(crate) fn should_quit(&self) -> bool {
        self.quit
    }

    pub(crate) fn start(&mut self) -> Vec<Screen> {
        self.request(self.screen)
    }

    fn request(&mut self, screen: Screen) -> Vec<Screen> {
        if self.pending.insert(screen) {
            vec![screen]
        } else {
            Vec::new()
        }
    }

    fn select(&mut self, screen: Screen) -> Vec<Screen> {
        if screen != self.screen {
            self.screen = screen;
            self.scroll = 0;
        }
        // Every visit re-reads the daemon, as the shell always has.
        self.request(screen)
    }

    fn step(&mut self, forward: bool) -> Vec<Screen> {
        let index = Screen::ALL
            .iter()
            .position(|screen| *screen == self.screen)
            .unwrap_or(0);
        let count = Screen::ALL.len();
        let next = if forward {
            (index + 1) % count
        } else {
            (index + count - 1) % count
        };
        self.select(Screen::ALL[next])
    }

    fn body_lines(&self) -> u16 {
        self.bodies.get(&self.screen).map_or(0, |body| {
            u16::try_from(body.lines.len()).unwrap_or(u16::MAX)
        })
    }

    pub(crate) fn on_key(&mut self, key: KeyEvent) -> Vec<Screen> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return Vec::new();
        }
        if let Some(overlay) = self.overlay.take() {
            self.overlay = self.on_overlay_key(overlay, key);
            return Vec::new();
        }
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                Vec::new()
            }
            KeyCode::Char('1' | 'n') => self.select(Screen::Network),
            KeyCode::Char('2' | 'd') => self.select(Screen::Devices),
            KeyCode::Char('3' | 'i') => self.select(Screen::Diagnostics),
            KeyCode::Tab | KeyCode::Right => self.step(true),
            KeyCode::BackTab | KeyCode::Left => self.step(false),
            KeyCode::Char('r') => self.request(self.screen),
            KeyCode::Char('h' | '?') => {
                self.overlay = Some(Overlay::Help);
                Vec::new()
            }
            // Esc clears a finished request's message, and does nothing else.
            KeyCode::Esc => {
                if !matches!(self.status, Some(Status::Busy(_))) {
                    self.status = None;
                }
                Vec::new()
            }
            code => {
                self.on_view_key(code);
                Vec::new()
            }
        }
    }

    /// Keys that belong to the visible view: actions, device selection, then scrolling.
    fn on_view_key(&mut self, code: KeyCode) {
        let devices = self.screen == Screen::Devices && self.devices.is_some();
        let network = self.network.filter(|_| self.screen == Screen::Network);
        match code {
            KeyCode::Char('l') if network.is_some_and(|facts| facts.in_network) && self.idle() => {
                self.overlay = Some(Overlay::ConfirmLeave);
            }
            KeyCode::Char('t') if network.is_some_and(|facts| facts.retry) => {
                self.start_action(Action::Retry);
            }
            KeyCode::Char('c') if network.is_some_and(|facts| !facts.in_network) && self.idle() => {
                self.overlay = Some(Overlay::Input {
                    purpose: Purpose::Create,
                    text: String::new(),
                    error: None,
                });
            }
            KeyCode::Char('e') if devices => self.open_rename(),
            KeyCode::Enter if devices && self.selected_device().is_some() => {
                self.overlay = Some(Overlay::Details);
            }
            KeyCode::Down | KeyCode::Char('j') if devices => {
                let count = self.devices.as_ref().map_or(0, Vec::len);
                self.selected = (self.selected + 1).min(count.saturating_sub(1));
            }
            KeyCode::Up | KeyCode::Char('k') if devices => {
                self.selected = self.selected.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.scroll = self.scroll.saturating_add(1).min(self.body_lines());
            }
            KeyCode::Up | KeyCode::Char('k') => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::PageDown => {
                self.scroll = self.scroll.saturating_add(10).min(self.body_lines());
            }
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(10),
            KeyCode::Home => self.scroll = 0,
            _ => {}
        }
    }

    /// Handle a key while a window is open; returns the window to keep open, if any.
    fn on_overlay_key(&mut self, overlay: Overlay, key: KeyEvent) -> Option<Overlay> {
        match overlay {
            Overlay::Help | Overlay::Details => match key.code {
                KeyCode::Char('q') => {
                    self.quit = true;
                    None
                }
                KeyCode::Char('e')
                    if overlay == Overlay::Details
                        && self
                            .selected_device()
                            .is_some_and(|node| node.reachability == Reachability::Local) =>
                {
                    self.open_rename();
                    self.overlay.take()
                }
                KeyCode::Esc | KeyCode::Enter | KeyCode::Char('h' | '?') => None,
                _ => Some(overlay),
            },
            Overlay::ConfirmLeave => match key.code {
                KeyCode::Char('y' | 'l') => {
                    self.start_action(Action::Leave);
                    None
                }
                KeyCode::Char('n') | KeyCode::Esc => None,
                _ => Some(Overlay::ConfirmLeave),
            },
            Overlay::Input {
                purpose,
                mut text,
                error,
            } => match key.code {
                KeyCode::Esc => None,
                KeyCode::Enter => match DisplayName::new(text.trim()) {
                    Ok(name) => {
                        self.start_action(match purpose {
                            Purpose::Create => Action::Create(name),
                            Purpose::Rename => Action::Rename(name),
                        });
                        None
                    }
                    Err(_) => {
                        let error = Some(if text.trim().is_empty() {
                            "Type a name first"
                        } else {
                            "Use at most 64 characters, without control characters"
                        });
                        Some(Overlay::Input {
                            purpose,
                            text,
                            error,
                        })
                    }
                },
                KeyCode::Backspace => {
                    text.pop();
                    Some(Overlay::Input {
                        purpose,
                        text,
                        error: None,
                    })
                }
                KeyCode::Char(ch) if !ch.is_control() => {
                    if text.chars().count() < DisplayName::MAX_CHARS {
                        text.push(ch);
                    }
                    Some(Overlay::Input {
                        purpose,
                        text,
                        error: None,
                    })
                }
                _ => Some(Overlay::Input {
                    purpose,
                    text,
                    error,
                }),
            },
        }
    }

    fn idle(&self) -> bool {
        !matches!(self.status, Some(Status::Busy(_)))
    }

    fn selected_device(&self) -> Option<&NodeSummary> {
        self.devices.as_ref()?.get(self.selected)
    }

    /// Rename starts from this computer's current name.
    fn open_rename(&mut self) {
        if !self.idle() {
            return;
        }
        let current = self
            .devices
            .iter()
            .flatten()
            .find(|node| node.reachability == Reachability::Local)
            .map(|node| node.name.as_str().to_owned())
            .unwrap_or_default();
        self.overlay = Some(Overlay::Input {
            purpose: Purpose::Rename,
            text: current,
            error: None,
        });
    }

    /// Queue a request unless one is already running.
    fn start_action(&mut self, action: Action) {
        if self.idle() {
            self.status = Some(Status::Busy(action.progress()));
            self.queued = Some(action);
        }
    }

    /// The request to start, if the user just confirmed one.
    pub(crate) fn take_action(&mut self) -> Option<Action> {
        self.queued.take()
    }

    /// Show how a request ended and re-read what it may have changed.
    pub(crate) fn on_finished(&mut self, finished: Finished) -> Vec<Screen> {
        self.status = Some(match finished.outcome {
            Ok(text) => Status::Done(text),
            Err(text) => Status::Failed(text),
        });
        let mut requests = self.request(self.screen);
        if self.screen != Screen::Network {
            requests.extend(self.request(Screen::Network));
        }
        requests
    }

    pub(crate) fn on_signal(&mut self, signal: Signal) -> Vec<Screen> {
        self.link = match signal {
            Signal::Connected | Signal::Changed => Link::Connected,
            Signal::Disconnected => Link::Disconnected,
        };
        // Re-read the visible view: fresh data after a change, or the offline explanation.
        self.request(self.screen)
    }

    pub(crate) fn on_loaded(&mut self, loaded: Loaded) {
        self.pending.remove(&loaded.screen);
        match loaded.screen {
            Screen::Network => self.network = loaded.facts.network,
            Screen::Devices => {
                // Keep the same device selected across a refresh when it is still listed.
                let previous = self.selected_device().map(|node| node.id);
                self.devices = loaded.facts.devices;
                self.fingerprint = loaded.facts.fingerprint;
                let count = self.devices.as_ref().map_or(0, Vec::len);
                self.selected = previous
                    .and_then(|id| self.devices.as_ref()?.iter().position(|node| node.id == id))
                    .unwrap_or(self.selected)
                    .min(count.saturating_sub(1));
                if self.devices.is_none() && self.overlay == Some(Overlay::Details) {
                    self.overlay = None;
                }
            }
            Screen::Diagnostics => {}
        }
        self.bodies.insert(loaded.screen, loaded.body);
    }
}

/// The service connection, shown at the right of the title bar while it is fine.
fn link_badge(link: Link) -> Line<'static> {
    match link {
        Link::Unknown => Line::from(Span::styled(" ◌ Connecting… ", Style::new().fg(MUTED))),
        Link::Connected => Line::from(vec![
            Span::styled(" ● ", Style::new().fg(crate::views::GOOD)),
            Span::styled("Live ", Style::new().fg(MUTED)),
        ]),
        Link::Disconnected => Line::default(),
    }
}

/// Shown across the top while contact is lost, so a retained view is not taken as current
/// (WATCH-3). Fits the 40-column minimum.
const LOST: &str = "⚠ Reconnecting… view may be out of date";

const HELP: [(&str, &str); 10] = [
    ("1-3, n/d/i", "choose a view"),
    ("Tab, Shift-Tab", "next / previous view"),
    ("↑↓ j/k PgUp PgDn", "move / scroll"),
    ("Enter", "details of the selected device"),
    ("l / c / t", "leave / start a network / retry"),
    ("e", "rename this computer (Devices)"),
    ("r", "refresh this view"),
    ("Esc", "close a window or a message"),
    ("? or h", "this help"),
    ("q or Ctrl-C", "quit"),
];

impl App {
    /// The footer: this view's actions first, then the keys that always work.
    fn footer_keys(&self) -> Vec<(&'static str, &'static str)> {
        let mut keys = Vec::new();
        match self.screen {
            Screen::Network => match self.network {
                Some(facts) if facts.in_network => {
                    if facts.retry {
                        keys.push(("t", "retry"));
                    }
                    keys.push(("l", "leave"));
                }
                Some(_) => keys.push(("c", "start a network")),
                None => {}
            },
            Screen::Devices if self.devices.is_some() => {
                keys.extend([("↑↓", "select"), ("Enter", "details"), ("e", "rename")]);
            }
            _ => keys.push(("↑↓", "scroll")),
        }
        keys.extend([
            ("1-3", "views"),
            ("r", "refresh"),
            ("?", "help"),
            ("q", "quit"),
        ]);
        keys
    }
}

fn rounded() -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(MUTED))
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

    let selected = Screen::ALL
        .iter()
        .position(|screen| *screen == app.screen)
        .unwrap_or(0);
    let titles = Screen::ALL.iter().enumerate().map(|(index, screen)| {
        Line::from(vec![
            Span::styled(format!("{} ", index + 1), Style::new().fg(MUTED)),
            Span::raw(screen.title()),
        ])
    });
    frame.render_widget(
        Tabs::new(titles)
            .select(selected)
            .divider(Span::styled("│", Style::new().fg(MUTED)))
            .highlight_style(
                Style::new()
                    .fg(Color::Black)
                    .bg(ACCENT)
                    .add_modifier(Modifier::BOLD),
            )
            .block(
                rounded()
                    .title(Span::styled(
                        " ◆ BlueRoute ",
                        Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
                    ))
                    .title_top(link_badge(app.link).right_aligned()),
            ),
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

    let loading = app.pending.contains(&app.screen);
    let mut block = rounded().title(Span::styled(
        format!(" {} ", app.screen.title()),
        Style::new().fg(Color::White).add_modifier(Modifier::BOLD),
    ));
    if loading {
        block = block.title_top(
            Line::from(Span::styled(" refreshing… ", Style::new().fg(MUTED))).right_aligned(),
        );
    }
    let text = match (&app.devices, app.screen) {
        // Devices are drawn here so the selection follows keys without a reload.
        (Some(devices), Screen::Devices) => views::devices(devices, app.selected),
        _ => app
            .bodies
            .get(&app.screen)
            .cloned()
            .unwrap_or_else(|| Text::from(Span::styled("Loading…", Style::new().fg(MUTED)))),
    };
    frame.render_widget(
        Paragraph::new(text)
            .wrap(Wrap { trim: false })
            .scroll((app.scroll, 0))
            .block(block.padding(ratatui::widgets::Padding::horizontal(1))),
        body,
    );
    if let Some(line) = &app.status {
        let (mark, color, text) = match line {
            Status::Busy(text) => ("◌ ", ACCENT, text),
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

    let mut keys = vec![Span::raw(" ")];
    for (index, (key, action)) in app.footer_keys().iter().enumerate() {
        if index > 0 {
            keys.push(Span::styled("  ", Style::new().fg(MUTED)));
        }
        keys.push(Span::styled(
            *key,
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ));
        keys.push(Span::styled(format!(" {action}"), Style::new().fg(MUTED)));
    }
    frame.render_widget(Paragraph::new(Line::from(keys)), footer);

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

fn hint_line(keys: &[(&str, &str)]) -> Line<'static> {
    let mut spans = Vec::new();
    for (index, (key, action)) in keys.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(Span::styled(
            (*key).to_owned(),
            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {action}"), Style::new().fg(MUTED)));
    }
    Line::from(spans)
}

fn draw_overlay(frame: &mut Frame, app: &App, overlay: &Overlay, area: Rect) {
    let (title, mut lines, width) = match overlay {
        Overlay::Help => {
            let lines: Vec<Line> = HELP
                .iter()
                .map(|(key, action)| {
                    Line::from(vec![
                        Span::styled(
                            format!("{key:<18}"),
                            Style::new().fg(ACCENT).add_modifier(Modifier::BOLD),
                        ),
                        Span::raw(*action),
                    ])
                })
                .collect();
            (" Help ".to_owned(), lines, 64)
        }
        Overlay::Details => {
            let Some(node) = app.selected_device() else {
                return;
            };
            let mut lines = views::device_details(node, app.fingerprint.as_deref()).lines;
            lines.push(Line::default());
            lines.push(if node.reachability == Reachability::Local {
                hint_line(&[("e", "rename"), ("Esc", "close")])
            } else {
                hint_line(&[("Esc", "close")])
            });
            (" Device ".to_owned(), lines, 84)
        }
        Overlay::ConfirmLeave => (
            " Leave the network? ".to_owned(),
            vec![
                Line::from("This computer leaves the network. Computers connected to it"),
                Line::from("through this one lose their connection."),
                Line::default(),
                hint_line(&[("y", "leave"), ("n / Esc", "cancel")]),
            ],
            64,
        ),
        Overlay::Input {
            purpose,
            text,
            error,
        } => {
            let mut lines = vec![
                Line::from(Span::styled(purpose.prompt(), Style::new().fg(MUTED))),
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
            lines.push(hint_line(&[("Enter", "confirm"), ("Esc", "cancel")]));
            (purpose.title().to_owned(), lines, 60)
        }
    };
    if lines.is_empty() {
        lines.push(Line::default());
    }
    let height = u16::try_from(lines.len() + 2).unwrap_or(u16::MAX);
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

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn screen_text(terminal: &Terminal<TestBackend>) -> String {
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

    fn render(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        screen_text(&terminal)
    }

    fn loaded(screen: Screen, body: &str) -> Loaded {
        Loaded {
            screen,
            body: Text::from(body.to_owned()),
            facts: Facts::default(),
        }
    }

    #[test]
    fn starts_by_loading_the_network_view_and_renders_it_when_it_arrives() {
        let mut app = App::default();
        assert_eq!(app.start(), vec![Screen::Network]);
        let text = render(&app, 80, 20);
        assert!(text.contains("Loading…"));
        assert!(text.contains("refreshing…"));
        assert!(text.contains("Connecting…"));
        app.on_loaded(loaded(Screen::Network, "Working well"));
        let text = render(&app, 80, 20);
        assert!(text.contains("Working well"));
        assert!(!text.contains("refreshing…"));
        assert!(text.contains("BlueRoute"));
        assert!(text.contains("1 Network") && text.contains("3 Diagnostics"));
    }

    #[test]
    fn keys_navigate_refresh_and_never_duplicate_an_in_flight_load() {
        let mut app = App::default();
        app.start();
        app.on_loaded(loaded(Screen::Network, "o"));
        assert_eq!(app.on_key(key(KeyCode::Char('2'))), vec![Screen::Devices]);
        // Already loading: a second request for the same view is not sent.
        assert!(app.on_key(key(KeyCode::Char('d'))).is_empty());
        app.on_loaded(loaded(Screen::Devices, "kawa"));
        assert_eq!(app.on_key(key(KeyCode::Char('r'))), vec![Screen::Devices]);
        app.on_loaded(loaded(Screen::Devices, "kawa"));
        assert_eq!(app.on_key(key(KeyCode::Tab)), vec![Screen::Diagnostics]);
        app.on_loaded(loaded(Screen::Diagnostics, "API"));
        assert_eq!(app.on_key(key(KeyCode::BackTab)), vec![Screen::Devices]);
        app.on_loaded(loaded(Screen::Devices, "kawa"));
        assert_eq!(app.on_key(key(KeyCode::Left)), vec![Screen::Network]);
        app.on_loaded(loaded(Screen::Network, "o"));
        // Wraps around both ways.
        assert_eq!(app.on_key(key(KeyCode::Left)), vec![Screen::Diagnostics]);
        assert!(render(&app, 80, 20).contains(" Diagnostics "));
        assert!(app.on_key(key(KeyCode::Char('x'))).is_empty());
        assert!(!app.should_quit());
    }

    #[test]
    fn help_is_an_overlay_that_esc_closes_and_q_or_ctrl_c_quits() {
        let mut app = App::default();
        app.on_loaded(loaded(Screen::Network, "body"));
        app.on_key(key(KeyCode::Char('?')));
        let text = render(&app, 80, 20);
        assert!(text.contains(" Help "));
        assert!(text.contains("rename this computer"));
        // Keys other than close or quit do nothing while help is open.
        assert!(app.on_key(key(KeyCode::Char('2'))).is_empty());
        app.on_key(key(KeyCode::Esc));
        assert!(!render(&app, 80, 20).contains(" Help "));
        // Esc on the main view is not quit.
        app.on_key(key(KeyCode::Esc));
        assert!(!app.should_quit());
        app.on_key(key(KeyCode::Char('q')));
        assert!(app.should_quit());

        let mut app = App::default();
        app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.should_quit());
        let mut app = App::default();
        app.on_key(key(KeyCode::Char('h')));
        app.on_key(key(KeyCode::Char('q')));
        assert!(app.should_quit());
    }

    #[test]
    fn daemon_signals_drive_the_banner_and_reload_the_visible_view() {
        let mut app = App::default();
        app.start();
        app.on_loaded(loaded(Screen::Network, "first"));
        assert_eq!(app.on_signal(Signal::Connected), vec![Screen::Network]);
        assert!(render(&app, 80, 20).contains("● Live"));
        // A burst of changes sends one load while one is in flight.
        assert!(app.on_signal(Signal::Changed).is_empty());
        app.on_loaded(loaded(Screen::Network, "second"));
        assert!(render(&app, 80, 20).contains("second"));

        assert_eq!(app.on_signal(Signal::Disconnected), vec![Screen::Network]);
        let text = render(&app, 80, 20);
        assert!(text.contains(LOST) && !text.contains("● Live"));
        // Still whole at the narrowest supported width.
        assert!(render(&app, MIN_WIDTH, MIN_HEIGHT).contains(LOST));
        // The last view stays visible until the reload explains what happened.
        assert!(text.contains("second"));
        app.on_loaded(loaded(
            Screen::Network,
            "Daemon unavailable or incompatible.",
        ));
        app.on_signal(Signal::Connected);
        app.on_loaded(loaded(Screen::Network, "restored"));
        let text = render(&app, 80, 20);
        assert!(text.contains("restored") && text.contains("● Live") && !text.contains(LOST));
    }

    #[test]
    fn it_redraws_at_any_size_and_explains_a_terminal_that_is_too_small() {
        let mut app = App::default();
        let long: String = (0..60).map(|line| format!("line {line}\n")).collect();
        app.on_loaded(loaded(Screen::Network, &long));
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        assert!(screen_text(&terminal).contains("line 0"));
        // Resizing: the next draw uses the new size.
        terminal.backend_mut().resize(MIN_WIDTH, MIN_HEIGHT);
        terminal.autoresize().unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        assert!(screen_text(&terminal).contains("line 0"));
        terminal.backend_mut().resize(20, 5);
        terminal.autoresize().unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        assert!(screen_text(&terminal).contains("too small"));

        // Scrolling moves the view and stops at the end of the text.
        for _ in 0..5 {
            app.on_key(key(KeyCode::Down));
        }
        let text = render(&app, 80, 20);
        assert!(text.contains("line 5") && !text.contains("line 4\n"));
        for _ in 0..20 {
            app.on_key(key(KeyCode::PageDown));
        }
        assert_eq!(app.scroll, 60);
        app.on_key(key(KeyCode::Home));
        assert_eq!(app.scroll, 0);
        // Changing view resets the scroll.
        app.on_key(key(KeyCode::Down));
        app.on_key(key(KeyCode::Char('2')));
        assert_eq!(app.scroll, 0);
    }

    fn node(byte: u8, label: &str, reachability: Reachability) -> NodeSummary {
        NodeSummary {
            id: blueroute_core::NodeId::from_bytes([byte; 16]),
            name: DisplayName::new(label).unwrap(),
            reachability,
            reported: None,
        }
    }

    fn network_loaded(in_network: bool, retry: bool) -> Loaded {
        Loaded {
            screen: Screen::Network,
            body: Text::from("network"),
            facts: Facts {
                network: Some(NetworkFacts { in_network, retry }),
                ..Facts::default()
            },
        }
    }

    fn devices_loaded(nodes: Vec<NodeSummary>) -> Loaded {
        Loaded {
            screen: Screen::Devices,
            body: Text::from("devices"),
            facts: Facts {
                devices: Some(views::ordered_devices(nodes)),
                fingerprint: Some("ef".repeat(32)),
                ..Facts::default()
            },
        }
    }

    fn type_text(app: &mut App, text: &str) {
        for ch in text.chars() {
            app.on_key(key(KeyCode::Char(ch)));
        }
    }

    #[test]
    fn leave_asks_first_then_runs_once_and_reports_how_it_ended() {
        let mut app = App::default();
        app.start();
        app.on_loaded(network_loaded(true, false));
        assert!(render(&app, 100, 24).contains("l leave"));
        // Retry is not offered while the link is fine, and create is not offered in a network.
        app.on_key(key(KeyCode::Char('t')));
        app.on_key(key(KeyCode::Char('c')));
        assert_eq!(app.take_action(), None);
        assert!(app.overlay.is_none());

        app.on_key(key(KeyCode::Char('l')));
        assert!(render(&app, 100, 24).contains("Leave the network?"));
        app.on_key(key(KeyCode::Char('n')));
        assert_eq!(app.take_action(), None);
        app.on_key(key(KeyCode::Char('l')));
        app.on_key(key(KeyCode::Char('y')));
        assert_eq!(app.take_action(), Some(Action::Leave));
        let text = render(&app, 100, 24);
        assert!(
            text.contains("Leaving the network… a password window may open"),
            "{text}"
        );
        // One request at a time.
        app.on_key(key(KeyCode::Char('l')));
        assert!(app.overlay.is_none() && app.take_action().is_none());

        let reload = app.on_finished(Finished {
            outcome: Err("Not allowed. Run: sudo blueroute network leave".to_owned()),
        });
        assert_eq!(reload, vec![Screen::Network]);
        assert!(render(&app, 100, 24).contains("✗ Not allowed"));
        app.on_key(key(KeyCode::Esc));
        assert!(!render(&app, 100, 24).contains("Not allowed"));
    }

    #[test]
    fn retry_runs_only_when_offered() {
        let mut app = App::default();
        app.on_loaded(network_loaded(true, true));
        assert!(render(&app, 100, 24).contains("t retry"));
        app.on_key(key(KeyCode::Char('t')));
        assert_eq!(app.take_action(), Some(Action::Retry));
    }

    #[test]
    fn start_a_network_takes_a_checked_name() {
        let mut app = App::default();
        app.on_loaded(network_loaded(false, false));
        app.on_key(key(KeyCode::Char('l')));
        assert!(app.overlay.is_none(), "nothing to leave");
        app.on_key(key(KeyCode::Char('c')));
        assert!(render(&app, 100, 24).contains("Start a network"));
        // Typed letters go to the name, not to the views or quit.
        app.on_key(key(KeyCode::Enter));
        assert!(render(&app, 100, 24).contains("Type a name first"));
        type_text(&mut app, "  Lab q2x");
        app.on_key(key(KeyCode::Backspace));
        assert!(!app.should_quit() && app.screen == Screen::Network);
        assert!(render(&app, 100, 24).contains("Lab q2█"));
        app.on_key(key(KeyCode::Enter));
        assert_eq!(
            app.take_action(),
            Some(Action::Create(DisplayName::new("Lab q2").unwrap()))
        );

        // Esc cancels without a request; names stop at the length limit.
        let mut app = App::default();
        app.on_loaded(network_loaded(false, false));
        app.on_key(key(KeyCode::Char('c')));
        type_text(&mut app, &"x".repeat(80));
        let Some(Overlay::Input { text, .. }) = &app.overlay else {
            panic!("input closed");
        };
        assert_eq!(text.chars().count(), DisplayName::MAX_CHARS);
        app.on_key(key(KeyCode::Esc));
        assert!(app.overlay.is_none() && app.take_action().is_none());
    }

    #[test]
    fn devices_are_selected_with_arrows_and_open_their_details() {
        let mut app = App::default();
        app.on_key(key(KeyCode::Char('2')));
        app.on_loaded(devices_loaded(vec![
            node(2, "droog3", Reachability::DirectLink),
            node(1, "kawa", Reachability::Local),
        ]));
        let text = render(&app, 100, 24);
        assert!(
            text.contains("▸ ● kawa"),
            "this computer first and selected: {text}"
        );
        assert!(text.contains("Enter details"));
        app.on_key(key(KeyCode::Down));
        app.on_key(key(KeyCode::Down));
        assert!(
            render(&app, 100, 24).contains("▸ ● droog3"),
            "stops at the last row"
        );
        app.on_key(key(KeyCode::Enter));
        let text = render(&app, 100, 24);
        assert!(
            text.contains(" Device ") && text.contains("Device ID"),
            "{text}"
        );
        assert!(
            !text.contains("e rename   Esc close"),
            "only this computer can be renamed"
        );
        app.on_key(key(KeyCode::Char('e')));
        assert_eq!(app.overlay, Some(Overlay::Details));
        app.on_key(key(KeyCode::Esc));

        // A refresh keeps the same device selected even if the order changes.
        app.on_loaded(devices_loaded(vec![
            node(1, "kawa", Reachability::Local),
            node(4, "another", Reachability::DirectLink),
            node(2, "droog3", Reachability::DirectLink),
        ]));
        assert!(render(&app, 100, 24).contains("▸ ● droog3"));

        // This computer's details show its key and rename it from there, prefilled.
        app.on_key(key(KeyCode::Up));
        app.on_key(key(KeyCode::Up));
        app.on_key(key(KeyCode::Enter));
        let text = render(&app, 120, 30);
        assert!(
            text.contains(&"ef".repeat(32)) && text.contains("e rename   Esc close"),
            "{text}"
        );
        app.on_key(key(KeyCode::Char('e')));
        assert!(render(&app, 100, 24).contains("kawa█"));
        app.on_key(key(KeyCode::Backspace));
        type_text(&mut app, "i");
        app.on_key(key(KeyCode::Enter));
        assert_eq!(
            app.take_action(),
            Some(Action::Rename(DisplayName::new("kawi").unwrap()))
        );
        let reload = app.on_finished(Finished {
            outcome: Ok("Renamed to kawi".to_owned()),
        });
        assert_eq!(reload, vec![Screen::Devices, Screen::Network]);
        assert!(render(&app, 100, 24).contains("✓ Renamed to kawi"));
    }
}
