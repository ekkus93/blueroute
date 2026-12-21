#![doc = "Linux system adapter boundaries for BlueRoute."]

mod bluez;
mod bnep;
mod bus_changes;
mod capability_report;
mod forwarding;
mod forwarding_reconciliation;
mod identity;
mod ipv4_observation;
mod isolated_routes;
mod kernel_address;
mod kernel_routes;
mod local_nap;
mod macvlan;
mod membership_store;
mod network_discovery;
mod networkmanager;
mod pan;
mod route_executor;
mod route_netlink;
mod route_projection;
mod route_reconciliation;
mod secret_store;
mod segment_routes;
mod sleep_watch;
mod tcp_connect;

/// The D-Bus error name of a failed call. zbus keeps most as `MethodError`, but turns the
/// standard `org.freedesktop.DBus.Error.*` names (such as `UnknownObject` for an object BlueZ no
/// longer has) into its `FDO` variant; a check that matched only `MethodError` missed those
/// (RIG-25).
pub(crate) fn dbus_error_name(error: &zbus::Error) -> Option<String> {
    match error {
        zbus::Error::MethodError(name, _, _) => Some(name.as_str().to_owned()),
        zbus::Error::FDO(fdo) => Some(zbus::DBusError::name(fdo.as_ref()).as_str().to_owned()),
        _ => None,
    }
}

/// The error name to classify a failed BlueZ call by: a method error BlueZ returned, or a
/// standard "no such object/interface/method/property" reply, which zbus delivers in its `FDO`
/// variant (an adapter or device that went away). Other standard errors, such as
/// `ServiceUnknown` when BlueZ itself is gone, stay `None` so they keep meaning "BlueZ
/// unavailable".
pub(crate) fn bluez_reply_error_name(error: &zbus::Error) -> Option<String> {
    match error {
        zbus::Error::MethodError(..) => dbus_error_name(error),
        zbus::Error::FDO(fdo)
            if matches!(
                fdo.as_ref(),
                zbus::fdo::Error::UnknownObject(_)
                    | zbus::fdo::Error::UnknownInterface(_)
                    | zbus::fdo::Error::UnknownMethod(_)
                    | zbus::fdo::Error::UnknownProperty(_)
            ) =>
        {
            dbus_error_name(error)
        }
        _ => None,
    }
}

/// A proxy for one-off calls and property reads. zbus caches properties by default: the first
/// read subscribes to change signals and fetches every property, and dropping the proxy
/// unsubscribes. Nothing here watches property changes, so that was pure bus traffic on every
/// observation (RIG-23).
pub(crate) async fn uncached_proxy<'a, D, P, I>(
    connection: &zbus::Connection,
    destination: D,
    path: P,
    interface: I,
) -> zbus::Result<zbus::Proxy<'a>>
where
    D: TryInto<zbus::names::BusName<'a>>,
    D::Error: Into<zbus::Error>,
    P: TryInto<zbus::zvariant::ObjectPath<'a>>,
    P::Error: Into<zbus::Error>,
    I: TryInto<zbus::names::InterfaceName<'a>>,
    I::Error: Into<zbus::Error>,
{
    zbus::proxy::Builder::new(connection)
        .destination(destination)?
        .path(path)?
        .interface(interface)?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
}

