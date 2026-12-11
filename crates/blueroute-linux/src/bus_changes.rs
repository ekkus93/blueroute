//! Change notices from NetworkManager and BlueZ (RIG-27, RIG-28), so a joined computer rereads
//! its address, the active IPv4 networks and its Bluetooth link when the service reports a
//! change, instead of on a short timer. A notice carries no state and authorizes nothing: it only
//! means "reread". Callers keep a slow periodic reread as well, in case a notice is ever lost.
use blueroute_core::{CoreError, ErrorKind};
use futures_lite::{StreamExt, future};
use zbus::message::Type as MessageType;
use zbus::{Connection, MatchRule, MessageStream};

use crate::PeerHandle;

const NM_SERVICE: &str = "org.freedesktop.NetworkManager";
const BLUEZ_SERVICE: &str = "org.bluez";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const PROPERTIES_CHANGED: &str = "PropertiesChanged";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
/// Signals that add, change or remove connection profiles, and so which addresses BlueRoute owns.
const NM_PROFILE_INTERFACES: [&str; 2] = [
    "org.freedesktop.NetworkManager.Settings",
    "org.freedesktop.NetworkManager.Settings.Connection",
];
/// Objects whose property changes can change which IPv4 networks are active where. Wi-Fi access
/// point, scan and statistics updates are on other interfaces, so the bus never delivers them.
const NM_ACTIVE_STATE_INTERFACES: [&str; 4] = [
    "org.freedesktop.NetworkManager",
    "org.freedesktop.NetworkManager.Device",
    "org.freedesktop.NetworkManager.IP4Config",
    "org.freedesktop.NetworkManager.Connection.Active",
];
/// Any queued notice already means "reread", so a small queue loses nothing that matters.
const QUEUE: usize = 16;

fn changes_error(
    kind: ErrorKind,
    message: &'static str,
    error: impl std::fmt::Display,
) -> CoreError {
    CoreError::with_diagnostic(kind, message, error.to_string())
}

/// Signal subscriptions on one bus connection, polled without waiting. Kept on a connection of
/// their own: a full signal queue stops a zbus connection from reading, which must never hold up
/// the replies to calls made on another connection.
struct ChangeStreams {
    streams: Vec<MessageStream>,
    kind: ErrorKind,
}

impl ChangeStreams {
    async fn subscribe(
        connection: &Connection,
        rules: Vec<MatchRule<'static>>,
        kind: ErrorKind,
    ) -> Result<Self, CoreError> {
        let mut streams = Vec::with_capacity(rules.len());
        for rule in rules {
            streams.push(
                MessageStream::for_match_rule(rule, connection, Some(QUEUE))
                    .await
                    .map_err(|error| {
                        changes_error(kind, "failed to subscribe to changes", error)
                    })?,
            );
        }
        Ok(Self { streams, kind })
    }

    fn take_changed(&mut self) -> Result<bool, CoreError> {
        let mut changed = false;
        for stream in &mut self.streams {
            while let Some(next) = future::block_on(future::poll_once(stream.next())) {
                match next {
                    Some(Ok(_)) => changed = true,
                    Some(Err(error)) => {
                        return Err(changes_error(
                            self.kind,
                            "failed to read a change notice",
                            error,
                        ));
                    }
                    None => {
                        return Err(CoreError::new(
                            self.kind,
                            "a change notice subscription ended",
                        ));
                    }
                }
            }
        }
        Ok(changed)
    }
}

fn rule_error(kind: ErrorKind) -> impl Fn(zbus::Error) -> CoreError {
    move |error| changes_error(kind, "failed to build a change notice rule", error)
}

/// `PropertiesChanged` for `interface`, sent by the current owner of `sender`, optionally only
/// on `path`.
fn properties_changed(
    sender: &'static str,
    path: Option<&str>,
    interface: &'static str,
    kind: ErrorKind,
) -> Result<MatchRule<'static>, CoreError> {
    let mut rule = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(sender)
        .and_then(|rule| rule.interface(PROPERTIES_INTERFACE))
        .and_then(|rule| rule.member(PROPERTIES_CHANGED))
        .and_then(|rule| rule.arg(0, interface))
        .map_err(rule_error(kind))?;
    if let Some(path) = path {
        rule = rule.path(path.to_owned()).map_err(rule_error(kind))?;
    }
    Ok(rule.build())
}

