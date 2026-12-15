use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_io::Timer;
use futures_lite::{StreamExt, future};
use zbus::fdo::DBusProxy;
use zbus::message::Type as MessageType;
use zbus::names::{BusName, OwnedInterfaceName};
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, MatchRule, Message, MessageStream, Proxy};

use blueroute_core::{CoreError, ErrorKind};

use crate::{
    AdapterHandle, BackendFuture, BluezBackend, NapEvent, NapEventSubscription,
    NetworkInterfaceHandle, PanAttachment, PanBackend, PanRole, PanuEvent, PanuEventSubscription,
    PeerHandle,
};

const BLUEZ_SERVICE: &str = "org.bluez";
const ADAPTER_INTERFACE: &str = "org.bluez.Adapter1";
const NETWORK_INTERFACE: &str = "org.bluez.Network1";
const NETWORK_SERVER_INTERFACE: &str = "org.bluez.NetworkServer1";
const DEVICE_INTERFACE: &str = "org.bluez.Device1";
const OBJECT_MANAGER_INTERFACE: &str = "org.freedesktop.DBus.ObjectManager";
const PROPERTIES_INTERFACE: &str = "org.freedesktop.DBus.Properties";
const INTERFACES_REMOVED: &str = "InterfacesRemoved";
const PROPERTIES_CHANGED: &str = "PropertiesChanged";
const CONNECT_METHOD: &str = "Connect";
const DISCONNECT_METHOD: &str = "Disconnect";
const REGISTER_METHOD: &str = "Register";
const UNREGISTER_METHOD: &str = "Unregister";
const CONNECTED_PROPERTY: &str = "Connected";
const POWERED_PROPERTY: &str = "Powered";
const INTERFACE_PROPERTY: &str = "Interface";
const ADDRESS_PROPERTY: &str = "Address";
const REMOTE_NAP_ROLE: &str = "nap";
const LOCAL_NAP_ROLE: &str = "nap";
const SIGNAL_QUEUE_CAPACITY: usize = 64;
const PANU_CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const DEVICE_DISCONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const PANU_INTERFACE_SETTLE_DELAY: Duration = Duration::from_millis(300);
const NAP_EVENT_POLL_INTERVAL: Duration = Duration::from_millis(250);
const SYS_CLASS_NET: &str = "/sys/class/net";

#[derive(Debug, Default)]
pub(crate) struct NapControl {
    states: Mutex<HashMap<AdapterHandle, NapLifecycleState>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum NapLifecycleState {
    Registering(NapRegistration),
    Active(NapRegistration),
    Stopping(NapRegistration),
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct NapRegistration {
    bridge: NetworkInterfaceHandle,
    bluez_owner: String,
}

impl PanBackend for BluezBackend {
    fn connect_panu(&self, peer: PeerHandle) -> BackendFuture<'_, PanAttachment> {
        Box::pin(async move { connect_panu(&self.connection, &peer).await })
    }

    fn disconnect_panu(&self, peer: PeerHandle) -> BackendFuture<'_, ()> {
        Box::pin(async move { disconnect_panu(&self.connection, &peer).await })
    }

    fn subscribe_panu_events(
        &self,
        attachment: PanAttachment,
    ) -> BackendFuture<'_, Box<dyn PanuEventSubscription>> {
        Box::pin(async move {
            validate_panu_attachment(&attachment)?;
            // Subscribe before taking the state snapshot so a loss cannot fall into a
            // check-then-subscribe race window.
            let stream = bluez_signal_stream(&self.connection).await?;
            let observed =
                current_panu_attachment(&self.connection, attachment.peer.as_ref().unwrap())
                    .await?;
            let connected = observed_panu_is_same(&attachment, observed.as_ref());
            Ok(Box::new(BluezPanuSubscription {
                connection: self.connection.clone(),
                stream,
                attachment,
                pending_loss: !connected,
                finished: false,
            }) as Box<dyn PanuEventSubscription>)
        })
    }

    fn start_nap(
        &self,
        adapter: AdapterHandle,
        bridge: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, PanAttachment> {
        let control = Arc::clone(&self.nap);
        Box::pin(async move { start_nap(&self.connection, &control, &adapter, &bridge).await })
    }

    fn subscribe_nap_events(
        &self,
        adapter: AdapterHandle,
        attachment: PanAttachment,
    ) -> BackendFuture<'_, Box<dyn NapEventSubscription>> {
        let control = Arc::clone(&self.nap);
        Box::pin(async move {
            validate_nap_service_attachment(&attachment)?;
            let owner = current_bluez_owner(&self.connection)
                .await?
                .ok_or_else(|| {
                    CoreError::new(
                        ErrorKind::BluezUnavailable,
                        "BlueZ is not available on the system D-Bus",
                    )
                })?;
            ensure_owned_nap_registration(&control, &adapter, &attachment.interface, &owner)?;
            let clients = nap_client_interfaces(&attachment.interface)?;
            // Treat the initial authoritative bridge snapshot as attachments so a PANU
            // that connected between start_nap and subscription cannot be lost.
            let mut pending = VecDeque::new();
            queue_nap_client_changes(&BTreeSet::new(), &clients, &mut pending);
            Ok(Box::new(BluezNapSubscription {
                connection: self.connection.clone(),
                control,
                adapter,
                bridge: attachment.interface,
                bluez_owner: owner,
                clients,
                pending,
            }) as Box<dyn NapEventSubscription>)
        })
    }

    fn stop_nap(&self, adapter: AdapterHandle) -> BackendFuture<'_, ()> {
        let control = Arc::clone(&self.nap);
        Box::pin(async move { stop_nap(&self.connection, &control, &adapter).await })
    }
}

/// Disconnect a PANU link only when the freshly observed BlueZ attachment
/// still matches the exact peer and interface returned to this runtime.
///
/// A disappeared link is already clean. A replacement attachment must not be
/// disconnected using a stale join handle. This is a point-in-time guard:
/// concurrent BlueZ changes and daemon-restart ownership still need P6-009
/// reconciliation before production joining can be enabled.
impl BluezBackend {
    /// Re-observe the exact BlueZ PANU peer and interface before opening an
    /// outbound authenticated control socket. An absent link is not a usable
    /// transport, even if its NetworkManager address still appears active.
    /// This snapshot does not replace continuous PANU loss supervision.
    pub async fn require_matching_panu(&self, expected: &PanAttachment) -> Result<(), CoreError> {
        validate_panu_attachment(expected)?;
        let peer = expected.peer.as_ref().expect("validated PANU peer");
        let observed = current_panu_attachment(&self.connection, peer).await?;
        require_matching_panu_observation(expected, observed.as_ref())
    }

    /// The live PANU attachment for `peer`, if BlueZ reports one. Read-only observation used by
    /// restart-safe cleanup; it proves nothing about ownership by itself.
    pub async fn observe_panu(
        &self,
        peer: &PeerHandle,
    ) -> Result<Option<PanAttachment>, CoreError> {
        current_panu_attachment(&self.connection, peer).await
    }

    /// Whether BlueZ currently has the device object (with its Network1 interface) at `peer`.
    /// A missing object means the device was removed (unpaired) or its adapter is gone, or the
    /// path is stale. Callers decide what that proves: package removal keeps it inconclusive; a
    /// joined client's leave takes it as the link being gone (decision 2026-12-12).
    pub async fn panu_device_present(&self, peer: &PeerHandle) -> Result<bool, CoreError> {
        let proxy = network_proxy(&self.connection, peer).await?;
        match proxy.get_property::<bool>(CONNECTED_PROPERTY).await {
            Ok(_) => Ok(true),
            Err(error) if network_interface_is_absent(&error) => Ok(false),
            Err(error) => Err(property_error(CONNECTED_PROPERTY, error)),
        }
    }

    /// Whether `adapter` currently lists the network-host (NAP) service, which BlueZ adds while a
    /// NAP server is registered on it. An adapter that went away and came back (unplugged, driver
    /// reloaded) has lost the registration although BlueZ kept running (RIG-26). Powering the
    /// adapter off keeps it. A missing adapter is an error, not `false`.
    pub async fn nap_service_listed(&self, adapter: &AdapterHandle) -> Result<bool, CoreError> {
        const NAP_UUID: &str = "00001116-0000-1000-8000-00805f9b34fb";
        let proxy = crate::uncached_proxy(
            &self.connection,
            BLUEZ_SERVICE,
            adapter.as_str(),
            ADAPTER_INTERFACE,
        )
        .await
        .map_err(|error| {
            pan_error(
                ErrorKind::BluezUnavailable,
                "failed to access the Bluetooth adapter",
                error,
            )
        })?;
        let uuids: Vec<String> = match proxy.get_property("UUIDs").await {
            Ok(uuids) => uuids,
            Err(error) if dbus_object_is_absent(&error) => {
                return Err(pan_error(
                    ErrorKind::MissingAdapter,
                    "the Bluetooth adapter hosting the network is gone",
                    error,
                ));
            }
            Err(error) => return Err(property_error("UUIDs", error)),
        };
        Ok(uuids.iter().any(|uuid| uuid.eq_ignore_ascii_case(NAP_UUID)))
    }

    /// Whether BlueZ's cached service list for `peer` includes the network-host (NAP) service.
    /// `None` when BlueZ has not resolved the device's services at all. The list is recorded
    /// when the devices pair, so a host paired before it started hosting lacks NAP until the
    /// two pair again (RIG-21); NetworkManager then offers no Bluetooth device for it.
    pub async fn offers_nap(&self, peer: &PeerHandle) -> Result<Option<bool>, CoreError> {
        const NAP_UUID: &str = "00001116-0000-1000-8000-00805f9b34fb";
        let proxy = crate::uncached_proxy(
            &self.connection,
            BLUEZ_SERVICE,
            peer.as_str(),
            DEVICE_INTERFACE,
        )
        .await
        .map_err(|error| {
            pan_error(
                ErrorKind::PanFailure,
                "failed to access the network host's Bluetooth device",
                error,
            )
        })?;
        let uuids: Vec<String> = proxy
            .get_property("UUIDs")
            .await
            .map_err(|error| property_error("UUIDs", error))?;
        if uuids.is_empty() {
            return Ok(None);
        }
        Ok(Some(
            uuids.iter().any(|uuid| uuid.eq_ignore_ascii_case(NAP_UUID)),
        ))
    }

