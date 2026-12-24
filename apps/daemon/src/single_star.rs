use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::future::Future;
use std::io::Read;
use std::net::{SocketAddrV4, TcpListener};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use async_io::Timer;

use blueroute_core::{
    CoreError, DaemonConfig, DisplayName, ErrorKind, Ipv4StarAddressPlan, MembershipRegistry,
    MembershipRole, MembershipState, NetworkId, NetworkMembership, NodeCapabilities,
    ensure_ipv4_segment_available,
};
use blueroute_linux::KernelBnep;
use blueroute_linux::{
    ActiveIpv4Prefix, AdapterHandle, BluetoothBackend, BluezBackend, InterfaceAddress,
    IpNetworkBackend, IpNetworkObservationBackend, LinuxRoute, NetworkAdvertisement,
    NetworkInterfaceHandle, NetworkManagerBackend, NetworkMembershipStore, NetworkStateBackend,
    PanBackend, plan_linux_route_reconciliation,
};
use blueroute_protocol::{ClosingNetwork, DiagnosticInterface, NetworkSummary, UnresolvedLeave};

use crate::HostAddressing;
use crate::closing::{
    CLOSING_DIRECTORY, ClosingIntent, ClosingStore, ClosureAnnouncer, PreparedLeave,
};
use crate::host_orphans::OrphanWatch;

pub type NetworkOperationFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, CoreError>> + Send + 'a>>;

const MAX_ADDRESS_CONFLICT_RETRIES: usize = 16;

pub trait NetworkOperations: Send + Sync {
    /// Read the current owned NAP endpoint without opening a second socket.
    /// The result is a snapshot, not peer identity or an enduring lease;
    /// a caller must recheck ownership before accepting control traffic.
    fn observed_owned_control_endpoint(&self) -> NetworkOperationFuture<'_, Option<SocketAddrV4>> {
        Box::pin(async { Ok(None) })
    }

    /// Bind an owned, nonblocking listener with its immutable NAP identity
    /// and endpoint. The caller must still re-observe ownership before each
    /// accept, perform pinned mutual TLS and close sessions during teardown.
    fn bind_guarded_control_listener(
        &self,
    ) -> NetworkOperationFuture<'_, Option<crate::ObservedControlListener>> {
        Box::pin(async { Ok(None) })
    }

    /// Return a TCP listener only for the currently active, independently
    /// observed NAP host address. A missing provider is NOT a wildcard bind.
    /// Merely binding does not activate authenticated peer sessions.
    fn bind_owned_control_listener(&self) -> NetworkOperationFuture<'_, Option<TcpListener>> {
        Box::pin(async { Ok(None) })
    }

    fn create_network(&self, name: DisplayName) -> NetworkOperationFuture<'_, NetworkId>;
    /// Leave the current network. A host leave is transactional (C-02): every check that can
    /// fail runs first and fails with the host untouched; once the closing intent is durable the
    /// leave is committed and a failure is `ErrorKind::LeaveCleanupPending`, finished by a
    /// repeated leave or the maintenance tick, never undone.
    fn leave_network(&self) -> NetworkOperationFuture<'_, ()>;
    /// A committed host leave whose cleanup is not finished (C-02). `None` when there is none.
    fn closing_status(&self) -> Option<ClosingNetwork> {
        None
    }
    /// A host leave unresolved before its commit, or a leave record that cannot be read
    /// (CCR-R1). `None` when there is none.
    fn unresolved_leave(&self) -> Option<UnresolvedLeave> {
        None
    }
    fn reconcile_on_startup(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }
    /// While running (P13): make a persisted hosted network really be up, repairing what a
    /// BlueZ or NetworkManager restart took away. `Ok(true)` when something was redone. A node
    /// that hosts nothing returns `Ok(false)`; joined clients are the reconnector's job.
    fn reconcile_running(&self) -> NetworkOperationFuture<'_, bool> {
        Box::pin(async { Ok(false) })
    }
    fn list_networks(&self) -> NetworkOperationFuture<'_, Vec<NetworkSummary>>;
    /// Only return independently observed backend-owned interface addresses.
    /// None means no observation provider is available; it is not an empty
    /// interface inventory. No peer identity is inferred from an IP address.
    fn diagnostic_interfaces(
        &self,
    ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
        Box::pin(async { Ok(None) })
    }
    fn start_discovery(&self) -> NetworkOperationFuture<'_, ()>;
    fn stop_discovery(&self) -> NetworkOperationFuture<'_, ()>;
    /// Take the daemon's latest capability observation for operation-time checks (CR-F4). The
    /// daemon calls this with every observation it publishes, so the gate an operation checks
    /// is never older than what status reports. Recording an observation must not touch
    /// networking.
    fn observe_capabilities(&self, _capabilities: &NodeCapabilities) {}

    /// The running host's radio, for the topology actuator (P9-004 T6d3b). `None` when this
    /// node hosts nothing or the runtime has no radio.
    fn hosting_radio(&self) -> Option<HostingRadio> {
        None
    }

    /// Start hosting `network` as a member hub at `host` (P9-004 T6e2c3b). Only a member of
    /// the current network, never its first host, and only outside any other transition.
    fn start_member_hub(
        &self,
        _network: NetworkId,
        _host: blueroute_core::IpPrefix,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { Err(member_hub_unavailable()) })
    }

    /// Stop this member's hosting of `network`; nothing hosted is nothing to do.
    fn stop_member_hub(&self, _network: NetworkId) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { Err(member_hub_unavailable()) })
    }

    /// The address this member hosts `network` with now, if it is a member hub.
    fn member_hub_address(&self, _network: NetworkId) -> Option<blueroute_core::IpPrefix> {
        None
    }

    /// This member's radio for its actuator (T6e2c3c); only for a client member of `network`.
    fn member_radio(
        &self,
        _network: NetworkId,
    ) -> NetworkOperationFuture<'_, Option<HostingRadio>> {
        Box::pin(async { Ok(None) })
    }
}

fn member_hub_unavailable() -> CoreError {
    CoreError::new(
        ErrorKind::CapabilityUnavailable,
        "this node cannot host a segment as a member hub",
    )
}

/// What the topology actuator needs of a running host's radio (P9-004 T6d3b).
#[derive(Clone)]
pub struct HostingRadio {
    pub network: NetworkId,
    pub adapter: AdapterHandle,
    pub bridge: NetworkInterfaceHandle,
    pub bluez: BluezBackend,
}

pub trait NetworkIdGenerator: Send + Sync {
    fn generate(&self) -> Result<NetworkId, CoreError>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemNetworkIdGenerator;

impl NetworkIdGenerator for SystemNetworkIdGenerator {
    fn generate(&self) -> Result<NetworkId, CoreError> {
        let mut bytes = [0_u8; 16];
        let mut random = File::open("/dev/urandom").map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::PersistenceError,
                "failed to open the Linux random source for a network identity",
                error.to_string(),
            )
        })?;
        random.read_exact(&mut bytes).map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::PersistenceError,
                "failed to generate a BlueRoute network identity",
                error.to_string(),
            )
        })?;
        Ok(NetworkId::from_bytes(bytes))
    }
}

pub trait StarHostRuntime: Send + Sync {
    /// The running host's radio (P9-004 T6d3b); `None` when not hosting.
    fn hosting_radio(&self) -> Option<HostingRadio> {
        None
    }

    /// A transition-safe, read-only snapshot of the active NAP control IP.
    fn observed_owned_control_endpoint(
        &self,
        _config: DaemonConfig,
    ) -> NetworkOperationFuture<'_, Option<SocketAddrV4>> {
        Box::pin(async { Ok(None) })
    }

    /// Production binds under the host transition guard, returning a socket
    /// paired with the exact network identity and backend-owned endpoint.
    fn bind_guarded_control_listener(
        &self,
        _config: DaemonConfig,
    ) -> NetworkOperationFuture<'_, Option<crate::ObservedControlListener>> {
        Box::pin(async { Ok(None) })
    }

    /// Active-host backend boundary. The production implementation rechecks
    /// NetworkManager-owned addresses before binding; fakes need no listener.
    fn bind_owned_control_listener(
        &self,
        _config: DaemonConfig,
    ) -> NetworkOperationFuture<'_, Option<TcpListener>> {
        Box::pin(async { Ok(None) })
    }

    fn diagnostic_interfaces(
        &self,
    ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
        Box::pin(async { Ok(None) })
    }

    /// A joined client's interfaces carrying addresses `network` owns and that are live now
    /// (P13-008). `None` when this runtime cannot observe them.
    fn diagnostic_client_interfaces(
        &self,
        _network: NetworkId,
    ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
        Box::pin(async { Ok(None) })
    }

    /// Every check `stop_host` would refuse on, without changing anything (C-02). A host leave
    /// runs this before it commits, so a refusal leaves hosting and clients untouched.
    fn prepare_stop_host(
        &self,
        _network: NetworkId,
        _bridge: NetworkInterfaceHandle,
        _address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { Ok(()) })
    }

    fn start_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()>;

    fn stop_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()>;

    /// Stop a member hub's hosting (P9-004 T6e2c3b). Unlike `stop_host`, nothing hosted is
    /// nothing to do: it never falls back to removing the network's owned state, which on a
    /// member would include its own uplink. A runtime without member hubs refuses.
    fn stop_member_host(
        &self,
        _network: NetworkId,
        _bridge: NetworkInterfaceHandle,
        _address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { Err(member_hub_unavailable()) })
    }

    /// The address this runtime hosts `network` with now, if it hosts it.
    fn hosted_address(&self, _network: NetworkId) -> Option<InterfaceAddress> {
        None
    }

    /// This node's radio for a member's actuator (T6e2c3c): its powered adapter, and the
    /// bridge it would host `network` on. `None` for a runtime without a radio.
    fn member_radio(
        &self,
        _network: NetworkId,
        _bridge: NetworkInterfaceHandle,
    ) -> NetworkOperationFuture<'_, Option<HostingRadio>> {
        Box::pin(async { Ok(None) })
    }

    /// Make sure the hosted runtime is really up while the daemon keeps running (P13). Returns
    /// whether anything had to be redone. The default just (re)starts the host, which is all a
    /// runtime without live observations can do.
    fn reassert_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, bool> {
        Box::pin(async move {
            self.start_host(network, bridge, address)
                .await
                .map(|()| false)
        })
    }
}

/// Say in the journal when the host ended sessions a replaced bridge orphaned, or could not: the
/// repair is otherwise silent, and the hardware evidence needs to tell it from the client
/// reconnecting by itself (RIG-36). Only a count is logged.
fn log_orphan_release(result: &Result<usize, CoreError>) {
    let (outcome, clients, failure) = match result {
        Ok(0) => return,
        Ok(released) => ("succeeded", *released, None),
        Err(error) => ("failed", 0, Some(format!("{:?}", error.kind()))),
    };
    eprintln!(
        "{}",
        serde_json::json!({
            "component": "daemon_runtime",
            "event": "host_orphans_released",
            "outcome": outcome,
            "clients": clients,
            "failure_class": failure,
        })
    );
}

/// What a service restart has taken away from a running host (P13-002/003).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct HostRepair {
    /// BlueZ restarted: its NAP registration and advertisement are gone.
    pub(crate) bluetooth: bool,
    /// NetworkManager restarted: re-ensure the owned bridge and address.
    pub(crate) network: bool,
}

/// Decide from observed service owners, never from remembered success. A service that is not
/// running at all is an error, so health degrades instead of reporting a host that is down.
pub(crate) fn host_repairs_after_restart(
    started_bluez: Option<&str>,
    current_bluez: Option<&str>,
    started_network_manager: Option<&str>,
    current_network_manager: Option<&str>,
) -> Result<HostRepair, CoreError> {
    let current_bluez = current_bluez.ok_or_else(|| {
        CoreError::new(
            ErrorKind::BluezUnavailable,
            "BlueZ is not running, so the hosted network is down",
        )
    })?;
    let current_network_manager = current_network_manager.ok_or_else(|| {
        CoreError::new(
            ErrorKind::NetworkBackendUnavailable,
            "NetworkManager is not running, so the hosted network is down",
        )
    })?;
    Ok(HostRepair {
        bluetooth: started_bluez != Some(current_bluez),
        network: started_network_manager != Some(current_network_manager),
    })
}

/// The BlueZ operations the running host repair needs, so its sequencing is tested without BlueZ.
trait HostBluetooth: Sync {
    type Advertisement: Clone + Send;

    fn nap_service_listed<'a>(
        &'a self,
        adapter: &'a AdapterHandle,
    ) -> NetworkOperationFuture<'a, bool>;
    fn stop_advertisement(
        &self,
        advertisement: Self::Advertisement,
    ) -> NetworkOperationFuture<'_, ()>;
    fn release_nap(&self, adapter: AdapterHandle) -> NetworkOperationFuture<'_, ()>;
    fn select_adapter(&self) -> NetworkOperationFuture<'_, AdapterHandle>;
    fn register_nap(
        &self,
        adapter: AdapterHandle,
        bridge: NetworkInterfaceHandle,
    ) -> NetworkOperationFuture<'_, ()>;
    fn start_advertisement(
        &self,
        adapter: AdapterHandle,
        network: NetworkId,
    ) -> NetworkOperationFuture<'_, Self::Advertisement>;
    /// Whether BlueZ has any active advertising instance on `adapter`; `None` when it cannot say.
    fn advertising_instances_active<'a>(
        &'a self,
        adapter: &'a AdapterHandle,
    ) -> NetworkOperationFuture<'a, Option<bool>>;
}

impl HostBluetooth for BluezBackend {
    type Advertisement = NetworkAdvertisement;

    fn nap_service_listed<'a>(
        &'a self,
        adapter: &'a AdapterHandle,
    ) -> NetworkOperationFuture<'a, bool> {
        Box::pin(BluezBackend::nap_service_listed(self, adapter))
    }

    fn stop_advertisement(
        &self,
        advertisement: NetworkAdvertisement,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(self.stop_network_advertisement(advertisement))
    }

    fn release_nap(&self, adapter: AdapterHandle) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move { PanBackend::stop_nap(self, adapter).await })
    }

    fn select_adapter(&self) -> NetworkOperationFuture<'_, AdapterHandle> {
        Box::pin(select_powered_adapter(self))
    }

    fn register_nap(
        &self,
        adapter: AdapterHandle,
        bridge: NetworkInterfaceHandle,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            PanBackend::start_nap(self, adapter, bridge)
                .await
                .map(|_| ())
        })
    }

    fn start_advertisement(
        &self,
        adapter: AdapterHandle,
        network: NetworkId,
    ) -> NetworkOperationFuture<'_, NetworkAdvertisement> {
        Box::pin(self.start_network_advertisement(adapter, network))
    }

    fn advertising_instances_active<'a>(
        &'a self,
        adapter: &'a AdapterHandle,
    ) -> NetworkOperationFuture<'a, Option<bool>> {
        Box::pin(async move { Ok(BluezBackend::advertising_instances_active(self, adapter).await) })
    }
}

/// What the running host has registered with BlueZ.
#[derive(Clone)]
struct BluetoothHosting<A> {
    adapter: AdapterHandle,
    advertisement: A,
    /// Whether `advertisement` is registered now (BR-03).
    advertised: bool,
    bluez_owner: Option<String>,
}

/// Bring the NAP registration and the discovery advertisement back after a BlueZ restart
/// (`owner_changed`), after the adapter lost them while BlueZ kept running (RIG-26), or because an
/// earlier repair registered the NAP but could not activate the advertisement (BR-03). Returns the
/// state reached, even when a step failed, and whether anything was redone. The caller keeps that
/// state, so the next pass resumes at the step that failed: a NAP now listed on the adapter must
/// not be taken for a complete host while the advertisement is missing.
async fn reassert_bluetooth<B: HostBluetooth>(
    bluez: &B,
    network: NetworkId,
    bridge: &NetworkInterfaceHandle,
    hosting: &BluetoothHosting<B::Advertisement>,
    owner_changed: bool,
    current_owner: Option<String>,
) -> (BluetoothHosting<B::Advertisement>, Result<bool, CoreError>) {
    let mut state = hosting.clone();
    let adapter_replaced = if owner_changed {
        false
    } else {
        match bluez.nap_service_listed(&state.adapter).await {
            Ok(listed) => !listed,
            // The adapter hosting the network is gone (for example hci0 replaced by hci1). BlueZ
            // dropped its NAP and advertisement with it, so the host moves to the adapter
            // selected now. The stop steps below only clear our own records (P13-004).
            Err(error) if error.kind() == ErrorKind::MissingAdapter => true,
            Err(error) => return (state, Err(error)),
        }
    };
    if !owner_changed && !adapter_replaced && state.advertised {
        // BlueZ can lose the advertisement while keeping the NAP listed. When it reports no
        // active advertising instance at all, ours is gone: register it again. When it cannot
        // say, trust what was registered; this never proves that anyone hears it.
        if !matches!(
            bluez.advertising_instances_active(&state.adapter).await,
            Ok(Some(false))
        ) {
            return (state, Ok(false));
        }
        eprintln!(
            "{}",
            serde_json::json!({
                "component": "daemon_runtime",
                "event": "host_advertisement_not_active",
                "outcome": "registering_again",
            })
        );
        state.advertised = false;
    }
    // The old advertisement object may still be exported on our connection; BlueZ no longer knows
    // it (DoesNotExist is tolerated), so remove it before adding again.
    if let Err(error) = bluez.stop_advertisement(state.advertisement.clone()).await {
        return (state, Err(error));
    }
    if owner_changed || adapter_replaced {
        state.advertised = false;
        if adapter_replaced {
            // Same BlueZ, so the NAP is still recorded as ours and `start_nap` would skip it.
            // Unregistering what BlueZ no longer has only clears that record.
            if let Err(error) = bluez.release_nap(state.adapter.clone()).await {
                return (state, Err(error));
            }
        }
        let adapter = match bluez.select_adapter().await {
            Ok(adapter) => adapter,
            Err(error) => return (state, Err(error)),
        };
        // `start_nap` registers again because the BlueZ owner changed.
        if let Err(error) = bluez.register_nap(adapter.clone(), bridge.clone()).await {
            return (state, Err(error));
        }
        // The NAP is registered on this owner and adapter whatever the advertisement does next.
        state.adapter = adapter;
        state.bluez_owner = current_owner;
    }
    match bluez
        .start_advertisement(state.adapter.clone(), network)
        .await
    {
        Ok(advertisement) => {
            state.advertisement = advertisement;
            state.advertised = true;
            (state, Ok(true))
        }
        Err(error) => (state, Err(error)),
    }
}

/// The route operations the running host check needs (P13-001), so it is tested without
/// NetworkManager. `owned_routes` lists only routes on BlueRoute-owned profiles, of every network.
trait HostRoutes: Sync {
    fn owned_routes(&self) -> NetworkOperationFuture<'_, Vec<LinuxRoute>>;
    fn remove_owned_route(&self, route: LinuxRoute) -> NetworkOperationFuture<'_, ()>;
}

impl HostRoutes for NetworkManagerBackend {
    fn owned_routes(&self) -> NetworkOperationFuture<'_, Vec<LinuxRoute>> {
        IpNetworkBackend::routes(self)
    }

    fn remove_owned_route(&self, route: LinuxRoute) -> NetworkOperationFuture<'_, ()> {
        IpNetworkBackend::remove_route(self, route)
    }
}

/// The routes a host wants for its network. A single star routes nothing: its clients share the
/// bridge's subnet, which the address alone makes reachable. Cross-star routes belong to the
/// isolated routing namespace and are not part of a host NetworkManager profile.
fn desired_host_routes(_network: NetworkId) -> Vec<LinuxRoute> {
    Vec::new()
}