async fn system_bus(kind: ErrorKind) -> Result<Connection, CoreError> {
    Connection::system().await.map_err(|error| {
        changes_error(
            kind,
            "failed to connect to the system bus for change notices",
            error,
        )
    })
}

/// A subscription to NetworkManager's change signals.
pub struct NetworkManagerChanges(ChangeStreams);

impl NetworkManagerChanges {
    const KIND: ErrorKind = ErrorKind::NetworkBackendUnavailable;

    pub async fn connect_system() -> Result<Self, CoreError> {
        Self::connect(&system_bus(Self::KIND).await?).await
    }

    /// Subscribe before the first read, so no change between that read and the subscription is
    /// missed. Only signals sent by the current owner of NetworkManager's bus name count.
    pub async fn connect(connection: &Connection) -> Result<Self, CoreError> {
        let mut rules = Vec::new();
        for interface in NM_PROFILE_INTERFACES {
            rules.push(
                MatchRule::builder()
                    .msg_type(MessageType::Signal)
                    .sender(NM_SERVICE)
                    .and_then(|rule| rule.interface(interface))
                    .map_err(rule_error(Self::KIND))?
                    .build(),
            );
        }
        for interface in NM_ACTIVE_STATE_INTERFACES {
            rules.push(properties_changed(NM_SERVICE, None, interface, Self::KIND)?);
        }
        Ok(Self(
            ChangeStreams::subscribe(connection, rules, Self::KIND).await?,
        ))
    }

    /// Whether NetworkManager reported a change since the last call. Never waits. An error means
    /// the subscription ended, so changes can no longer be seen.
    pub fn take_changed(&mut self) -> Result<bool, CoreError> {
        self.0.take_changed()
    }
}

/// A subscription to BlueZ's changes for one Bluetooth peer's link: the peer device and its
/// network profile, its adapter, and either object appearing or going away. Changes to other
/// devices (such as headphones) are filtered out by the bus.
pub struct BluezLinkChanges(ChangeStreams);

impl BluezLinkChanges {
    const KIND: ErrorKind = ErrorKind::BluezUnavailable;

    pub async fn connect_system(peer: &PeerHandle) -> Result<Self, CoreError> {
        Self::connect(&system_bus(Self::KIND).await?, peer).await
    }

    /// Subscribe before the first check, so no change in between is missed. Only signals sent by
    /// the current owner of BlueZ's bus name count.
    pub async fn connect(connection: &Connection, peer: &PeerHandle) -> Result<Self, CoreError> {
        let device = peer.as_str();
        let adapter = device
            .rsplit_once("/dev_")
            .map(|(adapter, _)| adapter)
            .filter(|adapter| !adapter.is_empty())
            .ok_or_else(|| {
                CoreError::new(
                    ErrorKind::ProtocolError,
                    "Bluetooth peer handle does not identify its adapter",
                )
            })?;
        let mut rules = vec![
            properties_changed(
                BLUEZ_SERVICE,
                Some(device),
                "org.bluez.Network1",
                Self::KIND,
            )?,
            properties_changed(BLUEZ_SERVICE, Some(device), "org.bluez.Device1", Self::KIND)?,
            properties_changed(
                BLUEZ_SERVICE,
                Some(adapter),
                "org.bluez.Adapter1",
                Self::KIND,
            )?,
        ];
        for member in ["InterfacesAdded", "InterfacesRemoved"] {
            for path in [device, adapter] {
                rules.push(
                    MatchRule::builder()
                        .msg_type(MessageType::Signal)
                        .sender(BLUEZ_SERVICE)
                        .and_then(|rule| rule.interface(OBJECT_MANAGER))
                        .and_then(|rule| rule.member(member))
                        .and_then(|rule| rule.arg_path(0, path.to_owned()))
                        .map_err(rule_error(Self::KIND))?
                        .build(),
                );
            }
        }
        Ok(Self(
            ChangeStreams::subscribe(connection, rules, Self::KIND).await?,
        ))
    }

    /// Whether BlueZ reported a change to this link since the last call. Never waits. An error
    /// means the subscription ended, so changes can no longer be seen.
    pub fn take_changed(&mut self) -> Result<bool, CoreError> {
        self.0.take_changed()
    }
}
