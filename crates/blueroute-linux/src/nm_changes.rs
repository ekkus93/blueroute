//! Change notices from NetworkManager (RIG-27), so a joined computer rereads its address and the
//! active IPv4 networks when NetworkManager reports a change instead of on a short timer. A notice
//! carries no state and authorizes nothing: it only means "reread". Callers keep a slow periodic
//! reread as well, in case a notice is ever lost.
use blueroute_core::{CoreError, ErrorKind};
use futures_lite::{StreamExt, future};
use zbus::message::Type as MessageType;
use zbus::{Connection, MatchRule, MessageStream};

const NM_SERVICE: &str = "org.freedesktop.NetworkManager";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const PROPERTIES_CHANGED: &str = "PropertiesChanged";
/// Signals that add, change or remove connection profiles, and so which addresses BlueRoute owns.
const PROFILE_INTERFACES: [&str; 2] = [
    "org.freedesktop.NetworkManager.Settings",
    "org.freedesktop.NetworkManager.Settings.Connection",
];
/// Objects whose property changes can change which IPv4 networks are active where. Wi-Fi access
/// point, scan and statistics updates are on other interfaces, so the bus never delivers them.
const ACTIVE_STATE_INTERFACES: [&str; 4] = [
    "org.freedesktop.NetworkManager",
    "org.freedesktop.NetworkManager.Device",
    "org.freedesktop.NetworkManager.IP4Config",
    "org.freedesktop.NetworkManager.Connection.Active",
];
/// Any queued notice already means "reread", so a small queue loses nothing that matters.
const QUEUE: usize = 16;

fn changes_error(message: &'static str, error: impl std::fmt::Display) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::NetworkBackendUnavailable,
        message,
        error.to_string(),
    )
}

/// A subscription to NetworkManager's change signals, on a bus connection of its own: a full
/// signal queue stops a zbus connection from reading, which must never hold up the replies to
/// NetworkManager calls made on another connection.
pub struct NetworkManagerChanges {
    streams: Vec<MessageStream>,
}

impl NetworkManagerChanges {
    pub async fn connect_system() -> Result<Self, CoreError> {
        let connection = Connection::system().await.map_err(|error| {
            changes_error(
                "failed to connect to the system bus for NetworkManager change notices",
                error,
            )
        })?;
        Self::connect(&connection).await
    }

    /// Subscribe before the first read, so no change between that read and the subscription is
    /// missed. Only signals sent by the current owner of NetworkManager's bus name count.
    pub async fn connect(connection: &Connection) -> Result<Self, CoreError> {
        let mut rules = Vec::new();
        for interface in PROFILE_INTERFACES {
            rules.push(
                MatchRule::builder()
                    .msg_type(MessageType::Signal)
                    .sender(NM_SERVICE)
                    .and_then(|rule| rule.interface(interface))
                    .map_err(|error| {
                        changes_error("failed to build a NetworkManager change rule", error)
                    })?
                    .build(),
            );
        }
        for interface in ACTIVE_STATE_INTERFACES {
            rules.push(
                MatchRule::builder()
                    .msg_type(MessageType::Signal)
                    .sender(NM_SERVICE)
                    .and_then(|rule| rule.interface(PROPERTIES_INTERFACE))
                    .and_then(|rule| rule.member(PROPERTIES_CHANGED))
                    .and_then(|rule| rule.arg(0, interface))
                    .map_err(|error| {
                        changes_error("failed to build a NetworkManager change rule", error)
                    })?
                    .build(),
            );
        }
        let mut streams = Vec::with_capacity(rules.len());
        for rule in rules {
            streams.push(
                MessageStream::for_match_rule(rule, connection, Some(QUEUE))
                    .await
                    .map_err(|error| {
                        changes_error("failed to subscribe to NetworkManager changes", error)
                    })?,
            );
        }
        Ok(Self { streams })
    }

    /// Whether NetworkManager reported a change since the last call. Never waits. An error means
    /// the subscription ended, so changes can no longer be seen.
    pub fn take_changed(&mut self) -> Result<bool, CoreError> {
        let mut changed = false;
        for stream in &mut self.streams {
            while let Some(next) = future::block_on(future::poll_once(stream.next())) {
                match next {
                    Some(Ok(_)) => changed = true,
                    Some(Err(error)) => {
                        return Err(changes_error(
                            "failed to read a NetworkManager change notice",
                            error,
                        ));
                    }
                    None => {
                        return Err(CoreError::new(
                            ErrorKind::NetworkBackendUnavailable,
                            "the NetworkManager change subscription ended",
                        ));
                    }
                }
            }
        }
        Ok(changed)
    }
}
