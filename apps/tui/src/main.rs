//! Full-screen terminal UI over the version-checked daemon client (P11), laid out like the
//! desktop app: Network, Devices, Diagnose and Settings.
//!
//! The main thread owns the terminal and handles keys; a loader thread reads the daemon so a slow
//! daemon never freezes input; a watcher thread holds a daemon event subscription (with bounded
//! reconnect backoff) and only reports that something changed, after which the UI re-reads the
//! typed snapshot. Each change the user asks for (see `actions`) runs on its own short-lived
//! thread, one at a time, so a password window never blocks the screen.
use std::io::{self, IsTerminal};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

mod actions;
mod app;
mod diagnose;
mod diagnostics;
mod pages;
mod snapshot;
mod watch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Screen {
    Network,
    Devices,
    Diagnose,
    Settings,
}

impl Screen {
    pub(crate) const ALL: [Self; 4] =
        [Self::Network, Self::Devices, Self::Diagnose, Self::Settings];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Network => "Network",
            Self::Devices => "Devices",
            Self::Diagnose => "Diagnose",
            Self::Settings => "Settings",
        }
    }
}

/// Read the daemon on its own thread whenever asked, and send each result back.
fn spawn_loader(results: Sender<snapshot::View>) -> io::Result<Sender<()>> {
    let (requests, incoming) = mpsc::channel::<()>();
    std::thread::Builder::new()
        .name("blueroute-tui-loader".to_owned())
        .spawn(move || {
            while incoming.recv().is_ok() {
                // Requests that piled up during a read are answered by one fresh read.
                while incoming.try_recv().is_ok() {}
                let view = futures_lite::future::block_on(snapshot::fetch());
                if results.send(view).is_err() {
                    break;
                }
            }
        })?;
    Ok(requests)
}

fn run(
    terminal: &mut ratatui::DefaultTerminal,
    loaded: &Receiver<snapshot::View>,
    signals: &Receiver<watch::Signal>,
    requests: &Sender<()>,
) -> io::Result<()> {
    use ratatui::crossterm::event::{self, Event, KeyEventKind};

    let reload = |wanted: bool| {
        if wanted {
            let _ = requests.send(());
        }
    };
    let (finished_sender, finished) = mpsc::channel();
    let mut state = app::App::default();
    reload(state.start());
    while !state.should_quit() {
        terminal.draw(|frame| app::draw(frame, &state))?;
        if event::poll(Duration::from_millis(200))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    reload(state.on_key(key));
                    if let Some(action) = state.take_action()
                        && let Err(error) = actions::spawn(action, finished_sender.clone())
                    {
                        reload(state.on_finished(actions::Finished::failed(
                            "Could not start the request",
                            "The program could not start a worker thread",
                            &error.to_string(),
                        )));
                    }
                }
                // Ratatui redraws at the new size on the next loop.
                Event::Resize(_, _) => {}
                _ => {}
            }
        }
        while let Ok(signal) = signals.try_recv() {
            reload(state.on_signal(signal));
        }
        while let Ok(view) = loaded.try_recv() {
            state.on_loaded(view);
        }
        while let Ok(result) = finished.try_recv() {
            reload(state.on_finished(result));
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