/// Compare the routes this network wants with the routes its owned profiles carry, and remove
/// any it does not want, such as one left by an earlier build or added by hand to the owned
/// profile. Routes owned by another network, and every route not on a BlueRoute-owned profile,
/// are never touched; an owned route that shares a destination with one of them is refused, not
/// guessed at. Returns whether anything was removed.
async fn reconcile_host_routes<N: HostRoutes>(
    backend: &N,
    network: NetworkId,
) -> Result<bool, CoreError> {
    let observed = backend.owned_routes().await?;
    let plan = plan_linux_route_reconciliation(network, &desired_host_routes(network), &observed)?;
    // Adding a route needs the whole kernel table to rule out a foreign one at that destination
    // (P8-005's executor); owned profiles alone cannot show that.
    if !plan.upsert.is_empty() {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "the running host check cannot add routes",
        ));
    }
    let changed = !plan.remove.is_empty();
    for route in plan.remove {
        backend.remove_owned_route(route).await?;
    }
    Ok(changed)
}

/// How long a host operation waits for another one to finish before failing (RIG-01).
const HOST_TRANSITION_WAIT: Duration = Duration::from_secs(10);
const HOST_TRANSITION_POLL: Duration = Duration::from_millis(20);

#[derive(Default)]
pub struct LinuxStarHostRuntime {
    active: Mutex<Option<ActiveLinuxStarHost>>,
    transition: AtomicBool,
    /// How long an operation waits for the transition guard. Zero (the default) fails at once.
    transition_wait: Duration,
    /// Where the planned address lives: the NetworkManager bridge profile, or a MACVLAN in the
    /// route worker's namespace (T7c). Chosen once; never mixed.
    addressing: HostAddressing,
    /// The clients bridged into the host's bridge, remembered between passes of the running
    /// check so a client orphaned by a removed bridge can be found and released (RIG-36).
    orphans: Mutex<OrphanWatch>,
}

#[derive(Clone)]
struct ActiveLinuxStarHost {
    network: NetworkId,
    bridge: NetworkInterfaceHandle,
    address: InterfaceAddress,
    adapter: blueroute_linux::AdapterHandle,
    advertisement: NetworkAdvertisement,
    /// Whether `advertisement` is registered with BlueZ now. A repair that re-registered the NAP
    /// but could not activate the advertisement leaves this `false`, so the next pass retries the
    /// advertisement alone instead of finding the NAP listed and reporting a healthy host (BR-03).
    advertised: bool,
    bluez: BluezBackend,
    network_backend: NetworkManagerBackend,
    addressing: HostAddressing,
    /// Service instances the registrations were made with (see `host_repairs_after_restart`).
    bluez_owner: Option<String>,
    network_manager_owner: Option<String>,
}

impl LinuxStarHostRuntime {
    /// The production runtime. Its operations serialize on one transition guard: the control
    /// listener observes its endpoint every 250 ms while idle and the health check reasserts the
    /// host every 15 s, so they meet often, and failing on contact made a healthy host report
    /// Degraded and retire its listener (RIG-01). Each waits for the other instead; every
    /// operation still observes the host only while no other one is changing it.
    pub fn new() -> Self {
        Self {
            transition_wait: HOST_TRANSITION_WAIT,
            ..Self::default()
        }
    }

    /// The production runtime with its address kept in the route worker's namespace.
    pub fn with_addressing(mut self, addressing: HostAddressing) -> Self {
        self.addressing = addressing;
        self
    }

    /// RIG-36: one pass of the orphan watch for the running host. `rebuilt` is true when this
    /// check recreated the bridge. The watch is taken out of its lock for the pass, so no lock is
    /// held across an await; the host's transition guard keeps passes from overlapping.
    async fn heal_orphaned_clients(
        &self,
        active: &ActiveLinuxStarHost,
        rebuilt: bool,
    ) -> Result<usize, CoreError> {
        let mut watch = std::mem::take(&mut *self.orphans.lock().map_err(lock_error)?);
        let index = blueroute_linux::interface_index(active.bridge.as_str());
        let result = watch
            .pass(
                &KernelBnep,
                Some(&active.bluez),
                &active.bridge,
                rebuilt,
                index,
            )
            .await;
        *self.orphans.lock().map_err(lock_error)? = watch;
        log_orphan_release(&result);
        result
    }

    async fn claim_transition(&self) -> Result<TransitionGuard<'_>, CoreError> {
        let deadline = Instant::now() + self.transition_wait;
        loop {
            match TransitionGuard::claim(&self.transition) {
                Ok(guard) => return Ok(guard),
                Err(error) if Instant::now() >= deadline => return Err(error),
                Err(_) => {
                    Timer::after(HOST_TRANSITION_POLL).await;
                }
            }
        }
    }

    /// The retained runtime a stop would act on, after the ownership checks (P6-008). `None`
    /// means nothing is retained (the daemon restarted and restoring the host failed, so the
    /// NAP and advertisement went away with the old D-Bus connection): only what still carries
    /// this network's ownership is then removed. Read-only.
    fn retained_for_stop(
        &self,
        network: NetworkId,
        bridge: &NetworkInterfaceHandle,
        address: &InterfaceAddress,
    ) -> Result<Option<ActiveLinuxStarHost>, CoreError> {
        let slot = self.active.lock().map_err(lock_error)?;
        match slot.as_ref() {
            None => Ok(None),
            Some(active) if active.network != network => Err(CoreError::new(
                ErrorKind::InvalidState,
                "refusing to stop a BlueRoute star owned by another network",
            )),
            Some(active) if active.bridge != *bridge || active.address != *address => {
                Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "refusing to stop a BlueRoute star with mismatched owned runtime state",
                ))
            }
            Some(active) => Ok(Some(active.clone())),
        }
    }

    /// Caller must hold the NAP transition guard across the backend query.
    /// Both observation and binding use exactly the same ownership checks.
    async fn observed_owned_host_addresses(
        &self,
        config: &DaemonConfig,
    ) -> Result<Option<OwnedHostAddresses>, CoreError> {
        let active = self.active.lock().map_err(lock_error)?.clone();
        let Some(active) = active else {
            return Ok(None);
        };
        // The bootstrap host must hold exactly its planned address; a member hub (T6e2c1) the
        // `.1` of a pool segment of its own. Anything else fails closed.
        let planned = blueroute_core::hub_segment_of(
            active.network,
            config.ipv4_address_pool,
            active.address.prefix,
        );
        if active.address.owner != active.network
            || active.address.interface != active.bridge
            || planned.is_err()
        {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "active NAP runtime does not match its planned host address",
            ));
        }
        let addresses = active
            .addressing
            .observed(&active.network_backend, active.network)
            .await?;
        Ok(Some(OwnedHostAddresses {
            network: active.network,
            host: active.address.prefix,
            observed: addresses,
        }))
    }
}

/// The active host's network, its own address and a fresh observation of owned addresses.
struct OwnedHostAddresses {
    network: NetworkId,
    host: blueroute_core::IpPrefix,
    observed: Vec<InterfaceAddress>,
}

// Idempotent host startup requires the entire owned runtime identity to match.
// A matching logical NetworkId alone must not silently accept a different
// bridge or address after a configuration change or an inconsistent restore.
fn same_host_ownership(
    active_network: NetworkId,
    active_bridge: &NetworkInterfaceHandle,
    active_address: &InterfaceAddress,
    requested_network: NetworkId,
    requested_bridge: &NetworkInterfaceHandle,
    requested_address: &InterfaceAddress,
) -> bool {
    active_network == requested_network
        && active_bridge == requested_bridge
        && active_address == requested_address
}

impl StarHostRuntime for LinuxStarHostRuntime {
    fn hosting_radio(&self) -> Option<HostingRadio> {
        let active = self.active.lock().ok()?;
        let host = active.as_ref()?;
        Some(HostingRadio {
            network: host.network,
            adapter: host.adapter.clone(),
            bridge: host.bridge.clone(),
            bluez: host.bluez.clone(),
        })
    }

    fn bind_guarded_control_listener(
        &self,
        config: DaemonConfig,
    ) -> NetworkOperationFuture<'_, Option<crate::ObservedControlListener>> {
        Box::pin(async move {
            // The network identity, fresh backend observation, TCP bind and
            // listener construction all occur before startup/teardown can
            // acquire the same host transition guard.
            let _transition = self.claim_transition().await?;
            let Some(owned) = self.observed_owned_host_addresses(&config).await? else {
                return Ok(None);
            };
            let network = owned.network;
            // In routes mode the worker observes and binds in its namespace, in one command.
            if let Some(isolated) = self.addressing.route_worker(network)? {
                return isolated.bind_listener();
            }
            let endpoint =
                crate::owned_nap_control_address_at(network, owned.host, &owned.observed)?;
            let listener =
                crate::bind_owned_nap_control_listener_at(network, owned.host, &owned.observed)?;
            let owned = crate::ObservedControlListener::new(network, endpoint, listener)?;
            Ok(Some(owned))
        })
    }

    fn observed_owned_control_endpoint(
        &self,
        config: DaemonConfig,
    ) -> NetworkOperationFuture<'_, Option<SocketAddrV4>> {
        Box::pin(async move {
            let _transition = self.claim_transition().await?;
            let Some(owned) = self.observed_owned_host_addresses(&config).await? else {
                return Ok(None);
            };
            if let Some(isolated) = self.addressing.route_worker(owned.network)? {
                return isolated.endpoint();
            }
            let address =
                crate::owned_nap_control_address_at(owned.network, owned.host, &owned.observed)?;
            Ok(Some(address))
        })
    }

    fn bind_owned_control_listener(
        &self,
        config: DaemonConfig,
    ) -> NetworkOperationFuture<'_, Option<TcpListener>> {
        Box::pin(async move {
            // Serialize both the backend observation and TCP bind with NAP
            // startup/teardown; an unlocked snapshot could become stale.
            let _transition = self.claim_transition().await?;
            let Some(owned) = self.observed_owned_host_addresses(&config).await? else {
                return Ok(None);
            };
            // A socket made here is in the host namespace, where a routed address does not
            // exist: refuse rather than bind somewhere else.
            if self.addressing.is_isolated() {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "an isolated host's control listener comes from the route worker",
                ));
            }
            let listener = crate::bind_owned_nap_control_listener_at(
                owned.network,
                owned.host,
                &owned.observed,
            )?;
            Ok(Some(listener))
        })
    }

    fn diagnostic_interfaces(
        &self,
    ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
        Box::pin(async move {
            // Do not observe a partially started or torn-down NAP host.
            // The fresh backend address query belongs to this transition.
            let _transition = self.claim_transition().await?;
            let active = self.active.lock().map_err(lock_error)?.clone();
            // An idle daemon cannot report host runtime observations; it
            // must not treat an unknown inventory as an observed empty list.
            let Some(active) = active else {
                return Ok(None);
            };
            let addresses = active
                .addressing
                .observed(&active.network_backend, active.network)
                .await?;
            Ok(Some(owned_interface_diagnostics(
                active.network,
                &addresses,
            )))
        })
    }

    fn diagnostic_client_interfaces(
        &self,
        network: NetworkId,
    ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
        Box::pin(async move {
            let network_manager = NetworkManagerBackend::connect_system().await?;
            let mut live = Vec::new();
            for address in network_manager.addresses().await? {
                // A profile can still list an address removed from the interface by hand.
                if address.owner == network && network_manager.address_is_live(&address).await? {
                    live.push(address);
                }
            }
            Ok(Some(owned_interface_diagnostics(network, &live)))
        })
    }

    fn start_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = self.claim_transition().await?;
            {
                let active = self.active.lock().map_err(lock_error)?;
                if let Some(active) = active.as_ref() {
                    return if same_host_ownership(
                        active.network,
                        &active.bridge,
                        &active.address,
                        network,
                        &bridge,
                        &address,
                    ) {
                        Ok(())
                    } else {
                        Err(CoreError::new(
                            ErrorKind::InvalidState,
                            "a different BlueRoute host configuration is already active",
                        ))
                    };
                }
            }

            // Routes mode: the worker exists before anything mutates, so a worker that cannot
            // start fails the create here with nothing to undo (design rule 5).
            self.addressing.require_worker(network)?;
            let bluez = BluezBackend::connect_system().await?;
            let network_backend = NetworkManagerBackend::connect_system().await?;
            let active_prefixes = network_backend
                .active_ipv4_prefixes_with_interfaces()
                .await?;
            let owned_addresses = network_backend.addresses().await?;
            let unowned_prefixes = active_prefix_conflicts_after_restart(
                network,
                &bridge,
                &address,
                &owned_addresses,
                &active_prefixes,
            );
            ensure_ipv4_segment_available(address.prefix, unowned_prefixes)?;
            let adapter = select_powered_adapter(&bluez).await?;

            network_backend
                .ensure_bridge(network, bridge.clone())
                .await?;

            if let Err(error) = self
                .addressing
                .ensure(&network_backend, &bridge, &address)
                .await
            {
                return Err(rollback_setup(
                    error,
                    &bluez,
                    &network_backend,
                    &self.addressing,
                    network,
                    &adapter,
                    &bridge,
                    &address,
                    false,
                    false,
                )
                .await);
            }

            if let Err(error) = bluez.start_nap(adapter.clone(), bridge.clone()).await {
                return Err(rollback_setup(
                    error,
                    &bluez,
                    &network_backend,
                    &self.addressing,
                    network,
                    &adapter,
                    &bridge,
                    &address,
                    true,
                    true,
                )
                .await);
            }

            let advertisement = match bluez
                .start_network_advertisement(adapter.clone(), network)
                .await
            {
                Ok(advertisement) => advertisement,
                Err(error) => {
                    return Err(rollback_setup(
                        error,
                        &bluez,
                        &network_backend,
                        &self.addressing,
                        network,
                        &adapter,
                        &bridge,
                        &address,
                        true,
                        true,
                    )
                    .await);
                }
            };

            // Unknown owners are recorded as such and simply trigger a repair on the next check.
            let bluez_owner = bluez.service_owner().await.ok().flatten();
            let network_manager_owner = network_backend.service_owner().await.ok().flatten();
            let active_host = ActiveLinuxStarHost {
                network,
                bridge,
                address,
                adapter,
                advertisement,
                advertised: true,
                bluez,
                network_backend,
                addressing: self.addressing.clone(),
                bluez_owner,
                network_manager_owner,
            };
            let install_error = {
                match self.active.lock() {
                    Ok(mut active) if active.is_none() => {
                        *active = Some(active_host.clone());
                        // A new host has recorded no clients yet.
                        if let Ok(mut orphans) = self.orphans.lock() {
                            *orphans = OrphanWatch::default();
                        }
                        None
                    }
                    Ok(_) => Some(CoreError::new(
                        ErrorKind::InvalidState,
                        "BlueRoute host runtime changed unexpectedly while creating a network",
                    )),
                    Err(lock) => Some(lock_error(lock)),
                }
            };
            if let Some(error) = install_error {
                Err(rollback_active_host(error, &active_host).await)
            } else {
                Ok(())
            }
        })
    }

    fn reassert_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, bool> {
        Box::pin(async move {
            let active = self.active.lock().map_err(lock_error)?.clone();
            let Some(active) = active else {
                // Nothing running (a failed start, or after a restore failed): try again.
                return self
                    .start_host(network, bridge, address)
                    .await
                    .map(|()| true);
            };
            if !same_host_ownership(
                active.network,
                &active.bridge,
                &active.address,
                network,
                &bridge,
                &address,
            ) {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "a different BlueRoute host configuration is active",
                ));
            }
            let _transition = self.claim_transition().await?;
            let current_bluez = active.bluez.service_owner().await?;
            let current_network_manager = active.network_backend.service_owner().await?;
            let mut repair = host_repairs_after_restart(
                active.bluez_owner.as_deref(),
                current_bluez.as_deref(),
                active.network_manager_owner.as_deref(),
                current_network_manager.as_deref(),
            )?;
            // Without a restart, still observe the owned address: someone may have removed it
            // from the profile, or from the interface itself while the profile still lists it
            // (RIG-18: NetworkManager does not put back an address removed with `ip addr del`).
            if !repair.network
                && !active
                    .addressing
                    .is_live(&active.network_backend, &active.bridge, &active.address)
                    .await?
            {
                repair.network = true;
            }
            let mut repaired = active.clone();
            if repair.network {
                // Both are idempotent and touch only this network's owned bridge and address.
                active
                    .network_backend
                    .ensure_bridge(network, active.bridge.clone())
                    .await?;
                active
                    .addressing
                    .ensure(&active.network_backend, &active.bridge, &active.address)
                    .await?;
                repaired.network_manager_owner = current_network_manager;
            }
            // A bridge rebuilt under a connected client leaves that client's kernel session
            // attached to nothing (RIG-36); look for it on every pass and release it.
            let orphans = self.heal_orphaned_clients(&active, repair.network).await;
            let hosting = BluetoothHosting {
                adapter: active.adapter.clone(),
                advertisement: active.advertisement.clone(),
                advertised: active.advertised,
                bluez_owner: active.bluez_owner.clone(),
            };
            let (hosting, bluetooth) = reassert_bluetooth(
                &active.bluez,
                network,
                &active.bridge,
                &hosting,
                repair.bluetooth,
                current_bluez,
            )
            .await;
            let repaired_bluetooth = bluetooth.as_ref().is_ok_and(|changed| *changed);
            // Routes are checked on every pass, whatever happened above: a route needs no
            // restart to appear on the owned profile.
            let routes = reconcile_host_routes(&active.network_backend, network).await;
            repaired.adapter = hosting.adapter;
            repaired.advertisement = hosting.advertisement;
            repaired.advertised = hosting.advertised;
            repaired.bluez_owner = hosting.bluez_owner;
            // Keep what was repaired even when a later step failed, so the next pass resumes there.
            let repaired_anything = repair.network || repaired_bluetooth;
            if repaired_anything || bluetooth.is_err() {
                let mut slot = self.active.lock().map_err(lock_error)?;
                match slot.as_ref() {
                    Some(current) if current.network == network => *slot = Some(repaired),
                    _ => {
                        return Err(CoreError::new(
                            ErrorKind::InvalidState,
                            "BlueRoute host runtime changed unexpectedly during repair",
                        ));
                    }
                }
            }
            bluetooth?;
            let repaired_routes = routes?;
            let released_clients = orphans?;
            Ok(repaired_anything || repaired_routes || released_clients > 0)
        })
    }

    fn prepare_stop_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = self.claim_transition().await?;
            let active = self.retained_for_stop(network, &bridge, &address)?;
            if active.is_none() {
                // Nothing retained: teardown will talk to NetworkManager, so it must be there.
                crate::SystemClientLeave::connect_network_manager().await?;
            }
            Ok(())
        })
    }

    fn stop_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = self.claim_transition().await?;
            let active = self.retained_for_stop(network, &bridge, &address)?;
            let Some(active) = active else {
                let backend = crate::SystemClientLeave::connect_network_manager().await?;
                let removed = crate::remove_owned_network_state(&backend, network).await;
                // Last: the worker goes once everything it served is gone (design rule 6).
                return self.addressing.release_worker_after(network, removed);
            };

            self.finish_stop(network, &active, true).await
        })
    }

    fn stop_member_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = self.claim_transition().await?;
            // A member hub keeps its worker: its client side still uses the same network's.
            match self.retained_for_stop(network, &bridge, &address)? {
                Some(active) => self.finish_stop(network, &active, false).await,
                None => Ok(()),
            }
        })
    }

    fn hosted_address(&self, network: NetworkId) -> Option<InterfaceAddress> {
        let active = self.active.lock().ok()?;
        let host = active.as_ref().filter(|host| host.network == network)?;
        Some(host.address.clone())
    }

    fn member_radio(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
    ) -> NetworkOperationFuture<'_, Option<HostingRadio>> {
        Box::pin(async move {
            let bluez = BluezBackend::connect_system().await?;
            let adapter = select_powered_adapter(&bluez).await?;
            Ok(Some(HostingRadio {
                network,
                adapter,
                bridge,
                bluez,
            }))
        })
    }
}

