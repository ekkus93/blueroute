//! Change notices from NetworkManager and BlueZ (RIG-27, RIG-28), so a joined computer rereads
//! its address, the active IPv4 networks and its Bluetooth link when the service reports a
//! change, instead of on a short timer, and the daemon's host check runs as soon as either
//! service restarts or reports a change (P13-001). A notice carries no state and authorizes
//! nothing: it only means "reread". Callers keep a slow periodic reread as well, in case a notice
//! is ever lost.
use std::collections::HashMap;
use std::pin::Pin;
use std::task::Poll;

use blueroute_core::{CoreError, ErrorKind};
use futures_lite::{Stream, StreamExt, future};
use zbus::message::Type as MessageType;
use zbus::zvariant::{ObjectPath, OwnedValue};
use zbus::{Connection, MatchRule, Message, MessageStream};

use crate::PeerHandle;

const NM_SERVICE: &str = "org.freedesktop.NetworkManager";
const BLUEZ_SERVICE: &str = "org.bluez";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const PROPERTIES_CHANGED: &str = "PropertiesChanged";
const OBJECT_MANAGER: &str = "org.freedesktop.DBus.ObjectManager";
const BUS_SERVICE: &str = "org.freedesktop.DBus";
const NAME_OWNER_CHANGED: &str = "NameOwnerChanged";
const ADAPTER_INTERFACE: &str = "org.bluez.Adapter1";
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
        let rules = network_manager_rules(Self::KIND)?;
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

/// NetworkManager's profile and active-state rules, shared by both NetworkManager subscribers.
fn network_manager_rules(kind: ErrorKind) -> Result<Vec<MatchRule<'static>>, CoreError> {
    let mut rules = Vec::new();
    for interface in NM_PROFILE_INTERFACES {
        rules.push(
            MatchRule::builder()
                .msg_type(MessageType::Signal)
                .sender(NM_SERVICE)
                .and_then(|rule| rule.interface(interface))
                .map_err(rule_error(kind))?
                .build(),
        );
    }
    for interface in NM_ACTIVE_STATE_INTERFACES {
        rules.push(properties_changed(NM_SERVICE, None, interface, kind)?);
    }
    Ok(rules)
}

/// Whether a delivered signal means the host should be checked again. The bus has already
/// filtered by sender and interface; BlueZ's object signals are also sent for every remote device
/// seen in a scan, so only an adapter object (`/org/bluez/hciN`) appearing or going away counts.
fn host_change_counts(message: &Message) -> bool {
    let header = message.header();
    let member = header.member().map(|member| member.as_str());
    if header.interface().map(|interface| interface.as_str()) != Some(OBJECT_MANAGER) {
        return true;
    }
    if !matches!(member, Some("InterfacesAdded" | "InterfacesRemoved")) {
        return false;
    }
    // InterfacesAdded carries `(o, a{sa{sv}})` and InterfacesRemoved `(o, as)`.
    type Added<'a> = (ObjectPath<'a>, HashMap<String, HashMap<String, OwnedValue>>);
    let body = message.body();
    let path = match member {
        Some("InterfacesAdded") => body.deserialize::<Added<'_>>().map(|(path, _)| path),
        _ => body
            .deserialize::<(ObjectPath<'_>, Vec<String>)>()
            .map(|(path, _)| path),
    };
    path.is_ok_and(|path| is_adapter_path(path.as_str()))
}

fn is_adapter_path(path: &str) -> bool {
    path.strip_prefix("/org/bluez/hci")
        .is_some_and(|index| !index.is_empty() && index.bytes().all(|byte| byte.is_ascii_digit()))
}

/// Everything the running host check depends on: BlueZ or NetworkManager restarting (their bus
/// name changing owner), NetworkManager's profiles, devices, addresses and active connections,
/// and BlueZ's adapters (power, appearing, going away). Signals about remote Bluetooth devices,
/// such as headphones or scan results, do not count.
pub struct HostChanges {
    streams: Vec<MessageStream>,
}

impl HostChanges {
    const KIND: ErrorKind = ErrorKind::Internal;

    pub async fn connect_system() -> Result<Self, CoreError> {
        Self::connect(&system_bus(Self::KIND).await?).await
    }