    /// Disconnect a host's client device entirely and wait until BlueZ reports it disconnected
    /// (RIG-02). Only for a peer whose NAP session the kernel proved was bridged into this
    /// network's bridge: BlueZ offers no per-session disconnect for NAP clients, so every other
    /// profile of that device drops too. A device that is gone or already disconnected is done.
    /// The Bluetooth address of `adapter` (P9-004 T6d3b: this node's radio hint).
    pub async fn adapter_address(&self, adapter: &AdapterHandle) -> Result<[u8; 6], CoreError> {
        parse_bd_address(&adapter_address_text(&self.connection, adapter.as_str()).await?)
    }

    /// The address of the local adapter `peer` is reached through: the address the peer sees
    /// for this computer on that link.
    pub async fn local_address_for_peer(&self, peer: &PeerHandle) -> Result<[u8; 6], CoreError> {
        parse_bd_address(&local_adapter_address_for_peer(&self.connection, peer).await?)
    }

    pub async fn disconnect_device(&self, peer: &PeerHandle) -> Result<(), CoreError> {
        let proxy = crate::uncached_proxy(
            &self.connection,
            BLUEZ_SERVICE,
            peer.as_str(),
            DEVICE_INTERFACE,
        )
        .await
        .map_err(|error| {
            pan_error(
                ErrorKind::PanFailure,
                "failed to access a Bluetooth network client",
                error,
            )
        })?;
        match proxy.call_method(DISCONNECT_METHOD, &()).await {
            Ok(_) => {}
            Err(error) if disconnect_is_already_absent(&error) => return Ok(()),
            Err(error) => return Err(disconnect_error(error)),
        }
        let deadline = std::time::Instant::now() + DEVICE_DISCONNECT_TIMEOUT;
        loop {
            match proxy.get_property::<bool>(CONNECTED_PROPERTY).await {
                Ok(false) => return Ok(()),
                Err(error) if network_interface_is_absent(&error) => return Ok(()),
                Ok(true) if std::time::Instant::now() < deadline => {
                    Timer::after(NAP_EVENT_POLL_INTERVAL).await;
                }
                Ok(true) => {
                    return Err(CoreError::new(
                        ErrorKind::PanFailure,
                        "a BlueRoute network client is still connected after disconnecting it",
                    ));
                }
                Err(error) => return Err(property_error(CONNECTED_PROPERTY, error)),
            }
        }
    }

    pub async fn disconnect_matching_panu(
        &self,
        expected: &PanAttachment,
    ) -> Result<(), CoreError> {
        validate_panu_attachment(expected)?;
        let peer = expected.peer.as_ref().expect("validated PANU peer");
        let observed = current_panu_attachment(&self.connection, peer).await?;
        if should_disconnect_matching_panu(expected, observed.as_ref())? {
            disconnect_panu(&self.connection, peer).await?;
        }
        Ok(())
    }
}

fn observed_panu_is_same(expected: &PanAttachment, observed: Option<&PanAttachment>) -> bool {
    observed == Some(expected)
}

fn require_matching_panu_observation(
    expected: &PanAttachment,
    observed: Option<&PanAttachment>,
) -> Result<(), CoreError> {
    validate_panu_attachment(expected)?;
    match observed {
        Some(current) if current == expected => Ok(()),
        None => Err(CoreError::new(
            ErrorKind::PanFailure,
            "PANU link disappeared before outbound control connection",
        )),
        Some(_) => Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU attachment changed before outbound control connection",
        )),
    }
}

fn should_disconnect_matching_panu(
    expected: &PanAttachment,
    observed: Option<&PanAttachment>,
) -> Result<bool, CoreError> {
    validate_panu_attachment(expected)?;
    match observed {
        None => Ok(false),
        Some(current) if current == expected => Ok(true),
        Some(_) => Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU attachment changed before cleanup; refusing to disconnect a replacement link",
        )),
    }
}

struct BluezPanuSubscription {
    connection: Connection,
    stream: MessageStream,
    attachment: PanAttachment,
    pending_loss: bool,
    finished: bool,
}

impl PanuEventSubscription for BluezPanuSubscription {
    fn next_event(&mut self) -> BackendFuture<'_, Option<PanuEvent>> {
        Box::pin(async move {
            if self.finished {
                return Ok(None);
            }
            if self.pending_loss {
                self.pending_loss = false;
                self.finished = true;
                return Ok(Some(PanuEvent::Lost(self.attachment.clone())));
            }

            let peer = self
                .attachment
                .peer
                .as_ref()
                .expect("validated PANU attachment must have a peer")
                .clone();
            loop {
                let Some(message) = self.stream.next().await else {
                    return Ok(None);
                };
                let message = message.map_err(|error| {
                    pan_error(
                        ErrorKind::BluezUnavailable,
                        "failed while receiving Bluetooth PAN link changes",
                        error,
                    )
                })?;
                if !panu_loss_trigger(&message, &peer)? {
                    continue;
                }
                let observed = current_panu_attachment(&self.connection, &peer).await?;
                if !observed_panu_is_same(&self.attachment, observed.as_ref()) {
                    // A replacement attachment on the same peer is not the
                    // original session's PANU link. Retire the old generation.
                    self.finished = true;
                    return Ok(Some(PanuEvent::Lost(self.attachment.clone())));
                }
            }
        })
    }
}

struct BluezNapSubscription {
    connection: Connection,
    control: Arc<NapControl>,
    adapter: AdapterHandle,
    bridge: NetworkInterfaceHandle,
    bluez_owner: String,
    clients: BTreeSet<NetworkInterfaceHandle>,
    pending: VecDeque<NapEvent>,
}

impl NapEventSubscription for BluezNapSubscription {
    fn next_event(&mut self) -> BackendFuture<'_, Option<NapEvent>> {
        Box::pin(async move {
            if !self.registration_is_current().await? {
                self.pending.clear();
                return Ok(None);
            }
            if let Some(event) = self.pending.pop_front() {
                return Ok(Some(event));
            }

            loop {
                Timer::after(NAP_EVENT_POLL_INTERVAL).await;
                if !self.registration_is_current().await? {
                    self.pending.clear();
                    return Ok(None);
                }
                let current = nap_client_interfaces(&self.bridge)?;
                queue_nap_client_changes(&self.clients, &current, &mut self.pending);
                self.clients = current;
                if let Some(event) = self.pending.pop_front() {
                    return Ok(Some(event));
                }
            }
        })
    }
}

impl BluezNapSubscription {
    async fn registration_is_current(&self) -> Result<bool, CoreError> {
        let owner = current_bluez_owner(&self.connection).await?;
        if owner.as_deref() != Some(self.bluez_owner.as_str()) {
            return Ok(false);
        }
        nap_registration_is_active(
            &self.control,
            &self.adapter,
            &self.bridge,
            &self.bluez_owner,
        )
    }
}

async fn start_nap(
    connection: &Connection,
    control: &NapControl,
    adapter: &AdapterHandle,
    bridge: &NetworkInterfaceHandle,
) -> Result<PanAttachment, CoreError> {
    validate_nap_bridge(bridge)?;
    ensure_adapter_powered(connection, adapter).await?;
    let owner = current_bluez_owner(connection).await?.ok_or_else(|| {
        CoreError::new(
            ErrorKind::BluezUnavailable,
            "BlueZ is not available on the system D-Bus",
        )
    })?;
    let registration = NapRegistration {
        bridge: bridge.clone(),
        bluez_owner: owner,
    };

    if let Some(existing) = begin_nap_registration(control, adapter, &registration)? {
        return nap_service_attachment(existing.bridge);
    }

    let proxy = match network_server_proxy(connection, adapter, &registration.bluez_owner).await {
        Ok(proxy) => proxy,
        Err(error) => {
            return Err(cleanup_nap_setup_failure(control, adapter, error));
        }
    };
    match proxy
        .call_method(REGISTER_METHOD, &(LOCAL_NAP_ROLE, bridge.as_str()))
        .await
    {
        Ok(_) => {
            if let Err(error) = activate_nap_registration(control, adapter, &registration) {
                let cleanup = proxy
                    .call_method(UNREGISTER_METHOD, &(LOCAL_NAP_ROLE,))
                    .await;
                let state_cleanup = clear_nap_registration(control, adapter);
                return match (cleanup, state_cleanup) {
                    (Ok(_), Ok(())) => Err(error),
                    (cleanup, state_cleanup) => Err(CoreError::with_diagnostic(
                        ErrorKind::Internal,
                        "registered the Bluetooth NAP but failed to record or fully roll back its ownership state",
                        format!(
                            "state error: {error}; D-Bus rollback: {cleanup:?}; local-state rollback: {state_cleanup:?}"
                        ),
                    )),
                };
            }
            nap_service_attachment(bridge.clone())
        }
        Err(error) => match clear_nap_registration(control, adapter) {
            Ok(()) => Err(nap_register_error(error)),
            Err(state_error) => Err(CoreError::with_diagnostic(
                ErrorKind::Internal,
                "Bluetooth NAP registration failed and local ownership state could not be cleared",
                format!("register error: {error}; state error: {state_error}"),
            )),
        },
    }
}

