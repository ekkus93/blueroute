//! Observation-based cleanup for a joined client (P6-009 S3, design D4).
//!
//! Leave must work after a daemon restart, when no in-memory handles exist. So it re-derives what
//! to remove from BlueRoute **ownership metadata** instead of remembering it, and it only ever
//! touches state it can prove is this network's:
//!
//! * NetworkManager addresses and profiles that carry this `NetworkId` as owner are removed.
//! * The PANU link is disconnected only when the live BlueZ attachment is for the recorded host
//!   device **and** is proven ours: either it equals the exact attachment this process retained,
//!   or it runs on an interface that carries this network's ownership. Anything else is foreign
//!   and is left alone.
//!
//! A joined client's PANU link is made by a NetworkManager Bluetooth profile this network owns
//! (RIG-05); while it is up, its interface carries this network's address, which is the proof.
//!
//! The PANU link goes first, while the owned profile still proves it is ours. On a host, the
//! clients whose NAP sessions the kernel shows bridged into an owned bridge are disconnected next,
//! while that bridge still proves they are this network's (RIG-02). Every step is idempotent, so a
//! failed leave can be retried and resumes correctly.

use std::collections::BTreeSet;

use blueroute_core::{CoreError, ErrorKind, NetworkId};
use blueroute_linux::{
    BackendFuture, BluetoothBackend, BluezBackend, InterfaceAddress, IpNetworkBackend, KernelBnep,
    NetworkInterfaceHandle, NetworkManagerBackend, NetworkStateBackend, PanAttachment, PanRole,
    PeerHandle, bridged_clients, end_client_sessions,
};
use blueroute_linux::{BnepControl, BridgedClient};