    /// Subscribe on a connection of its own (see `ChangeStreams`). Only signals from the bus
    /// itself or from the current owners of BlueZ's and NetworkManager's names count.
    pub async fn connect(connection: &Connection) -> Result<Self, CoreError> {
        let mut rules = Vec::new();
        for service in [BLUEZ_SERVICE, NM_SERVICE] {
            rules.push(
                MatchRule::builder()
                    .msg_type(MessageType::Signal)
                    .sender(BUS_SERVICE)
                    .and_then(|rule| rule.interface(BUS_SERVICE))
                    .and_then(|rule| rule.member(NAME_OWNER_CHANGED))
                    .and_then(|rule| rule.arg(0, service))
                    .map_err(rule_error(Self::KIND))?
                    .build(),
            );
        }
        rules.extend(network_manager_rules(Self::KIND)?);
        rules.push(properties_changed(
            BLUEZ_SERVICE,
            None,
            ADAPTER_INTERFACE,
            Self::KIND,
        )?);
        for member in ["InterfacesAdded", "InterfacesRemoved"] {
            rules.push(
                MatchRule::builder()
                    .msg_type(MessageType::Signal)
                    .sender(BLUEZ_SERVICE)
                    .and_then(|rule| rule.interface(OBJECT_MANAGER))
                    .and_then(|rule| rule.member(member))
                    .map_err(rule_error(Self::KIND))?
                    .build(),
            );
        }
        Ok(Self {
            streams: ChangeStreams::subscribe(connection, rules, Self::KIND)
                .await?
                .streams,
        })
    }

    /// Wait for the next change that counts. An error means the subscription ended, so changes
    /// can no longer be seen.
    pub async fn next_change(&mut self) -> Result<(), CoreError> {
        loop {
            let next = std::future::poll_fn(|cx| {
                for stream in &mut self.streams {
                    if let Poll::Ready(item) = Pin::new(stream).poll_next(cx) {
                        return Poll::Ready(item);
                    }
                }
                Poll::Pending
            })
            .await;
            match next {
                Some(Ok(message)) if host_change_counts(&message) => return Ok(()),
                Some(Ok(_)) => {}
                Some(Err(error)) => {
                    return Err(changes_error(
                        Self::KIND,
                        "failed to read a change notice",
                        error,
                    ));
                }
                None => {
                    return Err(CoreError::new(
                        Self::KIND,
                        "a change notice subscription ended",
                    ));
                }
            }
        }
    }

    /// Drop every notice already delivered, after one check has been asked for. Never waits.
    pub fn drain(&mut self) -> Result<(), CoreError> {
        for stream in &mut self.streams {
            while let Some(next) = future::block_on(future::poll_once(stream.next())) {
                match next {
                    Some(Ok(_)) => {}
                    Some(Err(error)) => {
                        return Err(changes_error(
                            Self::KIND,
                            "failed to read a change notice",
                            error,
                        ));
                    }
                    None => {
                        return Err(CoreError::new(
                            Self::KIND,
                            "a change notice subscription ended",
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use zbus::zvariant::Value;

    use super::*;

    fn object_signal(member: &str, path: &str) -> Message {
        let object = ObjectPath::try_from(path).unwrap();
        let builder = Message::signal("/", OBJECT_MANAGER, member).unwrap();
        if member == "InterfacesAdded" {
            let powered: HashMap<&str, Value<'_>> = HashMap::from([("Powered", Value::from(true))]);
            let interfaces = HashMap::from([("org.bluez.Adapter1", powered)]);
            builder.build(&(object, interfaces)).unwrap()
        } else {
            builder
                .build(&(object, vec!["org.bluez.Adapter1"]))
                .unwrap()
        }
    }

    #[test]
    fn only_an_adapter_object_appearing_or_going_counts_among_bluez_object_signals() {
        assert!(host_change_counts(&object_signal(
            "InterfacesRemoved",
            "/org/bluez/hci0"
        )));
        assert!(host_change_counts(&object_signal(
            "InterfacesRemoved",
            "/org/bluez/hci12"
        )));
        assert!(!host_change_counts(&object_signal(
            "InterfacesAdded",
            "/org/bluez/hci0/dev_74_75_48_C5_01_38"
        )));
        assert!(!host_change_counts(&object_signal(
            "InterfacesRemoved",
            "/org/bluez"
        )));
        assert!(!host_change_counts(&object_signal(
            "InterfacesRemoved",
            "/org/bluez/hcix"
        )));
        let other = Message::signal("/", OBJECT_MANAGER, "Other")
            .unwrap()
            .build(&())
            .unwrap();
        assert!(!host_change_counts(&other));
        let property = Message::signal("/org/bluez/hci0", PROPERTIES_INTERFACE, PROPERTIES_CHANGED)
            .unwrap()
            .build(&("org.bluez.Adapter1",))
            .unwrap();
        assert!(host_change_counts(&property));
    }
}