async fn stop_nap(
    connection: &Connection,
    control: &NapControl,
    adapter: &AdapterHandle,
) -> Result<(), CoreError> {
    let owner = current_bluez_owner(connection).await?;
    let Some(registration) = begin_nap_stop(control, adapter, owner.as_deref())? else {
        return Ok(());
    };
    match crate::bluez::adapter_listed(connection, adapter).await {
        Ok(true) => {}
        // The adapter is gone, and BlueZ dropped the NAP registration with it: only this record
        // is left. Clearing it lets a NAP register again if an adapter returns on this path
        // (P13-004).
        Ok(false) => return clear_nap_registration(control, adapter),
        Err(error) => {
            return match restore_nap_registration(control, adapter, &registration) {
                Ok(()) => Err(error),
                Err(state_error) => Err(CoreError::with_diagnostic(
                    ErrorKind::Internal,
                    "failed to read the Bluetooth adapters and failed to restore local ownership state",
                    format!("adapter error: {error}; state error: {state_error}"),
                )),
            };
        }
    }

    let proxy = match network_server_proxy(connection, adapter, &registration.bluez_owner).await {
        Ok(proxy) => proxy,
        Err(error) => {
            return match restore_nap_registration(control, adapter, &registration) {
                Ok(()) => Err(error),
                Err(state_error) => Err(CoreError::with_diagnostic(
                    ErrorKind::Internal,
                    "failed to access the Bluetooth NAP server and failed to restore local ownership state",
                    format!("server error: {error}; state error: {state_error}"),
                )),
            };
        }
    };

    match proxy
        .call_method(UNREGISTER_METHOD, &(LOCAL_NAP_ROLE,))
        .await
    {
        Ok(_) => clear_nap_registration(control, adapter),
        Err(error) if nap_unregister_is_already_absent(&error) => {
            clear_nap_registration(control, adapter)
        }
        Err(error) => match restore_nap_registration(control, adapter, &registration) {
            Ok(()) => Err(nap_unregister_error(error)),
            Err(state_error) => Err(CoreError::with_diagnostic(
                ErrorKind::Internal,
                "failed to stop the Bluetooth NAP and failed to restore local ownership state",
                format!("unregister error: {error}; state error: {state_error}"),
            )),
        },
    }
}

fn begin_nap_registration(
    control: &NapControl,
    adapter: &AdapterHandle,
    requested: &NapRegistration,
) -> Result<Option<NapRegistration>, CoreError> {
    let mut states = control.states.lock().map_err(nap_state_lock_error)?;
    match states.get(adapter).cloned() {
        Some(NapLifecycleState::Active(existing))
            if existing.bluez_owner == requested.bluez_owner
                && existing.bridge == requested.bridge =>
        {
            Ok(Some(existing))
        }
        Some(NapLifecycleState::Active(existing))
            if existing.bluez_owner == requested.bluez_owner =>
        {
            Err(CoreError::with_diagnostic(
                ErrorKind::InvalidState,
                "Bluetooth NAP is already active on a different bridge",
                format!(
                    "active bridge {:?}; requested bridge {:?}",
                    existing.bridge.as_str(),
                    requested.bridge.as_str()
                ),
            ))
        }
        Some(NapLifecycleState::Registering(existing))
        | Some(NapLifecycleState::Stopping(existing))
            if existing.bluez_owner == requested.bluez_owner =>
        {
            Err(CoreError::new(
                ErrorKind::InvalidState,
                "another Bluetooth NAP lifecycle operation is already in progress",
            ))
        }
        Some(_) | None => {
            states.insert(
                adapter.clone(),
                NapLifecycleState::Registering(requested.clone()),
            );
            Ok(None)
        }
    }
}

fn activate_nap_registration(
    control: &NapControl,
    adapter: &AdapterHandle,
    registration: &NapRegistration,
) -> Result<(), CoreError> {
    let mut states = control.states.lock().map_err(nap_state_lock_error)?;
    match states.get(adapter) {
        Some(NapLifecycleState::Registering(current)) if current == registration => {
            states.insert(
                adapter.clone(),
                NapLifecycleState::Active(registration.clone()),
            );
            Ok(())
        }
        _ => Err(CoreError::new(
            ErrorKind::Internal,
            "Bluetooth NAP ownership state changed during registration",
        )),
    }
}

fn begin_nap_stop(
    control: &NapControl,
    adapter: &AdapterHandle,
    current_owner: Option<&str>,
) -> Result<Option<NapRegistration>, CoreError> {
    let mut states = control.states.lock().map_err(nap_state_lock_error)?;
    let Some(state) = states.get(adapter).cloned() else {
        return Ok(None);
    };
    let registration = match state {
        NapLifecycleState::Active(registration) => registration,
        NapLifecycleState::Registering(_) | NapLifecycleState::Stopping(_) => {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "another Bluetooth NAP lifecycle operation is already in progress",
            ));
        }
    };

    if current_owner != Some(registration.bluez_owner.as_str()) {
        states.remove(adapter);
        return Ok(None);
    }

    states.insert(
        adapter.clone(),
        NapLifecycleState::Stopping(registration.clone()),
    );
    Ok(Some(registration))
}

fn restore_nap_registration(
    control: &NapControl,
    adapter: &AdapterHandle,
    registration: &NapRegistration,
) -> Result<(), CoreError> {
    let mut states = control.states.lock().map_err(nap_state_lock_error)?;
    states.insert(
        adapter.clone(),
        NapLifecycleState::Active(registration.clone()),
    );
    Ok(())
}

fn clear_nap_registration(control: &NapControl, adapter: &AdapterHandle) -> Result<(), CoreError> {
    let mut states = control.states.lock().map_err(nap_state_lock_error)?;
    states.remove(adapter);
    Ok(())
}

fn cleanup_nap_setup_failure(
    control: &NapControl,
    adapter: &AdapterHandle,
    setup_error: CoreError,
) -> CoreError {
    match clear_nap_registration(control, adapter) {
        Ok(()) => setup_error,
        Err(state_error) => {
            let setup_diagnostic = setup_error
                .diagnostic()
                .unwrap_or_else(|| setup_error.message());
            CoreError::with_diagnostic(
                ErrorKind::Internal,
                "Bluetooth NAP setup failed and local ownership state could not be cleared",
                format!("setup error: {setup_diagnostic}; state error: {state_error}"),
            )
        }
    }
}

fn nap_registration_is_active(
    control: &NapControl,
    adapter: &AdapterHandle,
    bridge: &NetworkInterfaceHandle,
    owner: &str,
) -> Result<bool, CoreError> {
    let states = control.states.lock().map_err(nap_state_lock_error)?;
    Ok(matches!(
        states.get(adapter),
        Some(NapLifecycleState::Active(registration))
            if registration.bluez_owner == owner && registration.bridge == *bridge
    ))
}

fn ensure_owned_nap_registration(
    control: &NapControl,
    adapter: &AdapterHandle,
    bridge: &NetworkInterfaceHandle,
    owner: &str,
) -> Result<(), CoreError> {
    if nap_registration_is_active(control, adapter, bridge, owner)? {
        Ok(())
    } else {
        Err(CoreError::new(
            ErrorKind::InvalidState,
            "NAP event subscription requires an active NAP owned by this backend",
        ))
    }
}

fn nap_state_lock_error<T>(error: std::sync::PoisonError<T>) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::Internal,
        "Bluetooth NAP ownership-state lock failed",
        error.to_string(),
    )
}

pub(crate) async fn current_bluez_owner(
    connection: &Connection,
) -> Result<Option<String>, CoreError> {
    let proxy = DBusProxy::new(connection).await.map_err(|error| {
        pan_error(
            ErrorKind::BluezUnavailable,
            "failed to create a system D-Bus service proxy for Bluetooth NAP ownership",
            error,
        )
    })?;
    let service = BusName::try_from(BLUEZ_SERVICE).map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::Internal,
            "BlueZ service name is invalid",
            error.to_string(),
        )
    })?;
    let has_owner = proxy
        .name_has_owner(service.clone())
        .await
        .map_err(|error| {
            pan_error(
                ErrorKind::BluezUnavailable,
                "failed to query BlueZ service availability for Bluetooth NAP ownership",
                error,
            )
        })?;
    if !has_owner {
        return Ok(None);
    }
    proxy
        .get_name_owner(service)
        .await
        .map(|owner| Some(owner.as_str().to_owned()))
        .map_err(|error| {
            pan_error(
                ErrorKind::BluezUnavailable,
                "failed to identify the current BlueZ service instance",
                error,
            )
        })
}

async fn ensure_adapter_powered(
    connection: &Connection,
    adapter: &AdapterHandle,
) -> Result<(), CoreError> {
    let proxy = crate::uncached_proxy(
        connection,
        BLUEZ_SERVICE,
        adapter.as_str(),
        ADAPTER_INTERFACE,
    )
    .await
    .map_err(|error| {
        pan_error(
            ErrorKind::BluezUnavailable,
            "failed to access the Bluetooth adapter for NAP registration",
            error,
        )
    })?;
    let powered: bool = proxy
        .get_property(POWERED_PROPERTY)
        .await
        .map_err(|error| {
            let kind = if dbus_object_is_absent(&error) {
                ErrorKind::MissingAdapter
            } else {
                ErrorKind::BluezUnavailable
            };
            pan_error(kind, "failed to read Bluetooth adapter power state", error)
        })?;
    if powered {
        Ok(())
    } else {
        Err(CoreError::new(
            ErrorKind::AdapterDisabled,
            "Bluetooth adapter is powered off",
        ))
    }
}

async fn network_server_proxy<'a>(
    connection: &'a Connection,
    adapter: &'a AdapterHandle,
    bluez_owner: &'a str,
) -> Result<Proxy<'a>, CoreError> {
    // Target the exact BlueZ service instance that owns our lifecycle state. Using the
    // well-known org.bluez name here would allow a restart between ownership checks and
    // a destructive Unregister call to redirect that call to a different service instance.
    crate::uncached_proxy(
        connection,
        bluez_owner,
        adapter.as_str(),
        NETWORK_SERVER_INTERFACE,
    )
    .await
    .map_err(|error| {
        pan_error(
            ErrorKind::BluezUnavailable,
            "failed to create the BlueZ NAP server proxy",
            error,
        )
    })
}