impl LinuxStarHostRuntime {
    /// Tear down `active` (scoped to its own address, bridge, NAP and advertisement) and clear
    /// the slot. The caller holds the transition guard.
    async fn finish_stop(
        &self,
        network: NetworkId,
        active: &ActiveLinuxStarHost,
        release_worker: bool,
    ) -> Result<(), CoreError> {
        let cleaned = cleanup_active_host(active).await;
        // The address, bridge and sessions are gone; only now does the worker go. A failure
        // returns before the host is forgotten, so the retried leave runs this again.
        if release_worker {
            self.addressing.release_worker_after(network, cleaned)?;
        } else {
            cleaned?;
        }
        let mut slot = self.active.lock().map_err(lock_error)?;
        if slot
            .as_ref()
            .is_some_and(|current| current.network == network)
        {
            *slot = None;
            if let Ok(mut orphans) = self.orphans.lock() {
                *orphans = OrphanWatch::default();
            }
            Ok(())
        } else {
            Err(CoreError::new(
                ErrorKind::InvalidState,
                "BlueRoute host runtime changed unexpectedly during cleanup",
            ))
        }
    }
}

#[derive(Clone)]
struct ActiveNetworkDiscovery {
    adapter: blueroute_linux::AdapterHandle,
    bluez: BluezBackend,
}

pub struct SingleStarNetworkOperations<R = LinuxStarHostRuntime, G = SystemNetworkIdGenerator> {
    store: NetworkMembershipStore,
    config: DaemonConfig,
    /// The latest capability observation: the startup probe, then every later one (CR-F4).
    capabilities: Mutex<NodeCapabilities>,
    runtime: R,
    generator: G,
    creating: AtomicBool,
    discovery: Mutex<Option<ActiveNetworkDiscovery>>,
    discovery_transition: AtomicBool,
    /// The durable closing intent of a committed host leave (C-02), beside the membership file.
    closing: ClosingStore,
    /// What status shows of that intent, kept in step with it. Gates read the record itself.
    closing_shown: Mutex<Option<ClosingNetwork>>,
    /// Tells connected clients of a committed closure; set by the daemon.
    announcer: Mutex<Option<Arc<dyn ClosureAnnouncer>>>,
    /// Unattended retries of unfinished cleanup wait until this moment (backoff).
    closing_retry_at: Mutex<Option<Instant>>,
}

impl SingleStarNetworkOperations<LinuxStarHostRuntime, SystemNetworkIdGenerator> {
    pub fn new(
        store: NetworkMembershipStore,
        config: DaemonConfig,
        capabilities: NodeCapabilities,
    ) -> Self {
        Self::with_runtime_and_generator(
            store,
            config,
            capabilities,
            LinuxStarHostRuntime::new(),
            SystemNetworkIdGenerator,
        )
    }
}

impl<R, G> SingleStarNetworkOperations<R, G>
where
    R: StarHostRuntime,
    G: NetworkIdGenerator,
{
    /// A member hub's precondition (T6e2c3b): this node is a client member of `network`, the
    /// current network, and no committed closure is pending.
    fn require_member_of(&self, network: NetworkId) -> Result<(), CoreError> {
        if self.closing.load()?.is_some() {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "the network is closing",
            ));
        }
        let registry = self.store.load()?;
        let member = current_network(&registry)? == Some(network)
            && registry.network(&network).is_some_and(|membership| {
                membership.state == MembershipState::Member
                    && membership.role == Some(MembershipRole::Client)
            });
        if member {
            Ok(())
        } else {
            Err(CoreError::new(
                ErrorKind::InvalidState,
                "only a client member of the current network can be a member hub",
            ))
        }
    }

    /// The runtime's hosted address for `network` when it is a member hub's, never the first
    /// host's bootstrap address.
    fn member_hub_address_inner(&self, network: NetworkId) -> Option<InterfaceAddress> {
        let address = self.runtime.hosted_address(network)?;
        let bootstrap =
            Ipv4StarAddressPlan::for_network(network, self.config.ipv4_address_pool).ok()?;
        (address.prefix != bootstrap.host).then_some(address)
    }

    pub fn with_runtime_and_generator(
        store: NetworkMembershipStore,
        config: DaemonConfig,
        capabilities: NodeCapabilities,
        runtime: R,
        generator: G,
    ) -> Self {
        let closing = ClosingStore::new(store.path().with_file_name(CLOSING_DIRECTORY));
        // An unreadable record is not hidden: gates re-read it and refuse.
        let shown = closing
            .load()
            .ok()
            .flatten()
            .map(|intent| closing_shown(&intent));
        Self {
            store,
            config,
            capabilities: Mutex::new(capabilities),
            runtime,
            generator,
            creating: AtomicBool::new(false),
            discovery: Mutex::new(None),
            discovery_transition: AtomicBool::new(false),
            closing,
            closing_shown: Mutex::new(shown),
            announcer: Mutex::new(None),
            closing_retry_at: Mutex::new(None),
        }
    }

    /// Tell connected clients through `peers` when a host leave commits (P7-006, C-02).
    pub fn announce_through(&self, peers: crate::AuthenticatedControlPeers) {
        if let Ok(mut announcer) = self.announcer.lock() {
            *announcer = Some(Arc::new(peers));
        }
    }

    #[cfg(test)]
    pub(crate) fn closing_store_for_tests(&self) -> &ClosingStore {
        &self.closing
    }

    #[cfg(test)]
    pub(crate) fn expire_closing_backoff_for_tests(&self) {
        if let Ok(mut retry) = self.closing_retry_at.lock() {
            *retry = None;
        }
    }

    fn announcer(&self) -> Option<Arc<dyn ClosureAnnouncer>> {
        self.announcer.lock().ok().and_then(|slot| slot.clone())
    }

    fn show_closing(&self, intent: Option<&ClosingIntent>) {
        if let Ok(mut shown) = self.closing_shown.lock() {
            *shown = intent.map(closing_shown);
        }
    }

    /// A failed step after the commit: remember why, back off, and report the leave as
    /// committed with cleanup pending. Nothing here restores hosting.
    fn cleanup_pending(&self, intent: &mut ClosingIntent, cause: CoreError) -> CoreError {
        intent.failed(&cause);
        if let Err(error) = self.closing.save(Some(intent)) {
            eprintln!("BlueRoute could not record the closing attempt: {error}");
        }
        self.show_closing(Some(intent));
        if let Ok(mut retry) = self.closing_retry_at.lock() {
            *retry = Some(Instant::now() + intent.backoff());
        }
        CoreError::with_diagnostic(
            ErrorKind::LeaveCleanupPending,
            "the network is closing: the leave is committed but its cleanup is not finished; \
             run the leave again to finish it",
            format!(
                "{}: {}",
                cause.message(),
                cause.diagnostic().unwrap_or("no detail")
            ),
        )
    }

    /// Write `role` for `network` in the membership file. With `None` this is the leave's
    /// older-reader guard: every restore path of every v3 daemon refuses an unknown role.
    fn save_role(
        &self,
        registry: &mut MembershipRegistry,
        network: NetworkId,
        role: Option<MembershipRole>,
    ) -> Result<(), CoreError> {
        let membership = registry.network_mut(&network).ok_or_else(|| {
            CoreError::new(
                ErrorKind::InvalidState,
                "BlueRoute membership changed during leave",
            )
        })?;
        membership.role = role;
        #[cfg(test)]
        if role.is_none() {
            crate::closing::injected(&self.closing.faults.guard)?;
        }
        self.store.save(registry)?;
        self.closing.observe(match role {
            None => "guard",
            Some(_) => "host role restored",
        });
        #[cfg(test)]
        if role.is_none() {
            crate::closing::injected(&self.closing.faults.guard_lands)?;
        }
        Ok(())
    }

    /// A leave refused before its commit, after its preparation record may have been written:
    /// restore the host role if the guard may have been written, then retire the record, each
    /// checked and in that order, so the record is kept for as long as it is the only proof of
    /// the role. Nothing was committed or announced either way, and the network is still
    /// hosted. If either write fails the refusal says so, and startup and the tick finish the
    /// rollback (CCR-R1 design, outcomes R1 and R2).
    fn abandon_preparation(
        &self,
        cause: CoreError,
        guarded: Option<(&mut MembershipRegistry, NetworkId)>,
    ) -> CoreError {
        let rollback = match guarded {
            Some((registry, network)) => {
                self.save_role(registry, network, Some(MembershipRole::Host))
            }
            None => Ok(()),
        };
        match rollback.and_then(|()| self.closing.save_prepared(None)) {
            Ok(()) => cause,
            Err(clear) => CoreError::with_diagnostic(
                ErrorKind::PersistenceError,
                "the leave did not happen and the network is still hosted; BlueRoute could not \
                 undo its preparation and will retry",
                format!(
                    "{}: {}; undoing the preparation: {}: {}",
                    cause.message(),
                    cause.diagnostic().unwrap_or("no detail"),
                    clear.message(),
                    clear.diagnostic().unwrap_or("no detail")
                ),
            ),
        }
    }

    /// With no commit record, a preparation record is a leave that was interrupted or refused
    /// before its commit: roll it back so the network is hosted again, never closed (CCR-R1
    /// design, section 5.2). Fails, keeping the record, when that cannot be done safely. The
    /// caller holds the transition guard and has already handled a commit record.
    ///
    /// Returns the error to report, after hosting, when the rollback is done but the record could
    /// not be retired: hosting continues, health stays Degraded and the next check retries.
    fn resolve_preparation(&self) -> Result<Option<CoreError>, CoreError> {
        let Some(prepared) = self.closing.load_prepared()? else {
            return Ok(None);
        };
        let network = prepared.network;
        let mut registry = self.store.load()?;
        if let Some(membership) = registry
            .network_mut(&network)
            .filter(|membership| membership.state == MembershipState::Member)
        {
            match membership.role {
                Some(MembershipRole::Client) => {
                    return Err(CoreError::new(
                        ErrorKind::InvalidState,
                        "an interrupted host leave names a network this node joined as a \
                         client; BlueRoute keeps its record and changes nothing",
                    ));
                }
                // The preparation proves this node hosted the network: restore the role.
                None => {
                    membership.role = Some(MembershipRole::Host);
                    let saved = self.store.save(&registry);
                    if saved.is_ok() {
                        self.closing.observe("host role restored");
                    }
                    saved.map_err(|error| {
                        CoreError::with_diagnostic(
                            ErrorKind::PersistenceError,
                            "BlueRoute could not undo an interrupted leave; the network stays \
                             stopped until it can",
                            format!(
                                "{}: {}",
                                error.message(),
                                error.diagnostic().unwrap_or("no detail")
                            ),
                        )
                    })?;
                }
                Some(MembershipRole::Host) => {}
            }
        }
        // Rolled back, or stale (the network was left by a daemon that ignores this record):
        // either way the record has nothing more to prove. A failure to retire it leaves an
        // uncommitted host, which keeps hosting; the next check retries.
        Ok(self.closing.save_prepared(None).err().map(|error| {
            CoreError::with_diagnostic(
                ErrorKind::PersistenceError,
                "an undone leave preparation could not be retired; BlueRoute keeps hosting and \
                 will retry",
                format!(
                    "{}: {}",
                    error.message(),
                    error.diagnostic().unwrap_or("no detail")
                ),
            )
        }))
    }

    /// A commit record the membership cannot explain: keep it, change nothing and refuse, rather
    /// than run host teardown on a network this node cannot prove it hosted, or drop the record
    /// and restore another network. Status shows why; the record on disk is not rewritten.
    fn closing_unexplained(&self, intent: &ClosingIntent, what: &str) -> CoreError {
        let reason = format!("the closing record {what}; BlueRoute keeps it and changes nothing");
        let mut shown = intent.clone();
        shown.last_error = Some(reason.clone());
        self.show_closing(Some(&shown));
        CoreError::new(ErrorKind::InvalidState, reason)
    }

    /// Finish a committed closure: stop the host (idempotent, owned state only), record the
    /// membership as left, then clear the intent. Never starts hosting. The caller holds the
    /// transition guard.
    async fn finish_closing(&self, mut intent: ClosingIntent) -> Result<(), CoreError> {
        let network = intent.network;
        let mut registry = match self.store.load() {
            Ok(registry) => registry,
            Err(error) => return Err(self.cleanup_pending(&mut intent, error)),
        };
        // What the membership says about the network the record names decides what finishing
        // may do (CCR-R1 design, section 5.1).
        let recorded = registry
            .network(&network)
            .map(|membership| (membership.state, membership.role));
        let active = match recorded {
            None => {
                return Err(self.closing_unexplained(
                    &intent,
                    "names a network this node has no membership for",
                ));
            }
            Some((MembershipState::Member, Some(MembershipRole::Client))) => {
                return Err(self
                    .closing_unexplained(&intent, "names a network this node joined as a client"));
            }
            // The unsafe state an earlier C-02 daemon could leave: committed, but the role still
            // says host, so a daemon from before C-02 would restore it. Write the guard before
            // anything else; until it is durable the closure is reported pending, never safe.
            Some((MembershipState::Member, Some(MembershipRole::Host))) => {
                if let Err(error) = self.save_role(&mut registry, network, None) {
                    return Err(self.cleanup_pending(&mut intent, error));
                }
                true
            }
            Some((MembershipState::Member, None)) => true,
            // Already left: only the records remain to clear.
            Some(_) => false,
        };
        if active {
            let steps = async {
                let bridge = bridge_name(network)?;
                let address = local_star_address(network, &self.config)?;
                self.runtime.stop_host(network, bridge, address).await?;
                let membership = registry.network_mut(&network).ok_or_else(|| {
                    CoreError::new(
                        ErrorKind::InvalidState,
                        "BlueRoute membership changed during leave",
                    )
                })?;
                membership.state = membership
                    .state
                    .transition(MembershipState::Leaving)?
                    .transition(MembershipState::NotMember)?;
                membership.role = None;
                for peer in membership
                    .peers()
                    .map(|peer| peer.node_id)
                    .collect::<Vec<_>>()
                {
                    membership.set_peer_member(peer, false);
                }
                self.store.save(&registry)?;
                self.closing.observe("left");
                #[cfg(test)]
                crate::closing::injected(&self.closing.faults.final_lands)?;
                Ok(())
            };
            if let Err(error) = steps.await {
                return Err(self.cleanup_pending(&mut intent, error));
            }
        }
        // The preparation goes before the commit record, so a preparation without one always
        // means an uncommitted leave. An invalid one is kept, and so is the commit record.
        let prepared = self
            .closing
            .load_prepared()
            .and_then(|prepared| match prepared {
                Some(_) => self.closing.save_prepared(None),
                None => Ok(()),
            });
        if let Err(error) = prepared.and_then(|()| self.closing.save(None)) {
            return Err(self.cleanup_pending(&mut intent, error));
        }
        self.show_closing(None);
        if let Ok(mut retry) = self.closing_retry_at.lock() {
            *retry = None;
        }
        if let Some(announcer) = self.announcer() {
            announcer.finished(network);
        }
        Ok(())
    }

    /// The capability observation an operation checks right now. A poisoned slot refuses.
    fn current_capabilities(&self) -> Result<NodeCapabilities, CoreError> {
        self.capabilities
            .lock()
            .map(|capabilities| capabilities.clone())
            .map_err(lock_error)
    }

    fn create_network_inner(&self, name: DisplayName) -> NetworkOperationFuture<'_, NetworkId> {
        Box::pin(async move {
            let _creating = TransitionGuard::claim(&self.creating)?;
            if self.closing.load()?.is_some() || self.closing.load_prepared()?.is_some() {
                return Err(closing_refusal());
            }
            ensure_nap_capability(&self.current_capabilities()?)?;

            let mut registry = self.store.load()?;
            if current_network(&registry)?.is_some() {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "this daemon already belongs to a BlueRoute network",
                ));
            }

            let mut attempted = BTreeSet::new();
            let mut last_conflict = None;
            let (network, bridge, address) = loop {
                if attempted.len() >= MAX_ADDRESS_CONFLICT_RETRIES {
                    let diagnostic = last_conflict
                        .as_ref()
                        .map(|error: &CoreError| error.to_string())
                        .unwrap_or_else(|| "no conflict diagnostic was recorded".to_owned());
                    return Err(CoreError::with_diagnostic(
                        ErrorKind::AddressConflict,
                        "failed to select a conflict-free BlueRoute IPv4 segment",
                        format!(
                            "attempted {} network identities; last conflict: {diagnostic}",
                            attempted.len()
                        ),
                    ));
                }

                let network = unique_network_id(&registry, &attempted, &self.generator)?;
                attempted.insert(network);
                let bridge = bridge_name(network)?;
                let address = local_star_address(network, &self.config)?;
                match self
                    .runtime
                    .start_host(network, bridge.clone(), address.clone())
                    .await
                {
                    Ok(()) => break (network, bridge, address),
                    Err(error) if error.kind() == ErrorKind::AddressConflict => {
                        last_conflict = Some(error);
                    }
                    Err(error) => return Err(error),
                }
            };

            let mut membership = NetworkMembership::new(network, name);
            membership.state = membership
                .state
                .transition(MembershipState::Joining)?
                .transition(MembershipState::Member)?;
            membership.role = Some(MembershipRole::Host);
            registry.remember_network(membership);

            if let Err(persist_error) = self.store.save(&registry) {
                return match self.runtime.stop_host(network, bridge, address).await {
                    Ok(()) => Err(persist_error),
                    Err(cleanup_error) => Err(CoreError::with_diagnostic(
                        ErrorKind::PersistenceError,
                        persist_error.message(),
                        format!(
                            "durable membership commit failed and runtime rollback also failed: {cleanup_error}; rollback diagnostic={:?}",
                            cleanup_error.diagnostic()
                        ),
                    )),
                };
            }

            Ok(network)
        })
    }
}