/// What the cleanup needs from the system. Fakeable so every case runs without hardware.
pub trait ClientLeaveBackend: Send + Sync {
    /// Addresses carrying this network's ownership.
    fn owned_addresses(&self, network: NetworkId) -> BackendFuture<'_, Vec<InterfaceAddress>>;
    /// Interfaces of NetworkManager profiles carrying this network's ownership.
    fn owned_profile_interfaces(
        &self,
        network: NetworkId,
    ) -> BackendFuture<'_, Vec<NetworkInterfaceHandle>>;
    fn remove_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()>;
    fn remove_owned_interface(
        &self,
        network: NetworkId,
        interface: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, ()>;
    fn observe_panu(&self, peer: PeerHandle) -> BackendFuture<'_, Option<PanAttachment>>;
    /// Whether BlueZ has the host device object. Missing means the device was removed (unpaired)
    /// or its adapter is gone; a joined client's leave takes that as the link being gone.
    fn panu_device_present(&self, peer: PeerHandle) -> BackendFuture<'_, bool>;
    /// Whether BlueZ lists any Bluetooth adapter. With none, nothing can be connected. The default
    /// answers "yes", which keeps a leave that needs this answer strict.
    fn bluetooth_adapter_present(&self) -> BackendFuture<'_, bool> {
        Box::pin(async { Ok(true) })
    }
    /// Disconnect only if the live attachment still equals `expected`.
    fn disconnect_panu(&self, expected: PanAttachment) -> BackendFuture<'_, ()>;
    /// Disconnect the clients bridged into `interface` when it is a bridge (RIG-02); a no-op for
    /// any other interface. Returns how many were disconnected.
    fn disconnect_bridged_clients(
        &self,
        interface: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, usize>;
    /// Delete this network's PANU profiles (RIG-05). They name the host, not an interface, so
    /// removing interface profiles does not reach them.
    fn remove_owned_panu(&self, network: NetworkId) -> BackendFuture<'_, ()>;
}

/// Tear down a joined client's PANU link and owned IP configuration for `network`.
///
/// `retained` is the exact link this process created, when it still has it; `hint` is the
/// recorded host device path. Either names the host device to look at; neither is trusted alone.
///
/// This variant is lenient: it removes the owned state even when no link could be looked at. It
/// is for callers that settle "unresolved" themselves (package removal, FU-04) and for host
/// cleanup. A joined client's leave uses [`leave_client_observed`], which does not.
pub async fn leave_observed(
    backend: &dyn ClientLeaveBackend,
    network: NetworkId,
    retained: Option<&PanAttachment>,
    hint: Option<&PeerHandle>,
) -> Result<(), CoreError> {
    teardown(backend, network, retained, hint, false).await
}

/// Leave of a joined client (BR-06). Like [`leave_observed`], but the ownership proof (the owned
/// addresses and profiles) is deleted only once the attachment is conclusively known to be gone:
/// observed absent, disconnected and then observed gone, or impossible because BlueZ has no
/// object for the host device (it was unpaired or its adapter is gone) or no adapter at all
/// (maintainer decision, 2026-12-12). Even a stale device path is safe there: deleting this
/// network's PANU profile makes NetworkManager take down a link it still had active.
/// Anything else fails visibly and leaves everything in place for a retry:
///
/// * no host device is known (no retained link and no usable record) while an adapter is present,
/// * BlueZ cannot be asked,
/// * a link to the host is live but cannot be proven to be this network's.
pub async fn leave_client_observed(
    backend: &dyn ClientLeaveBackend,
    network: NetworkId,
    retained: Option<&PanAttachment>,
    hint: Option<&PeerHandle>,
) -> Result<(), CoreError> {
    teardown(backend, network, retained, hint, true).await
}

fn inconclusive(message: &'static str) -> CoreError {
    CoreError::new(ErrorKind::PanFailure, message)
}

async fn teardown(
    backend: &dyn ClientLeaveBackend,
    network: NetworkId,
    retained: Option<&PanAttachment>,
    hint: Option<&PeerHandle>,
    conclusive: bool,
) -> Result<(), CoreError> {
    let addresses: Vec<InterfaceAddress> = backend
        .owned_addresses(network)
        .await?
        .into_iter()
        .filter(|address| address.owner == network)
        .collect();
    let mut owned: BTreeSet<NetworkInterfaceHandle> = backend
        .owned_profile_interfaces(network)
        .await?
        .into_iter()
        .collect();
    owned.extend(addresses.iter().map(|address| address.interface.clone()));

    let host = retained
        .and_then(|link| link.peer.clone())
        .or_else(|| hint.cloned());
    if conclusive && host.is_none() && backend.bluetooth_adapter_present().await? {
        return Err(inconclusive(
            "the joined host device is not known, so the BlueRoute PANU link cannot be checked; \
             leave is not complete",
        ));
    }
    if let Some(host) = host {
        let live = backend.observe_panu(host.clone()).await?;
        match live {
            Some(live)
                if live.role == PanRole::Panu
                    && live.peer.as_ref() == Some(&host)
                    && (retained.is_some_and(|expected| &live == expected)
                        || owned.contains(&live.interface)) =>
            {
                backend.disconnect_panu(live.clone()).await?;
                // Keep the ownership proof until the link is observed gone (FU-04, REMOVE-2): a
                // disconnect that did not take leaves everything in place for a retry.
                if backend.observe_panu(host).await?.as_ref() == Some(&live) {
                    return Err(CoreError::new(
                        ErrorKind::PanFailure,
                        "the BlueRoute PANU link is still connected after disconnecting it",
                    ));
                }
            }
            Some(_) if conclusive => {
                return Err(inconclusive(
                    "a link to the joined host exists but is not provably this network's; \
                     leave is not complete",
                ));
            }
            // No link observed, or no device object (unpaired, adapter gone): nothing to
            // disconnect. Either way the link is gone (decision 2026-12-12).
            _ => {}
        }
    }

    // A host's clients go before the bridge whose ports prove they are this network's.
    for interface in &owned {
        backend
            .disconnect_bridged_clients(interface.clone())
            .await?;
    }
    for address in addresses {
        backend.remove_address(address).await?;
    }
    for interface in owned {
        backend.remove_owned_interface(network, interface).await?;
    }
    // Last: once the link is proven gone, the profile that made it is no longer needed as proof.
    backend.remove_owned_panu(network).await
}

/// Remove every NetworkManager address and profile that carries this network's ownership, after
/// disconnecting the clients bridged into an owned bridge. No PANU link of this computer is looked
/// at. Host leave uses this after a daemon restart, when no runtime handles exist (P6-008): BlueZ
/// drops NAP registrations and advertisements together with the D-Bus connection that made them,
/// but not the client sessions it accepted (RIG-02), so those are disconnected here.
pub async fn remove_owned_network_state(
    backend: &dyn ClientLeaveBackend,
    network: NetworkId,
) -> Result<(), CoreError> {
    leave_observed(backend, network, None, None).await
}

/// Disconnect the clients whose NAP sessions are bridged into `bridge` (RIG-02). While
/// `bluetoothd` runs, each client device is disconnected through BlueZ first, which otherwise
/// keeps the client's channel open; only then are the kernel sessions of the clients BlueZ dropped
/// ended. A client BlueZ failed to drop keeps its session, so it stays a port of the bridge and a
/// retry finds it again; every client is tried even when one fails. Without `bluetoothd`, ending
/// the kernel session closes the channel. `bluez` is used when given; otherwise a connection is
/// opened only if there are clients.
///
/// `ownership` is given when the caller holds only a remembered bridge handle (the running host's
/// teardown). The bridge is then re-observed as this network's own, through its NetworkManager
/// ownership metadata, before any client is dispatched; an identically named bridge that is not
/// ours is refused (BR-02). Callers that just derived the bridge from ownership pass `None`.
pub async fn disconnect_host_clients(
    bridge: &NetworkInterfaceHandle,
    bluez: Option<&BluezBackend>,
    ownership: Option<(&dyn ClientLeaveBackend, NetworkId)>,
) -> Result<usize, CoreError> {
    if bridged_clients(&KernelBnep, bridge)?.is_empty() {
        return Ok(0);
    }
    let opened;
    let bluez = match bluez {
        Some(bluez) => Some(bluez),
        // `connect_system` fails when BlueZ is not on the bus: then its handle is gone too.
        None => match BluezBackend::connect_system().await {
            Ok(bluez) => {
                opened = bluez;
                Some(&opened)
            }
            Err(_) => None,
        },
    };
    let bluez = match bluez {
        Some(bluez) if bluez.service_available().await? => Some(bluez),
        _ => None,
    };
    disconnect_clients(
        &KernelBnep,
        bridge,
        bluez.map(|bluez| bluez as &dyn DeviceDisconnect),
        ownership,
    )
    .await
}

/// Whether NetworkManager currently shows `bridge` as carrying this network's ownership.
async fn bridge_is_owned(
    backend: &dyn ClientLeaveBackend,
    network: NetworkId,
    bridge: &NetworkInterfaceHandle,
) -> Result<bool, CoreError> {
    let profiles = backend.owned_profile_interfaces(network).await?;
    if profiles.contains(bridge) {
        return Ok(true);
    }
    Ok(backend
        .owned_addresses(network)
        .await?
        .iter()
        .any(|address| address.owner == network && &address.interface == bridge))
}

/// Disconnecting a whole client device: BlueZ, or a fake in tests.
pub(crate) trait DeviceDisconnect: Sync {
    fn disconnect_device<'a>(&'a self, device: &'a PeerHandle) -> BackendFuture<'a, ()>;
}

impl DeviceDisconnect for BluezBackend {
    fn disconnect_device<'a>(&'a self, device: &'a PeerHandle) -> BackendFuture<'a, ()> {
        Box::pin(BluezBackend::disconnect_device(self, device))
    }
}

/// [`disconnect_host_clients`] with its system calls passed in, so its order is tested.
async fn disconnect_clients(
    control: &dyn BnepControl,
    bridge: &NetworkInterfaceHandle,
    bluez: Option<&dyn DeviceDisconnect>,
    ownership: Option<(&dyn ClientLeaveBackend, NetworkId)>,
) -> Result<usize, CoreError> {
    let clients = bridged_clients(control, bridge)?;
    if let Some((backend, network)) = ownership
        && !clients.is_empty()
        && !bridge_is_owned(backend, network, bridge).await?
    {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "refusing to disconnect clients: the bridge is no longer observed as owned by this \
             BlueRoute network",
        ));
    }
    release_clients(control, &clients, bluez).await
}