fn validate_nap_bridge(bridge: &NetworkInterfaceHandle) -> Result<(), CoreError> {
    let name = bridge.as_str();
    if !valid_linux_interface_name(name) {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "NAP bridge is not a valid Linux interface name",
        ));
    }
    let path = std::path::Path::new(SYS_CLASS_NET).join(name);
    if !path.is_dir() {
        return Err(CoreError::with_diagnostic(
            ErrorKind::InvalidInput,
            "NAP bridge does not exist",
            path.display().to_string(),
        ));
    }
    if !path.join("bridge").is_dir() {
        return Err(CoreError::with_diagnostic(
            ErrorKind::InvalidInput,
            "NAP interface is not a Linux bridge",
            name.to_owned(),
        ));
    }
    Ok(())
}

fn valid_linux_interface_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 15
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\0')
}

fn validate_nap_service_attachment(attachment: &PanAttachment) -> Result<(), CoreError> {
    if attachment.role != PanRole::Nap {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "NAP event subscription requires a NAP attachment",
        ));
    }
    if attachment.peer.is_some() {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "NAP service attachment must not identify a remote peer",
        ));
    }
    validate_nap_bridge(&attachment.interface)
}

fn nap_service_attachment(bridge: NetworkInterfaceHandle) -> Result<PanAttachment, CoreError> {
    validate_nap_bridge(&bridge)?;
    Ok(PanAttachment {
        role: PanRole::Nap,
        interface: bridge,
        peer: None,
    })
}

fn nap_client_attachment(interface: NetworkInterfaceHandle) -> PanAttachment {
    PanAttachment {
        role: PanRole::Nap,
        interface,
        peer: None,
    }
}

fn nap_client_interfaces(
    bridge: &NetworkInterfaceHandle,
) -> Result<BTreeSet<NetworkInterfaceHandle>, CoreError> {
    validate_nap_bridge(bridge)?;
    let path = std::path::Path::new(SYS_CLASS_NET)
        .join(bridge.as_str())
        .join("brif");
    let entries = fs::read_dir(&path).map_err(|error| {
        pan_error(
            ErrorKind::PanFailure,
            "failed to inspect NAP bridge client interfaces",
            error,
        )
    })?;
    let mut clients = BTreeSet::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            pan_error(
                ErrorKind::PanFailure,
                "failed to inspect a NAP bridge member",
                error,
            )
        })?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if network_interface_is_bluetooth(&name)? {
            clients.insert(NetworkInterfaceHandle::new(name)?);
        }
    }
    Ok(clients)
}

fn network_interface_is_bluetooth(name: &str) -> Result<bool, CoreError> {
    let uevent = std::path::Path::new(SYS_CLASS_NET)
        .join(name)
        .join("uevent");
    let content = fs::read_to_string(&uevent).map_err(|error| {
        pan_error(
            ErrorKind::PanFailure,
            "failed to identify a NAP bridge member",
            error,
        )
    })?;
    Ok(uevent_reports_bluetooth(&content))
}

fn uevent_reports_bluetooth(content: &str) -> bool {
    content
        .lines()
        .any(|line| line.trim().eq_ignore_ascii_case("DEVTYPE=bluetooth"))
}

fn queue_nap_client_changes(
    previous: &BTreeSet<NetworkInterfaceHandle>,
    current: &BTreeSet<NetworkInterfaceHandle>,
    pending: &mut VecDeque<NapEvent>,
) {
    for interface in previous.difference(current) {
        pending.push_back(NapEvent::ClientDetached(nap_client_attachment(
            interface.clone(),
        )));
    }
    for interface in current.difference(previous) {
        pending.push_back(NapEvent::ClientAttached(nap_client_attachment(
            interface.clone(),
        )));
    }
}

fn nap_register_error(error: zbus::Error) -> CoreError {
    let (kind, message) = match crate::bluez_reply_error_name(&error) {
        Some(name) => nap_register_method_error(&name),
        None => (
            ErrorKind::BluezUnavailable,
            "Bluetooth NAP registration failed because BlueZ is unavailable",
        ),
    };
    pan_error(kind, message, error)
}

fn nap_register_method_error(name: &str) -> (ErrorKind, &'static str) {
    match name {
        "org.bluez.Error.AlreadyExists" => (
            ErrorKind::InvalidState,
            "a Bluetooth NAP server is already registered on this adapter",
        ),
        "org.bluez.Error.NotReady" => (
            ErrorKind::AdapterDisabled,
            "Bluetooth adapter is not ready to provide a NAP",
        ),
        "org.bluez.Error.InvalidArguments" => (
            ErrorKind::ProtocolError,
            "BlueZ rejected the NAP registration arguments",
        ),
        "org.bluez.Error.NotAuthorized" | "org.freedesktop.DBus.Error.AccessDenied" => (
            ErrorKind::CapabilityUnavailable,
            "Bluetooth NAP registration is not authorized on this system",
        ),
        "org.freedesktop.DBus.Error.ServiceUnknown"
        | "org.freedesktop.DBus.Error.NameHasNoOwner" => (
            ErrorKind::BluezUnavailable,
            "BlueZ restarted or became unavailable during NAP registration",
        ),
        "org.freedesktop.DBus.Error.UnknownMethod"
        | "org.freedesktop.DBus.Error.UnknownInterface"
        | "org.bluez.Error.NotSupported"
        | "org.bluez.Error.NotAvailable" => (
            ErrorKind::CapabilityUnavailable,
            "BlueZ does not provide the NAP server capability on this adapter",
        ),
        _ => (ErrorKind::PanFailure, "Bluetooth NAP registration failed"),
    }
}

fn nap_unregister_error(error: zbus::Error) -> CoreError {
    let kind = match &error {
        zbus::Error::MethodError(name, _, _)
            if matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.UnknownMethod"
                    | "org.freedesktop.DBus.Error.UnknownInterface"
                    | "org.bluez.Error.NotSupported"
                    | "org.bluez.Error.NotAvailable"
            ) =>
        {
            ErrorKind::CapabilityUnavailable
        }
        zbus::Error::MethodError(_, _, _) => ErrorKind::PanFailure,
        _ => ErrorKind::BluezUnavailable,
    };
    pan_error(kind, "failed to stop the Bluetooth NAP server", error)
}

fn nap_unregister_is_already_absent(error: &zbus::Error) -> bool {
    matches!(
        crate::dbus_error_name(error).as_deref(),
        Some(
            "org.bluez.Error.DoesNotExist"
                | "org.freedesktop.DBus.Error.UnknownObject"
                | "org.freedesktop.DBus.Error.UnknownInterface"
                | "org.freedesktop.DBus.Error.UnknownMethod"
                | "org.freedesktop.DBus.Error.ServiceUnknown"
                | "org.freedesktop.DBus.Error.NameHasNoOwner"
        )
    )
}

fn dbus_object_is_absent(error: &zbus::Error) -> bool {
    matches!(
        crate::dbus_error_name(error).as_deref(),
        Some(
            "org.bluez.Error.DoesNotExist"
                | "org.freedesktop.DBus.Error.UnknownObject"
                | "org.freedesktop.DBus.Error.UnknownInterface"
        )
    )
}

async fn connect_panu(
    connection: &Connection,
    peer: &PeerHandle,
) -> Result<PanAttachment, CoreError> {
    if let Some(attachment) = current_panu_attachment(connection, peer).await? {
        return Ok(attachment);
    }

    let local_address = local_adapter_address_for_peer(connection, peer).await?;
    let previous_interfaces = kernel_interfaces_with_address(&local_address)?;
    let proxy = network_proxy(connection, peer).await?;
    let connect = async {
        proxy
            .call_method(CONNECT_METHOD, &(REMOTE_NAP_ROLE,))
            .await
            .map(Some)
    };
    let timeout = async {
        Timer::after(PANU_CONNECT_TIMEOUT).await;
        Ok::<Option<Message>, zbus::Error>(None)
    };

    match future::race(connect, timeout).await {
        Ok(Some(reply)) => {
            let interface: String = reply.body().deserialize().map_err(|error| {
                pan_error(
                    ErrorKind::ProtocolError,
                    "BlueZ returned an invalid PAN interface name",
                    error,
                )
            })?;
            // BlueZ returns the kernel-created name (normally bnepN), but udev may
            // immediately rename that netdev according to predictable-interface policy.
            // Give udev a short settle window, then resolve the live kernel name.
            Timer::after(PANU_INTERFACE_SETTLE_DELAY).await;
            let current_interfaces = kernel_interfaces_with_address(&local_address)?;
            let interface = select_panu_interface_name(
                &interface,
                &current_interfaces,
                Some(&previous_interfaces),
            )?;
            panu_attachment(peer, interface)
        }
        Ok(None) => match abort_pending_panu_connect(connection, peer).await {
            Ok(()) => Err(CoreError::new(
                ErrorKind::PanFailure,
                "Bluetooth PAN connection timed out and was cancelled",
            )),
            Err(cleanup) => Err(CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "Bluetooth PAN connection timed out and cleanup failed",
                cleanup
                    .diagnostic()
                    .unwrap_or_else(|| cleanup.message())
                    .to_owned(),
            )),
        },
        Err(error) => {
            if let Ok(Some(attachment)) = current_panu_attachment(connection, peer).await {
                return Ok(attachment);
            }
            if connect_is_in_progress(&error) {
                return Err(pan_error(
                    ErrorKind::InvalidState,
                    "another Bluetooth PAN connection attempt is already in progress",
                    error,
                ));
            }
            if connect_is_already_connected(&error) {
                return Err(CoreError::new(
                    ErrorKind::ProtocolError,
                    "BlueZ reported an existing PAN connection without an active interface",
                ));
            }
            Err(connect_error(error))
        }
    }
}

async fn abort_pending_panu_connect(
    connection: &Connection,
    peer: &PeerHandle,
) -> Result<(), CoreError> {
    let proxy = network_proxy(connection, peer).await?;
    match proxy.call_method(DISCONNECT_METHOD, &()).await {
        Ok(_) => Ok(()),
        Err(error) if disconnect_is_already_absent(&error) => Ok(()),
        Err(error) => Err(disconnect_error(error)),
    }
}