impl<R, G> NetworkOperations for SingleStarNetworkOperations<R, G>
where
    R: StarHostRuntime,
    G: NetworkIdGenerator,
{
    fn hosting_radio(&self) -> Option<HostingRadio> {
        self.runtime.hosting_radio()
    }

    fn start_member_hub(
        &self,
        network: NetworkId,
        host: blueroute_core::IpPrefix,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = TransitionGuard::claim(&self.creating)?;
            self.require_member_of(network)?;
            // Only a member hub's address: never the bootstrap host's.
            let segment =
                blueroute_core::hub_segment_of(network, self.config.ipv4_address_pool, host)?;
            let bootstrap =
                Ipv4StarAddressPlan::for_network(network, self.config.ipv4_address_pool)?;
            if segment == bootstrap.segment {
                return Err(CoreError::new(
                    ErrorKind::InvalidInput,
                    "a member hub never hosts the bootstrap segment",
                ));
            }
            let bridge = bridge_name(network)?;
            let address = InterfaceAddress {
                owner: network,
                interface: bridge.clone(),
                prefix: host,
            };
            self.runtime.start_host(network, bridge, address).await
        })
    }

    fn stop_member_hub(&self, network: NetworkId) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = TransitionGuard::claim(&self.creating)?;
            self.require_member_of(network)?;
            let Some(address) = self.member_hub_address_inner(network) else {
                return Ok(());
            };
            self.runtime
                .stop_member_host(network, address.interface.clone(), address)
                .await
        })
    }

    fn member_hub_address(&self, network: NetworkId) -> Option<blueroute_core::IpPrefix> {
        self.member_hub_address_inner(network)
            .map(|address| address.prefix)
    }

    fn member_radio(&self, network: NetworkId) -> NetworkOperationFuture<'_, Option<HostingRadio>> {
        Box::pin(async move {
            self.require_member_of(network)?;
            self.runtime
                .member_radio(network, bridge_name(network)?)
                .await
        })
    }

    fn observe_capabilities(&self, capabilities: &NodeCapabilities) {
        // A poisoned slot keeps refusing in `current_capabilities`; never fail open here.
        if let Ok(mut slot) = self.capabilities.lock() {
            *slot = capabilities.clone();
        }
    }

    fn bind_guarded_control_listener(
        &self,
    ) -> NetworkOperationFuture<'_, Option<crate::ObservedControlListener>> {
        Box::pin(async move {
            // A live NAP backend is insufficient authority if durable local
            // membership was revoked or replaced. Check before binding and
            // again after the asynchronous guarded bind completes.
            let Some(network) = current_network(&self.store.load()?)? else {
                return Ok(None);
            };
            // A committed closure serves no new listener (C-02).
            if self.closing.load()?.is_some() {
                return Ok(None);
            }
            let Some(listener) = self
                .runtime
                .bind_guarded_control_listener(self.config.clone())
                .await?
            else {
                return Ok(None);
            };
            if listener.network() != network
                || current_network(&self.store.load()?)? != Some(network)
            {
                // Dropping the listener closes its queued unauthenticated
                // candidates; never expose a socket from a stale membership.
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "NAP control listener is not backed by current durable membership",
                ));
            }
            Ok(Some(listener))
        })
    }

    fn observed_owned_control_endpoint(&self) -> NetworkOperationFuture<'_, Option<SocketAddrV4>> {
        Box::pin(async move {
            // A live NAP backend alone does not establish durable membership.
            // The caller must still recheck both facts before every accept.
            let Some(network) = current_network(&self.store.load()?)? else {
                return Ok(None);
            };
            let observed = self
                .runtime
                .observed_owned_control_endpoint(self.config.clone())
                .await?;
            if current_network(&self.store.load()?)? != Some(network) {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "NAP control endpoint lost durable membership during observation",
                ));
            }
            let Some(endpoint) = observed else {
                return Ok(None);
            };
            let planned = Ipv4StarAddressPlan::for_network(network, self.config.ipv4_address_pool)?;
            let std::net::IpAddr::V4(ip) = planned.host.address else {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "NAP control host must have an IPv4 address",
                ));
            };
            if endpoint != SocketAddrV4::new(ip, crate::CONTROL_TCP_PORT) {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "NAP control endpoint does not match durable host network",
                ));
            }
            Ok(Some(endpoint))
        })
    }

    fn bind_owned_control_listener(&self) -> NetworkOperationFuture<'_, Option<TcpListener>> {
        Box::pin(async move {
            // Legacy raw-socket access must not bypass the durable membership
            // checks enforced by the guarded listener API. This still does
            // not authenticate clients; production must use the guarded API.
            let Some(network) = current_network(&self.store.load()?)? else {
                return Ok(None);
            };
            if self.closing.load()?.is_some() {
                return Ok(None);
            }
            let listener = self
                .runtime
                .bind_owned_control_listener(self.config.clone())
                .await?;
            if current_network(&self.store.load()?)? != Some(network) {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "NAP control bind lost durable membership",
                ));
            }
            let Some(listener) = listener else {
                return Ok(None);
            };
            let planned = Ipv4StarAddressPlan::for_network(network, self.config.ipv4_address_pool)?;
            let std::net::IpAddr::V4(ip) = planned.host.address else {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "NAP control host must have an IPv4 address",
                ));
            };
            let expected = std::net::SocketAddr::V4(SocketAddrV4::new(ip, crate::CONTROL_TCP_PORT));
            if listener.local_addr().map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::PanFailure,
                    "cannot inspect raw NAP control listener",
                    error.to_string(),
                )
            })? != expected
            {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "raw NAP control listener does not match durable host network",
                ));
            }
            Ok(Some(listener))
        })
    }

    fn diagnostic_interfaces(
        &self,
    ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
        Box::pin(async move {
            if let Some(interfaces) = self.runtime.diagnostic_interfaces().await? {
                return Ok(Some(interfaces));
            }
            // Not hosting: a joined client reports its own PANU interface (P13-008). Diagnostics
            // are wanted most when something is broken, so an unreadable store or an unreachable
            // NetworkManager leaves the interfaces unknown instead of failing the whole snapshot;
            // the health and recent errors already report those faults.
            let Ok(registry) = self.store.load() else {
                return Ok(None);
            };
            let Ok(Some(network)) = current_network(&registry) else {
                return Ok(None);
            };
            let role = registry
                .network(&network)
                .and_then(|membership| membership.role);
            if role != Some(MembershipRole::Client) {
                return Ok(None);
            }
            Ok(self
                .runtime
                .diagnostic_client_interfaces(network)
                .await
                .unwrap_or(None))
        })
    }

    fn create_network(&self, name: DisplayName) -> NetworkOperationFuture<'_, NetworkId> {
        self.create_network_inner(name)
    }

    fn closing_status(&self) -> Option<ClosingNetwork> {
        let shown = self
            .closing_shown
            .lock()
            .ok()
            .and_then(|shown| shown.clone());
        // A commit the leave could not confirm (outcome U) was never shown, yet a record on disk
        // is a committed closure that this daemon will finish: show it, so status agrees with
        // the gates, which read the disk (CCF-INTEGRATION-01).
        shown.or_else(|| {
            self.closing
                .load()
                .ok()
                .flatten()
                .map(|intent| closing_shown(&intent))
        })
    }

    /// Read from disk each time, so it cannot drift from the records the gates read. A
    /// committed closure is `closing_status`, never this; a preparation is not unresolved
    /// while a transition, such as the leave that wrote it, holds the guard.
    fn unresolved_leave(&self) -> Option<UnresolvedLeave> {
        let unreadable = |record: &str, error: CoreError| UnresolvedLeave {
            network: None,
            reason: format!(
                "the {record} cannot be read ({}); BlueRoute keeps it and changes nothing",
                error.message()
            ),
        };
        let committed = match self.closing.load() {
            Ok(intent) => intent.is_some(),
            Err(error) => return Some(unreadable("closing record", error)),
        };
        let prepared = match self.closing.load_prepared() {
            Ok(prepared) => prepared,
            Err(error) => return Some(unreadable("leave preparation record", error)),
        };
        if committed || self.creating.load(Ordering::SeqCst) {
            return None;
        }
        prepared.map(|prepared| UnresolvedLeave {
            network: Some(prepared.network),
            reason: "a host leave was interrupted before it was committed and is not undone \
                     yet; nobody was told and BlueRoute retries on its next check"
                .to_owned(),
        })
    }

    fn leave_network(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = TransitionGuard::claim(&self.creating)?;
            // A repeated leave finishes a committed closure at once (C-02).
            if let Some(intent) = self.closing.load()? {
                return self.finish_closing(intent).await;
            }
            // A record that could not be retired is rewritten by this leave's own preparation.
            let _unretired = self.resolve_preparation()?;
            // Prepare: every check that can fail, with nothing changed and nobody told.
            let mut registry = self.store.load()?;
            let Some(network) = current_network(&registry)? else {
                return Ok(());
            };
            let Some(membership) = registry.network(&network) else {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "active BlueRoute membership is missing from durable state",
                ));
            };
            // Host leave tears down a hosted network. Never run it for a joined client or for a
            // member whose role is unknown: that would act on resources this node does not own.
            require_host_role(membership.role, "leave")?;
            let bridge = bridge_name(network)?;
            let address = local_star_address(network, &self.config)?;
            self.runtime
                .prepare_stop_host(network, bridge, address)
                .await?;

            // Steps 1 to 3 of the CCR-R1 design. No await from here to the commit's result, so
            // only a crash, never a cancelled request, can stop between them; every write's
            // result is checked, and an error is never assumed to mean nothing was written.

            // Prepare durably: record that this node hosts the network before anything
            // suppresses its role, so an interrupted leave is rolled back rather than guessed.
            let prepared = PreparedLeave::new(network);
            if let Err(error) = self
                .closing
                .make_durable()
                .and_then(|()| self.closing.save_prepared(Some(&prepared)))
            {
                return Err(self.abandon_preparation(error, None));
            }

            // Guard: the unknown role, which no v3 daemon restores, is durable before any
            // commit exists, so no committed state lets an older daemon host this network.
            if let Err(error) = self.save_role(&mut registry, network, None) {
                return Err(self.abandon_preparation(error, Some((&mut registry, network))));
            }

            // Commit: the durable intent. From here the leave is finished, never undone, and
            // nothing may start hosting this network again.
            let intent = ClosingIntent::new(network);
            if let Err(error) = self.closing.save(Some(&intent)) {
                // The record may have been replaced before the error. Only a checked clear
                // makes this a refusal; otherwise the disk decides later (outcome U).
                if let Err(clear) = self.closing.save(None) {
                    return Err(commit_unconfirmed(&error, &clear));
                }
                return Err(self.abandon_preparation(error, Some((&mut registry, network))));
            }
            self.show_closing(Some(&intent));
            // The commit record now decides; the preparation is retired here or by the cleanup.
            if let Err(error) = self.closing.save_prepared(None) {
                eprintln!("BlueRoute could not retire the leave preparation yet: {error}");
            }

            // Announce, bounded and best effort, while the PAN link is still up (P7-006).
            // Not a write: the point from which clients may have been sent the closing message
            // (test observer).
            self.closing.observe("announcing");
            if let Some(announcer) = self.announcer() {
                announcer.begin(network);
                let outcome = announcer.announce(network).await;
                // Completed writes are not receipt: the protocol has no acknowledgement (CCR-R2).
                eprintln!(
                    "BlueRoute sent the closing message: {} write(s) completed, {} failed or \
                     unknown{}; receipt is not confirmed",
                    outcome.notified,
                    outcome.failed,
                    if outcome.timed_out {
                        " (the wait timed out)"
                    } else {
                        ""
                    }
                );
            }
            self.finish_closing(intent).await
        })
    }

    fn reconcile_on_startup(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = TransitionGuard::claim(&self.creating)?;
            // A committed closure is finished, never restored as a host (C-02). Once it is
            // finished its network is no longer current, so the restore below can only start a
            // network the membership still names, such as one created after that leave.
            if let Some(intent) = self.closing.load()? {
                self.finish_closing(intent).await?;
            }
            // An uncommitted leave is rolled back first; one that cannot be is never hosted.
            let unretired = self.resolve_preparation()?;
            let registry = self.store.load()?;
            if let Some(network) = current_network(&registry)? {
                // The persisted role decides what this node is. A joined client must never be
                // restored as a host, and an unknown role is never guessed (P6-009).
                let role = registry
                    .network(&network)
                    .and_then(|membership| membership.role);
                require_host_role(role, "restore")?;
                ensure_nap_capability(&self.current_capabilities()?)?;
                self.runtime
                    .start_host(
                        network,
                        bridge_name(network)?,
                        local_star_address(network, &self.config)?,
                    )
                    .await?;
            }
            unretired.map_or(Ok(()), Err)
        })
    }

    fn reconcile_running(&self) -> NetworkOperationFuture<'_, bool> {
        Box::pin(async move {
            // A create or leave in progress owns the host; check again on the next tick.
            let Ok(_transition) = TransitionGuard::claim(&self.creating) else {
                return Ok(false);
            };
            // Unfinished cleanup of a committed closure: retry with backoff, never reassert
            // (C-02).
            if let Some(intent) = self.closing.load()? {
                let wait = self
                    .closing_retry_at
                    .lock()
                    .map_err(lock_error)?
                    .and_then(|at| at.checked_duration_since(Instant::now()));
                if wait.is_some() {
                    return Err(CoreError::with_diagnostic(
                        ErrorKind::LeaveCleanupPending,
                        "the network is closing and its cleanup is still pending",
                        intent.last_error.unwrap_or_default(),
                    ));
                }
                return self.finish_closing(intent).await.map(|()| true);
            }
            let unretired = self.resolve_preparation()?;
            let registry = self.store.load()?;
            let hosted = current_network(&registry)?.filter(|network| {
                registry
                    .network(network)
                    .is_some_and(|membership| membership.role == Some(MembershipRole::Host))
            });
            let repaired = match hosted {
                Some(network) => {
                    self.runtime
                        .reassert_host(
                            network,
                            bridge_name(network)?,
                            local_star_address(network, &self.config)?,
                        )
                        .await?
                }
                None => false,
            };
            unretired.map_or(Ok(repaired), Err)
        })
    }

    fn list_networks(&self) -> NetworkOperationFuture<'_, Vec<NetworkSummary>> {
        Box::pin(async move {
            let registry = self.store.load()?;
            let mut networks = BTreeMap::new();
            for membership in registry.networks() {
                let local_member = if membership.state == MembershipState::Member {
                    1
                } else {
                    0
                };
                networks.insert(
                    membership.network_id,
                    NetworkSummary {
                        id: membership.network_id,
                        name: membership.network_name.clone(),
                        member_count: local_member
                            + membership.peers().filter(|peer| peer.is_member()).count() as u32,
                    },
                );
            }

            let discovery = self.discovery.lock().map_err(lock_error)?.clone();
            if let Some(discovery) = discovery {
                let discovered = discovery
                    .bluez
                    .discovered_network_ids(discovery.adapter.clone())
                    .await?;
                merge_discovered_networks(&mut networks, discovered)?;
            }

            Ok(networks.into_values().collect())
        })
    }

    fn start_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = TransitionGuard::claim(&self.discovery_transition)?;
            if self.discovery.lock().map_err(lock_error)?.is_some() {
                return Ok(());
            }

            let bluez = BluezBackend::connect_system().await?;
            let adapter = select_powered_discovery_adapter(&bluez).await?;
            // An LE scan with the controller's duplicate filter off (P6-012), on this dedicated
            // connection, whose filter BlueZ drops with it.
            bluez.start_network_discovery(adapter.clone()).await?;
            let active = ActiveNetworkDiscovery { adapter, bluez };

            let install_error = match self.discovery.lock() {
                Ok(mut slot) if slot.is_none() => {
                    *slot = Some(active.clone());
                    None
                }
                Ok(_) => Some(CoreError::new(
                    ErrorKind::InvalidState,
                    "BlueRoute discovery state changed unexpectedly while starting discovery",
                )),
                Err(error) => Some(lock_error(error)),
            };
            if let Some(error) = install_error {
                return match active.bluez.stop_discovery(active.adapter).await {
                    Ok(()) => Err(error),
                    Err(cleanup_error) => Err(CoreError::with_diagnostic(
                        error.kind(),
                        error.message(),
                        format!(
                            "{}; discovery rollback also failed: {cleanup_error}",
                            error.diagnostic().unwrap_or("no discovery diagnostic")
                        ),
                    )),
                };
            }
            Ok(())
        })
    }

    fn stop_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            let _transition = TransitionGuard::claim(&self.discovery_transition)?;
            let active = self.discovery.lock().map_err(lock_error)?.clone();
            let Some(active) = active else {
                return Ok(());
            };

            active.bluez.stop_discovery(active.adapter.clone()).await?;
            let mut slot = self.discovery.lock().map_err(lock_error)?;
            if slot
                .as_ref()
                .is_some_and(|current| current.adapter == active.adapter)
            {
                *slot = None;
                Ok(())
            } else {
                Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "BlueRoute discovery state changed unexpectedly while stopping discovery",
                ))
            }
        })
    }
}

fn closing_shown(intent: &ClosingIntent) -> ClosingNetwork {
    ClosingNetwork {
        network: intent.network,
        last_error: intent.last_error.clone(),
    }
}

/// Outcome U of the CCR-R1 design: the commit write reported an error and the record could
/// not be cleared, so it may or may not be durable. Nobody was told. Startup and the tick decide
/// from disk: a commit record is finished, none is rolled back.
fn commit_unconfirmed(error: &CoreError, clear: &CoreError) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::PersistenceError,
        "the leave could not be confirmed and nobody was told; BlueRoute will finish or undo it",
        format!(
            "{}: {}; clearing the closing record: {}: {}",
            error.message(),
            error.diagnostic().unwrap_or("no detail"),
            clear.message(),
            clear.diagnostic().unwrap_or("no detail")
        ),
    )
}

fn closing_refusal() -> CoreError {
    CoreError::new(
        ErrorKind::InvalidState,
        "the previous network is still being closed; run the leave again to finish it first",
    )
}

fn merge_discovered_networks(
    networks: &mut BTreeMap<NetworkId, NetworkSummary>,
    discovered: impl IntoIterator<Item = NetworkId>,
) -> Result<(), CoreError> {
    for network in discovered {
        if let std::collections::btree_map::Entry::Vacant(entry) = networks.entry(network) {
            entry.insert(discovered_network_summary(network)?);
        }
    }
    Ok(())
}

fn active_prefix_conflicts_after_restart(
    network: NetworkId,
    bridge: &NetworkInterfaceHandle,
    address: &InterfaceAddress,
    owned_addresses: &[InterfaceAddress],
    active_prefixes: &[ActiveIpv4Prefix],
) -> Vec<blueroute_core::IpPrefix> {
    let exact_owned_address_exists = owned_addresses.iter().any(|owned| {
        owned.owner == network
            && owned.interface == *bridge
            && owned.interface == address.interface
            && owned.prefix == address.prefix
    });
    // NetworkManager reports both the bridge's address (10.201.x.1/24) and the subnet route it
    // implies (10.201.x.0/24) on the bridge. Both are this network's own segment; treating the
    // route as foreign made every restart with the bridge still up fail (RIG-03).
    active_prefixes
        .iter()
        .filter(|active| {
            !(exact_owned_address_exists
                && active.interface.as_ref() == Some(bridge)
                && same_ipv4_segment(active.prefix, address.prefix))
        })
        .map(|active| active.prefix)
        .collect()
}

/// Whether two IPv4 prefixes have the same length and the same network.
fn same_ipv4_segment(left: blueroute_core::IpPrefix, right: blueroute_core::IpPrefix) -> bool {
    match (left.address, right.address) {
        (std::net::IpAddr::V4(left_address), std::net::IpAddr::V4(right_address))
            if left.prefix_len == right.prefix_len && left.prefix_len <= 32 =>
        {
            let mask = u32::MAX
                .checked_shl(32 - u32::from(left.prefix_len))
                .unwrap_or(0);
            u32::from(left_address) & mask == u32::from(right_address) & mask
        }
        _ => false,
    }
}

fn discovered_network_summary(network: NetworkId) -> Result<NetworkSummary, CoreError> {
    let id = network.to_string();
    Ok(NetworkSummary {
        id: network,
        name: DisplayName::new(format!("BlueRoute {}", &id[..8]))?,
        member_count: 0,
    })
}

/// Project only backend-reported, BlueRoute-owned IPv4 address entries for
/// the active NAP network into read-only local diagnostics. This is not a
/// physical link or authenticated peer observation. Foreign and other-network
/// addresses are never attributed to the hosted network.
fn owned_interface_diagnostics(
    network: NetworkId,
    addresses: &[InterfaceAddress],
) -> Vec<DiagnosticInterface> {
    let mut interfaces: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for address in addresses {
        if address.owner != network {
            continue;
        }
        let prefix = format!("{}/{}", address.prefix.address, address.prefix.prefix_len);
        interfaces
            .entry(address.interface.as_str().to_owned())
            .or_default()
            .push(prefix);
    }
    interfaces
        .into_iter()
        .map(|(name, mut addresses)| {
            addresses.sort();
            addresses.dedup();
            DiagnosticInterface { name, addresses }
        })
        .collect()
}

/// The daemon's startup reconciliation (P6-009, C-02), then the current network read again from
/// the store. Startup may change what is current: it finishes a committed host leave left by a
/// crash or a cut-short cleanup, which makes that network `NotMember`. The status read before
/// reconciliation would otherwise keep naming it, because the maintenance tick clears only a
/// closure it saw pending. A failed reconciliation degrades health; if the store cannot be read
/// again, the earlier value stays. Returns whether reconciliation succeeded.
pub async fn reconcile_startup(
    operations: &dyn NetworkOperations,
    store: &NetworkMembershipStore,
    status: &mut blueroute_protocol::DaemonStatus,
) -> bool {
    let reconciled = match operations.reconcile_on_startup().await {
        Ok(()) => true,
        Err(error) => {
            if status.health == blueroute_core::HealthLevel::Healthy {
                status.health = blueroute_core::HealthLevel::Degraded;
            }
            eprintln!(
                "{}",
                serde_json::json!({
                    "component": "daemon_runtime",
                    "event": "startup_reconciliation",
                    "outcome": "failed",
                    "failure_class": format!("{:?}", error.kind()),
                })
            );
            false
        }
    };
    if let Ok(current) = store.load().and_then(|registry| current_network(&registry)) {
        status.current_network = current;
    }
    reconciled
}

pub fn current_network(registry: &MembershipRegistry) -> Result<Option<NetworkId>, CoreError> {
    let mut members = registry
        .networks()
        .filter(|membership| membership.state == MembershipState::Member)
        .map(|membership| membership.network_id);
    let current = members.next();
    if members.next().is_some() {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "durable state contains more than one active BlueRoute network",
        ));
    }
    Ok(current)
}

