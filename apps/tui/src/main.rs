//! Full-screen terminal UI over the version-checked daemon client (P11).
//!
//! The main thread owns the terminal and handles keys; a loader thread fetches views so a slow
//! daemon never freezes input; a watcher thread holds a daemon event subscription (with bounded
//! reconnect backoff) and only reports that something changed, after which the UI re-reads the
//! typed snapshot. Each change the user asks for (see `actions`) runs on its own short-lived
//! thread, one at a time, so a password window never blocks the screen.
use std::io::{self, IsTerminal};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

mod actions;
mod app;
mod diagnostics;
mod views;
mod watch;

use blueroute_client::BlueRouteClient;
use blueroute_protocol::{Command, Response};
use ratatui::text::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Screen {
    Network,
    Devices,
    Diagnostics,
}

impl Screen {
    pub(crate) const ALL: [Self; 3] = [Self::Network, Self::Devices, Self::Diagnostics];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Network => "Network",
            Self::Devices => "Devices",
            Self::Diagnostics => "Diagnostics",
        }
    }
}

const UNEXPECTED: &str = "BlueRoute's service gave an unexpected answer";
const UNEXPECTED_HELP: &str = "Update BlueRoute so the service and this program match.";

async fn fetch_view(screen: Screen) -> app::Loaded {
    let (body, facts) = fetch(screen).await;
    app::Loaded {
        screen,
        body,
        facts,
    }
}

async fn fetch(screen: Screen) -> (Text<'static>, app::Facts) {
    let none = app::Facts::default();
    // Open a fresh version-checked client on each navigation/refresh. This
    // recovers after daemon restarts without replaying any privileged action.
    let client = match BlueRouteClient::connect().await {
        Ok(client) => client,
        Err(error) => return (views::failed(&error), none),
    };
    match screen {
        Screen::Network => match client.status().await {
            Ok(status) => {
                // Everything but status is optional: a failed read shows as not reported.
                let networks = match client.request(&Command::ListNetworks).await {
                    Ok(Response::Networks(networks)) => networks,
                    _ => Vec::new(),
                };
                let nodes = match client.request(&Command::ListNodes).await {
                    Ok(Response::Nodes(nodes)) => Some(nodes),
                    _ => None,
                };
                let link = match client.request(&Command::GetClientLink).await {
                    Ok(Response::ClientLink(link)) => link,
                    _ => None,
                };
                let facts = app::Facts {
                    network: Some(views::network_facts(&status, link.as_ref())),
                    ..app::Facts::default()
                };
                let body = views::network(&status, &networks, nodes.as_deref(), link.as_ref());
                (body, facts)
            }
            Err(error) => (views::failed(&error), none),
        },
        Screen::Devices => match client.request(&Command::ListNodes).await {
            Ok(Response::Nodes(nodes)) => {
                // Optional: without diagnostics the details only lack this computer's key.
                let fingerprint = match client.request(&Command::GetDiagnostics).await {
                    Ok(Response::Diagnostics(snapshot)) => snapshot.local_control_tls_spki_sha256,
                    _ => None,
                };
                let ordered = views::ordered_devices(nodes);
                let body = views::devices(&ordered, 0);
                let facts = app::Facts {
                    devices: Some(ordered),
                    fingerprint,
                    ..app::Facts::default()
                };
                (body, facts)
            }
            Ok(_) => (views::unexpected_or(UNEXPECTED, UNEXPECTED_HELP), none),
            Err(error) => (views::failed(&error), none),
        },
        Screen::Diagnostics => match client.request(&Command::GetDiagnostics).await {
            Ok(Response::Diagnostics(snapshot)) => (
                views::diagnostics(&diagnostics::format_diagnostics(&snapshot)),
                none,
            ),
            Ok(_) => (views::unexpected_or(UNEXPECTED, UNEXPECTED_HELP), none),
            Err(error) => (views::failed(&error), none),
        },
    }
}

/// Fetch each requested view on its own thread and send the rendered text back.
fn spawn_loader(results: Sender<app::Loaded>) -> io::Result<Sender<Screen>> {
    let (requests, incoming) = mpsc::channel::<Screen>();
    std::thread::Builder::new()
        .name("blueroute-tui-loader".to_owned())
        .spawn(move || {
            while let Ok(screen) = incoming.recv() {
                let loaded = futures_lite::future::block_on(fetch_view(screen));
                if results.send(loaded).is_err() {
                    break;
                }
            }
        })?;
    Ok(requests)
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    loaded: &Receiver<app::Loaded>,
    signals: &Receiver<watch::Signal>,
    requests: &Sender<Screen>,
) -> io::Result<()> {
    use ratatui::crossterm::event::{self, Event, KeyEventKind};

    let (finished_sender, finished) = mpsc::channel();
    let mut state = app::App::default();
    for request in state.start() {
        let _ = requests.send(request);
    }
    while !state.should_quit() {
        terminal.draw(|frame| app::draw(frame, &state))?;
        if event::poll(Duration::from_millis(200))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    for request in state.on_key(key) {
                        let _ = requests.send(request);
                    }
                    if let Some(action) = state.take_action()
                        && let Err(error) = actions::spawn(action, finished_sender.clone())
                    {
                        state.on_finished(actions::Finished {
                            outcome: Err(format!("Could not start the request: {error}")),
                        });
                    }
                }
                // Ratatui redraws at the new size on the next loop.
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
        while let Ok(signal) = signals.try_recv() {
            for request in state.on_signal(signal) {
                let _ = requests.send(request);
            }
        }
        while let Ok(result) = loaded.try_recv() {
            state.on_loaded(result);
        }
        while let Ok(result) = finished.try_recv() {
            for request in state.on_finished(result) {
                let _ = requests.send(request);
            }
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        eprintln!("BlueRoute TUI requires an interactive text terminal.");
        std::process::exit(2);
    }
    let (results, loaded) = mpsc::channel();
    let requests = spawn_loader(results)?;
    let signals = watch::spawn()?;
    // `init` enters raw mode and the alternate screen and installs a panic hook that restores
    // the terminal; `restore` undoes it on every exit path below.
    let mut terminal = ratatui::init();
    let outcome = run(&mut terminal, &loaded, &signals, &requests);
    ratatui::restore();
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_data_is_not_reported_as_observed_empty() {
        assert_eq!(
            diagnostics::observed_count::<u8>(None),
            "unavailable (not observed)"
        );
        assert_eq!(
            diagnostics::observed_count(Some(&[] as &[u8])),
            "0 reported"
        );
    }
}