async fn disconnect_panu(connection: &Connection, peer: &PeerHandle) -> Result<(), CoreError> {
    // Desired-state semantics: if the authoritative Network1 state is already down,
    // disconnect is complete without issuing another method call.
    if current_panu_attachment(connection, peer).await?.is_none() {
        return Ok(());
    }

    let proxy = network_proxy(connection, peer).await?;
    match proxy.call_method(DISCONNECT_METHOD, &()).await {
        Ok(_) => Ok(()),
        Err(error) if disconnect_is_already_absent(&error) => Ok(()),
        Err(error) => {
            // BlueZ Network1 has used generic Failed for some teardown paths. Re-read
            // the desired state before deciding that a failed method call is fatal.
            match current_panu_attachment(connection, peer).await {
                Ok(None) => Ok(()),
                Ok(Some(_)) | Err(_) => Err(disconnect_error(error)),
            }
        }
    }
}

async fn current_panu_attachment(
    connection: &Connection,
    peer: &PeerHandle,
) -> Result<Option<PanAttachment>, CoreError> {
    let proxy = network_proxy(connection, peer).await?;
    let connected: bool = match proxy.get_property(CONNECTED_PROPERTY).await {
        Ok(connected) => connected,
        Err(error) if network_interface_is_absent(&error) => return Ok(None),
        Err(error) => return Err(property_error(CONNECTED_PROPERTY, error)),
    };
    if !connected {
        return Ok(None);
    }
    let interface: String = proxy
        .get_property(INTERFACE_PROPERTY)
        .await
        .map_err(|error| property_error(INTERFACE_PROPERTY, error))?;
    let local_address = local_adapter_address_for_peer(connection, peer).await?;
    let current_interfaces = kernel_interfaces_with_address(&local_address)?;
    let interface = select_panu_interface_name(&interface, &current_interfaces, None)?;
    panu_attachment(peer, interface).map(Some)
}

async fn local_adapter_address_for_peer(
    connection: &Connection,
    peer: &PeerHandle,
) -> Result<String, CoreError> {
    adapter_address_text(connection, peer_adapter_path(peer)?).await
}

/// BlueZ's `Address` of the adapter at `adapter_path`, as BlueZ writes it (`AA:BB:CC:DD:EE:FF`).
async fn adapter_address_text(
    connection: &Connection,
    adapter_path: &str,
) -> Result<String, CoreError> {
    let proxy = crate::uncached_proxy(connection, BLUEZ_SERVICE, adapter_path, ADAPTER_INTERFACE)
        .await
        .map_err(|error| {
            pan_error(
                ErrorKind::BluezUnavailable,
                "failed to access the Bluetooth adapter for PAN interface resolution",
                error,
            )
        })?;
    proxy
        .get_property(ADDRESS_PROPERTY)
        .await
        .map_err(|error| property_error(ADDRESS_PROPERTY, error))
}

/// The Bluetooth address of the device a BlueZ peer path names (`.../dev_AA_BB_CC_DD_EE_FF`).
pub fn peer_bd_address(peer: &PeerHandle) -> Result<[u8; 6], CoreError> {
    let invalid = || {
        CoreError::with_diagnostic(
            ErrorKind::ProtocolError,
            "Bluetooth peer handle does not name a device address",
            peer.as_str(),
        )
    };
    let (_, device) = peer.as_str().rsplit_once("/dev_").ok_or_else(invalid)?;
    let mut address = [0_u8; 6];
    let mut parts = device.split('_');
    for byte in &mut address {
        let part = parts.next().ok_or_else(invalid)?;
        if part.len() != 2 {
            return Err(invalid());
        }
        *byte = u8::from_str_radix(part, 16).map_err(|_| invalid())?;
    }
    if parts.next().is_some() {
        return Err(invalid());
    }
    Ok(address)
}

/// A Bluetooth address as BlueZ writes it: six colon-separated pairs of hex digits.
pub fn parse_bd_address(text: &str) -> Result<[u8; 6], CoreError> {
    let invalid = || {
        CoreError::with_diagnostic(
            ErrorKind::ProtocolError,
            "BlueZ reported a malformed Bluetooth address",
            text,
        )
    };
    let mut address = [0_u8; 6];
    let mut parts = text.split(':');
    for byte in &mut address {
        let part = parts.next().ok_or_else(invalid)?;
        if part.len() != 2 {
            return Err(invalid());
        }
        *byte = u8::from_str_radix(part, 16).map_err(|_| invalid())?;
    }
    if parts.next().is_some() {
        return Err(invalid());
    }
    Ok(address)
}

fn peer_adapter_path(peer: &PeerHandle) -> Result<&str, CoreError> {
    peer.as_str()
        .rsplit_once("/dev_")
        .map(|(adapter, _)| adapter)
        .filter(|adapter| !adapter.is_empty())
        .ok_or_else(|| {
            CoreError::new(
                ErrorKind::ProtocolError,
                "Bluetooth peer handle does not identify its adapter",
            )
        })
}

fn kernel_interfaces_with_address(address: &str) -> Result<HashSet<String>, CoreError> {
    let entries = fs::read_dir(SYS_CLASS_NET).map_err(|error| {
        pan_error(
            ErrorKind::PanFailure,
            "failed to inspect Linux network interfaces for the Bluetooth PAN link",
            error,
        )
    })?;
    let mut interfaces = HashSet::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            pan_error(
                ErrorKind::PanFailure,
                "failed to inspect a Linux network interface for the Bluetooth PAN link",
                error,
            )
        })?;
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let interface_address = match fs::read_to_string(entry.path().join("address")) {
            Ok(value) => value,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(pan_error(
                    ErrorKind::PanFailure,
                    "failed to read a Linux network-interface address for PAN resolution",
                    error,
                ));
            }
        };
        if interface_address.trim().eq_ignore_ascii_case(address) {
            interfaces.insert(name);
        }
    }
    Ok(interfaces)
}

fn select_panu_interface_name(
    reported: &str,
    current: &HashSet<String>,
    previous: Option<&HashSet<String>>,
) -> Result<String, CoreError> {
    if current.contains(reported) {
        return Ok(reported.to_owned());
    }

    if let Some(previous) = previous {
        let new_interfaces = current
            .difference(previous)
            .cloned()
            .collect::<Vec<String>>();
        if new_interfaces.len() == 1 {
            return Ok(new_interfaces[0].clone());
        }
    } else if current.len() == 1 {
        return Ok(current.iter().next().expect("one interface exists").clone());
    }

    let mut candidates = current.iter().cloned().collect::<Vec<_>>();
    candidates.sort();
    Err(CoreError::with_diagnostic(
        ErrorKind::PanFailure,
        "Bluetooth PAN interface was renamed but its current Linux name could not be resolved",
        format!("BlueZ reported {reported:?}; matching kernel interfaces: {candidates:?}"),
    ))
}

async fn network_proxy<'a>(
    connection: &'a Connection,
    peer: &'a PeerHandle,
) -> Result<Proxy<'a>, CoreError> {
    crate::uncached_proxy(connection, BLUEZ_SERVICE, peer.as_str(), NETWORK_INTERFACE)
        .await
        .map_err(|error| {
            pan_error(
                ErrorKind::PanFailure,
                "failed to access the Bluetooth PAN network profile",
                error,
            )
        })
}

fn panu_attachment(peer: &PeerHandle, interface: String) -> Result<PanAttachment, CoreError> {
    if interface.trim().is_empty() {
        return Err(CoreError::new(
            ErrorKind::ProtocolError,
            "BlueZ returned an empty PAN interface name",
        ));
    }
    Ok(PanAttachment {
        role: PanRole::Panu,
        interface: NetworkInterfaceHandle::new(interface)?,
        peer: Some(peer.clone()),
    })
}

fn validate_panu_attachment(attachment: &PanAttachment) -> Result<(), CoreError> {
    if attachment.role != PanRole::Panu {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "PANU event subscription requires a PANU attachment",
        ));
    }
    if attachment.peer.is_none() {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "PANU event subscription requires a peer",
        ));
    }
    Ok(())
}

async fn bluez_signal_stream(connection: &Connection) -> Result<MessageStream, CoreError> {
    let rule = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(BLUEZ_SERVICE)
        .map_err(|error| {
            pan_error(
                ErrorKind::BluezUnavailable,
                "failed to build the Bluetooth PAN signal subscription",
                error,
            )
        })?
        .build();
    MessageStream::for_match_rule(rule, connection, Some(SIGNAL_QUEUE_CAPACITY))
        .await
        .map_err(|error| {
            pan_error(
                ErrorKind::BluezUnavailable,
                "failed to subscribe to Bluetooth PAN changes",
                error,
            )
        })
}

fn panu_loss_trigger(message: &Message, peer: &PeerHandle) -> Result<bool, CoreError> {
    let header = message.header();
    let interface = header.interface().map(|name| name.as_str());
    let member = header.member().map(|name| name.as_str());

    if interface == Some(OBJECT_MANAGER_INTERFACE) && member == Some(INTERFACES_REMOVED) {
        let (path, interfaces): (OwnedObjectPath, Vec<OwnedInterfaceName>) =
            message.body().deserialize().map_err(|error| {
                pan_error(
                    ErrorKind::ProtocolError,
                    "failed to decode a Bluetooth PAN InterfacesRemoved signal",
                    error,
                )
            })?;
        return Ok(path.as_str() == peer.as_str()
            && interfaces
                .iter()
                .any(|name| matches!(name.as_str(), NETWORK_INTERFACE | DEVICE_INTERFACE)));
    }

    if interface != Some(PROPERTIES_INTERFACE)
        || member != Some(PROPERTIES_CHANGED)
        || header.path().map(|path| path.as_str()) != Some(peer.as_str())
    {
        return Ok(false);
    }

    let (interface_name, changed, invalidated): (
        OwnedInterfaceName,
        HashMap<String, OwnedValue>,
        Vec<String>,
    ) = message.body().deserialize().map_err(|error| {
        pan_error(
            ErrorKind::ProtocolError,
            "failed to decode a Bluetooth PAN PropertiesChanged signal",
            error,
        )
    })?;

    Ok(properties_change_can_affect_panu_state(
        interface_name.as_str(),
        &changed,
        &invalidated,
    ))
}