/// Host-only operations require a persisted `Host` role.
fn require_host_role(role: Option<MembershipRole>, operation: &str) -> Result<(), CoreError> {
    match role {
        Some(MembershipRole::Host) => Ok(()),
        Some(MembershipRole::Client) => Err(CoreError::new(
            ErrorKind::InvalidState,
            format!(
                "refusing host {operation}: this node joined the network as a client (client restart reconciliation is P6-009)"
            ),
        )),
        None => Err(CoreError::new(
            ErrorKind::InvalidState,
            format!("refusing host {operation}: the persisted membership role is unknown"),
        )),
    }
}

fn ensure_nap_capability(capabilities: &NodeCapabilities) -> Result<(), CoreError> {
    match capabilities.can_host_pan() {
        Some(true) => Ok(()),
        Some(false) => Err(CoreError::new(
            ErrorKind::CapabilityUnavailable,
            "this Linux node does not expose BlueZ NAP capability",
        )),
        None => Err(CoreError::new(
            ErrorKind::CapabilityUnavailable,
            "BlueZ NAP capability is unknown; refusing to create a hosted network",
        )),
    }
}

fn unique_network_id(
    registry: &MembershipRegistry,
    attempted: &BTreeSet<NetworkId>,
    generator: &impl NetworkIdGenerator,
) -> Result<NetworkId, CoreError> {
    for _ in 0..16 {
        let candidate = generator.generate()?;
        if registry.network(&candidate).is_none() && !attempted.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err(CoreError::new(
        ErrorKind::Internal,
        "failed to generate a unique BlueRoute network identity",
    ))
}

pub(crate) fn bridge_name(network: NetworkId) -> Result<NetworkInterfaceHandle, CoreError> {
    let id = network.to_string();
    NetworkInterfaceHandle::new(format!("brb-{}", &id[..8]))
}

fn local_star_address(
    network: NetworkId,
    config: &DaemonConfig,
) -> Result<InterfaceAddress, CoreError> {
    config.validate()?;
    let plan = Ipv4StarAddressPlan::for_network(network, config.ipv4_address_pool)?;
    Ok(InterfaceAddress {
        interface: bridge_name(network)?,
        prefix: plan.host,
        owner: network,
    })
}

/// The adapter a host starts on or moves to (P13-004, `select_hosting_adapter`).
async fn select_powered_adapter(
    bluez: &BluezBackend,
) -> Result<blueroute_linux::AdapterHandle, CoreError> {
    blueroute_linux::select_hosting_adapter(&bluez.adapters().await?)
}

async fn select_powered_discovery_adapter(
    bluez: &BluezBackend,
) -> Result<blueroute_linux::AdapterHandle, CoreError> {
    let adapters = bluez.adapters().await?;
    if let Some(adapter) = adapters.into_iter().find(|adapter| adapter.powered) {
        return Ok(adapter.handle);
    }
    Err(CoreError::new(
        ErrorKind::AdapterDisabled,
        "no powered Bluetooth adapter is available for BlueRoute discovery",
    ))
}

#[allow(clippy::too_many_arguments)]
async fn rollback_setup(
    original: CoreError,
    bluez: &BluezBackend,
    network_backend: &NetworkManagerBackend,
    addressing: &HostAddressing,
    network: NetworkId,
    adapter: &blueroute_linux::AdapterHandle,
    bridge: &NetworkInterfaceHandle,
    address: &InterfaceAddress,
    cleanup_nap: bool,
    cleanup_address: bool,
) -> CoreError {
    let mut failures = Vec::new();
    if cleanup_nap && let Err(error) = bluez.stop_nap(adapter.clone()).await {
        failures.push(format!("stop NAP: {error}"));
    }
    if cleanup_address && let Err(error) = addressing.remove(network_backend, bridge, address).await
    {
        failures.push(format!("remove address: {error}"));
    }
    if let Err(error) = network_backend
        .remove_owned_interface(network, bridge.clone())
        .await
    {
        failures.push(format!("remove bridge: {error}"));
    }
    attach_cleanup_failures(original, failures)
}

async fn rollback_active_host(original: CoreError, active: &ActiveLinuxStarHost) -> CoreError {
    match cleanup_active_host(active).await {
        Ok(()) => original,
        Err(cleanup) => CoreError::with_diagnostic(
            original.kind(),
            original.message(),
            format!(
                "{}; runtime rollback also failed: {cleanup}; cleanup diagnostic={:?}",
                original.diagnostic().unwrap_or("no original diagnostic"),
                cleanup.diagnostic()
            ),
        ),
    }
}

async fn cleanup_active_host(active: &ActiveLinuxStarHost) -> Result<(), CoreError> {
    let mut failures = Vec::new();
    if let Err(error) = active
        .bluez
        .stop_network_advertisement(active.advertisement.clone())
        .await
    {
        failures.push(format!("stop discovery advertisement: {error}"));
    }
    if let Err(error) = active.bluez.stop_nap(active.adapter.clone()).await {
        failures.push(format!("stop NAP: {error}"));
    }
    // BlueZ keeps the clients it accepted connected after the NAP is gone (RIG-02). Disconnect
    // them now, with no NAP to admit new ones and while the bridge still proves they are ours.
    // If one stays connected, keep the address and the bridge: without the bridge's ports a
    // retried leave could no longer prove that client is ours, and it would stay attached.
    // The bridge is re-observed as ours first: the handle is remembered, and a foreign bridge with
    // the same name must never have its clients disconnected (BR-02).
    let ownership = crate::SystemClientLeave::observing(active.network_backend.clone());
    if let Err(error) = crate::disconnect_host_clients(
        &active.bridge,
        Some(&active.bluez),
        Some((&ownership, active.network)),
    )
    .await
    {
        failures.push(format!("disconnect clients: {error}"));
        failures.push("kept the address and bridge for a retry".to_owned());
        return Err(CoreError::with_diagnostic(
            ErrorKind::Internal,
            "failed to fully clean up BlueRoute host runtime state",
            failures.join("; "),
        ));
    }
    if let Err(error) = active
        .addressing
        .remove(&active.network_backend, &active.bridge, &active.address)
        .await
    {
        failures.push(format!("remove address: {error}"));
    }
    if let Err(error) = active
        .network_backend
        .remove_owned_interface(active.network, active.bridge.clone())
        .await
    {
        failures.push(format!("remove bridge: {error}"));
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(CoreError::with_diagnostic(
            ErrorKind::Internal,
            "failed to fully clean up BlueRoute host runtime state",
            failures.join("; "),
        ))
    }
}

fn attach_cleanup_failures(original: CoreError, failures: Vec<String>) -> CoreError {
    if failures.is_empty() {
        return original;
    }
    CoreError::with_diagnostic(
        original.kind(),
        original.message(),
        format!(
            "{}; runtime rollback failures: {}",
            original.diagnostic().unwrap_or("no original diagnostic"),
            failures.join("; ")
        ),
    )
}

fn lock_error<T>(error: std::sync::PoisonError<T>) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::Internal,
        "BlueRoute runtime state lock was poisoned",
        error.to_string(),
    )
}

struct TransitionGuard<'a> {
    flag: &'a AtomicBool,
}

impl<'a> TransitionGuard<'a> {
    fn claim(flag: &'a AtomicBool) -> Result<Self, CoreError> {
        flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| {
                CoreError::new(
                    ErrorKind::InvalidState,
                    "a conflicting BlueRoute network transition is already in progress",
                )
            })?;
        Ok(Self { flag })
    }
}

impl Drop for TransitionGuard<'_> {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod repair_bus_tests;