/// End the sessions of `clients` in the RIG-02 order: BlueZ drops each device first (every client
/// is tried), then the kernel sessions of the clients BlueZ dropped end. A client BlueZ failed to
/// drop keeps its session, so a retry still finds it. With no BlueZ (not running) the kernel
/// sessions end directly. Returns how many clients were released.
pub(crate) async fn release_clients(
    control: &dyn BnepControl,
    clients: &[BridgedClient],
    bluez: Option<&dyn DeviceDisconnect>,
) -> Result<usize, CoreError> {
    let mut failures = Vec::new();
    let dropped: Vec<BridgedClient> = match bluez {
        None => clients.to_vec(),
        Some(bluez) => {
            let mut dropped = Vec::with_capacity(clients.len());
            for client in clients {
                let result = match client.device() {
                    Ok(device) => bluez.disconnect_device(&device).await,
                    Err(error) => Err(error),
                };
                match result {
                    Ok(()) => dropped.push(client.clone()),
                    Err(error) => failures.push(error),
                }
            }
            dropped
        }
    };
    if let Err(error) = end_client_sessions(control, &dropped).await {
        failures.push(error);
    }
    match failures.len() {
        0 => Ok(clients.len()),
        1 => Err(failures.remove(0)),
        count => Err(CoreError::with_diagnostic(
            ErrorKind::PanFailure,
            "BlueRoute network clients are still connected after disconnecting them",
            format!(
                "{count} failures: {}",
                failures
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        )),
    }
}

/// The production backend: NetworkManager ownership metadata and, for client leave, BlueZ.
pub struct SystemClientLeave {
    network_manager: NetworkManagerBackend,
    bluez: Option<BluezBackend>,
}

impl SystemClientLeave {
    pub async fn connect() -> Result<Self, CoreError> {
        Ok(Self {
            network_manager: NetworkManagerBackend::connect_system().await?,
            bluez: Some(BluezBackend::connect_system().await?),
        })
    }

    /// Ownership observations only, for a caller that already holds a NetworkManager connection.
    pub fn observing(network_manager: NetworkManagerBackend) -> Self {
        Self {
            network_manager,
            bluez: None,
        }
    }

    /// NetworkManager only, for `remove_owned_network_state`, so it works while `bluetoothd` is
    /// down. Any PANU request on it is refused.
    pub async fn connect_network_manager() -> Result<Self, CoreError> {
        Ok(Self {
            network_manager: NetworkManagerBackend::connect_system().await?,
            bluez: None,
        })
    }

    fn bluez(&self) -> Result<&BluezBackend, CoreError> {
        self.bluez.as_ref().ok_or_else(|| {
            CoreError::new(
                ErrorKind::Internal,
                "this cleanup backend was opened without Bluetooth access",
            )
        })
    }
}

impl crate::OwnedInventory for SystemClientLeave {
    fn owned_resources(&self) -> BackendFuture<'_, Vec<(NetworkId, crate::OwnedKind)>> {
        Box::pin(async move {
            let mut owned: Vec<(NetworkId, crate::OwnedKind)> = self
                .network_manager
                .addresses()
                .await?
                .into_iter()
                .map(|address| (address.owner, crate::OwnedKind::Address))
                .collect();
            owned.extend(
                self.network_manager
                    .network_connections()
                    .await?
                    .into_iter()
                    .filter_map(|connection| connection.owner)
                    .map(|owner| (owner, crate::OwnedKind::Profile)),
            );
            Ok(owned)
        })
    }
}