fn properties_change_can_affect_panu_state(
    interface: &str,
    changed: &HashMap<String, OwnedValue>,
    invalidated: &[String],
) -> bool {
    let properties = match interface {
        NETWORK_INTERFACE => Some(&[CONNECTED_PROPERTY, INTERFACE_PROPERTY][..]),
        DEVICE_INTERFACE => Some(&[CONNECTED_PROPERTY][..]),
        _ => None,
    };
    let Some(properties) = properties else {
        return false;
    };
    properties.iter().any(|property| {
        changed.contains_key(*property)
            || invalidated
                .iter()
                .any(|invalid| invalid.as_str() == *property)
    })
}

fn connect_is_already_connected(error: &zbus::Error) -> bool {
    matches!(
        error,
        zbus::Error::MethodError(name, _, _)
            if name.as_str() == "org.bluez.Error.AlreadyConnected"
    )
}

fn connect_is_in_progress(error: &zbus::Error) -> bool {
    match error {
        zbus::Error::MethodError(name, detail, _) => {
            name.as_str() == "org.bluez.Error.InProgress"
                || (name.as_str() == "org.bluez.Error.Failed"
                    && detail
                        .as_deref()
                        .is_some_and(|message| message.contains("already in progress")))
        }
        _ => false,
    }
}

fn connect_error(error: zbus::Error) -> CoreError {
    let (kind, message) = match crate::bluez_reply_error_name(&error) {
        Some(name) => connect_method_error(&name),
        None => (
            ErrorKind::BluezUnavailable,
            "Bluetooth PAN connection failed because BlueZ is unavailable",
        ),
    };
    pan_error(kind, message, error)
}

fn connect_method_error(name: &str) -> (ErrorKind, &'static str) {
    match name {
        "org.bluez.Error.ConnectionAttemptFailed" => (
            ErrorKind::PanFailure,
            "Bluetooth PAN connection attempt failed",
        ),
        "org.bluez.Error.NotAuthorized" | "org.freedesktop.DBus.Error.AccessDenied" => (
            ErrorKind::AuthenticationFailed,
            "Bluetooth PAN connection was not authorized",
        ),
        "org.bluez.Error.NotReady" => (
            ErrorKind::PanFailure,
            "Bluetooth peer is not ready for a PAN connection",
        ),
        "org.bluez.Error.DoesNotExist" | "org.freedesktop.DBus.Error.UnknownObject" => (
            ErrorKind::InvalidState,
            "Bluetooth peer is no longer available",
        ),
        "org.freedesktop.DBus.Error.UnknownMethod"
        | "org.freedesktop.DBus.Error.UnknownInterface"
        | "org.bluez.Error.NotSupported"
        | "org.bluez.Error.NotAvailable" => (
            ErrorKind::CapabilityUnavailable,
            "Bluetooth peer does not expose a usable PAN network profile",
        ),
        _ => (ErrorKind::PanFailure, "Bluetooth PAN connection failed"),
    }
}

fn disconnect_error(error: zbus::Error) -> CoreError {
    let kind = match &error {
        zbus::Error::MethodError(name, _, _)
            if matches!(
                name.as_str(),
                "org.freedesktop.DBus.Error.UnknownMethod"
                    | "org.freedesktop.DBus.Error.UnknownInterface"
                    | "org.bluez.Error.NotSupported"
                    | "org.bluez.Error.NotAvailable"
            ) =>
        {
            ErrorKind::CapabilityUnavailable
        }
        zbus::Error::MethodError(_, _, _) => ErrorKind::PanFailure,
        _ => ErrorKind::BluezUnavailable,
    };
    pan_error(kind, "failed to disconnect the Bluetooth PAN link", error)
}

fn disconnect_is_already_absent(error: &zbus::Error) -> bool {
    matches!(
        crate::dbus_error_name(error).as_deref(),
        Some(
            "org.bluez.Error.NotConnected"
                | "org.bluez.Error.DoesNotExist"
                | "org.freedesktop.DBus.Error.UnknownObject"
        )
    )
}

fn network_interface_is_absent(error: &zbus::Error) -> bool {
    matches!(
        crate::dbus_error_name(error).as_deref(),
        Some(
            "org.bluez.Error.DoesNotExist"
                | "org.freedesktop.DBus.Error.UnknownObject"
                | "org.freedesktop.DBus.Error.UnknownInterface"
        )
    ) || bluez_lacks_network_interface(error)
}

/// BlueZ's reply when a device object exists but has no `org.bluez.Network1` interface, as for a
/// host cached without its network service (P6-011): `InvalidArgs` "No such interface
/// 'org.bluez.Network1'". Such a device can have no PAN link. Any other `InvalidArgs` stays an
/// error.
fn bluez_lacks_network_interface(error: &zbus::Error) -> bool {
    let description = match error {
        zbus::Error::FDO(fdo) => match fdo.as_ref() {
            zbus::fdo::Error::InvalidArgs(description) => Some(description.as_str()),
            _ => None,
        },
        zbus::Error::MethodError(name, description, _)
            if name.as_str() == "org.freedesktop.DBus.Error.InvalidArgs" =>
        {
            description.as_deref()
        }
        _ => None,
    };
    description == Some(format!("No such interface '{NETWORK_INTERFACE}'").as_str())
}

fn property_error(property: &'static str, error: zbus::Error) -> CoreError {
    pan_error(
        ErrorKind::ProtocolError,
        format!("failed to read Bluetooth PAN {property} state"),
        error,
    )
}