#[cfg(test)]
pub(crate) mod af56171_restore;
#[cfg(test)]
pub(crate) mod b5d7b41_restore;

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::fs;
    use std::net::IpAddr;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    use blueroute_core::{CapabilitySource, Sourced};

    use super::*;

    #[derive(Default)]
    struct FakeRuntimeState {
        starts: AtomicUsize,
        stops: AtomicUsize,
        active: AtomicBool,
        fail_start: AtomicBool,
        fail_stop: AtomicBool,
        address_conflicts_remaining: AtomicUsize,
    }

    #[derive(Clone, Default)]
    struct FakeRuntime {
        state: Arc<FakeRuntimeState>,
    }

    impl FakeRuntime {
        fn starts(&self) -> usize {
            self.state.starts.load(Ordering::SeqCst)
        }

        fn stops(&self) -> usize {
            self.state.stops.load(Ordering::SeqCst)
        }
    }

    impl StarHostRuntime for FakeRuntime {
        fn start_host(
            &self,
            _network: NetworkId,
            _bridge: NetworkInterfaceHandle,
            _address: InterfaceAddress,
        ) -> NetworkOperationFuture<'_, ()> {
            Box::pin(async move {
                self.state.starts.fetch_add(1, Ordering::SeqCst);
                if self
                    .state
                    .address_conflicts_remaining
                    .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |remaining| {
                        remaining.checked_sub(1)
                    })
                    .is_ok()
                {
                    return Err(CoreError::new(
                        ErrorKind::AddressConflict,
                        "fake active-route conflict",
                    ));
                }
                if self.state.fail_start.load(Ordering::SeqCst) {
                    Err(CoreError::new(ErrorKind::PanFailure, "fake NAP failure"))
                } else {
                    self.state.active.store(true, Ordering::SeqCst);
                    Ok(())
                }
            })
        }

        fn prepare_stop_host(
            &self,
            _network: NetworkId,
            _bridge: NetworkInterfaceHandle,
            _address: InterfaceAddress,
        ) -> NetworkOperationFuture<'_, ()> {
            Box::pin(async move {
                if self.state.active.load(Ordering::SeqCst) {
                    Ok(())
                } else {
                    Err(CoreError::new(
                        ErrorKind::InvalidState,
                        "fake host runtime is not active",
                    ))
                }
            })
        }

        fn stop_host(
            &self,
            _network: NetworkId,
            _bridge: NetworkInterfaceHandle,
            _address: InterfaceAddress,
        ) -> NetworkOperationFuture<'_, ()> {
            Box::pin(async move {
                self.state.stops.fetch_add(1, Ordering::SeqCst);
                if !self.state.active.load(Ordering::SeqCst) {
                    return Err(CoreError::new(
                        ErrorKind::InvalidState,
                        "fake host runtime is not active",
                    ));
                }
                if self.state.fail_stop.load(Ordering::SeqCst) {
                    return Err(CoreError::new(ErrorKind::PanFailure, "fake stop failure"));
                }
                self.state.active.store(false, Ordering::SeqCst);
                Ok(())
            })
        }
    }

    struct SequenceGenerator {
        values: Mutex<VecDeque<NetworkId>>,
    }

    impl SequenceGenerator {
        fn new(values: impl IntoIterator<Item = NetworkId>) -> Self {
            Self {
                values: Mutex::new(values.into_iter().collect()),
            }
        }
    }

    impl NetworkIdGenerator for SequenceGenerator {
        fn generate(&self) -> Result<NetworkId, CoreError> {
            self.values
                .lock()
                .map_err(lock_error)?
                .pop_front()
                .ok_or_else(|| CoreError::new(ErrorKind::Internal, "fake IDs exhausted"))
        }
    }

    fn nap_capabilities(enabled: Option<bool>) -> NodeCapabilities {
        NodeCapabilities {
            nap: enabled.map(|value| Sourced::new(value, CapabilitySource::Measured)),
            ..NodeCapabilities::default()
        }
    }

    /// A store in a private temporary directory. The returned guard removes the directory when
    /// dropped, even if the test panics, so callers keep it alive for the whole test.
    fn temp_store(
        label: &str,
    ) -> (
        tempfile::TempDir,
        std::path::PathBuf,
        NetworkMembershipStore,
    ) {
        let temp = tempfile::Builder::new()
            .prefix(&format!("blueroute-p6-001-{label}-"))
            .tempdir()
            .unwrap();
        let root = temp.path().join("root");
        fs::create_dir_all(&root).unwrap();
        let path = root.join("memberships-v1");
        (temp, root, NetworkMembershipStore::new(path))
    }

    #[test]
    fn repeated_host_start_requires_exact_network_bridge_and_address_ownership() {
        let network = NetworkId::from_bytes([0x31; 16]);
        let other = NetworkId::from_bytes([0x32; 16]);
        let bridge = bridge_name(network).unwrap();
        let address = local_star_address(network, &DaemonConfig::default()).unwrap();
        assert!(same_host_ownership(
            network, &bridge, &address, network, &bridge, &address
        ));
        assert!(!same_host_ownership(
            network, &bridge, &address, other, &bridge, &address
        ));
        let other_bridge = NetworkInterfaceHandle::new("brb-other").unwrap();
        assert!(!same_host_ownership(
            network,
            &bridge,
            &address,
            network,
            &other_bridge,
            &address
        ));
        let mut other_address = address.clone();
        other_address.owner = other;
        assert!(!same_host_ownership(
            network,
            &bridge,
            &address,
            network,
            &bridge,
            &other_address
        ));
        let mut other_address = address.clone();
        other_address.prefix =
            blueroute_core::IpPrefix::new("10.201.99.1".parse().unwrap(), 24).unwrap();
        assert!(!same_host_ownership(
            network,
            &bridge,
            &address,
            network,
            &bridge,
            &other_address
        ));
    }

    #[test]
    fn owned_interface_diagnostics_filter_other_networks_and_stabilize_order() {
        let owner = NetworkId::from_bytes([1; 16]);
        let foreign = NetworkId::from_bytes([2; 16]);
        let entries = vec![
            InterfaceAddress {
                interface: NetworkInterfaceHandle::new("brb-host").unwrap(),
                prefix: blueroute_core::IpPrefix::new("10.72.0.1".parse().unwrap(), 24).unwrap(),
                owner,
            },
            InterfaceAddress {
                interface: NetworkInterfaceHandle::new("eth0").unwrap(),
                prefix: blueroute_core::IpPrefix::new("192.168.0.10".parse().unwrap(), 24).unwrap(),
                owner: foreign,
            },
            InterfaceAddress {
                interface: NetworkInterfaceHandle::new("brb-host").unwrap(),
                prefix: blueroute_core::IpPrefix::new("10.72.0.1".parse().unwrap(), 24).unwrap(),
                owner,
            },
        ];
        assert_eq!(
            owned_interface_diagnostics(owner, &entries),
            vec![DiagnosticInterface {
                name: "brb-host".into(),
                addresses: vec!["10.72.0.1/24".into()],
            }]
        );
        assert!(
            owned_interface_diagnostics(foreign, &entries)
                .iter()
                .all(|item| item.name != "brb-host")
        );
        assert!(owned_interface_diagnostics(NetworkId::from_bytes([3; 16]), &entries).is_empty());
    }

    #[test]
    fn idle_host_cannot_bind_control_listener_through_runtime_or_operations() {
        futures_lite::future::block_on(async {
            let empty_runtime = LinuxStarHostRuntime::default();
            assert!(
                empty_runtime
                    .bind_guarded_control_listener(DaemonConfig::default())
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(
                empty_runtime
                    .bind_owned_control_listener(DaemonConfig::default())
                    .await
                    .unwrap()
                    .is_none()
            );

            assert!(
                empty_runtime
                    .observed_owned_control_endpoint(DaemonConfig::default())
                    .await
                    .unwrap()
                    .is_none()
            );

            let (_temp, _, store) = temp_store("idle-control-listener");
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                FakeRuntime::default(),
                SequenceGenerator::new([]),
            );
            assert!(
                operations
                    .bind_guarded_control_listener()
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(
                operations
                    .bind_owned_control_listener()
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(
                operations
                    .observed_owned_control_endpoint()
                    .await
                    .unwrap()
                    .is_none()
            );
        });
    }

    #[test]
    fn diagnostic_interfaces_rejects_host_transition_then_recovers_when_idle() {
        futures_lite::future::block_on(async {
            let runtime = LinuxStarHostRuntime::default();
            let transition = TransitionGuard::claim(&runtime.transition).unwrap();
            let error = runtime.diagnostic_interfaces().await.unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidState);
            drop(transition);
            assert!(runtime.diagnostic_interfaces().await.unwrap().is_none());
        });
    }

    #[test]
    fn control_listener_binding_rejects_host_transition_and_recovers_when_idle() {
        futures_lite::future::block_on(async {
            let runtime = LinuxStarHostRuntime::default();
            // A startup or teardown already owns the transition; binding
            // must fail before it can query a stale host address.
            let transition = TransitionGuard::claim(&runtime.transition).unwrap();
            let guarded_error = runtime
                .bind_guarded_control_listener(DaemonConfig::default())
                .await
                .err()
                .unwrap();
            assert_eq!(guarded_error.kind(), ErrorKind::InvalidState);
            let failure = runtime
                .bind_owned_control_listener(DaemonConfig::default())
                .await
                .unwrap_err();
            assert_eq!(failure.kind(), ErrorKind::InvalidState);
            let observed = runtime
                .observed_owned_control_endpoint(DaemonConfig::default())
                .await
                .unwrap_err();
            assert_eq!(observed.kind(), ErrorKind::InvalidState);
            drop(transition);
            assert!(
                runtime
                    .bind_owned_control_listener(DaemonConfig::default())
                    .await
                    .unwrap()
                    .is_none()
            );
            assert!(
                runtime
                    .observed_owned_control_endpoint(DaemonConfig::default())
                    .await
                    .unwrap()
                    .is_none()
            );
        });
    }

    #[test]
    fn discovered_network_merge_preserves_remembered_metadata() {
        let remembered = NetworkId::from_bytes([0x11; 16]);
        let discovered = NetworkId::from_bytes([0x22; 16]);
        let mut networks = BTreeMap::from([(
            remembered,
            NetworkSummary {
                id: remembered,
                name: DisplayName::new("Remembered name").unwrap(),
                member_count: 1,
            },
        )]);

        merge_discovered_networks(&mut networks, [remembered, discovered, discovered]).unwrap();

        assert_eq!(networks.len(), 2);
        assert_eq!(networks[&remembered].name.as_str(), "Remembered name");
        assert_eq!(networks[&discovered].name.as_str(), "BlueRoute 22222222");
        assert_eq!(networks[&discovered].member_count, 0);
    }

    #[test]
    fn restart_collision_check_ignores_only_the_owned_bridge_segment() {
        let network = NetworkId::from_bytes([0x61; 16]);
        let bridge = NetworkInterfaceHandle::new("brb-61616161").unwrap();
        let foreign = NetworkInterfaceHandle::new("eth0").unwrap();
        let prefix = |text: &str, length| {
            blueroute_core::IpPrefix::new(text.parse().unwrap(), length).unwrap()
        };
        let address = InterfaceAddress {
            interface: bridge.clone(),
            prefix: prefix("10.201.44.1", 24),
            owner: network,
        };
        let owned = vec![address.clone()];
        let on = |interface: &NetworkInterfaceHandle, text: &str, length| ActiveIpv4Prefix {
            interface: Some(interface.clone()),
            prefix: prefix(text, length),
        };
        // What NetworkManager reports for a running host (RIG-03): the bridge's address and its
        // subnet route, plus a foreign interface on the same segment and other routes.
        let active = vec![
            on(&bridge, "10.201.44.1", 24),
            on(&bridge, "10.201.44.0", 24),
            on(&bridge, "10.201.45.0", 24),
            on(&bridge, "10.201.44.0", 23),
            on(&foreign, "10.201.44.0", 24),
        ];

        assert_eq!(
            active_prefix_conflicts_after_restart(network, &bridge, &address, &owned, &active),
            vec![
                prefix("10.201.45.0", 24),
                prefix("10.201.44.0", 23),
                prefix("10.201.44.0", 24)
            ]
        );
        // Without the exact owned address nothing on the bridge is exempt.
        assert_eq!(
            active_prefix_conflicts_after_restart(network, &bridge, &address, &[], &active).len(),
            5
        );
        // The segment it would start still conflicts only with the foreign interface.
        let conflicts =
            active_prefix_conflicts_after_restart(network, &bridge, &address, &owned, &active);
        assert!(ensure_ipv4_segment_available(address.prefix, conflicts[2..].to_vec()).is_err());
        assert!(ensure_ipv4_segment_available(address.prefix, conflicts[..1].to_vec()).is_ok());
    }

    #[test]
    fn a_routes_mode_host_whose_worker_cannot_start_fails_before_it_touches_anything() {
        let workers = Arc::new(crate::topology_route_owner::test_support::FakeWorkers::default());
        *workers.fail_ensure.lock().unwrap() = true;
        let runtime = LinuxStarHostRuntime::default().with_addressing(HostAddressing::isolated(
            blueroute_core::NodeId::from_bytes([0x61; 16]),
            Arc::new(|| None),
            workers.clone(),
        ));
        let network = NetworkId::from_bytes([0x62; 16]);
        let bridge = bridge_name(network).unwrap();
        let address = InterfaceAddress {
            owner: network,
            interface: bridge.clone(),
            prefix: blueroute_core::IpPrefix::new("10.201.9.1".parse().unwrap(), 24).unwrap(),
        };
        let error = futures_lite::future::block_on(runtime.start_host(network, bridge, address))
            .unwrap_err();
        // The worker's own refusal, not a BlueZ or NetworkManager error: nothing was reached.
        assert_eq!(error.message(), "no worker");
        assert_eq!(workers.calls().len(), 1);
    }

    #[test]
    fn a_waiting_host_operation_runs_once_the_other_finishes() {
        let runtime = LinuxStarHostRuntime {
            transition_wait: Duration::from_secs(5),
            ..LinuxStarHostRuntime::default()
        };
        std::thread::scope(|scope| {
            let held = TransitionGuard::claim(&runtime.transition).unwrap();
            scope.spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                drop(held);
            });
            // Not an error while the other operation finishes (RIG-01).
            futures_lite::future::block_on(runtime.diagnostic_interfaces()).unwrap();
        });
        let impatient = LinuxStarHostRuntime {
            transition_wait: Duration::from_millis(50),
            ..LinuxStarHostRuntime::default()
        };
        let _held = TransitionGuard::claim(&impatient.transition).unwrap();
        let error = futures_lite::future::block_on(impatient.diagnostic_interfaces()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
    }

    #[test]
    fn create_network_commits_membership_only_after_runtime_setup() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("commit");
            let network = NetworkId::from_bytes([7; 16]);
            let runtime = FakeRuntime::default();
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([network]),
            );

            let created = operations
                .create_network(DisplayName::new("Workshop").unwrap())
                .await
                .unwrap();
            assert_eq!(created, network);
            assert_eq!(runtime.starts(), 1);
            let networks = operations.list_networks().await.unwrap();
            assert_eq!(networks.len(), 1);
            assert_eq!(networks[0].id, network);
            assert_eq!(networks[0].name.as_str(), "Workshop");
            assert_eq!(networks[0].member_count, 1);
        });
    }

    #[test]
    fn leave_stops_owned_host_clears_membership_and_retains_peer_trust() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("leave");
            let network = NetworkId::from_bytes([0x31; 16]);
            let peer = blueroute_core::NodeId::from_bytes([0x32; 16]);
            let runtime = FakeRuntime::default();
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([network]),
            );
            operations
                .create_network(DisplayName::new("Leave me").unwrap())
                .await
                .unwrap();
            let mut registry = operations.store.load().unwrap();
            let membership = registry.network_mut(&network).unwrap();
            membership.trust_peer(peer);
            membership.set_peer_member(peer, true);
            operations.store.save(&registry).unwrap();

            operations.leave_network().await.unwrap();
            operations.leave_network().await.unwrap();

            let restored = operations.store.load().unwrap();
            let membership = restored.network(&network).unwrap();
            assert_eq!(membership.state, MembershipState::NotMember);
            assert!(membership.is_peer_trusted(&peer));
            assert!(!membership.is_peer_member(&peer));
            assert_eq!(current_network(&restored).unwrap(), None);
            assert_eq!(runtime.state.stops.load(Ordering::SeqCst), 1);
            assert!(!runtime.state.active.load(Ordering::SeqCst));
        });
    }

    #[test]
    fn leave_refuses_to_clear_membership_when_runtime_is_not_owned() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("leave-not-owned");
            let network = NetworkId::from_bytes([0x41; 16]);
            let runtime = FakeRuntime::default();
            let mut registry = MembershipRegistry::default();
            let mut membership =
                NetworkMembership::new(network, DisplayName::new("Retained").unwrap());
            membership.state = MembershipState::Joining
                .transition(MembershipState::Member)
                .unwrap();
            membership.role = Some(MembershipRole::Host);
            registry.remember_network(membership);
            store.save(&registry).unwrap();
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime,
                SequenceGenerator::new([]),
            );

            let error = operations.leave_network().await.unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidState);
            assert_eq!(
                current_network(&operations.store.load().unwrap()).unwrap(),
                Some(network)
            );
        });
    }

    #[test]
    fn startup_reconciliation_restores_host_from_durable_membership() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("startup-reconcile");
            let network = NetworkId::from_bytes([0x71; 16]);
            let mut registry = MembershipRegistry::default();
            let mut membership =
                NetworkMembership::new(network, DisplayName::new("Restore me").unwrap());
            membership.state = MembershipState::Joining
                .transition(MembershipState::Member)
                .unwrap();
            membership.role = Some(MembershipRole::Host);
            registry.remember_network(membership);
            store.save(&registry).unwrap();
            let runtime = FakeRuntime::default();
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([]),
            );

            operations.reconcile_on_startup().await.unwrap();

            assert_eq!(runtime.starts(), 1);
            assert!(runtime.state.active.load(Ordering::SeqCst));
            assert_eq!(
                current_network(&operations.store.load().unwrap()).unwrap(),
                Some(network)
            );
        });
    }

    #[test]
    fn startup_reconciliation_keeps_membership_when_runtime_restore_fails() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("startup-reconcile-failure");
            let network = NetworkId::from_bytes([0x72; 16]);
            let mut registry = MembershipRegistry::default();
            let mut membership =
                NetworkMembership::new(network, DisplayName::new("Retry restore").unwrap());
            membership.state = MembershipState::Joining
                .transition(MembershipState::Member)
                .unwrap();
            membership.role = Some(MembershipRole::Host);
            registry.remember_network(membership);
            store.save(&registry).unwrap();
            let runtime = FakeRuntime::default();
            runtime.state.fail_start.store(true, Ordering::SeqCst);
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([]),
            );

            assert_eq!(
                operations.reconcile_on_startup().await.unwrap_err().kind(),
                ErrorKind::PanFailure
            );
            assert_eq!(runtime.starts(), 1);
            assert_eq!(
                current_network(&operations.store.load().unwrap()).unwrap(),
                Some(network)
            );
        });
    }

    #[test]
    fn failed_host_cleanup_keeps_membership_for_retry() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("leave-cleanup-failure");
            let network = NetworkId::from_bytes([0x51; 16]);
            let runtime = FakeRuntime::default();
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([network]),
            );
            operations
                .create_network(DisplayName::new("Retry leave").unwrap())
                .await
                .unwrap();
            runtime.state.fail_stop.store(true, Ordering::SeqCst);

            // The leave committed before the teardown failed (C-02): it is reported as pending,
            // never undone, and hosting is not started again.
            assert_eq!(
                operations.leave_network().await.unwrap_err().kind(),
                ErrorKind::LeaveCleanupPending
            );
            assert_eq!(
                current_network(&operations.store.load().unwrap()).unwrap(),
                Some(network)
            );
            assert!(operations.closing_status().is_some());
            assert_eq!(runtime.starts(), 1);
            // Repeating the leave finishes it once the fault is gone.
            runtime.state.fail_stop.store(false, Ordering::SeqCst);
            operations.leave_network().await.unwrap();
            assert!(operations.closing_status().is_none());
            assert_eq!(
                current_network(&operations.store.load().unwrap()).unwrap(),
                None
            );
            assert_eq!(runtime.starts(), 1);
        });
    }

    #[test]
    fn unavailable_nap_fails_before_runtime_mutation() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("no-nap");
            let runtime = FakeRuntime::default();
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(false)),
                runtime.clone(),
                SequenceGenerator::new([NetworkId::from_bytes([8; 16])]),
            );

            let error = operations
                .create_network(DisplayName::new("Unsupported").unwrap())
                .await
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::CapabilityUnavailable);
            assert_eq!(runtime.starts(), 0);
        });
    }

    #[test]
    fn runtime_failure_does_not_persist_membership() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("runtime-fail");
            let runtime = FakeRuntime::default();
            runtime.state.fail_start.store(true, Ordering::SeqCst);
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([NetworkId::from_bytes([9; 16])]),
            );

            let error = operations
                .create_network(DisplayName::new("Failure").unwrap())
                .await
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::PanFailure);
            assert_eq!(runtime.starts(), 1);
            assert!(operations.list_networks().await.unwrap().is_empty());
        });
    }

    #[test]
    fn second_create_is_rejected_without_a_second_runtime_start() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("duplicate");
            let runtime = FakeRuntime::default();
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([
                    NetworkId::from_bytes([10; 16]),
                    NetworkId::from_bytes([11; 16]),
                ]),
            );

            operations
                .create_network(DisplayName::new("First").unwrap())
                .await
                .unwrap();
            let error = operations
                .create_network(DisplayName::new("Second").unwrap())
                .await
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidState);
            assert_eq!(runtime.starts(), 1);
        });
    }

    #[test]
    fn address_conflict_retries_with_a_fresh_network_identity_before_commit() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("address-retry");
            let runtime = FakeRuntime::default();
            runtime
                .state
                .address_conflicts_remaining
                .store(1, Ordering::SeqCst);
            let first = NetworkId::from_bytes([0x21; 16]);
            let second = NetworkId::from_bytes([0x22; 16]);
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime.clone(),
                SequenceGenerator::new([first, second]),
            );

            let created = operations
                .create_network(DisplayName::new("Retry").unwrap())
                .await
                .unwrap();
            assert_eq!(created, second);
            assert_eq!(runtime.starts(), 2);
            let registry = operations.store.load().unwrap();
            assert!(registry.network(&first).is_none());
            assert_eq!(
                registry.network(&second).unwrap().state,
                MembershipState::Member
            );
        });
    }

    #[test]
    fn network_identity_drives_stable_bridge_and_subnet() {
        let network =
            NetworkId::from_bytes([0x12, 0x34, 0x56, 0x78, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let bridge = bridge_name(network).unwrap();
        assert_eq!(bridge.as_str(), "brb-12345678");
        assert!(bridge.as_str().len() <= 15);

        let address = local_star_address(network, &DaemonConfig::default()).unwrap();
        assert_eq!(address.interface, bridge);
        assert_eq!(address.owner, network);
        assert_eq!(address.prefix.prefix_len, 24);
        let IpAddr::V4(ipv4) = address.prefix.address else {
            panic!("P6-001 must allocate IPv4");
        };
        assert_eq!(ipv4.octets()[0..2], [10, 201]);
        assert_eq!(ipv4.octets()[3], 1);
    }
    #[test]
    fn guarded_control_bind_requires_stable_durable_host_membership() {
        use std::net::{SocketAddr, TcpListener, TcpStream};

        #[derive(Clone)]
        struct BindingRuntime {
            host: NetworkId,
            membership_path: std::path::PathBuf,
            replace_membership: Option<NetworkId>,
            binds: Arc<AtomicUsize>,
            bound_address: Arc<Mutex<Option<SocketAddrV4>>>,
        }

        impl StarHostRuntime for BindingRuntime {
            fn bind_guarded_control_listener(
                &self,
                _config: DaemonConfig,
            ) -> NetworkOperationFuture<'_, Option<crate::ObservedControlListener>> {
                Box::pin(async move {
                    self.binds.fetch_add(1, Ordering::SeqCst);
                    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
                    let SocketAddr::V4(endpoint) = socket.local_addr().unwrap() else {
                        panic!("test must bind IPv4");
                    };
                    *self.bound_address.lock().unwrap() = Some(endpoint);
                    if let Some(replacement) = self.replace_membership {
                        let mut registry = MembershipRegistry::default();
                        let mut member = NetworkMembership::new(
                            replacement,
                            DisplayName::new("Replaced host").unwrap(),
                        );
                        member.state = MembershipState::Member;
                        member.role = Some(MembershipRole::Host);
                        registry.remember_network(member);
                        NetworkMembershipStore::new(&self.membership_path)
                            .save(&registry)
                            .unwrap();
                    }
                    Ok(Some(crate::ObservedControlListener::new(
                        self.host, endpoint, socket,
                    )?))
                })
            }

            fn start_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }

            fn stop_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }
        }

        futures_lite::future::block_on(async {
            let network = NetworkId::from_bytes([0x91; 16]);
            let other = NetworkId::from_bytes([0x92; 16]);
            for scenario in 0..4 {
                let (_temp, root, store) = temp_store("guarded-durable-membership");
                if scenario != 0 {
                    let mut registry = MembershipRegistry::default();
                    let mut member =
                        NetworkMembership::new(network, DisplayName::new("Host").unwrap());
                    member.state = MembershipState::Member;
                    member.role = Some(MembershipRole::Host);
                    registry.remember_network(member);
                    store.save(&registry).unwrap();
                }
                let binds = Arc::new(AtomicUsize::new(0));
                let bound_address = Arc::new(Mutex::new(None));
                let runtime = BindingRuntime {
                    host: if scenario == 2 { other } else { network },
                    membership_path: root.join("memberships-v1"),
                    replace_membership: if scenario == 3 { Some(other) } else { None },
                    binds: Arc::clone(&binds),
                    bound_address: Arc::clone(&bound_address),
                };
                let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                    store,
                    DaemonConfig::default(),
                    nap_capabilities(Some(true)),
                    runtime,
                    SequenceGenerator::new([]),
                );
                let result = operations.bind_guarded_control_listener().await;
                if scenario == 0 {
                    assert!(result.unwrap().is_none(), "no member cannot bind");
                    assert_eq!(binds.load(Ordering::SeqCst), 0);
                } else if scenario == 1 {
                    let listener = result.unwrap().expect("stable member may bind");
                    assert_eq!(listener.network(), network);
                    let endpoint = bound_address.lock().unwrap().unwrap();
                    assert!(TcpStream::connect(endpoint).is_ok());
                    drop(listener);
                    assert!(TcpStream::connect(endpoint).is_err());
                } else {
                    assert_eq!(result.err().unwrap().kind(), ErrorKind::InvalidState);
                    let endpoint = bound_address.lock().unwrap().unwrap();
                    assert!(
                        TcpStream::connect(endpoint).is_err(),
                        "mismatched or changed membership must close listener"
                    );
                }
            }
        });
    }

    #[test]
    fn observed_control_endpoint_rechecks_durable_membership_and_network_identity() {
        #[derive(Clone)]
        struct EndpointRuntime {
            endpoint: SocketAddrV4,
            membership_path: std::path::PathBuf,
            replace_membership: Option<NetworkId>,
            observations: Arc<AtomicUsize>,
        }

        impl StarHostRuntime for EndpointRuntime {
            fn observed_owned_control_endpoint(
                &self,
                _config: DaemonConfig,
            ) -> NetworkOperationFuture<'_, Option<SocketAddrV4>> {
                Box::pin(async move {
                    self.observations.fetch_add(1, Ordering::SeqCst);
                    if let Some(replacement) = self.replace_membership {
                        let mut registry = MembershipRegistry::default();
                        let mut member = NetworkMembership::new(
                            replacement,
                            DisplayName::new("Changed host").unwrap(),
                        );
                        member.state = MembershipState::Member;
                        member.role = Some(MembershipRole::Host);
                        registry.remember_network(member);
                        NetworkMembershipStore::new(&self.membership_path)
                            .save(&registry)
                            .unwrap();
                    }
                    Ok(Some(self.endpoint))
                })
            }

            fn start_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }

            fn stop_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }
        }

        futures_lite::future::block_on(async {
            let network = NetworkId::from_bytes([0x91; 16]);
            let other = NetworkId::from_bytes([0x92; 16]);
            let config = DaemonConfig::default();
            let planned =
                Ipv4StarAddressPlan::for_network(network, config.ipv4_address_pool).unwrap();
            let std::net::IpAddr::V4(ip) = planned.host.address else {
                panic!("NAP host plan must be IPv4");
            };
            let expected = SocketAddrV4::new(ip, crate::CONTROL_TCP_PORT);
            for scenario in 0..4 {
                let (_temp, root, store) = temp_store("observed-durable-endpoint");
                if scenario != 0 {
                    let mut registry = MembershipRegistry::default();
                    let mut member =
                        NetworkMembership::new(network, DisplayName::new("Host").unwrap());
                    member.state = MembershipState::Member;
                    member.role = Some(MembershipRole::Host);
                    registry.remember_network(member);
                    store.save(&registry).unwrap();
                }
                let observations = Arc::new(AtomicUsize::new(0));
                let runtime = EndpointRuntime {
                    endpoint: if scenario == 2 {
                        SocketAddrV4::new(*expected.ip(), expected.port() + 1)
                    } else {
                        expected
                    },
                    membership_path: root.join("memberships-v1"),
                    replace_membership: if scenario == 3 { Some(other) } else { None },
                    observations: Arc::clone(&observations),
                };
                let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                    store,
                    config.clone(),
                    nap_capabilities(Some(true)),
                    runtime,
                    SequenceGenerator::new([]),
                );
                let result = operations.observed_owned_control_endpoint().await;
                match scenario {
                    0 => {
                        assert!(result.unwrap().is_none());
                        assert_eq!(observations.load(Ordering::SeqCst), 0);
                    }
                    1 => {
                        assert_eq!(result.unwrap(), Some(expected));
                        assert_eq!(observations.load(Ordering::SeqCst), 1);
                    }
                    _ => {
                        assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidState);
                        assert_eq!(observations.load(Ordering::SeqCst), 1);
                    }
                }
            }
        });
    }

    #[test]
    fn raw_control_bind_cannot_bypass_durable_membership() {
        use std::net::{SocketAddr, TcpListener, TcpStream};

        #[derive(Clone)]
        struct RawRuntime {
            membership_path: std::path::PathBuf,
            replace_membership: Option<NetworkId>,
            binds: Arc<AtomicUsize>,
            bound_address: Arc<Mutex<Option<SocketAddrV4>>>,
        }

        impl StarHostRuntime for RawRuntime {
            fn bind_owned_control_listener(
                &self,
                _config: DaemonConfig,
            ) -> NetworkOperationFuture<'_, Option<TcpListener>> {
                Box::pin(async move {
                    self.binds.fetch_add(1, Ordering::SeqCst);
                    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
                    let SocketAddr::V4(endpoint) = socket.local_addr().unwrap() else {
                        panic!("test must bind IPv4");
                    };
                    *self.bound_address.lock().unwrap() = Some(endpoint);
                    if let Some(replacement) = self.replace_membership {
                        let mut registry = MembershipRegistry::default();
                        let mut member = NetworkMembership::new(
                            replacement,
                            DisplayName::new("Replaced host").unwrap(),
                        );
                        member.state = MembershipState::Member;
                        member.role = Some(MembershipRole::Host);
                        registry.remember_network(member);
                        NetworkMembershipStore::new(&self.membership_path)
                            .save(&registry)
                            .unwrap();
                    }
                    Ok(Some(socket))
                })
            }

            fn start_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }

            fn stop_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }
        }

        futures_lite::future::block_on(async {
            let network = NetworkId::from_bytes([0x91; 16]);
            let other = NetworkId::from_bytes([0x92; 16]);
            for scenario in 0..3 {
                let (_temp, root, store) = temp_store("raw-control-durable-membership");
                if scenario != 0 {
                    let mut registry = MembershipRegistry::default();
                    let mut member =
                        NetworkMembership::new(network, DisplayName::new("Host").unwrap());
                    member.state = MembershipState::Member;
                    member.role = Some(MembershipRole::Host);
                    registry.remember_network(member);
                    store.save(&registry).unwrap();
                }
                let binds = Arc::new(AtomicUsize::new(0));
                let bound_address = Arc::new(Mutex::new(None));
                let runtime = RawRuntime {
                    membership_path: root.join("memberships-v1"),
                    replace_membership: if scenario == 2 { Some(other) } else { None },
                    binds: Arc::clone(&binds),
                    bound_address: Arc::clone(&bound_address),
                };
                let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                    store,
                    DaemonConfig::default(),
                    nap_capabilities(Some(true)),
                    runtime,
                    SequenceGenerator::new([]),
                );
                let result = operations.bind_owned_control_listener().await;
                if scenario == 0 {
                    assert!(result.unwrap().is_none());
                    assert_eq!(binds.load(Ordering::SeqCst), 0);
                } else {
                    assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidState);
                    assert_eq!(binds.load(Ordering::SeqCst), 1);
                    let endpoint = bound_address.lock().unwrap().unwrap();
                    assert!(
                        TcpStream::connect(endpoint).is_err(),
                        "raw listener must close after endpoint or membership mismatch"
                    );
                }
            }
        });
    }

    /// A runtime for member hub tests: records what it started, and whether the wide
    /// `stop_host` was ever asked (it must not be, on a member).
    #[derive(Clone, Default)]
    struct MemberRuntime {
        hosted: Arc<Mutex<Option<InterfaceAddress>>>,
        wide_stops: Arc<AtomicUsize>,
        member_stops: Arc<AtomicUsize>,
    }

    impl StarHostRuntime for MemberRuntime {
        fn start_host(
            &self,
            _network: NetworkId,
            _bridge: NetworkInterfaceHandle,
            address: InterfaceAddress,
        ) -> NetworkOperationFuture<'_, ()> {
            Box::pin(async move {
                *self.hosted.lock().unwrap() = Some(address);
                Ok(())
            })
        }

        fn stop_host(
            &self,
            _network: NetworkId,
            _bridge: NetworkInterfaceHandle,
            _address: InterfaceAddress,
        ) -> NetworkOperationFuture<'_, ()> {
            Box::pin(async move {
                self.wide_stops.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
        }

        fn stop_member_host(
            &self,
            _network: NetworkId,
            _bridge: NetworkInterfaceHandle,
            address: InterfaceAddress,
        ) -> NetworkOperationFuture<'_, ()> {
            Box::pin(async move {
                self.member_stops.fetch_add(1, Ordering::SeqCst);
                let mut hosted = self.hosted.lock().unwrap();
                if hosted.as_ref() == Some(&address) {
                    *hosted = None;
                }
                Ok(())
            })
        }

        fn hosted_address(&self, network: NetworkId) -> Option<InterfaceAddress> {
            self.hosted
                .lock()
                .unwrap()
                .clone()
                .filter(|address| address.owner == network)
        }
    }

    /// P9-004 T6e2c3b: a client member of the current network starts hosting at a member hub's
    /// address on the network's own bridge, and stops through the member stop, never the wide
    /// `stop_host`. The first host, a non-member, the bootstrap address and an address the plan
    /// does not allow are refused; stopping with nothing hosted does nothing.
    #[test]
    fn a_client_member_hosts_and_stops_as_a_member_hub_only() {
        futures_lite::future::block_on(async {
            let network = NetworkId::from_bytes([0x5a; 16]);
            let config = DaemonConfig::default();
            let plan = Ipv4StarAddressPlan::for_network(network, config.ipv4_address_pool).unwrap();
            let member_host =
                blueroute_core::IpPrefix::new(IpAddr::V4([10, 201, 91, 1].into()), 24).unwrap();
            let build = |label: &str, role: Option<MembershipRole>| {
                let (temp, _, store) = temp_store(label);
                if let Some(role) = role {
                    store
                        .save(&registry_with_role(network, Some(role)))
                        .unwrap();
                }
                let runtime = MemberRuntime::default();
                let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                    store,
                    config.clone(),
                    nap_capabilities(Some(true)),
                    runtime.clone(),
                    SequenceGenerator::new([]),
                );
                (temp, runtime, operations)
            };

            let (_temp, runtime, client) = build("member-hub", Some(MembershipRole::Client));
            assert_eq!(client.member_hub_address(network), None);
            client.stop_member_hub(network).await.unwrap();
            assert_eq!(runtime.member_stops.load(Ordering::SeqCst), 0);
            for refused in [
                plan.host,
                blueroute_core::IpPrefix::new(IpAddr::V4([10, 201, 91, 7].into()), 24).unwrap(),
            ] {
                assert!(client.start_member_hub(network, refused).await.is_err());
            }
            assert!(runtime.hosted.lock().unwrap().is_none());
            client.start_member_hub(network, member_host).await.unwrap();
            let hosted = runtime.hosted.lock().unwrap().clone().unwrap();
            assert_eq!(hosted.interface, bridge_name(network).unwrap());
            assert_eq!(hosted.prefix, member_host);
            assert_eq!(client.member_hub_address(network), Some(member_host));
            client.stop_member_hub(network).await.unwrap();
            assert_eq!(client.member_hub_address(network), None);
            assert_eq!(runtime.member_stops.load(Ordering::SeqCst), 1);
            assert_eq!(runtime.wide_stops.load(Ordering::SeqCst), 0);

            // The first host's bootstrap address is never reported as a member hub's.
            *runtime.hosted.lock().unwrap() = Some(local_star_address(network, &config).unwrap());
            assert_eq!(client.member_hub_address(network), None);

            for (label, role) in [("hub-host", Some(MembershipRole::Host)), ("hub-none", None)] {
                let (_temp, runtime, operations) = build(label, role);
                assert!(
                    operations
                        .start_member_hub(network, member_host)
                        .await
                        .is_err()
                );
                assert!(operations.stop_member_hub(network).await.is_err());
                assert!(runtime.hosted.lock().unwrap().is_none());
            }
        });
    }

    fn registry_with_role(network: NetworkId, role: Option<MembershipRole>) -> MembershipRegistry {
        let mut membership =
            NetworkMembership::new(network, DisplayName::new("Role test").unwrap());
        membership.state = MembershipState::Member;
        membership.role = role;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        registry
    }

    #[test]
    fn service_restarts_are_decided_from_observed_owners_not_remembered_success() {
        let same =
            host_repairs_after_restart(Some(":1.5"), Some(":1.5"), Some(":1.9"), Some(":1.9"));
        assert_eq!(same.unwrap(), HostRepair::default());
        let bluez =
            host_repairs_after_restart(Some(":1.5"), Some(":1.40"), Some(":1.9"), Some(":1.9"));
        assert_eq!(
            bluez.unwrap(),
            HostRepair {
                bluetooth: true,
                network: false
            }
        );
        let nm =
            host_repairs_after_restart(Some(":1.5"), Some(":1.5"), Some(":1.9"), Some(":1.41"));
        assert_eq!(
            nm.unwrap(),
            HostRepair {
                bluetooth: false,
                network: true
            }
        );
        // An owner unknown at start is repaired rather than trusted.
        let unknown = host_repairs_after_restart(None, Some(":1.5"), None, Some(":1.9"));
        assert_eq!(
            unknown.unwrap(),
            HostRepair {
                bluetooth: true,
                network: true
            }
        );
        // A service that is gone is an error, never a quiet "nothing to do".
        assert_eq!(
            host_repairs_after_restart(Some(":1.5"), None, Some(":1.9"), Some(":1.9"))
                .unwrap_err()
                .kind(),
            ErrorKind::BluezUnavailable
        );
        assert_eq!(
            host_repairs_after_restart(Some(":1.5"), Some(":1.5"), Some(":1.9"), None)
                .unwrap_err()
                .kind(),
            ErrorKind::NetworkBackendUnavailable
        );
    }

    /// P13-008: a hosting runtime reports its bridge; otherwise only a joined client asks the
    /// runtime for its own PANU interface, and a node in no network reports none.
    #[test]
    fn diagnostic_interfaces_cover_a_joined_client_and_nothing_else() {
        #[derive(Default)]
        struct ClientInterfaces {
            hosting: bool,
            asked: Mutex<Vec<NetworkId>>,
        }

        fn interface(name: &str) -> Vec<DiagnosticInterface> {
            vec![DiagnosticInterface {
                name: name.into(),
                addresses: vec!["10.201.7.2/24".into()],
            }]
        }

        impl StarHostRuntime for ClientInterfaces {
            fn diagnostic_interfaces(
                &self,
            ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
                Box::pin(async move { Ok(self.hosting.then(|| interface("brb-host"))) })
            }

            fn diagnostic_client_interfaces(
                &self,
                network: NetworkId,
            ) -> NetworkOperationFuture<'_, Option<Vec<DiagnosticInterface>>> {
                Box::pin(async move {
                    self.asked.lock().unwrap().push(network);
                    Ok(Some(interface("bnep0")))
                })
            }

            fn start_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }

            fn stop_host(
                &self,
                _network: NetworkId,
                _bridge: NetworkInterfaceHandle,
                _address: InterfaceAddress,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async { Ok(()) })
            }
        }

        let observe = |label: &str, role: Option<Option<MembershipRole>>, hosting: bool| {
            let (_temp, _, store) = temp_store(&format!("interfaces-{label}"));
            let network = NetworkId::from_bytes([0x77; 16]);
            if let Some(role) = role {
                store.save(&registry_with_role(network, role)).unwrap();
            }
            let runtime = ClientInterfaces {
                hosting,
                ..ClientInterfaces::default()
            };
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                runtime,
                SequenceGenerator::new([]),
            );
            let interfaces =
                futures_lite::future::block_on(operations.diagnostic_interfaces()).unwrap();
            let asked = operations.runtime.asked.lock().unwrap().clone();
            (interfaces, asked, network)
        };

        let (hosted, asked, _) = observe("host", Some(Some(MembershipRole::Host)), true);
        assert_eq!(hosted, Some(interface("brb-host")));
        assert!(asked.is_empty(), "a host never asks for client interfaces");

        let (joined, asked, network) = observe("client", Some(Some(MembershipRole::Client)), false);
        assert_eq!(joined, Some(interface("bnep0")));
        assert_eq!(asked, [network]);

        for (label, role) in [
            ("none", None),
            ("unknown-role", Some(None)),
            ("host-down", Some(Some(MembershipRole::Host))),
        ] {
            let (interfaces, asked, _) = observe(label, role, false);
            assert!(interfaces.is_none(), "{label}: unobserved, not empty");
            assert!(asked.is_empty(), "{label}");
        }
    }

    #[test]
    fn running_reconciliation_reasserts_only_a_persisted_host() {
        futures_lite::future::block_on(async {
            let operations_for = |store, runtime: &FakeRuntime| {
                SingleStarNetworkOperations::with_runtime_and_generator(
                    store,
                    DaemonConfig::default(),
                    nap_capabilities(Some(true)),
                    runtime.clone(),
                    SequenceGenerator::new([]),
                )
            };
            // No network: nothing to do.
            let (_temp, _, store) = temp_store("running-none");
            let runtime = FakeRuntime::default();
            assert!(
                !operations_for(store, &runtime)
                    .reconcile_running()
                    .await
                    .unwrap()
            );
            assert_eq!(runtime.starts(), 0);

            // A joined client or an unknown role is never hosted.
            for (label, role) in [("client", Some(MembershipRole::Client)), ("unknown", None)] {
                let (_temp, _, store) = temp_store(&format!("running-{label}"));
                store
                    .save(&registry_with_role(NetworkId::from_bytes([0x75; 16]), role))
                    .unwrap();
                let runtime = FakeRuntime::default();
                assert!(
                    !operations_for(store, &runtime)
                        .reconcile_running()
                        .await
                        .unwrap()
                );
                assert_eq!(runtime.starts(), 0, "{label}");
            }

            // A host is re-asserted every time, and a failure is reported, not hidden.
            let (_temp, _, store) = temp_store("running-host");
            let network = NetworkId::from_bytes([0x76; 16]);
            store
                .save(&registry_with_role(network, Some(MembershipRole::Host)))
                .unwrap();
            let runtime = FakeRuntime::default();
            let operations = operations_for(store, &runtime);
            operations.reconcile_running().await.unwrap();
            operations.reconcile_running().await.unwrap();
            assert_eq!(runtime.starts(), 2);
            runtime.state.fail_start.store(true, Ordering::SeqCst);
            assert_eq!(
                operations.reconcile_running().await.unwrap_err().kind(),
                ErrorKind::PanFailure
            );
            // Durable membership is never touched by the check.
            assert_eq!(
                current_network(&operations.store.load().unwrap()).unwrap(),
                Some(network)
            );

            // While a create or leave owns the host, the check skips this tick.
            runtime.state.fail_start.store(false, Ordering::SeqCst);
            let _busy = TransitionGuard::claim(&operations.creating).unwrap();
            assert!(!operations.reconcile_running().await.unwrap());
            assert_eq!(runtime.starts(), 3);
        });
    }

    #[test]
    fn startup_never_restores_a_joined_client_or_an_unknown_role_as_a_host() {
        futures_lite::future::block_on(async {
            for (label, role) in [("client", Some(MembershipRole::Client)), ("unknown", None)] {
                let (_temp, _, store) = temp_store(&format!("startup-role-{label}"));
                let network = NetworkId::from_bytes([0x73; 16]);
                store.save(&registry_with_role(network, role)).unwrap();
                let runtime = FakeRuntime::default();
                let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                    store,
                    DaemonConfig::default(),
                    nap_capabilities(Some(true)),
                    runtime.clone(),
                    SequenceGenerator::new([]),
                );
                let error = operations.reconcile_on_startup().await.unwrap_err();
                assert_eq!(error.kind(), ErrorKind::InvalidState, "{label}");
                // Nothing was hosted and the durable membership is untouched.
                assert_eq!(runtime.starts(), 0, "{label}");
                assert_eq!(
                    current_network(&operations.store.load().unwrap()).unwrap(),
                    Some(network)
                );
            }
        });
    }

    #[test]
    fn host_leave_refuses_a_joined_client_or_an_unknown_role_and_touches_nothing() {
        futures_lite::future::block_on(async {
            for (label, role) in [("client", Some(MembershipRole::Client)), ("unknown", None)] {
                let (_temp, _, store) = temp_store(&format!("leave-role-{label}"));
                let network = NetworkId::from_bytes([0x74; 16]);
                store.save(&registry_with_role(network, role)).unwrap();
                let runtime = FakeRuntime::default();
                let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                    store,
                    DaemonConfig::default(),
                    nap_capabilities(Some(true)),
                    runtime.clone(),
                    SequenceGenerator::new([]),
                );
                let error = operations.leave_network().await.unwrap_err();
                assert_eq!(error.kind(), ErrorKind::InvalidState, "{label}");
                assert_eq!(runtime.stops(), 0, "{label}");
                let registry = operations.store.load().unwrap();
                assert_eq!(registry.network(&network).unwrap().role, role);
                assert_eq!(
                    registry.network(&network).unwrap().state,
                    MembershipState::Member
                );
            }
        });
    }

    #[test]
    fn creating_records_the_host_role_and_host_leave_clears_it() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("create-role");
            let network = NetworkId::from_bytes([0x75; 16]);
            let operations = SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(Some(true)),
                FakeRuntime::default(),
                SequenceGenerator::new([network]),
            );
            operations
                .create_network(DisplayName::new("Created").unwrap())
                .await
                .unwrap();
            let registry = operations.store.load().unwrap();
            assert_eq!(
                registry.network(&network).unwrap().role,
                Some(MembershipRole::Host)
            );
            operations.leave_network().await.unwrap();
            let registry = operations.store.load().unwrap();
            assert_eq!(registry.network(&network).unwrap().role, None);
            assert_eq!(
                registry.network(&network).unwrap().state,
                MembershipState::NotMember
            );
        });
    }

    // CR-F4 (docs/CODE_REVIEW_REMEDIATION_TODO.md, CAP-1..CAP-4). The first test failed on baseline
    // 4ca5042, where creation read the startup capability copy.
    #[test]
    fn cr_f4_recovered_hosting_capability_unblocks_create_without_restart() {
        futures_lite::future::block_on(async {
            let (_temp, root, store) = temp_store("cr-f4-recovery");
            let runtime = FakeRuntime::default();
            let network = NetworkId::from_bytes([0xf4; 16]);
            let operations = Arc::new(SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                // Startup observed no hosting capability.
                nap_capabilities(Some(false)),
                runtime.clone(),
                SequenceGenerator::new([network]),
            ));
            let service = crate::DaemonService::with_operations(
                blueroute_protocol::DaemonStatus {
                    api_version: blueroute_protocol::ApiVersion::CURRENT,
                    local_node: Some(blueroute_core::NodeId::from_bytes([0xf5; 16])),
                    current_network: None,
                    health: blueroute_core::HealthLevel::Healthy,
                    capabilities: nap_capabilities(Some(false)),
                },
                operations,
                Arc::new(crate::DurablePeerTrustOperations::new(
                    NetworkMembershipStore::new(root.join("trust-memberships")),
                )),
            );
            let create = || {
                service.execute(blueroute_protocol::Command::CreateNetwork {
                    name: DisplayName::new("Recovered").unwrap(),
                })
            };
            // Still incapable: refused, nothing reaches the runtime.
            assert!(create().await.is_err());
            assert_eq!(runtime.starts(), 0);

            // The same daemon later observes usable hosting (no restart); observers are told.
            let marks = service.state_publisher().marks();
            service
                .update_runtime_observation(
                    blueroute_core::HealthLevel::Healthy,
                    nap_capabilities(Some(true)),
                    None,
                )
                .unwrap();
            assert_eq!(
                service
                    .status_snapshot()
                    .unwrap()
                    .capabilities
                    .can_host_pan(),
                Some(true),
                "published readiness says hosting is available"
            );
            assert!(
                service.state_publisher().marks() > marks,
                "the readiness change must be announced to observers"
            );
            create()
                .await
                .expect("eligible creation proceeds on fresh capabilities");
            assert_eq!(runtime.starts(), 1);
        });
    }

    /// One daemon service over one operations instance with a fake runtime, starting from
    /// `startup` hosting capability on both.
    struct CapabilityFixture {
        _temp: tempfile::TempDir,
        runtime: FakeRuntime,
        service: crate::DaemonService,
    }

    impl CapabilityFixture {
        fn new(label: &str, startup: Option<bool>) -> Self {
            let (temp, root, store) = temp_store(label);
            let runtime = FakeRuntime::default();
            let operations = Arc::new(SingleStarNetworkOperations::with_runtime_and_generator(
                store,
                DaemonConfig::default(),
                nap_capabilities(startup),
                runtime.clone(),
                SequenceGenerator::new([
                    NetworkId::from_bytes([0xf6; 16]),
                    NetworkId::from_bytes([0xf7; 16]),
                ]),
            ));
            let service = crate::DaemonService::with_operations(
                blueroute_protocol::DaemonStatus {
                    api_version: blueroute_protocol::ApiVersion::CURRENT,
                    local_node: Some(blueroute_core::NodeId::from_bytes([0xf8; 16])),
                    current_network: None,
                    health: blueroute_core::HealthLevel::Healthy,
                    capabilities: nap_capabilities(startup),
                },
                operations,
                Arc::new(crate::DurablePeerTrustOperations::new(
                    NetworkMembershipStore::new(root.join("trust-memberships")),
                )),
            );
            Self {
                _temp: temp,
                runtime,
                service,
            }
        }

        fn observe(&self, capabilities: NodeCapabilities) {
            self.service
                .update_runtime_observation(
                    blueroute_core::HealthLevel::Healthy,
                    capabilities,
                    None,
                )
                .unwrap();
        }

        fn published(&self) -> Option<bool> {
            self.service
                .status_snapshot()
                .unwrap()
                .capabilities
                .can_host_pan()
        }

        async fn create(&self) -> Result<String, crate::RequestError> {
            self.service
                .execute(blueroute_protocol::Command::CreateNetwork {
                    name: DisplayName::new("Live").unwrap(),
                })
                .await
        }
    }

    #[test]
    fn cr_f4_unknown_to_true_recovery_unblocks_create() {
        futures_lite::future::block_on(async {
            let fx = CapabilityFixture::new("cr-f4-unknown", None);
            assert!(fx.create().await.is_err());
            assert_eq!(fx.runtime.starts(), 0);
            fx.observe(nap_capabilities(Some(true)));
            fx.create()
                .await
                .expect("creation proceeds once hosting is observed");
            assert_eq!(fx.runtime.starts(), 1);
        });
    }

    #[test]
    fn cr_f4_lost_or_failed_observations_close_the_gate_again() {
        futures_lite::future::block_on(async {
            for (label, observation) in [
                ("cr-f4-lost", nap_capabilities(Some(false))),
                // What the runtime worker publishes when its probe fails.
                ("cr-f4-probe-failed", NodeCapabilities::default()),
            ] {
                let fx = CapabilityFixture::new(label, Some(true));
                fx.observe(observation);
                assert_ne!(fx.published(), Some(true));
                let refused = fx
                    .create()
                    .await
                    .expect_err("an unusable observation refuses");
                assert!(
                    matches!(refused.fdo(), Some(zbus::fdo::Error::NotSupported(_))),
                    "{label}: {refused:?}"
                );
                assert_eq!(fx.runtime.starts(), 0, "{label}: the runtime was reached");
                assert_eq!(fx.service.status_snapshot().unwrap().current_network, None);
            }
        });
    }

    #[test]
    fn cr_f4_reading_or_refreshing_capabilities_creates_nothing() {
        futures_lite::future::block_on(async {
            let fx = CapabilityFixture::new("cr-f4-read-only", Some(false));
            fx.observe(nap_capabilities(Some(true)));
            for command in [
                blueroute_protocol::Command::GetCapabilities,
                blueroute_protocol::Command::GetStatus,
                blueroute_protocol::Command::ListNetworks,
            ] {
                fx.service.execute(command).await.unwrap();
            }
            assert_eq!(fx.runtime.starts(), 0);
            assert_eq!(fx.service.status_snapshot().unwrap().current_network, None);
        });
    }

    #[test]
    fn cr_f4_concurrent_observations_leave_status_and_gate_in_agreement() {
        futures_lite::future::block_on(async {
            let fx = CapabilityFixture::new("cr-f4-concurrent", Some(false));
            let writers: Vec<_> = (0..8)
                .map(|writer| {
                    let service = fx.service.clone();
                    std::thread::spawn(move || {
                        for round in 0..200 {
                            let usable = (writer + round) % 2 == 0;
                            service
                                .update_runtime_observation(
                                    blueroute_core::HealthLevel::Healthy,
                                    nap_capabilities(Some(usable)),
                                    None,
                                )
                                .unwrap();
                        }
                    })
                })
                .collect();
            for writer in writers {
                writer.join().unwrap();
            }
            // Whatever order the writers finished in, the gate agrees with what status shows.
            let published = fx.published();
            let created = fx.create().await.is_ok();
            assert_eq!(created, published == Some(true), "published {published:?}");
            assert_eq!(fx.runtime.starts(), usize::from(created));
        });
    }

    /// BR-03: a BlueZ stand-in whose NAP and advertisement steps can be made to fail.
    mod host_bluetooth {
        use super::*;

        #[derive(Default)]
        struct State {
            /// What the adapter lists: the NAP service.
            nap_listed: bool,
            /// What BlueZ has registered: the discovery advertisement (a generation number).
            advertised: Option<u32>,
            fail_advertisement: bool,
            /// Removing the old advertisement fails for real (BlueZ unreachable).
            fail_stop: bool,
            /// Reading hci0's services fails with this kind (MissingAdapter: hci0 is gone).
            hci0_listing_error: Option<ErrorKind>,
            /// What BlueZ says about active advertising instances (`None`: it cannot say).
            instances_active: Option<bool>,
            /// The adapter `select_adapter` picks (hci0 if unset).
            selected: Option<&'static str>,
            /// The adapters the NAP and the advertisement were registered on, in order.
            registered_on: Vec<String>,
            registrations: u32,
            log: Vec<&'static str>,
        }

        #[derive(Default)]
        struct FakeBluez(Mutex<State>);

        impl HostBluetooth for FakeBluez {
            type Advertisement = u32;

            fn nap_service_listed<'a>(
                &'a self,
                adapter: &'a AdapterHandle,
            ) -> NetworkOperationFuture<'a, bool> {
                Box::pin(async move {
                    let state = self.0.lock().unwrap();
                    match state.hci0_listing_error {
                        Some(kind) if adapter.as_str() == "/org/bluez/hci0" => {
                            Err(CoreError::new(kind, "injected listing"))
                        }
                        _ => Ok(state.nap_listed),
                    }
                })
            }

            fn stop_advertisement(&self, _advertisement: u32) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async move {
                    let mut state = self.0.lock().unwrap();
                    state.log.push("stop advertisement");
                    if state.fail_stop {
                        return Err(CoreError::new(ErrorKind::BluezUnavailable, "injected stop"));
                    }
                    state.advertised = None;
                    Ok(())
                })
            }

            fn release_nap(&self, _adapter: AdapterHandle) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async move {
                    let mut state = self.0.lock().unwrap();
                    state.log.push("stop nap");
                    state.nap_listed = false;
                    Ok(())
                })
            }

            fn select_adapter(&self) -> NetworkOperationFuture<'_, AdapterHandle> {
                Box::pin(async move {
                    let selected = self.0.lock().unwrap().selected.unwrap_or("/org/bluez/hci0");
                    Ok(AdapterHandle::new(selected).unwrap())
                })
            }

            fn register_nap(
                &self,
                adapter: AdapterHandle,
                _bridge: NetworkInterfaceHandle,
            ) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async move {
                    let mut state = self.0.lock().unwrap();
                    state.log.push("start nap");
                    state
                        .registered_on
                        .push(format!("nap {}", adapter.as_str()));
                    state.nap_listed = true;
                    Ok(())
                })
            }

            fn start_advertisement(
                &self,
                adapter: AdapterHandle,
                _network: NetworkId,
            ) -> NetworkOperationFuture<'_, u32> {
                Box::pin(async move {
                    let mut state = self.0.lock().unwrap();
                    state.log.push("start advertisement");
                    state
                        .registered_on
                        .push(format!("advertisement {}", adapter.as_str()));
                    if state.fail_advertisement {
                        return Err(CoreError::new(ErrorKind::BluezUnavailable, "injected"));
                    }
                    state.registrations += 1;
                    state.advertised = Some(state.registrations);
                    Ok(state.registrations)
                })
            }

            fn advertising_instances_active<'a>(
                &'a self,
                _adapter: &'a AdapterHandle,
            ) -> NetworkOperationFuture<'a, Option<bool>> {
                Box::pin(async move { Ok(self.0.lock().unwrap().instances_active) })
            }
        }

        fn healthy() -> BluetoothHosting<u32> {
            BluetoothHosting {
                adapter: AdapterHandle::new("/org/bluez/hci0").unwrap(),
                advertisement: 0,
                advertised: true,
                bluez_owner: Some(":1.10".to_owned()),
            }
        }

        fn pass(
            bluez: &FakeBluez,
            hosting: &BluetoothHosting<u32>,
            owner_changed: bool,
        ) -> (BluetoothHosting<u32>, Result<bool, CoreError>) {
            let bridge = NetworkInterfaceHandle::new("brb-94bd7e05").unwrap();
            futures_lite::future::block_on(reassert_bluetooth(
                bluez,
                NetworkId::from_bytes([0x61; 16]),
                &bridge,
                hosting,
                owner_changed,
                Some(":1.22".to_owned()),
            ))
        }

        /// The adapter returned (same BlueZ owner and adapter path), the NAP registers again,
        /// then the advertisement fails: it must be retried, not forgotten because the NAP is
        /// listed again.
        #[test]
        fn a_failed_advertisement_after_nap_repair_is_retried_and_never_reads_as_healthy() {
            let bluez = FakeBluez::default();
            bluez.0.lock().unwrap().fail_advertisement = true;

            let (hosting, first) = pass(&bluez, &healthy(), false);
            first.unwrap_err();
            assert!(bluez.0.lock().unwrap().nap_listed, "NAP registered");
            assert!(!hosting.advertised, "the host is not complete");

            // The next pass sees the NAP listed on an unchanged owner, still not a healthy host.
            let (hosting, second) = pass(&bluez, &hosting, false);
            second.unwrap_err();
            assert!(!hosting.advertised);
            assert_eq!(bluez.0.lock().unwrap().advertised, None);

            // BlueZ accepts the advertisement again: discoverability returns, NAP untouched.
            bluez.0.lock().unwrap().fail_advertisement = false;
            bluez.0.lock().unwrap().log.clear();
            let (hosting, third) = pass(&bluez, &hosting, false);
            assert!(third.unwrap(), "repair reported");
            assert!(hosting.advertised);
            assert!(bluez.0.lock().unwrap().advertised.is_some());
            assert!(!bluez.0.lock().unwrap().log.contains(&"start nap"));

            // Fully repaired: nothing more to do.
            let (_, last) = pass(&bluez, &hosting, false);
            assert!(!last.unwrap());
        }

        /// B: BlueZ keeps the NAP listed but reports no active advertising instance. The host
        /// registers the advertisement again; it does not call that a healthy host.
        #[test]
        fn an_advertisement_bluez_no_longer_has_active_is_registered_again() {
            let bluez = FakeBluez::default();
            {
                let mut state = bluez.0.lock().unwrap();
                state.nap_listed = true;
                state.advertised = Some(0);
                state.instances_active = Some(false);
            }
            let (hosting, repaired) = pass(&bluez, &healthy(), false);
            assert!(repaired.unwrap(), "repair reported");
            assert!(hosting.advertised);
            let state = bluez.0.lock().unwrap();
            assert_eq!(state.registrations, 1);
            assert!(!state.log.contains(&"start nap"), "the NAP is untouched");
        }

        /// B: an active instance, or BlueZ not saying, leaves a complete host alone.
        #[test]
        fn an_active_or_unreadable_instance_count_changes_nothing() {
            for instances in [Some(true), None] {
                let bluez = FakeBluez::default();
                {
                    let mut state = bluez.0.lock().unwrap();
                    state.nap_listed = true;
                    state.instances_active = instances;
                }
                let (hosting, result) = pass(&bluez, &healthy(), false);
                assert!(!result.unwrap(), "{instances:?}");
                assert!(hosting.advertised);
                assert_eq!(bluez.0.lock().unwrap().registrations, 0, "{instances:?}");
            }
        }

        /// C-01-03 (ADV-02): a real cleanup failure is not completed cleanup. The pass fails,
        /// nothing is registered over it, and later passes retry from the same point until
        /// BlueZ cooperates, then the host settles with one NAP and one advertisement.
        #[test]
        fn a_real_cleanup_failure_keeps_the_repair_pending_until_it_succeeds() {
            let bluez = FakeBluez::default();
            // The adapter came back without the NAP; the old advertisement cannot be removed.
            {
                let mut state = bluez.0.lock().unwrap();
                state.advertised = Some(0);
                state.fail_stop = true;
            }
            let mut hosting = healthy();
            for attempt in 1..=2 {
                let (next, result) = pass(&bluez, &hosting, false);
                assert!(result.is_err(), "attempt {attempt}");
                hosting = next;
                let state = bluez.0.lock().unwrap();
                assert!(
                    !state.nap_listed,
                    "attempt {attempt}: no NAP over the failure"
                );
                assert_eq!(state.registrations, 0, "attempt {attempt}");
            }
            bluez.0.lock().unwrap().fail_stop = false;
            let (hosting, repaired) = pass(&bluez, &hosting, false);
            assert!(repaired.unwrap(), "repair reported");
            assert!(hosting.advertised);
            {
                let state = bluez.0.lock().unwrap();
                assert!(state.nap_listed);
                assert_eq!(state.registrations, 1);
                let nap_starts = state
                    .log
                    .iter()
                    .filter(|step| **step == "start nap")
                    .count();
                assert_eq!(nap_starts, 1);
            }
            let (_, settled) = pass(&bluez, &hosting, false);
            assert!(!settled.unwrap(), "an unchanged sample does no more work");
        }

        /// C-01-03: with a BlueZ owner change, a failed cleanup keeps the old owner recorded, so
        /// the next pass still sees the change and finishes the repair on the current owner.
        #[test]
        fn a_cleanup_failure_after_an_owner_change_keeps_the_change_pending() {
            let bluez = FakeBluez::default();
            bluez.0.lock().unwrap().fail_stop = true;
            let (hosting, first) = pass(&bluez, &healthy(), true);
            first.unwrap_err();
            assert_eq!(
                hosting.bluez_owner.as_deref(),
                Some(":1.10"),
                "old owner kept"
            );
            assert!(!bluez.0.lock().unwrap().nap_listed);
            bluez.0.lock().unwrap().fail_stop = false;
            let (hosting, second) = pass(&bluez, &hosting, true);
            assert!(second.unwrap());
            assert!(hosting.advertised);
            assert_eq!(hosting.bluez_owner.as_deref(), Some(":1.22"));
            assert_eq!(bluez.0.lock().unwrap().registrations, 1);
        }

        /// P13-004: the hosting adapter disappears and another appears with the same BlueZ (hci0
        /// replaced by hci1). The repair clears what it held on hci0 and moves the NAP and the
        /// advertisement to hci1, instead of failing on hci0 at every pass.
        #[test]
        fn a_replaced_adapter_moves_the_host_to_the_new_one() {
            let bluez = FakeBluez::default();
            {
                let mut state = bluez.0.lock().unwrap();
                state.hci0_listing_error = Some(ErrorKind::MissingAdapter);
                state.selected = Some("/org/bluez/hci1");
            }
            let (hosting, moved) = pass(&bluez, &healthy(), false);
            assert!(moved.unwrap(), "repair reported");
            assert_eq!(hosting.adapter.as_str(), "/org/bluez/hci1");
            assert!(hosting.advertised);
            {
                let state = bluez.0.lock().unwrap();
                assert_eq!(
                    state.log,
                    [
                        "stop advertisement",
                        "stop nap",
                        "start nap",
                        "start advertisement"
                    ]
                );
                assert_eq!(
                    state.registered_on,
                    ["nap /org/bluez/hci1", "advertisement /org/bluez/hci1"]
                );
            }
            let (_, settled) = pass(&bluez, &hosting, false);
            assert!(!settled.unwrap(), "settled on hci1");
        }

        /// P13-004: only a missing adapter moves the host. A BlueZ that cannot be read fails the
        /// pass and keeps the host where it is, for the next pass to retry.
        #[test]
        fn an_unreadable_adapter_fails_the_pass_without_moving_the_host() {
            let bluez = FakeBluez::default();
            {
                let mut state = bluez.0.lock().unwrap();
                state.hci0_listing_error = Some(ErrorKind::BluezUnavailable);
                state.selected = Some("/org/bluez/hci1");
            }
            let (hosting, result) = pass(&bluez, &healthy(), false);
            assert_eq!(result.unwrap_err().kind(), ErrorKind::BluezUnavailable);
            assert_eq!(hosting.adapter.as_str(), "/org/bluez/hci0");
            assert!(
                bluez.0.lock().unwrap().log.is_empty(),
                "nothing stopped or started"
            );
        }

        #[test]
        fn a_bluez_restart_with_a_failed_advertisement_resumes_without_a_second_nap() {
            let bluez = FakeBluez::default();
            bluez.0.lock().unwrap().fail_advertisement = true;
            let (hosting, first) = pass(&bluez, &healthy(), true);
            first.unwrap_err();
            // The owner is recorded once the NAP is registered on it.
            assert_eq!(hosting.bluez_owner.as_deref(), Some(":1.22"));
            bluez.0.lock().unwrap().fail_advertisement = false;
            let (hosting, second) = pass(&bluez, &hosting, false);
            assert!(second.unwrap());
            assert!(hosting.advertised);
            let nap_starts = bluez
                .0
                .lock()
                .unwrap()
                .log
                .iter()
                .filter(|step| **step == "start nap")
                .count();
            assert_eq!(nap_starts, 1);
        }
    }

    /// P13-001: the running host check compares the routes the network wants (none, for a single
    /// star) with the routes its owned profiles carry.
    mod host_routes {
        use super::*;

        #[derive(Default)]
        struct FakeRoutes {
            routes: Mutex<Vec<LinuxRoute>>,
            removed: Mutex<Vec<LinuxRoute>>,
            fail_removal: bool,
        }

        impl HostRoutes for FakeRoutes {
            fn owned_routes(&self) -> NetworkOperationFuture<'_, Vec<LinuxRoute>> {
                Box::pin(async move { Ok(self.routes.lock().unwrap().clone()) })
            }

            fn remove_owned_route(&self, route: LinuxRoute) -> NetworkOperationFuture<'_, ()> {
                Box::pin(async move {
                    if self.fail_removal {
                        return Err(CoreError::new(
                            ErrorKind::NetworkBackendUnavailable,
                            "injected removal",
                        ));
                    }
                    self.routes.lock().unwrap().retain(|kept| *kept != route);
                    self.removed.lock().unwrap().push(route);
                    Ok(())
                })
            }
        }

        const OURS: [u8; 16] = [0x61; 16];
        const OTHER: [u8; 16] = [0x62; 16];

        fn route(owner: [u8; 16], destination: &str) -> LinuxRoute {
            LinuxRoute {
                destination: blueroute_core::IpPrefix::new(destination.parse().unwrap(), 24)
                    .unwrap(),
                via: Some("10.201.7.2".parse().unwrap()),
                interface: NetworkInterfaceHandle::new("brb-94bd7e05").unwrap(),
                metric: 100,
                owner: NetworkId::from_bytes(owner),
            }
        }

        fn check(backend: &FakeRoutes) -> Result<bool, CoreError> {
            futures_lite::future::block_on(reconcile_host_routes(
                backend,
                NetworkId::from_bytes(OURS),
            ))
        }

        #[test]
        fn a_host_without_owned_routes_changes_nothing() {
            let backend = FakeRoutes::default();
            assert!(!check(&backend).unwrap());
            assert!(backend.removed.lock().unwrap().is_empty());
        }

        #[test]
        fn a_stale_route_of_the_network_is_removed_once() {
            let backend = FakeRoutes::default();
            let stale = route(OURS, "10.202.0.0");
            *backend.routes.lock().unwrap() = vec![stale.clone()];
            assert!(check(&backend).unwrap(), "the removal is reported");
            assert_eq!(*backend.removed.lock().unwrap(), [stale]);
            assert!(!check(&backend).unwrap(), "settled");
            assert_eq!(backend.removed.lock().unwrap().len(), 1);
        }

        #[test]
        fn another_networks_routes_are_left_alone() {
            let backend = FakeRoutes::default();
            *backend.routes.lock().unwrap() = vec![route(OTHER, "10.203.0.0")];
            assert!(!check(&backend).unwrap());
            assert!(backend.removed.lock().unwrap().is_empty());
        }

        #[test]
        fn an_owned_route_sharing_a_destination_with_another_owner_is_refused() {
            let backend = FakeRoutes::default();
            *backend.routes.lock().unwrap() =
                vec![route(OURS, "10.204.0.0"), route(OTHER, "10.204.0.0")];
            assert_eq!(check(&backend).unwrap_err().kind(), ErrorKind::InvalidInput);
            assert!(backend.removed.lock().unwrap().is_empty());
        }

        #[test]
        fn an_owned_route_that_cannot_be_read_safely_is_refused() {
            let backend = FakeRoutes::default();
            let mut invalid = route(OURS, "10.205.0.0");
            invalid.metric = 0;
            *backend.routes.lock().unwrap() = vec![invalid];
            check(&backend).unwrap_err();
            assert!(backend.removed.lock().unwrap().is_empty());
        }

        #[test]
        fn a_failed_removal_fails_the_check_and_is_retried() {
            let mut backend = FakeRoutes {
                fail_removal: true,
                ..FakeRoutes::default()
            };
            *backend.routes.lock().unwrap() = vec![route(OURS, "10.206.0.0")];
            assert_eq!(
                check(&backend).unwrap_err().kind(),
                ErrorKind::NetworkBackendUnavailable
            );
            backend.fail_removal = false;
            assert!(check(&backend).unwrap());
            assert!(backend.routes.lock().unwrap().is_empty());
        }
    }
}