impl ClientLeaveBackend for SystemClientLeave {
    fn owned_addresses(&self, network: NetworkId) -> BackendFuture<'_, Vec<InterfaceAddress>> {
        Box::pin(async move {
            Ok(self
                .network_manager
                .addresses()
                .await?
                .into_iter()
                .filter(|address| address.owner == network)
                .collect())
        })
    }

    fn owned_profile_interfaces(
        &self,
        network: NetworkId,
    ) -> BackendFuture<'_, Vec<NetworkInterfaceHandle>> {
        Box::pin(async move {
            Ok(self
                .network_manager
                .network_connections()
                .await?
                .into_iter()
                .filter(|connection| connection.owner == Some(network))
                .filter_map(|connection| connection.interface)
                .collect())
        })
    }

    fn remove_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()> {
        self.network_manager.remove_address(address)
    }

    fn remove_owned_interface(
        &self,
        network: NetworkId,
        interface: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, ()> {
        self.network_manager
            .remove_owned_interface(network, interface)
    }

    fn observe_panu(&self, peer: PeerHandle) -> BackendFuture<'_, Option<PanAttachment>> {
        Box::pin(async move { self.bluez()?.observe_panu(&peer).await })
    }

    fn panu_device_present(&self, peer: PeerHandle) -> BackendFuture<'_, bool> {
        Box::pin(async move { self.bluez()?.panu_device_present(&peer).await })
    }

    fn bluetooth_adapter_present(&self) -> BackendFuture<'_, bool> {
        Box::pin(async move { Ok(!self.bluez()?.adapters().await?.is_empty()) })
    }

    fn disconnect_panu(&self, expected: PanAttachment) -> BackendFuture<'_, ()> {
        Box::pin(async move { self.bluez()?.disconnect_matching_panu(&expected).await })
    }

    fn disconnect_bridged_clients(
        &self,
        interface: NetworkInterfaceHandle,
    ) -> BackendFuture<'_, usize> {
        Box::pin(
            async move { disconnect_host_clients(&interface, self.bluez.as_ref(), None).await },
        )
    }

    fn remove_owned_panu(&self, network: NetworkId) -> BackendFuture<'_, ()> {
        Box::pin(async move { self.network_manager.remove_owned_panu(network).await })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use blueroute_core::{CoreError, ErrorKind, IpPrefix};

    use super::*;

    fn net() -> NetworkId {
        NetworkId::from_bytes([0x41; 16])
    }

    fn other() -> NetworkId {
        NetworkId::from_bytes([0x42; 16])
    }

    fn iface(name: &str) -> NetworkInterfaceHandle {
        NetworkInterfaceHandle::new(name).unwrap()
    }

    fn host() -> PeerHandle {
        PeerHandle::new("/org/bluez/hci0/dev_AA_00_00_00_00_01").unwrap()
    }

    fn address(owner: NetworkId, name: &str) -> InterfaceAddress {
        InterfaceAddress {
            interface: iface(name),
            prefix: IpPrefix::new("192.168.77.2".parse().unwrap(), 24).unwrap(),
            owner,
        }
    }

    fn attachment(name: &str, role: PanRole, peer: Option<PeerHandle>) -> PanAttachment {
        PanAttachment {
            role,
            interface: iface(name),
            peer,
        }
    }

    #[derive(Default)]
    struct State {
        addresses: Vec<InterfaceAddress>,
        profiles: Vec<(NetworkId, NetworkInterfaceHandle)>,
        panu: Option<PanAttachment>,
        /// Bridges with clients bridged in.
        bridged: Vec<NetworkInterfaceHandle>,
        /// Owners of PANU profiles (RIG-05).
        panu_profiles: Vec<NetworkId>,
        calls: Vec<String>,
        fail_address_removal: bool,
        fail_client_disconnect: bool,
        /// BlueZ has no object for the host device (unpaired, adapter gone).
        host_device_missing: bool,
        /// BlueZ lists no adapter at all.
        no_adapter: bool,
        /// BlueZ cannot be asked at all.
        bluez_unavailable: bool,
    }

    fn unavailable() -> CoreError {
        CoreError::new(ErrorKind::BluezUnavailable, "injected BlueZ outage")
    }

    #[derive(Default)]
    struct Fake(Mutex<State>);

    impl Fake {
        fn with(build: impl FnOnce(&mut State)) -> Self {
            let fake = Self::default();
            build(&mut fake.0.lock().unwrap());
            fake
        }

        fn calls(&self) -> Vec<String> {
            self.0.lock().unwrap().calls.clone()
        }
    }

    impl ClientLeaveBackend for Fake {
        fn owned_addresses(&self, _network: NetworkId) -> BackendFuture<'_, Vec<InterfaceAddress>> {
            // Deliberately unfiltered: the code under test must not trust the backend's filter.
            Box::pin(async move { Ok(self.0.lock().unwrap().addresses.clone()) })
        }

        fn owned_profile_interfaces(
            &self,
            network: NetworkId,
        ) -> BackendFuture<'_, Vec<NetworkInterfaceHandle>> {
            Box::pin(async move {
                Ok(self
                    .0
                    .lock()
                    .unwrap()
                    .profiles
                    .iter()
                    .filter(|(owner, _)| *owner == network)
                    .map(|(_, interface)| interface.clone())
                    .collect())
            })
        }

        fn remove_address(&self, address: InterfaceAddress) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                let mut state = self.0.lock().unwrap();
                if state.fail_address_removal {
                    return Err(CoreError::new(
                        ErrorKind::NetworkBackendUnavailable,
                        "injected address removal failure",
                    ));
                }
                state
                    .calls
                    .push(format!("remove_address {}", address.interface.as_str()));
                state.addresses.retain(|existing| existing != &address);
                Ok(())
            })
        }

        fn remove_owned_interface(
            &self,
            network: NetworkId,
            interface: NetworkInterfaceHandle,
        ) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                let mut state = self.0.lock().unwrap();
                state
                    .calls
                    .push(format!("remove_profile {}", interface.as_str()));
                state
                    .profiles
                    .retain(|(owner, existing)| !(*owner == network && existing == &interface));
                Ok(())
            })
        }

        fn panu_device_present(&self, _peer: PeerHandle) -> BackendFuture<'_, bool> {
            Box::pin(async move {
                let state = self.0.lock().unwrap();
                if state.bluez_unavailable {
                    return Err(unavailable());
                }
                Ok(!state.host_device_missing)
            })
        }

        fn bluetooth_adapter_present(&self) -> BackendFuture<'_, bool> {
            Box::pin(async move {
                let state = self.0.lock().unwrap();
                if state.bluez_unavailable {
                    return Err(unavailable());
                }
                Ok(!state.no_adapter)
            })
        }

        fn observe_panu(&self, _peer: PeerHandle) -> BackendFuture<'_, Option<PanAttachment>> {
            Box::pin(async move {
                let state = self.0.lock().unwrap();
                if state.bluez_unavailable {
                    return Err(unavailable());
                }
                Ok(state.panu.clone())
            })
        }

        fn disconnect_panu(&self, expected: PanAttachment) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                let mut state = self.0.lock().unwrap();
                state
                    .calls
                    .push(format!("disconnect {}", expected.interface.as_str()));
                state.panu = None;
                Ok(())
            })
        }

        fn disconnect_bridged_clients(
            &self,
            interface: NetworkInterfaceHandle,
        ) -> BackendFuture<'_, usize> {
            Box::pin(async move {
                let mut state = self.0.lock().unwrap();
                if !state.bridged.contains(&interface) {
                    return Ok(0);
                }
                if state.fail_client_disconnect {
                    return Err(CoreError::new(
                        ErrorKind::PanFailure,
                        "injected client disconnect failure",
                    ));
                }
                state
                    .calls
                    .push(format!("disconnect_clients {}", interface.as_str()));
                state.bridged.retain(|bridge| bridge != &interface);
                Ok(1)
            })
        }

        fn remove_owned_panu(&self, network: NetworkId) -> BackendFuture<'_, ()> {
            Box::pin(async move {
                let mut state = self.0.lock().unwrap();
                if state.panu_profiles.contains(&network) {
                    state.calls.push("remove_panu_profile".to_owned());
                    state.panu_profiles.retain(|owner| *owner != network);
                }
                Ok(())
            })
        }
    }

    fn run(
        fake: &Fake,
        retained: Option<&PanAttachment>,
        hint: Option<&PeerHandle>,
    ) -> Result<(), CoreError> {
        futures_lite::future::block_on(leave_observed(fake, net(), retained, hint))
    }

    #[test]
    fn nothing_present_is_a_clean_no_op() {
        let fake = Fake::default();
        run(&fake, None, Some(&host())).unwrap();
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn after_a_restart_the_hint_and_ownership_find_and_remove_everything_link_first() {
        let fake = Fake::with(|state| {
            state.addresses.push(address(net(), "bnep0"));
            state.profiles.push((net(), iface("bnep0")));
            state.panu = Some(attachment("bnep0", PanRole::Panu, Some(host())));
        });
        run(&fake, None, Some(&host())).unwrap();
        assert_eq!(
            fake.calls(),
            [
                "disconnect bnep0",
                "remove_address bnep0",
                "remove_profile bnep0"
            ]
        );
    }

    #[test]
    fn a_link_not_on_an_owned_interface_is_foreign_and_left_alone() {
        let fake = Fake::with(|state| {
            state.addresses.push(address(net(), "bnep0"));
            state.panu = Some(attachment("bnep9", PanRole::Panu, Some(host())));
        });
        run(&fake, None, Some(&host())).unwrap();
        assert_eq!(
            fake.calls(),
            ["remove_address bnep0", "remove_profile bnep0"]
        );
        assert!(fake.0.lock().unwrap().panu.is_some());
    }

    #[test]
    fn a_link_to_another_device_or_with_another_role_is_never_disconnected() {
        for live in [
            attachment(
                "bnep0",
                PanRole::Panu,
                Some(PeerHandle::new("/org/bluez/hci0/dev_BB").unwrap()),
            ),
            attachment("bnep0", PanRole::Nap, Some(host())),
            attachment("bnep0", PanRole::Panu, None),
        ] {
            let fake = Fake::with(|state| {
                state.addresses.push(address(net(), "bnep0"));
                state.panu = Some(live);
            });
            run(&fake, None, Some(&host())).unwrap();
            assert_eq!(
                fake.calls(),
                ["remove_address bnep0", "remove_profile bnep0"]
            );
        }
    }

    #[test]
    fn the_exact_retained_attachment_proves_ownership_without_any_profile() {
        let link = attachment("bnep0", PanRole::Panu, Some(host()));
        let fake = Fake::with(|state| state.panu = Some(link.clone()));
        run(&fake, Some(&link), None).unwrap();
        assert_eq!(fake.calls(), ["disconnect bnep0"]);
    }

    #[test]
    fn a_replacement_link_without_ownership_is_not_disconnected() {
        let retained = attachment("bnep0", PanRole::Panu, Some(host()));
        let replacement = attachment("bnep5", PanRole::Panu, Some(host()));
        let fake = Fake::with(|state| state.panu = Some(replacement));
        run(&fake, Some(&retained), None).unwrap();
        assert!(fake.calls().is_empty());
    }

    #[test]
    fn foreign_addresses_and_profiles_are_never_touched() {
        let fake = Fake::with(|state| {
            state.addresses.push(address(other(), "bnep3"));
            state.profiles.push((other(), iface("bnep3")));
            state.addresses.push(address(net(), "bnep0"));
        });
        run(&fake, None, None).unwrap();
        assert_eq!(
            fake.calls(),
            ["remove_address bnep0", "remove_profile bnep0"]
        );
        let state = fake.0.lock().unwrap();
        assert_eq!(state.addresses, [address(other(), "bnep3")]);
        assert_eq!(state.profiles, [(other(), iface("bnep3"))]);
    }

    #[test]
    fn an_owned_profile_without_a_link_or_address_is_still_removed() {
        let fake = Fake::with(|state| state.profiles.push((net(), iface("bnep0"))));
        run(&fake, None, Some(&host())).unwrap();
        assert_eq!(fake.calls(), ["remove_profile bnep0"]);
    }

    #[test]
    fn a_failure_midway_is_retryable_and_the_second_attempt_finishes_the_job() {
        let fake = Fake::with(|state| {
            state.addresses.push(address(net(), "bnep0"));
            state.profiles.push((net(), iface("bnep0")));
            state.panu = Some(attachment("bnep0", PanRole::Panu, Some(host())));
            state.fail_address_removal = true;
        });
        let error = run(&fake, None, Some(&host())).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::NetworkBackendUnavailable);
        // The link was already disconnected while ownership was still provable.
        assert_eq!(fake.calls(), ["disconnect bnep0"]);
        fake.0.lock().unwrap().fail_address_removal = false;
        run(&fake, None, Some(&host())).unwrap();
        let state = fake.0.lock().unwrap();
        assert!(state.addresses.is_empty() && state.profiles.is_empty() && state.panu.is_none());
    }

    fn run_client(
        fake: &Fake,
        retained: Option<&PanAttachment>,
        hint: Option<&PeerHandle>,
    ) -> Result<(), CoreError> {
        futures_lite::future::block_on(leave_client_observed(fake, net(), retained, hint))
    }

    /// Owned NetworkManager state (the ownership proof) for a client, with no link yet.
    fn owned_client_state(state: &mut State) {
        state.addresses.push(address(net(), "bnep0"));
        state.profiles.push((net(), iface("bnep0")));
        state.panu_profiles = vec![net()];
    }

    /// Nothing was deleted: the proof for a retry is all still there.
    fn proof_retained(fake: &Fake) {
        let state = fake.0.lock().unwrap();
        assert_eq!(state.addresses, [address(net(), "bnep0")]);
        assert_eq!(state.profiles, [(net(), iface("bnep0"))]);
        assert_eq!(state.panu_profiles, vec![net()]);
    }

    #[test]
    fn br_06_restart_with_no_handle_and_no_host_hint_fails_and_keeps_the_proof() {
        // Missing or corrupt record both reach leave as "no hint".
        let fake = Fake::with(|state| {
            owned_client_state(state);
            state.panu = Some(attachment("bnep0", PanRole::Panu, Some(host())));
        });
        let error = run_client(&fake, None, None).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert!(fake.calls().is_empty());
        proof_retained(&fake);
        assert!(fake.0.lock().unwrap().panu.is_some());
        // The lenient leave (host cleanup, removal) is unchanged.
        run(&fake, None, None).unwrap();
    }

    #[test]
    fn br_06_a_retained_handle_names_the_host_without_any_record() {
        let link = attachment("bnep0", PanRole::Panu, Some(host()));
        let fake = Fake::with(|state| {
            owned_client_state(state);
            state.panu = Some(link.clone());
        });
        run_client(&fake, Some(&link), None).unwrap();
        assert_eq!(fake.calls()[0], "disconnect bnep0");
        assert!(fake.0.lock().unwrap().profiles.is_empty());
    }

    #[test]
    fn an_unpaired_host_or_a_missing_adapter_counts_as_the_link_being_gone() {
        // BlueZ has no object for the recorded host device: it was unpaired or its adapter is
        // gone, so nothing can be connected to it and leave completes (decision 2026-12-12).
        let fake = Fake::with(|state| {
            owned_client_state(state);
            state.host_device_missing = true;
        });
        run_client(&fake, None, Some(&host())).unwrap();
        assert!(
            !fake
                .calls()
                .iter()
                .any(|call| call.starts_with("disconnect"))
        );
        let state = fake.0.lock().unwrap();
        assert!(state.addresses.is_empty() && state.profiles.is_empty());
        assert!(state.panu_profiles.is_empty());
    }

    #[test]
    fn with_no_host_record_and_no_adapter_at_all_leave_completes() {
        let fake = Fake::with(|state| {
            owned_client_state(state);
            state.no_adapter = true;
        });
        run_client(&fake, None, None).unwrap();
        let state = fake.0.lock().unwrap();
        assert!(state.addresses.is_empty() && state.profiles.is_empty());
        assert!(state.panu_profiles.is_empty());
    }

    #[test]
    fn br_06_unavailable_bluez_fails_and_is_distinct_from_a_conclusive_absence() {
        let fake = Fake::with(|state| {
            owned_client_state(state);
            state.bluez_unavailable = true;
        });
        let error = run_client(&fake, None, Some(&host())).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::BluezUnavailable);
        assert!(fake.calls().is_empty());
        proof_retained(&fake);
        // Once BlueZ answers "present, no link", the very same state is conclusively absent.
        fake.0.lock().unwrap().bluez_unavailable = false;
        run_client(&fake, None, Some(&host())).unwrap();
        assert!(fake.0.lock().unwrap().panu_profiles.is_empty());
    }

    #[test]
    fn br_06_a_live_link_without_surviving_networkmanager_proof_is_not_declared_gone() {
        // The profile and address are gone (partial NetworkManager state), so nothing proves the
        // live link is ours: it is neither disconnected nor treated as absent.
        let fake = Fake::with(|state| {
            state.panu = Some(attachment("bnep0", PanRole::Panu, Some(host())));
            state.panu_profiles = vec![net()];
        });
        let error = run_client(&fake, None, Some(&host())).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert!(fake.calls().is_empty());
        assert!(fake.0.lock().unwrap().panu.is_some());
        assert_eq!(fake.0.lock().unwrap().panu_profiles, vec![net()]);
    }

    #[test]
    fn br_06_proven_absent_and_successfully_disconnected_both_complete_and_repeat_cleanly() {
        // Proven absent: BlueZ has the host and shows no link.
        let absent = Fake::with(owned_client_state);
        run_client(&absent, None, Some(&host())).unwrap();
        assert!(absent.0.lock().unwrap().panu_profiles.is_empty());
        // Repeated leave finds nothing and still succeeds.
        run_client(&absent, None, Some(&host())).unwrap();
        // Disconnected then observed gone.
        let connected = Fake::with(|state| {
            owned_client_state(state);
            state.panu = Some(attachment("bnep0", PanRole::Panu, Some(host())));
        });
        run_client(&connected, None, Some(&host())).unwrap();
        assert_eq!(
            connected.calls(),
            [
                "disconnect bnep0",
                "remove_address bnep0",
                "remove_profile bnep0",
                "remove_panu_profile"
            ]
        );
        run_client(&connected, None, Some(&host())).unwrap();
    }

    #[test]
    fn br_06_after_a_partial_teardown_the_retry_still_needs_a_conclusive_observation() {
        let fake = Fake::with(|state| {
            owned_client_state(state);
            state.panu = Some(attachment("bnep0", PanRole::Panu, Some(host())));
            state.fail_address_removal = true;
        });
        run_client(&fake, None, Some(&host())).unwrap_err();
        proof_retained(&fake);
        assert!(fake.0.lock().unwrap().panu.is_none());
        // BlueZ now cannot be asked: the link looks gone, but that is not an observation.
        {
            let mut state = fake.0.lock().unwrap();
            state.fail_address_removal = false;
            state.bluez_unavailable = true;
        }
        run_client(&fake, None, Some(&host())).unwrap_err();
        proof_retained(&fake);
        fake.0.lock().unwrap().bluez_unavailable = false;
        run_client(&fake, None, Some(&host())).unwrap();
        assert!(fake.0.lock().unwrap().panu_profiles.is_empty());
    }

    #[test]
    fn rig_05_the_networks_panu_profile_goes_last_and_no_other_networks() {
        // NetworkManager made the link: the owned address on its interface is the proof.
        let fake = Fake::with(|state| {
            state.addresses.push(address(net(), "enx0"));
            state.panu = Some(attachment("enx0", PanRole::Panu, Some(host())));
            state.panu_profiles = vec![net(), other()];
        });
        run(&fake, None, Some(&host())).unwrap();
        assert_eq!(
            fake.calls(),
            [
                "disconnect enx0",
                "remove_address enx0",
                "remove_profile enx0",
                "remove_panu_profile"
            ]
        );
        assert_eq!(fake.0.lock().unwrap().panu_profiles, vec![other()]);
    }

    #[test]
    fn rig_05_a_failed_leave_keeps_the_panu_profile_for_the_retry() {
        let fake = Fake::with(|state| {
            state.addresses.push(address(net(), "enx0"));
            state.panu_profiles = vec![net()];
            state.fail_address_removal = true;
        });
        run(&fake, None, Some(&host())).unwrap_err();
        assert_eq!(fake.0.lock().unwrap().panu_profiles, vec![net()]);
        fake.0.lock().unwrap().fail_address_removal = false;
        run(&fake, None, Some(&host())).unwrap();
        assert!(fake.0.lock().unwrap().panu_profiles.is_empty());
    }

    #[test]
    fn host_cleanup_disconnects_clients_of_an_owned_bridge_before_removing_it() {
        let fake = Fake::with(|state| {
            state.addresses = vec![address(net(), "brbr0")];
            state.profiles = vec![(net(), iface("brbr0")), (other(), iface("brother"))];
            state.bridged = vec![iface("brbr0"), iface("brother")];
        });
        futures_lite::future::block_on(remove_owned_network_state(&fake, net())).unwrap();
        assert_eq!(
            fake.calls(),
            [
                "disconnect_clients brbr0",
                "remove_address brbr0",
                "remove_profile brbr0"
            ]
        );
        // Another network's bridge keeps its clients.
        assert_eq!(fake.0.lock().unwrap().bridged, vec![iface("brother")]);
    }

    #[test]
    fn a_client_that_cannot_be_disconnected_keeps_the_bridge_as_proof() {
        let fake = Fake::with(|state| {
            state.addresses = vec![address(net(), "brbr0")];
            state.profiles = vec![(net(), iface("brbr0"))];
            state.bridged = vec![iface("brbr0")];
            state.fail_client_disconnect = true;
        });
        let error =
            futures_lite::future::block_on(remove_owned_network_state(&fake, net())).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert!(fake.calls().is_empty());
        fake.0.lock().unwrap().fail_client_disconnect = false;
        futures_lite::future::block_on(remove_owned_network_state(&fake, net())).unwrap();
        assert_eq!(fake.calls().len(), 3);
    }

    #[test]
    fn host_cleanup_after_a_restart_removes_only_owned_state_and_never_touches_bluetooth() {
        let fake = Fake::with(|state| {
            state.addresses = vec![address(net(), "brbr0"), address(other(), "brother")];
            state.profiles = vec![(net(), iface("brbr0")), (other(), iface("brother"))];
            // A live PANU link exists, but host cleanup never looks at Bluetooth.
            state.panu = Some(attachment("bnep0", PanRole::Panu, Some(host())));
        });
        futures_lite::future::block_on(remove_owned_network_state(&fake, net())).unwrap();
        assert_eq!(
            fake.calls(),
            ["remove_address brbr0", "remove_profile brbr0"]
        );
        let state = fake.0.lock().unwrap();
        assert_eq!(state.addresses, vec![address(other(), "brother")]);
        assert_eq!(state.profiles, vec![(other(), iface("brother"))]);
        assert!(state.panu.is_some());
        drop(state);
        // Idempotent: a second run (a retried leave) finds nothing of ours.
        futures_lite::future::block_on(remove_owned_network_state(&fake, net())).unwrap();
        assert_eq!(fake.calls().len(), 2);
    }

    /// RIG-02 teardown order: BlueZ first, every client tried, and a client BlueZ failed to drop
    /// keeps its kernel session so a retry still finds it bridged in.
    mod host_clients {
        use blueroute_linux::{BNEP_ROLE_NAP, BnepSession};

        use super::*;

        const A: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];
        const B: [u8; 6] = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60];

        /// One shared log of kernel and BlueZ calls, in order.
        #[derive(Default)]
        struct World {
            sessions: Mutex<Vec<BnepSession>>,
            log: Mutex<Vec<String>>,
            bluez_refuses: Mutex<Vec<&'static str>>,
        }

        impl BnepControl for World {
            fn bridge_ports(
                &self,
                _bridge: &NetworkInterfaceHandle,
            ) -> Result<Vec<String>, CoreError> {
                Ok(self
                    .sessions
                    .lock()
                    .unwrap()
                    .iter()
                    .map(|session| session.interface.clone())
                    .collect())
            }

            fn port_adapter(&self, _port: &str) -> Result<String, CoreError> {
                Ok("hci0".to_owned())
            }

            fn port_master(&self, _port: &str) -> Result<Option<String>, CoreError> {
                // Every session here is bridged into this network's bridge.
                Ok(Some("brb-stand-in".to_owned()))
            }

            fn sessions(&self) -> Result<Vec<BnepSession>, CoreError> {
                Ok(self.sessions.lock().unwrap().clone())
            }

            fn disconnect(&self, peer: [u8; 6]) -> Result<(), CoreError> {
                self.log
                    .lock()
                    .unwrap()
                    .push(format!("kernel {:02X}", peer[0]));
                self.sessions
                    .lock()
                    .unwrap()
                    .retain(|session| session.peer != peer);
                Ok(())
            }
        }

        impl DeviceDisconnect for World {
            fn disconnect_device<'a>(&'a self, device: &'a PeerHandle) -> BackendFuture<'a, ()> {
                Box::pin(async move {
                    let path = device.as_str();
                    let short = &path[path.len() - 17..path.len() - 15];
                    self.log.lock().unwrap().push(format!("bluez {short}"));
                    if self
                        .bluez_refuses
                        .lock()
                        .unwrap()
                        .iter()
                        .any(|p| path.ends_with(p))
                    {
                        return Err(CoreError::new(ErrorKind::PanFailure, "injected timeout"));
                    }
                    Ok(())
                })
            }
        }

        fn world() -> World {
            let session = |interface: &str, peer| BnepSession {
                interface: interface.to_owned(),
                peer,
                role: BNEP_ROLE_NAP,
            };
            World {
                sessions: Mutex::new(vec![session("enx1", A), session("enx2", B)]),
                ..World::default()
            }
        }

        fn run(world: &World, bluez: bool) -> Result<usize, CoreError> {
            let bridge = NetworkInterfaceHandle::new("brb-94bd7e05").unwrap();
            let bluez = bluez.then_some(world as &dyn DeviceDisconnect);
            futures_lite::future::block_on(disconnect_clients(world, &bridge, bluez, None))
        }

        #[test]
        fn bluez_drops_every_client_before_any_kernel_session_ends() {
            let world = world();
            assert_eq!(run(&world, true).unwrap(), 2);
            assert_eq!(
                *world.log.lock().unwrap(),
                ["bluez 02", "bluez 10", "kernel 02", "kernel 10"]
            );
            assert!(world.sessions.lock().unwrap().is_empty());
        }

        #[test]
        fn a_client_bluez_fails_to_drop_keeps_its_session_and_a_retry_finds_it() {
            let world = world();
            world
                .bluez_refuses
                .lock()
                .unwrap()
                .push("02_00_00_00_00_02");
            run(&world, true).unwrap_err();
            // The second client was still dropped; only it lost its kernel session.
            assert_eq!(
                *world.log.lock().unwrap(),
                ["bluez 02", "bluez 10", "kernel 10"]
            );
            assert_eq!(world.sessions.lock().unwrap().len(), 1);

            world.bluez_refuses.lock().unwrap().clear();
            world.log.lock().unwrap().clear();
            assert_eq!(run(&world, true).unwrap(), 1);
            assert_eq!(*world.log.lock().unwrap(), ["bluez 02", "kernel 02"]);
            assert!(world.sessions.lock().unwrap().is_empty());
        }

        fn run_owned(world: &World, ownership: &Fake) -> Result<usize, CoreError> {
            let bridge = NetworkInterfaceHandle::new("brb-94bd7e05").unwrap();
            futures_lite::future::block_on(disconnect_clients(
                world,
                &bridge,
                Some(world as &dyn DeviceDisconnect),
                Some((ownership as &dyn ClientLeaveBackend, net())),
            ))
        }

        /// BR-02: the host runtime only remembers the bridge's name. A foreign bridge that took
        /// the name over (no ownership, or another network's) must not have clients disconnected.
        #[test]
        fn a_replaced_foreign_bridge_gets_no_client_disconnect() {
            for foreign in [
                Fake::default(),
                Fake::with(|state| {
                    state.addresses = vec![address(other(), "brb-94bd7e05")];
                    state.profiles = vec![(other(), iface("brb-94bd7e05"))];
                }),
            ] {
                let world = world();
                let error = run_owned(&world, &foreign).unwrap_err();
                assert_eq!(error.kind(), ErrorKind::InvalidState);
                assert!(
                    world.log.lock().unwrap().is_empty(),
                    "dispatched a disconnect"
                );
                assert_eq!(world.sessions.lock().unwrap().len(), 2);
            }
        }

        #[test]
        fn a_bridge_still_observed_as_ours_has_its_clients_disconnected() {
            for owned in [
                Fake::with(|state| state.profiles = vec![(net(), iface("brb-94bd7e05"))]),
                Fake::with(|state| state.addresses = vec![address(net(), "brb-94bd7e05")]),
            ] {
                let world = world();
                assert_eq!(run_owned(&world, &owned).unwrap(), 2);
                assert!(world.sessions.lock().unwrap().is_empty());
            }
        }

        #[test]
        fn without_bluetoothd_only_the_kernel_sessions_end() {
            let world = world();
            assert_eq!(run(&world, false).unwrap(), 2);
            assert_eq!(*world.log.lock().unwrap(), ["kernel 02", "kernel 10"]);
        }
    }
}