pub use bluez::BluezBackend;
pub use bnep::{
    BNEP_ROLE_NAP, BnepControl, BnepSession, BridgedClient, KernelBnep, RecordedClient,
    bridged_clients, disconnect_bridged_clients, end_client_sessions, interface_index,
    orphaned_clients, recorded_clients,
};
pub use bus_changes::{BluezLinkChanges, HostChanges, NetworkManagerChanges};
pub use capability_report::{
    BluetoothControllerReport, CapabilityDiagnostic, CapabilityDiagnosticLevel,
    RuntimePrerequisite, SystemCapabilityProbe, SystemCapabilityReport, SystemSupportLevel,
};
pub use forwarding_reconciliation::reconcile_ipv4_forwarding;
pub use identity::{NodeIdentityGenerator, NodeIdentityStore, SystemNodeIdentityGenerator};
pub use isolated_routes::{IsolatedIpv4Routes, with_isolated_ipv4_routes};
pub use kernel_address::{KernelAddressBackend, KernelAddressLease};
pub use kernel_routes::{KernelIpv4RouteDestination, observe_kernel_ipv4_route_destinations};
pub use local_nap::{LinuxRadioLinks, RadioLinks};
pub use macvlan::PanCarrier;
pub use membership_store::NetworkMembershipStore;
pub use network_discovery::NetworkAdvertisement;
pub use networkmanager::NetworkManagerBackend;
pub use pan::peer_bd_address;
pub use route_executor::{
    LinuxOwnedRouteOperator, LinuxRouteChange, LinuxRouteExecutionReport,
    execute_linux_route_reconciliation,
};
pub use route_projection::{
    RouteDestinationBinding, RouteNextHopBinding, project_ipv4_route_intents,
};
pub use route_reconciliation::{LinuxRouteReconciliationPlan, plan_linux_route_reconciliation};
pub use secret_store::SecretFileStore;
pub use segment_routes::{
    LocalSegmentAttachment, project_ipv4_segment_routes, reconcile_ipv4_segment_routes,
};
pub use sleep_watch::SleepWatch;
pub use tcp_connect::{connect_tcp_from_ipv4, connect_tcp_from_ipv4_on_device};

use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::time::SystemTime;

use blueroute_core::{CoreError, ErrorKind, IpPrefix, NetworkBackend, NetworkId, NodeCapabilities};

/// Boxed future used by Linux adapter traits without requiring an async-trait dependency.
pub type BackendFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, CoreError>> + Send + 'a>>;