fn pan_error(
    kind: ErrorKind,
    message: impl Into<String>,
    error: impl std::fmt::Display,
) -> CoreError {
    CoreError::with_diagnostic(kind, message, error.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_peer_path_yields_its_device_address_and_nothing_else_does() {
        let peer = |path: &str| PeerHandle::new(path).unwrap();
        assert_eq!(
            peer_bd_address(&peer("/org/bluez/hci0/dev_02_00_00_00_00_02")).unwrap(),
            [0x02, 0x00, 0x00, 0x00, 0x00, 0x02]
        );
        for bad in [
            "/org/bluez/hci0",
            "/org/bluez/hci0/dev_02_00_00_00_00",
            "/org/bluez/hci0/dev_02_00_00_00_00_02_00",
            "/org/bluez/hci0/dev_02_00_00_00_00_0",
            "/org/bluez/hci0/dev_02_00_00_00_00_ZZ",
        ] {
            assert!(peer_bd_address(&peer(bad)).is_err(), "{bad}");
        }
    }

    use super::*;

    // LC-INTEGRATION-02 / VERIFY-2: a host device BlueZ has no object for is reported as absent
    // (`panu_device_present` = false), which removal cleanup treats as inconclusive and keeps the
    // proof. Any other failure stays an error, which cleanup counts as a failed network. Neither
    // becomes "link gone".
    #[test]
    fn a_missing_device_object_is_absent_and_other_failures_stay_errors() {
        let error = |name: &str| {
            zbus::Error::MethodError(
                zbus::names::OwnedErrorName::try_from(name).unwrap(),
                None,
                zbus::Message::method_call("/", "Get")
                    .unwrap()
                    .build(&())
                    .unwrap(),
            )
        };
        for absent in [
            "org.freedesktop.DBus.Error.UnknownObject",
            "org.freedesktop.DBus.Error.UnknownInterface",
            "org.bluez.Error.DoesNotExist",
        ] {
            assert!(network_interface_is_absent(&error(absent)), "{absent}");
        }
        for failure in [
            "org.freedesktop.DBus.Error.AccessDenied",
            "org.freedesktop.DBus.Error.NoReply",
            "org.freedesktop.DBus.Error.ServiceUnknown",
            "org.bluez.Error.Failed",
        ] {
            assert!(!network_interface_is_absent(&error(failure)), "{failure}");
        }
        // zbus delivers the standard D-Bus names in its FDO variant (RIG-25).
        for absent in [
            zbus::fdo::Error::UnknownObject("gone".to_owned()),
            zbus::fdo::Error::UnknownInterface("gone".to_owned()),
        ] {
            let error = zbus::Error::FDO(Box::new(absent));
            assert!(network_interface_is_absent(&error), "{error}");
            assert!(dbus_object_is_absent(&error), "{error}");
        }
        assert!(disconnect_is_already_absent(&zbus::Error::FDO(Box::new(
            zbus::fdo::Error::UnknownObject("gone".to_owned())
        ))));
        assert!(!network_interface_is_absent(&zbus::Error::FDO(Box::new(
            zbus::fdo::Error::AccessDenied("no".to_owned())
        ))));
        assert!(!network_interface_is_absent(&zbus::Error::InputOutput(
            std::sync::Arc::new(std::io::Error::other("bus closed"))
        )));
    }

    // P6-011: a host cached without its network service has a device object but no Network1
    // interface, and BlueZ answers `InvalidArgs` (seen on the rig, 2026-12-12). That device can
    // have no PAN link; an `InvalidArgs` for anything else is still an error.
    #[test]
    fn a_device_without_the_network_interface_has_no_link() {
        let lacking = "No such interface 'org.bluez.Network1'";
        let method_error = |description: &str| {
            zbus::Error::MethodError(
                zbus::names::OwnedErrorName::try_from("org.freedesktop.DBus.Error.InvalidArgs")
                    .unwrap(),
                Some(description.to_owned()),
                zbus::Message::method_call("/", "Get")
                    .unwrap()
                    .build(&())
                    .unwrap(),
            )
        };
        let fdo = |description: &str| {
            zbus::Error::FDO(Box::new(zbus::fdo::Error::InvalidArgs(
                description.to_owned(),
            )))
        };
        assert!(network_interface_is_absent(&fdo(lacking)));
        assert!(network_interface_is_absent(&method_error(lacking)));
        for other in [
            "No such property 'Connected'",
            "No such interface 'org.bluez.Device1'",
        ] {
            assert!(!network_interface_is_absent(&fdo(other)), "{other}");
            assert!(
                !network_interface_is_absent(&method_error(other)),
                "{other}"
            );
        }
    }

    fn peer() -> PeerHandle {
        PeerHandle::new("/org/bluez/hci0/dev_00_11_22_33_44_55").unwrap()
    }

    fn adapter() -> AdapterHandle {
        AdapterHandle::new("/org/bluez/hci0").unwrap()
    }

    fn bridge(name: &str) -> NetworkInterfaceHandle {
        NetworkInterfaceHandle::new(name).unwrap()
    }

    fn registration(bridge_name: &str, owner: &str) -> NapRegistration {
        NapRegistration {
            bridge: bridge(bridge_name),
            bluez_owner: owner.to_owned(),
        }
    }

    /// A stand-in BlueZ for `stop_nap`: it lists hci0 or not, and counts NAP unregisters.
    mod removed_adapter_bus {
        use std::collections::HashMap;
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

        use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

        use super::*;

        type Managed = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

        #[derive(Default)]
        struct Stand {
            listed: AtomicBool,
            unregisters: AtomicU32,
        }

        struct ObjectManager(Arc<Stand>);

        #[zbus::interface(name = "org.freedesktop.DBus.ObjectManager")]
        impl ObjectManager {
            fn get_managed_objects(&self) -> Managed {
                if !self.0.listed.load(Ordering::SeqCst) {
                    return Managed::new();
                }
                let powered = OwnedValue::try_from(Value::from(true)).unwrap();
                HashMap::from([(
                    OwnedObjectPath::try_from("/org/bluez/hci0").unwrap(),
                    HashMap::from([(
                        "org.bluez.Adapter1".to_owned(),
                        HashMap::from([("Powered".to_owned(), powered)]),
                    )]),
                )])
            }
        }

        struct NetworkServer(Arc<Stand>);

        #[zbus::interface(name = "org.bluez.NetworkServer1")]
        impl NetworkServer {
            fn unregister(&self, _role: String) {
                self.0.unregisters.fetch_add(1, Ordering::SeqCst);
            }
        }

        fn seed(control: &NapControl, owner: &str) {
            let registration = registration("br-blue", owner);
            begin_nap_registration(control, &adapter(), &registration).unwrap();
            activate_nap_registration(control, &adapter(), &registration).unwrap();
        }

        /// P13-004: BlueZ drops a NAP registration with its adapter. Stopping the NAP on an
        /// adapter BlueZ no longer lists clears our record without asking BlueZ, so a NAP can
        /// register again if an adapter returns on that path; a listed adapter is still
        /// unregistered. Needs a private session bus:
        /// `dbus-run-session -- cargo test -p blueroute-linux --lib --locked -- --ignored
        /// removed_adapter_bus`
        #[test]
        #[ignore = "needs a private bus: run with dbus-run-session"]
        fn a_nap_on_a_removed_adapter_is_forgotten_without_asking_bluez() {
            async_io::block_on(async {
                let stand = Arc::new(Stand::default());
                let bluez = zbus::connection::Builder::session()
                    .unwrap()
                    .name("org.bluez")
                    .unwrap()
                    .serve_at("/", ObjectManager(stand.clone()))
                    .unwrap()
                    .serve_at("/org/bluez/hci0", NetworkServer(stand.clone()))
                    .unwrap()
                    .build()
                    .await
                    .unwrap();
                let owner = bluez.unique_name().unwrap().to_string();
                let client = Connection::session().await.unwrap();
                let control = NapControl::default();

                seed(&control, &owner);
                stop_nap(&client, &control, &adapter()).await.unwrap();
                assert!(control.states.lock().unwrap().get(&adapter()).is_none());
                assert_eq!(
                    stand.unregisters.load(Ordering::SeqCst),
                    0,
                    "BlueZ not asked"
                );

                stand.listed.store(true, Ordering::SeqCst);
                seed(&control, &owner);
                stop_nap(&client, &control, &adapter()).await.unwrap();
                assert!(control.states.lock().unwrap().get(&adapter()).is_none());
                assert_eq!(stand.unregisters.load(Ordering::SeqCst), 1);
            });
        }
    }

    #[test]
    fn bluez_addresses_parse_only_in_their_exact_form() {
        assert_eq!(
            parse_bd_address("0A:1b:2C:3d:4E:5f").unwrap(),
            [0x0a, 0x1b, 0x2c, 0x3d, 0x4e, 0x5f]
        );
        for bad in [
            "",
            "0A:1B:2C:3D:4E",
            "0A:1B:2C:3D:4E:5F:60",
            "0A1B2C3D4E5F",
            "0A:1B:2C:3D:4E:G0",
        ] {
            assert!(parse_bd_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn panu_attachment_preserves_peer_and_interface() {
        let attachment = panu_attachment(&peer(), "bnep7".to_owned()).unwrap();
        assert_eq!(attachment.role, PanRole::Panu);
        assert_eq!(attachment.interface.as_str(), "bnep7");
        assert_eq!(attachment.peer, Some(peer()));
    }

    #[test]
    fn empty_interface_is_protocol_error() {
        assert_eq!(
            panu_attachment(&peer(), "   ".to_owned())
                .unwrap_err()
                .kind(),
            ErrorKind::ProtocolError
        );
    }

    #[test]
    fn panu_subscription_rejects_non_panu_attachment() {
        let attachment = PanAttachment {
            role: PanRole::Nap,
            interface: NetworkInterfaceHandle::new("bnep0").unwrap(),
            peer: None,
        };
        assert_eq!(
            validate_panu_attachment(&attachment).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }

    #[test]
    fn matching_panu_cleanup_accepts_only_the_exact_observed_attachment() {
        let expected = panu_attachment(&peer(), "bnep7".to_owned()).unwrap();
        assert!(should_disconnect_matching_panu(&expected, Some(&expected)).unwrap());
        assert!(!should_disconnect_matching_panu(&expected, None).unwrap());

        let replacement = panu_attachment(&peer(), "bnep8".to_owned()).unwrap();
        assert_eq!(
            should_disconnect_matching_panu(&expected, Some(&replacement))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
        let different_peer = PeerHandle::new("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF").unwrap();
        let foreign = panu_attachment(&different_peer, "bnep7".to_owned()).unwrap();
        assert_eq!(
            should_disconnect_matching_panu(&expected, Some(&foreign))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
    }

    #[test]
    fn panu_loss_detection_rejects_replaced_attachment_on_same_peer() {
        let expected = panu_attachment(&peer(), "bnep7".to_owned()).unwrap();
        let replacement = panu_attachment(&peer(), "bnep8".to_owned()).unwrap();
        let other = PeerHandle::new("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF").unwrap();
        let foreign = panu_attachment(&other, "bnep7".to_owned()).unwrap();

        assert!(observed_panu_is_same(&expected, Some(&expected)));
        assert!(!observed_panu_is_same(&expected, None));
        assert!(!observed_panu_is_same(&expected, Some(&replacement)));
        assert!(!observed_panu_is_same(&expected, Some(&foreign)));
    }

    #[test]
    fn outbound_control_requires_fresh_matching_panu_attachment() {
        let expected = panu_attachment(&peer(), "bnep7".to_owned()).unwrap();
        assert!(require_matching_panu_observation(&expected, Some(&expected)).is_ok());
        assert_eq!(
            require_matching_panu_observation(&expected, None)
                .unwrap_err()
                .kind(),
            ErrorKind::PanFailure
        );

        let replacement = panu_attachment(&peer(), "bnep8".to_owned()).unwrap();
        assert_eq!(
            require_matching_panu_observation(&expected, Some(&replacement))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
        let other = PeerHandle::new("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF").unwrap();
        let foreign = panu_attachment(&other, "bnep7".to_owned()).unwrap();
        assert_eq!(
            require_matching_panu_observation(&expected, Some(&foreign))
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );

        for invalid in [
            PanAttachment {
                role: PanRole::Nap,
                ..expected.clone()
            },
            PanAttachment {
                peer: None,
                ..expected.clone()
            },
        ] {
            assert_eq!(
                require_matching_panu_observation(&invalid, Some(&expected))
                    .unwrap_err()
                    .kind(),
                ErrorKind::InvalidInput
            );
        }
    }

    #[test]
    fn matching_panu_cleanup_rejects_non_panu_or_peerless_handles() {
        let expected = panu_attachment(&peer(), "bnep7".to_owned()).unwrap();
        for invalid in [
            PanAttachment {
                role: PanRole::Nap,
                ..expected.clone()
            },
            PanAttachment {
                peer: None,
                ..expected.clone()
            },
        ] {
            assert_eq!(
                should_disconnect_matching_panu(&invalid, None)
                    .unwrap_err()
                    .kind(),
                ErrorKind::InvalidInput
            );
        }
    }

    #[test]
    fn network_and_device_connected_changes_trigger_state_refresh() {
        let mut changed = HashMap::new();
        changed.insert(CONNECTED_PROPERTY.to_owned(), OwnedValue::from(false));
        assert!(properties_change_can_affect_panu_state(
            NETWORK_INTERFACE,
            &changed,
            &[]
        ));
        assert!(properties_change_can_affect_panu_state(
            DEVICE_INTERFACE,
            &changed,
            &[]
        ));
    }

    #[test]
    fn unrelated_properties_do_not_trigger_state_refresh() {
        let mut changed = HashMap::new();
        changed.insert("Alias".to_owned(), OwnedValue::from(false));
        assert!(!properties_change_can_affect_panu_state(
            DEVICE_INTERFACE,
            &changed,
            &[]
        ));
    }

    #[test]
    fn connection_attempt_failure_maps_to_pan_failure() {
        assert_eq!(
            connect_method_error("org.bluez.Error.ConnectionAttemptFailed"),
            (
                ErrorKind::PanFailure,
                "Bluetooth PAN connection attempt failed"
            )
        );
    }

    #[test]
    fn unavailable_network_profile_maps_to_capability_error() {
        assert_eq!(
            connect_method_error("org.freedesktop.DBus.Error.UnknownMethod").0,
            ErrorKind::CapabilityUnavailable
        );
    }

    #[test]
    fn reported_kernel_interface_is_preferred_when_it_still_exists() {
        let current = HashSet::from(["bnep0".to_owned(), "enx001122334455".to_owned()]);
        assert_eq!(
            select_panu_interface_name("bnep0", &current, None).unwrap(),
            "bnep0"
        );
    }

    #[test]
    fn newly_renamed_interface_is_selected_after_connect() {
        let previous = HashSet::from(["enxaaaaaaaaaaaa".to_owned()]);
        let current = HashSet::from(["enxaaaaaaaaaaaa".to_owned(), "enx001122334455".to_owned()]);
        assert_eq!(
            select_panu_interface_name("bnep0", &current, Some(&previous)).unwrap(),
            "enx001122334455"
        );
    }

    #[test]
    fn existing_connection_resolves_unique_renamed_interface() {
        let current = HashSet::from(["enx001122334455".to_owned()]);
        assert_eq!(
            select_panu_interface_name("bnep0", &current, None).unwrap(),
            "enx001122334455"
        );
    }

    #[test]
    fn ambiguous_renamed_interfaces_fail_instead_of_guessing() {
        let current = HashSet::from(["enx001122334455".to_owned(), "enx001122334456".to_owned()]);
        assert_eq!(
            select_panu_interface_name("bnep0", &current, None)
                .unwrap_err()
                .kind(),
            ErrorKind::PanFailure
        );
    }

    #[test]
    fn failed_nap_setup_cleanup_allows_retry() {
        let control = NapControl::default();
        let adapter = adapter();
        let registration = registration("br-blue", ":1.42");

        begin_nap_registration(&control, &adapter, &registration).unwrap();
        let error = cleanup_nap_setup_failure(
            &control,
            &adapter,
            CoreError::new(ErrorKind::BluezUnavailable, "proxy setup failed"),
        );
        assert_eq!(error.kind(), ErrorKind::BluezUnavailable);
        assert!(!control.states.lock().unwrap().contains_key(&adapter));
        assert_eq!(
            begin_nap_registration(&control, &adapter, &registration).unwrap(),
            None
        );
    }

    #[test]
    fn nap_registration_activity_requires_matching_active_state() {
        let control = NapControl::default();
        let adapter = adapter();
        let registration = registration("br-blue", ":1.42");

        begin_nap_registration(&control, &adapter, &registration).unwrap();
        assert!(
            !nap_registration_is_active(&control, &adapter, &registration.bridge, ":1.42").unwrap()
        );
        activate_nap_registration(&control, &adapter, &registration).unwrap();
        assert!(
            nap_registration_is_active(&control, &adapter, &registration.bridge, ":1.42").unwrap()
        );
        assert!(
            !nap_registration_is_active(&control, &adapter, &registration.bridge, ":1.99").unwrap()
        );
        assert!(
            !nap_registration_is_active(&control, &adapter, &bridge("br-other"), ":1.42").unwrap()
        );
        begin_nap_stop(&control, &adapter, Some(":1.42")).unwrap();
        assert!(
            !nap_registration_is_active(&control, &adapter, &registration.bridge, ":1.42").unwrap()
        );
    }

    #[test]
    fn nap_registration_is_idempotent_for_same_owned_bridge() {
        let control = NapControl::default();
        let adapter = adapter();
        let registration = registration("br-blue", ":1.42");

        assert_eq!(
            begin_nap_registration(&control, &adapter, &registration).unwrap(),
            None
        );
        assert_eq!(
            control.states.lock().unwrap().get(&adapter),
            Some(&NapLifecycleState::Registering(registration.clone()))
        );
        activate_nap_registration(&control, &adapter, &registration).unwrap();
        assert_eq!(
            begin_nap_registration(&control, &adapter, &registration).unwrap(),
            Some(registration.clone())
        );
        assert_eq!(
            control.states.lock().unwrap().get(&adapter),
            Some(&NapLifecycleState::Active(registration))
        );
    }

    #[test]
    fn nap_registration_rejects_different_bridge_for_same_bluez_instance() {
        let control = NapControl::default();
        let adapter = adapter();
        let first = registration("br-blue", ":1.42");
        let second = registration("br-other", ":1.42");

        begin_nap_registration(&control, &adapter, &first).unwrap();
        activate_nap_registration(&control, &adapter, &first).unwrap();
        assert_eq!(
            begin_nap_registration(&control, &adapter, &second)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
    }

    #[test]
    fn new_bluez_owner_replaces_stale_local_nap_ownership() {
        let control = NapControl::default();
        let adapter = adapter();
        let old = registration("br-blue", ":1.42");
        let new = registration("br-blue", ":1.99");

        begin_nap_registration(&control, &adapter, &old).unwrap();
        activate_nap_registration(&control, &adapter, &old).unwrap();
        assert_eq!(
            begin_nap_registration(&control, &adapter, &new).unwrap(),
            None
        );
        assert_eq!(
            control.states.lock().unwrap().get(&adapter),
            Some(&NapLifecycleState::Registering(new))
        );
    }

    #[test]
    fn nap_stop_does_not_unregister_state_from_an_old_bluez_instance() {
        let control = NapControl::default();
        let adapter = adapter();
        let registration = registration("br-blue", ":1.42");

        begin_nap_registration(&control, &adapter, &registration).unwrap();
        activate_nap_registration(&control, &adapter, &registration).unwrap();
        assert_eq!(
            begin_nap_stop(&control, &adapter, Some(":1.99")).unwrap(),
            None
        );
        assert!(!control.states.lock().unwrap().contains_key(&adapter));
    }

    #[test]
    fn nap_stop_marks_owned_registration_as_stopping() {
        let control = NapControl::default();
        let adapter = adapter();
        let registration = registration("br-blue", ":1.42");

        begin_nap_registration(&control, &adapter, &registration).unwrap();
        activate_nap_registration(&control, &adapter, &registration).unwrap();
        assert_eq!(
            begin_nap_stop(&control, &adapter, Some(":1.42")).unwrap(),
            Some(registration.clone())
        );
        assert_eq!(
            control.states.lock().unwrap().get(&adapter),
            Some(&NapLifecycleState::Stopping(registration))
        );
    }

    #[test]
    fn nap_initial_client_snapshot_reports_existing_clients() {
        let current = BTreeSet::from([bridge("bnep7"), bridge("bnep8")]);
        let mut pending = VecDeque::new();

        queue_nap_client_changes(&BTreeSet::new(), &current, &mut pending);
        assert_eq!(
            pending.pop_front(),
            Some(NapEvent::ClientAttached(PanAttachment {
                role: PanRole::Nap,
                interface: bridge("bnep7"),
                peer: None,
            }))
        );
        assert_eq!(
            pending.pop_front(),
            Some(NapEvent::ClientAttached(PanAttachment {
                role: PanRole::Nap,
                interface: bridge("bnep8"),
                peer: None,
            }))
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn nap_client_changes_are_deterministic_and_backend_neutral() {
        let previous = BTreeSet::from([bridge("bnep7"), bridge("bnep9")]);
        let current = BTreeSet::from([bridge("bnep8"), bridge("bnep9")]);
        let mut pending = VecDeque::new();

        queue_nap_client_changes(&previous, &current, &mut pending);
        assert_eq!(
            pending.pop_front(),
            Some(NapEvent::ClientDetached(PanAttachment {
                role: PanRole::Nap,
                interface: bridge("bnep7"),
                peer: None,
            }))
        );
        assert_eq!(
            pending.pop_front(),
            Some(NapEvent::ClientAttached(PanAttachment {
                role: PanRole::Nap,
                interface: bridge("bnep8"),
                peer: None,
            }))
        );
        assert!(pending.is_empty());
    }

    #[test]
    fn linux_bnep_uevent_is_recognized_as_bluetooth() {
        assert!(uevent_reports_bluetooth(
            "INTERFACE=bnep0\nIFINDEX=17\nDEVTYPE=bluetooth\n"
        ));
        assert!(!uevent_reports_bluetooth(
            "INTERFACE=eth0\nIFINDEX=2\nDEVTYPE=wlan\n"
        ));
    }

    #[test]
    fn nap_bridge_name_validation_is_bounded_and_path_safe() {
        assert!(valid_linux_interface_name("br-blue"));
        assert!(!valid_linux_interface_name(""));
        assert!(!valid_linux_interface_name("."));
        assert!(!valid_linux_interface_name(".."));
        assert!(!valid_linux_interface_name("a/b"));
        assert!(!valid_linux_interface_name("1234567890123456"));
    }

    #[test]
    fn unavailable_nap_server_maps_to_capability_error() {
        assert_eq!(
            nap_register_method_error("org.freedesktop.DBus.Error.UnknownMethod").0,
            ErrorKind::CapabilityUnavailable
        );
        assert_eq!(
            nap_register_method_error("org.bluez.Error.NotSupported").0,
            ErrorKind::CapabilityUnavailable
        );
        assert_eq!(
            nap_register_method_error("org.freedesktop.DBus.Error.ServiceUnknown").0,
            ErrorKind::BluezUnavailable
        );
    }

    #[test]
    fn existing_nap_registration_maps_to_invalid_state() {
        assert_eq!(
            nap_register_method_error("org.bluez.Error.AlreadyExists").0,
            ErrorKind::InvalidState
        );
    }
}