macro_rules! opaque_handle {
    ($name:ident) => {
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, CoreError> {
                let value = value.into();
                if value.trim().is_empty() {
                    return Err(CoreError::new(
                        blueroute_core::ErrorKind::InvalidInput,
                        concat!(stringify!($name), " cannot be empty"),
                    ));
                }
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

opaque_handle!(AdapterHandle);
opaque_handle!(PeerHandle);
opaque_handle!(NetworkInterfaceHandle);
opaque_handle!(NetworkConnectionHandle);
opaque_handle!(NetworkDeviceHandle);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BluetoothAdapter {
    pub handle: AdapterHandle,
    pub powered: bool,
    /// BlueZ offers its NAP server on this adapter (`org.bluez.NetworkServer1`).
    pub network_server: bool,
    /// This adapter can register LE advertisements (`org.bluez.LEAdvertisingManager1`).
    pub le_advertising: bool,
}

impl BluetoothAdapter {
    /// Whether a BlueRoute host can run on this adapter now: powered, with the NAP server its
    /// clients connect to and the LE advertising that lets them find the network (P13-004).
    pub fn can_host(&self) -> bool {
        self.powered && self.network_server && self.le_advertising
    }
}

/// The adapter a new or moved host uses (P13-004): the first adapter, in object-path order, that
/// can host now. A powered adapter without the NAP server or LE advertising is passed over, so a
/// second adapter that has both is used instead of failing on the first.
pub fn select_hosting_adapter(adapters: &[BluetoothAdapter]) -> Result<AdapterHandle, CoreError> {
    let mut sorted: Vec<&BluetoothAdapter> = adapters.iter().collect();
    sorted.sort_by(|left, right| left.handle.cmp(&right.handle));
    if let Some(adapter) = sorted.iter().find(|adapter| adapter.can_host()) {
        return Ok(adapter.handle.clone());
    }
    if sorted.iter().any(|adapter| adapter.powered) {
        return Err(CoreError::new(
            ErrorKind::CapabilityUnavailable,
            "no powered Bluetooth adapter offers both BlueZ's NAP server and LE advertising, \
             which a BlueRoute host needs",
        ));
    }
    Err(CoreError::new(
        ErrorKind::AdapterDisabled,
        "no powered Bluetooth adapter is available to host a BlueRoute NAP",
    ))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BluetoothAdapterEvent {
    Added(BluetoothAdapter),
    Removed(AdapterHandle),
    PoweredChanged {
        handle: AdapterHandle,
        powered: bool,
    },
}

/// Pull-based adapter event subscription that remains independent of D-Bus stream types.
pub trait AdapterEventSubscription: Send {
    fn next_event(&mut self) -> BackendFuture<'_, Option<BluetoothAdapterEvent>>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveredPeer {
    pub handle: PeerHandle,
    pub display_name: Option<String>,
    pub paired: bool,
    pub trusted: bool,
}

/// Opaque restore token for a bounded incoming Bluetooth pairing window.
#[derive(Debug, Eq, PartialEq)]
pub struct IncomingPairingWindow {
    pub(crate) adapter: AdapterHandle,
    pub(crate) restore_discoverable: bool,
    pub(crate) restore_pairable: bool,
}

impl IncomingPairingWindow {
    pub fn adapter(&self) -> &AdapterHandle {
        &self.adapter
    }
}

/// Returns the peers that are paired in `after` but were not paired in `before`, in `after`
/// order.
///
/// An incoming pairing window uses this to give Bluetooth transport trust only to peers that
/// paired while it was open, leaving every other device as it was. Trust here is BlueZ service
/// authorization (for example NAP), not BlueRoute membership.
pub fn peers_paired_since(before: &[DiscoveredPeer], after: &[DiscoveredPeer]) -> Vec<PeerHandle> {
    after
        .iter()
        .filter(|peer| peer.paired)
        .filter(|peer| {
            !before
                .iter()
                .any(|earlier| earlier.handle == peer.handle && earlier.paired)
        })
        .map(|peer| peer.handle.clone())
        .collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BluetoothPeerEvent {
    Added(DiscoveredPeer),
    Changed(DiscoveredPeer),
    Removed(PeerHandle),
}

/// Pull-based peer event subscription independent of BlueZ/D-Bus stream types.
pub trait PeerEventSubscription: Send {
    fn next_event(&mut self) -> BackendFuture<'_, Option<BluetoothPeerEvent>>;
}

/// Bluetooth operations that are independent of how PAN profiles are created.
pub trait BluetoothBackend: Send + Sync {
    fn adapters(&self) -> BackendFuture<'_, Vec<BluetoothAdapter>>;
    fn subscribe_adapter_events(&self) -> BackendFuture<'_, Box<dyn AdapterEventSubscription>>;
    fn start_discovery(&self, adapter: AdapterHandle) -> BackendFuture<'_, ()>;
    fn stop_discovery(&self, adapter: AdapterHandle) -> BackendFuture<'_, ()>;
    fn discovered_peers(&self, adapter: AdapterHandle) -> BackendFuture<'_, Vec<DiscoveredPeer>>;
    fn subscribe_peer_events(
        &self,
        adapter: AdapterHandle,
    ) -> BackendFuture<'_, Box<dyn PeerEventSubscription>>;
    fn begin_incoming_pairing(
        &self,
        adapter: AdapterHandle,
    ) -> BackendFuture<'_, IncomingPairingWindow>;
    fn end_incoming_pairing(&self, window: IncomingPairingWindow) -> BackendFuture<'_, ()>;
    fn pair(&self, peer: PeerHandle) -> BackendFuture<'_, ()>;
    fn set_trusted(&self, peer: PeerHandle, trusted: bool) -> BackendFuture<'_, ()>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PanRole {
    Panu,
    Nap,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PanAttachment {
    pub role: PanRole,
    pub interface: NetworkInterfaceHandle,
    pub peer: Option<PeerHandle>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PanuEvent {
    Lost(PanAttachment),
}

/// Pull-based PANU link event subscription independent of BlueZ/D-Bus stream types.
pub trait PanuEventSubscription: Send {
    fn next_event(&mut self) -> BackendFuture<'_, Option<PanuEvent>>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NapEvent {
    ClientAttached(PanAttachment),
    ClientDetached(PanAttachment),
}

/// Pull-based NAP client event subscription independent of BlueZ/D-Bus stream types.
pub trait NapEventSubscription: Send {
    fn next_event(&mut self) -> BackendFuture<'_, Option<NapEvent>>;
}

/// PAN lifecycle boundary. Its implementation may ultimately use BlueZ, NetworkManager, or both.
pub trait PanBackend: Send + Sync {
    fn connect_panu(&self, peer: PeerHandle) -> BackendFuture<'_, PanAttachment>;
    fn disconnect_panu(&self, peer: PeerHandle) -> BackendFuture<'_, ()>;
    fn subscribe_panu_events(
        &self,
        attachment: PanAttachment,
    ) -> BackendFuture<'_, Box<dyn PanuEventSubscription>>;
    fn start_nap(
        &self,
        adapter: AdapterHandle,
        bridge: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, PanAttachment>;
    fn subscribe_nap_events(
        &self,
        adapter: AdapterHandle,
        attachment: PanAttachment,
    ) -> BackendFuture<'_, Box<dyn NapEventSubscription>>;
    fn stop_nap(&self, adapter: AdapterHandle) -> BackendFuture<'_, ()>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetworkConnection {
    pub handle: NetworkConnectionHandle,
    pub id: String,
    pub uuid: String,
    pub connection_type: String,
    pub interface: Option<NetworkInterfaceHandle>,
    pub owner: Option<NetworkId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NetworkDevice {
    pub handle: NetworkDeviceHandle,
    pub interface: NetworkInterfaceHandle,
    pub managed: bool,
    pub device_type: u32,
    pub state: u32,
    pub active_connection: Option<NetworkConnectionHandle>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NetworkStateEvent {
    ConnectionAdded(NetworkConnection),
    ConnectionChanged(NetworkConnection),
    ConnectionRemoved(NetworkConnectionHandle),
    DeviceAdded(NetworkDevice),
    DeviceChanged(NetworkDevice),
    DeviceRemoved(NetworkDeviceHandle),
}

/// Pull-based NetworkManager state observation without exposing D-Bus stream types.
pub trait NetworkStateSubscription: Send {
    fn next_event(&mut self) -> BackendFuture<'_, Option<NetworkStateEvent>>;
}

/// Connection/device lifecycle boundary implemented by the selected Linux network manager.
pub trait NetworkStateBackend: Send + Sync {
    fn network_connections(&self) -> BackendFuture<'_, Vec<NetworkConnection>>;
    fn network_devices(&self) -> BackendFuture<'_, Vec<NetworkDevice>>;
    fn subscribe_network_state(&self) -> BackendFuture<'_, Box<dyn NetworkStateSubscription>>;
    fn ensure_bridge(
        &self,
        owner: NetworkId,
        bridge: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, NetworkConnection>;
    fn remove_owned_interface(
        &self,
        owner: NetworkId,
        interface: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, ()>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InterfaceAddress {
    pub interface: NetworkInterfaceHandle,
    pub prefix: IpPrefix,
    pub owner: NetworkId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinuxRoute {
    pub destination: IpPrefix,
    pub via: Option<IpAddr>,
    pub interface: NetworkInterfaceHandle,
    pub metric: u32,
    pub owner: NetworkId,
}

/// Read-only observation of active local IPv4 networks used for collision detection.
///
/// This is deliberately separate from `IpNetworkBackend::addresses`/`routes`, which enumerate
/// only BlueRoute-owned state for safe reconciliation and cleanup.
pub trait IpNetworkObservationBackend: Send + Sync {
    fn active_ipv4_prefixes(&self) -> BackendFuture<'_, Vec<IpPrefix>>;

    /// Active prefixes with interface provenance. Older/test backends may use
    /// the conservative default, which marks provenance unknown so callers
    /// cannot accidentally ignore a collision during ownership reconciliation.
    fn active_ipv4_prefixes_with_interfaces(&self) -> BackendFuture<'_, Vec<ActiveIpv4Prefix>> {
        Box::pin(async move {
            self.active_ipv4_prefixes().await.map(|prefixes| {
                prefixes
                    .into_iter()
                    .map(|prefix| ActiveIpv4Prefix {
                        interface: None,
                        prefix,
                    })
                    .collect()
            })
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActiveIpv4Prefix {
    pub interface: Option<NetworkInterfaceHandle>,
    pub prefix: IpPrefix,
}

/// Linux IP/network configuration boundary. It is intentionally not NetworkManager-specific.
pub trait IpNetworkBackend: Send + Sync {
    fn addresses(&self) -> BackendFuture<'_, Vec<InterfaceAddress>>;
    fn ensure_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()>;
    fn remove_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()>;
    fn routes(&self) -> BackendFuture<'_, Vec<LinuxRoute>>;
    fn ensure_route(&self, route: LinuxRoute) -> BackendFuture<'_, ()>;
    fn remove_route(&self, route: LinuxRoute) -> BackendFuture<'_, ()>;
    fn set_ipv4_forwarding(&self, enabled: bool) -> BackendFuture<'_, ()>;
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuntimeCapabilities {
    pub bluez_available: bool,
    pub network_backend: Option<NetworkBackend>,
    pub node: NodeCapabilities,
}

pub trait CapabilityProbe: Send + Sync {
    fn probe(&self) -> BackendFuture<'_, RuntimeCapabilities>;
}

/// Injectable clock for reconciliation/backoff tests.
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}

/// Injectable event boundary so state-machine tests do not require D-Bus or a UI.
pub trait EventSink<E>: Send + Sync {
    fn publish(&self, event: E);
}

/// The human-readable project name.
pub const PROJECT_NAME: &str = "BlueRoute";

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::sync::{Arc, Mutex};
    use std::task::{Context, Poll, Wake, Waker};

    use blueroute_core::{CapabilitySource, ErrorKind, Sourced};

    #[test]
    fn standard_dbus_errors_are_named_and_only_missing_objects_count_as_bluez_replies() {
        let fdo = |error: zbus::fdo::Error| zbus::Error::FDO(Box::new(error));
        // RIG-25: an object BlueZ no longer has arrives as FDO, not MethodError.
        let gone = fdo(zbus::fdo::Error::UnknownObject("gone".to_owned()));
        assert_eq!(
            super::dbus_error_name(&gone).as_deref(),
            Some("org.freedesktop.DBus.Error.UnknownObject")
        );
        assert_eq!(
            super::bluez_reply_error_name(&gone).as_deref(),
            Some("org.freedesktop.DBus.Error.UnknownObject")
        );
        // BlueZ itself gone is named, but is not a BlueZ reply to classify by.
        let no_bluez = fdo(zbus::fdo::Error::ServiceUnknown("org.bluez".to_owned()));
        assert_eq!(
            super::dbus_error_name(&no_bluez).as_deref(),
            Some("org.freedesktop.DBus.Error.ServiceUnknown")
        );
        assert_eq!(super::bluez_reply_error_name(&no_bluez), None);
        let io = zbus::Error::InputOutput(Arc::new(std::io::Error::other("bus closed")));
        assert_eq!(super::dbus_error_name(&io), None);
        assert_eq!(super::bluez_reply_error_name(&io), None);
    }

    use super::*;

    struct NoopWake;

    impl Wake for NoopWake {
        fn wake(self: Arc<Self>) {}
    }

    fn resolve<T>(mut future: BackendFuture<'_, T>) -> Result<T, CoreError> {
        let waker = Waker::from(Arc::new(NoopWake));
        let mut context = Context::from_waker(&waker);
        match Future::poll(future.as_mut(), &mut context) {
            Poll::Ready(result) => result,
            Poll::Pending => panic!("test backend unexpectedly returned a pending future"),
        }
    }

    #[derive(Default)]
    struct FakeBluetooth {
        discovery_started: Mutex<bool>,
    }

    struct EmptyAdapterSubscription;

    impl AdapterEventSubscription for EmptyAdapterSubscription {
        fn next_event(&mut self) -> BackendFuture<'_, Option<BluetoothAdapterEvent>> {
            Box::pin(async { Ok(None) })
        }
    }

    struct EmptyPeerSubscription;

    impl PeerEventSubscription for EmptyPeerSubscription {
        fn next_event(&mut self) -> BackendFuture<'_, Option<BluetoothPeerEvent>> {
            Box::pin(async { Ok(None) })
        }
    }

    impl BluetoothBackend for FakeBluetooth {
        fn adapters(&self) -> BackendFuture<'_, Vec<BluetoothAdapter>> {
            Box::pin(async {
                Ok(vec![BluetoothAdapter {
                    handle: AdapterHandle::new("fake0")?,
                    powered: true,
                    network_server: true,
                    le_advertising: true,
                }])
            })
        }

        fn subscribe_adapter_events(&self) -> BackendFuture<'_, Box<dyn AdapterEventSubscription>> {
            Box::pin(async {
                Ok(Box::new(EmptyAdapterSubscription) as Box<dyn AdapterEventSubscription>)
            })
        }

        fn start_discovery(&self, _adapter: AdapterHandle) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                *self.discovery_started.lock().map_err(|error| {
                    CoreError::with_diagnostic(
                        ErrorKind::Internal,
                        "fake Bluetooth state lock failed",
                        error.to_string(),
                    )
                })? = true;
                Ok(())
            })
        }

        fn stop_discovery(&self, _adapter: AdapterHandle) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                *self.discovery_started.lock().map_err(|error| {
                    CoreError::with_diagnostic(
                        ErrorKind::Internal,
                        "fake Bluetooth state lock failed",
                        error.to_string(),
                    )
                })? = false;
                Ok(())
            })
        }

        fn discovered_peers(
            &self,
            _adapter: AdapterHandle,
        ) -> BackendFuture<'_, Vec<DiscoveredPeer>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn subscribe_peer_events(
            &self,
            _adapter: AdapterHandle,
        ) -> BackendFuture<'_, Box<dyn PeerEventSubscription>> {
            Box::pin(async {
                Ok(Box::new(EmptyPeerSubscription) as Box<dyn PeerEventSubscription>)
            })
        }

        fn begin_incoming_pairing(
            &self,
            adapter: AdapterHandle,
        ) -> BackendFuture<'_, IncomingPairingWindow> {
            Box::pin(async move {
                Ok(IncomingPairingWindow {
                    adapter,
                    restore_discoverable: false,
                    restore_pairable: false,
                })
            })
        }

        fn end_incoming_pairing(&self, _window: IncomingPairingWindow) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn pair(&self, _peer: PeerHandle) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn set_trusted(&self, _peer: PeerHandle, _trusted: bool) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }
    }

    #[derive(Default)]
    struct FakeIpBackend {
        forwarding: Mutex<bool>,
    }

    impl IpNetworkBackend for FakeIpBackend {
        fn addresses(&self) -> BackendFuture<'_, Vec<InterfaceAddress>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn ensure_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn remove_address(&self, _address: InterfaceAddress) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn routes(&self) -> BackendFuture<'_, Vec<LinuxRoute>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn ensure_route(&self, _route: LinuxRoute) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn remove_route(&self, _route: LinuxRoute) -> BackendFuture<'_, ()> {
            Box::pin(async { Ok(()) })
        }

        fn set_ipv4_forwarding(&self, enabled: bool) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                *self.forwarding.lock().map_err(|error| {
                    CoreError::with_diagnostic(
                        ErrorKind::Internal,
                        "fake forwarding state lock failed",
                        error.to_string(),
                    )
                })? = enabled;
                Ok(())
            })
        }
    }

    #[test]
    fn fake_bluetooth_backend_exercises_boundary_without_dbus() {
        let backend = FakeBluetooth::default();
        let adapters = resolve(backend.adapters()).unwrap();
        assert_eq!(adapters.len(), 1);
        let mut subscription = resolve(backend.subscribe_adapter_events()).unwrap();
        assert_eq!(resolve(subscription.next_event()).unwrap(), None);
        resolve(backend.start_discovery(adapters[0].handle.clone())).unwrap();
        assert!(*backend.discovery_started.lock().unwrap());
        let mut peers = resolve(backend.subscribe_peer_events(adapters[0].handle.clone())).unwrap();
        assert_eq!(resolve(peers.next_event()).unwrap(), None);
        let window = resolve(backend.begin_incoming_pairing(adapters[0].handle.clone())).unwrap();
        assert_eq!(window.adapter(), &adapters[0].handle);
        resolve(backend.end_incoming_pairing(window)).unwrap();
    }

    fn peer(path: &str, paired: bool, trusted: bool) -> DiscoveredPeer {
        DiscoveredPeer {
            handle: PeerHandle::new(path).unwrap(),
            display_name: None,
            paired,
            trusted,
        }
    }

    #[test]
    fn only_peers_that_paired_during_the_window_are_selected() {
        let before = [
            peer("/org/bluez/hci0/dev_AA", true, false),
            peer("/org/bluez/hci0/dev_BB", false, false),
            peer("/org/bluez/hci0/dev_DD", true, true),
        ];
        let after = [
            // Already paired before the window: left alone even though untrusted.
            peer("/org/bluez/hci0/dev_AA", true, false),
            // Known but unpaired before, paired now.
            peer("/org/bluez/hci0/dev_BB", true, false),
            // Not present before (removed and paired again, or new).
            peer("/org/bluez/hci0/dev_CC", true, false),
            // Already paired and trusted.
            peer("/org/bluez/hci0/dev_DD", true, true),
            // Seen during the window but never paired.
            peer("/org/bluez/hci0/dev_EE", false, false),
        ];
        assert_eq!(
            peers_paired_since(&before, &after),
            vec![
                PeerHandle::new("/org/bluez/hci0/dev_BB").unwrap(),
                PeerHandle::new("/org/bluez/hci0/dev_CC").unwrap(),
            ]
        );
    }

    #[test]
    fn no_new_pairing_selects_nothing() {
        let peers = [peer("/org/bluez/hci0/dev_AA", true, false)];
        assert!(peers_paired_since(&peers, &peers).is_empty());
        assert!(peers_paired_since(&peers, &[]).is_empty());
    }

    #[test]
    fn fake_ip_backend_is_not_networkmanager_specific() {
        let backend = FakeIpBackend::default();
        resolve(backend.set_ipv4_forwarding(true)).unwrap();
        assert!(*backend.forwarding.lock().unwrap());
    }

    #[test]
    fn runtime_capabilities_can_describe_non_networkmanager_backend() {
        let capabilities = RuntimeCapabilities {
            bluez_available: true,
            network_backend: Some(NetworkBackend::SystemdNetworkd),
            node: NodeCapabilities {
                panu: Some(Sourced::new(true, CapabilitySource::Measured)),
                ..NodeCapabilities::default()
            },
        };
        assert_eq!(
            capabilities.network_backend,
            Some(NetworkBackend::SystemdNetworkd)
        );
    }

    fn adapter(
        path: &str,
        powered: bool,
        network_server: bool,
        le: bool,
    ) -> super::BluetoothAdapter {
        super::BluetoothAdapter {
            handle: super::AdapterHandle::new(path).unwrap(),
            powered,
            network_server,
            le_advertising: le,
        }
    }

    /// P13-004: a host uses the first adapter, by object path, that can host; a powered adapter
    /// missing the NAP server or LE advertising is passed over.
    #[test]
    fn the_hosting_adapter_is_the_first_that_can_host() {
        let pick = |adapters: &[super::BluetoothAdapter]| {
            super::select_hosting_adapter(adapters).map(|handle| handle.as_str().to_owned())
        };
        let hci0 = adapter("/org/bluez/hci0", true, true, true);
        let hci1 = adapter("/org/bluez/hci1", true, true, true);
        // Listed out of order: still the lowest path.
        assert_eq!(pick(&[hci1.clone(), hci0]).unwrap(), "/org/bluez/hci0");
        // hci0 lacks LE advertising, or the NAP server, or power: hci1 is used.
        for hci0 in [
            adapter("/org/bluez/hci0", true, true, false),
            adapter("/org/bluez/hci0", true, false, true),
            adapter("/org/bluez/hci0", false, true, true),
        ] {
            assert_eq!(pick(&[hci0, hci1.clone()]).unwrap(), "/org/bluez/hci1");
        }
        // Powered adapters, none able to host: a missing capability, not a disabled adapter.
        let refused = pick(&[
            adapter("/org/bluez/hci0", true, true, false),
            adapter("/org/bluez/hci1", true, false, true),
        ])
        .unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::CapabilityUnavailable);
        // Nothing powered, or nothing at all.
        let off = pick(&[adapter("/org/bluez/hci0", false, true, true)]).unwrap_err();
        assert_eq!(off.kind(), ErrorKind::AdapterDisabled);
        assert_eq!(pick(&[]).unwrap_err().kind(), ErrorKind::AdapterDisabled);
    }
}
