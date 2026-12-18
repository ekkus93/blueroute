//! A joined client's PANU link, made and owned by NetworkManager (RIG-05).
//!
//! NetworkManager 1.52 never manages a Bluetooth PAN interface that BlueZ connected on someone
//! else's behalf, so an address cannot be put on such an interface. The client instead owns one
//! NetworkManager Bluetooth profile per network that names the host device and carries the
//! address; activating it makes NetworkManager connect PANU through BlueZ and configure the
//! interface, and deleting it disconnects. The profile carries the same ownership metadata as
//! every other BlueRoute profile, so cleanup stays scoped to the owning NetworkId.
//!
//! NetworkManager keeps a Bluetooth device for a paired host only while some profile names that
//! host, and drops it when the last such profile is deleted. After a leave or package removal
//! deleted the owned profile there may be no device at all, so the profile is created first and
//! the device is awaited afterwards (RIG-10).

use super::addresses::address_is_live;
use super::dbus::{
    device_proxy, network_error, network_manager_proxy, object_path, settings_connection_proxy,
    settings_proxy,
};
use super::inventory::{get_settings, list_connections, list_devices};
use super::ownership::{
    bd_address_text, is_panu_profile, panu_owned_settings, panu_profile_target, profile_owner,
    reject_foreign_active_connection,
};
use super::profile::update_profile;
use super::{
    ADD_CONNECTION2_BLOCK_AUTOCONNECT, ADD_CONNECTION2_TO_DISK, APPLY_TIMEOUT,
    DEVICE_TYPE_BLUETOOTH, NmSettings, PANU_ACTIVATE_TIMEOUT, RECONCILE_INTERVAL,
};
use crate::{InterfaceAddress, NetworkConnectionHandle, NetworkDevice, NetworkInterfaceHandle};
use async_io::Timer;
use blueroute_core::{CoreError, ErrorKind, IpPrefix, NetworkId};
use std::collections::HashMap;
use std::time::Instant;
use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

/// NetworkManager's `NM_DEVICE_STATE_ACTIVATED`.
const DEVICE_STATE_ACTIVATED: u32 = 100;

/// Activation attempts. NetworkManager 1.52 looks the PAN interface up by the name BlueZ
/// reported (`bnep0`), and loses when udev renames it first ("cannot find device bnep0"); the
/// attempt fails and the device returns to disconnected (RIG-09). Another attempt usually wins.
const PANU_ACTIVATION_ATTEMPTS: u32 = 3;

/// An owned PANU profile and the settings it was read with.
pub(super) struct PanuProfile {
    pub(super) path: String,
    pub(super) settings: NmSettings,
}

/// Every PANU profile owned by `owner`.
pub(super) async fn owned_panu_profiles(
    connection: &Connection,
    owner: NetworkId,
) -> Result<Vec<PanuProfile>, CoreError> {
    let paths: Vec<OwnedObjectPath> = settings_proxy(connection)
        .await?
        .call("ListConnections", &())
        .await
        .map_err(|error| {
            network_error(
                ErrorKind::NetworkBackendUnavailable,
                "failed to enumerate NetworkManager connection profiles",
                error,
            )
        })?;
    let mut profiles = Vec::new();
    for path in paths {
        let path = path.to_string();
        let settings = get_settings(connection, &path).await?;
        if profile_owner(&settings)? == Some(owner) && is_panu_profile(&settings) {
            profiles.push(PanuProfile { path, settings });
        }
    }
    Ok(profiles)
}

/// Connect this computer to `host` as a PANU client of `owner`'s network. Configure `address`
/// when supplied, and return the live interface once NetworkManager reports activation. On
/// any failure after the profile exists, the profile is removed again so nothing is stranded.
pub(super) async fn connect_owned_panu(
    connection: &Connection,
    owner: NetworkId,
    host: [u8; 6],
    address: Option<IpPrefix>,
) -> Result<NetworkInterfaceHandle, CoreError> {
    // Fail before creating anything when the host device already runs someone else's profile.
    if let Some(device) = find_bluetooth_device(connection, host).await? {
        reject_foreign_active_connection(connection, &device, owner).await?;
    }
    let wanted = panu_owned_settings(owner, host, address)?;
    let mut profiles = owned_panu_profiles(connection, owner).await?;
    let (path, changed) = match profiles.len() {
        0 => (add_profile(connection, &wanted).await?, false),
        1 => {
            let profile = profiles.remove(0);
            let changed = panu_profile_target(&profile.settings) != Some(host)
                || !same_ipv4(&profile.settings, &wanted);
            if changed {
                update_profile(connection, &profile.path, &wanted).await?;
            }
            (profile.path, changed)
        }
        count => {
            return Err(CoreError::with_diagnostic(
                ErrorKind::InvalidState,
                "several BlueRoute-owned PANU profiles exist for one network",
                format!("owner={owner} count={count}"),
            ));
        }
    };
    let connected = async {
        // The owned profile now names the host, so NetworkManager (re)creates its device for it.
        let device = wait_for_bluetooth_device(connection, host).await?;
        reject_foreign_active_connection(connection, &device, owner).await?;
        activate_and_wait(connection, &path, host, owner, address, changed).await
    };
    match connected.await {
        Ok(interface) => Ok(interface),
        Err(error) => match remove_owned_panu(connection, owner).await {
            Ok(()) => Err(error),
            Err(cleanup) => Err(CoreError::with_diagnostic(
                error.kind(),
                error.message(),
                format!("also failed to remove the BlueRoute PANU profile: {cleanup}"),
            )),
        },
    }
}

/// Delete every PANU profile `owner` owns, which also makes NetworkManager disconnect its link,
/// and wait until NetworkManager no longer lists them. Nothing owned means nothing to do.
pub(super) async fn remove_owned_panu(
    connection: &Connection,
    owner: NetworkId,
) -> Result<(), CoreError> {
    for profile in owned_panu_profiles(connection, owner).await? {
        settings_connection_proxy(connection, &profile.path)
            .await?
            .call::<_, _, ()>("Delete", &())
            .await
            .map_err(|error| {
                network_error(
                    ErrorKind::NetworkBackendUnavailable,
                    "failed to remove a BlueRoute-owned PANU profile",
                    error,
                )
            })?;
        wait_for_profile_absent(connection, &profile.path).await?;
    }
    Ok(())
}

/// The live interface of the device on which the profile at `path` is active, if it is.
pub(super) async fn active_panu_interface(
    connection: &Connection,
    path: &str,
) -> Result<Option<NetworkInterfaceHandle>, CoreError> {
    for device in list_devices(connection).await? {
        if device_type_is_bluetooth(&device) && device_runs(&device, path) {
            return ip_interface(connection, &device).await;
        }
    }
    Ok(None)
}

async fn add_profile(connection: &Connection, settings: &NmSettings) -> Result<String, CoreError> {
    let args: HashMap<String, OwnedValue> = HashMap::new();
    let flags = ADD_CONNECTION2_TO_DISK | ADD_CONNECTION2_BLOCK_AUTOCONNECT;
    let (path, _result): (OwnedObjectPath, HashMap<String, OwnedValue>) =
        settings_proxy(connection)
            .await?
            .call("AddConnection2", &(settings, flags, args))
            .await
            .map_err(|error| {
                network_error(
                    ErrorKind::NetworkBackendUnavailable,
                    "failed to create a BlueRoute-owned PANU profile",
                    error,
                )
            })?;
    Ok(path.to_string())
}

async fn activate_and_wait(
    connection: &Connection,
    path: &str,
    host: [u8; 6],
    owner: NetworkId,
    address: Option<IpPrefix>,
    changed: bool,
) -> Result<NetworkInterfaceHandle, CoreError> {
    let mut attempt = 1;
    loop {
        match activate_once(
            connection,
            path,
            host,
            owner,
            address,
            changed && attempt == 1,
        )
        .await
        {
            Ok(interface) => return Ok(interface),
            Err(Activation::Failed(_)) if attempt < PANU_ACTIVATION_ATTEMPTS => attempt += 1,
            Err(Activation::Failed(error) | Activation::Error(error)) => return Err(error),
        }
    }
}

enum Activation {
    /// NetworkManager tried and gave up; another attempt may succeed.
    Failed(CoreError),
    Error(CoreError),
}

impl From<CoreError> for Activation {
    fn from(error: CoreError) -> Self {
        Self::Error(error)
    }
}

/// Whether the owned address is on the PAN interface `device` carries right now.
async fn carries_address(
    connection: &Connection,
    device: &NetworkDevice,
    owner: NetworkId,
    address: Option<IpPrefix>,
) -> Result<bool, CoreError> {
    let Some(interface) = ip_interface(connection, device).await? else {
        return Ok(false);
    };
    let Some(address) = address else {
        return crate::kernel_address::has_no_kernel_ipv4_address(&interface);
    };
    address_is_live(
        connection,
        &InterfaceAddress {
            interface,
            prefix: address,
            owner,
        },
    )
    .await
}

async fn activate_once(
    connection: &Connection,
    path: &str,
    host: [u8; 6],
    owner: NetworkId,
    address: Option<IpPrefix>,
    changed: bool,
) -> Result<NetworkInterfaceHandle, Activation> {
    let device = bluetooth_device(connection, host).await?;
    // Already running our profile counts only with its address on the link: NetworkManager does
    // not put back an address removed by hand, but activating the profile again does (RIG-24).
    if changed
        || !device_runs(&device, path)
        || !carries_address(connection, &device, owner, address).await?
    {
        let connection_path = object_path(path)?;
        let device_path = object_path(device.handle.as_str())?;
        let root = object_path("/")?;
        let _active: OwnedObjectPath = network_manager_proxy(connection)
            .await?
            .call("ActivateConnection", &(connection_path, device_path, root))
            .await
            .map_err(|error| {
                network_error(
                    ErrorKind::PanFailure,
                    "NetworkManager refused to connect the BlueRoute PANU profile",
                    error,
                )
            })?;
    }
    let deadline = Instant::now() + PANU_ACTIVATE_TIMEOUT;
    loop {
        let device = bluetooth_device(connection, host).await?;
        if device_runs(&device, path)
            && device.state == DEVICE_STATE_ACTIVATED
            && let Some(interface) = ip_interface(connection, &device).await?
            && carries_address(connection, &device, owner, address).await?
        {
            return Ok(interface);
        }
        // Our activation is over (the device no longer runs the profile) without succeeding.
        if !device_runs(&device, path) {
            return Err(Activation::Failed(CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "NetworkManager failed to connect the BlueRoute PANU link",
                format!(
                    "host={} device-state={} profile={path}",
                    bd_address_text(host),
                    device.state
                ),
            )));
        }
        if Instant::now() >= deadline {
            return Err(Activation::Error(CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "NetworkManager did not connect the BlueRoute PANU link before the timeout",
                format!(
                    "host={} device-state={} profile={path}",
                    bd_address_text(host),
                    device.state
                ),
            )));
        }
        Timer::after(RECONCILE_INTERVAL).await;
    }
}

/// NetworkManager's Bluetooth device for the remote `host`, named by the host's address. There
/// is one only while the host is paired and some profile names it.
async fn find_bluetooth_device(
    connection: &Connection,
    host: [u8; 6],
) -> Result<Option<NetworkDevice>, CoreError> {
    let name = bd_address_text(host);
    Ok(list_devices(connection)
        .await?
        .into_iter()
        .find(|device| device_type_is_bluetooth(device) && device.interface.as_str() == name))
}

async fn bluetooth_device(
    connection: &Connection,
    host: [u8; 6],
) -> Result<NetworkDevice, CoreError> {
    find_bluetooth_device(connection, host)
        .await?
        .ok_or_else(|| no_bluetooth_device(host))
}

/// The device for `host`, waiting up to `APPLY_TIMEOUT` for NetworkManager to create it after
/// an owned profile started naming the host.
async fn wait_for_bluetooth_device(
    connection: &Connection,
    host: [u8; 6],
) -> Result<NetworkDevice, CoreError> {
    let deadline = Instant::now() + APPLY_TIMEOUT;
    loop {
        if let Some(device) = find_bluetooth_device(connection, host).await? {
            return Ok(device);
        }
        if Instant::now() >= deadline {
            return Err(no_bluetooth_device(host));
        }
        Timer::after(RECONCILE_INTERVAL).await;
    }
}

fn no_bluetooth_device(host: [u8; 6]) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::PanFailure,
        "NetworkManager has no Bluetooth device for the network host; is it paired?",
        format!("host={}", bd_address_text(host)),
    )
}

fn device_type_is_bluetooth(device: &NetworkDevice) -> bool {
    device.device_type == DEVICE_TYPE_BLUETOOTH
}

fn device_runs(device: &NetworkDevice, path: &str) -> bool {
    device
        .active_connection
        .as_ref()
        .map(NetworkConnectionHandle::as_str)
        == Some(path)
}

pub(super) async fn ip_interface(
    connection: &Connection,
    device: &NetworkDevice,
) -> Result<Option<NetworkInterfaceHandle>, CoreError> {
    let name: String = device_proxy(connection, device.handle.as_str())
        .await?
        .get_property("IpInterface")
        .await
        .map_err(|error| {
            network_error(
                ErrorKind::NetworkBackendUnavailable,
                "failed to read the interface of a NetworkManager Bluetooth device",
                error,
            )
        })?;
    if name.is_empty() {
        return Ok(None);
    }
    NetworkInterfaceHandle::new(name).map(Some)
}

fn same_ipv4(current: &NmSettings, wanted: &NmSettings) -> bool {
    ["method", "address-data"].into_iter().all(|key| {
        current
            .get(super::IPV4_SETTING)
            .and_then(|group| group.get(key))
            == wanted
                .get(super::IPV4_SETTING)
                .and_then(|group| group.get(key))
    })
}

async fn wait_for_profile_absent(connection: &Connection, path: &str) -> Result<(), CoreError> {
    let deadline = Instant::now() + APPLY_TIMEOUT;
    loop {
        if list_connections(connection)
            .await?
            .iter()
            .all(|profile| profile.handle.as_str() != path)
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(CoreError::with_diagnostic(
                ErrorKind::NetworkBackendUnavailable,
                "NetworkManager did not remove the BlueRoute PANU profile before the timeout",
                path,
            ));
        }
        Timer::after(RECONCILE_INTERVAL).await;
    }
}

#[cfg(test)]
mod tests {
    use super::super::ownership::{is_panu_profile, panu_owned_settings, panu_profile_target};
    use super::super::test_support::network;
    use super::super::{BLUETOOTH_SETTING, CONNECTION_SETTING, IPV4_SETTING, KIND_BRIDGE};
    use super::*;
    use crate::networkmanager::ownership::{base_owned_settings, profile_owner};

    const HOST: [u8; 6] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x02];

    fn prefix() -> IpPrefix {
        IpPrefix::new("10.201.166.2".parse().unwrap(), 24).unwrap()
    }

    #[test]
    fn a_panu_profile_names_its_host_and_carries_the_owned_address() {
        let settings = panu_owned_settings(network(7), HOST, Some(prefix())).unwrap();
        assert_eq!(profile_owner(&settings).unwrap(), Some(network(7)));
        assert!(is_panu_profile(&settings));
        assert_eq!(panu_profile_target(&settings), Some(HOST));
        let connection = &settings[CONNECTION_SETTING];
        assert_eq!(
            connection["type"],
            OwnedValue::try_from(zbus::zvariant::Value::from(BLUETOOTH_SETTING)).unwrap()
        );
        // Never brought up by NetworkManager on its own, never bound to an interface name
        // (NetworkManager chooses the PAN interface), never a default route.
        assert_eq!(connection["autoconnect"], OwnedValue::from(false));
        assert!(!connection.contains_key("interface-name"));
        let ipv4 = &settings[IPV4_SETTING];
        assert_eq!(ipv4["never-default"], OwnedValue::from(true));
        assert!(ipv4.contains_key("address-data"));
        assert_eq!(
            settings[BLUETOOTH_SETTING]["type"],
            OwnedValue::try_from(zbus::zvariant::Value::from("panu")).unwrap()
        );
    }

    #[test]
    fn the_profile_identity_is_stable_per_network_and_host() {
        let uuid = |settings: &NmSettings| settings[CONNECTION_SETTING]["uuid"].clone();
        let first = panu_owned_settings(network(7), HOST, Some(prefix())).unwrap();
        let again = panu_owned_settings(network(7), HOST, Some(prefix())).unwrap();
        let other_network = panu_owned_settings(network(8), HOST, Some(prefix())).unwrap();
        assert_eq!(uuid(&first), uuid(&again));
        assert_ne!(uuid(&first), uuid(&other_network));
    }

    #[test]
    fn switching_panu_to_a_carrier_disables_ipv4_without_changing_profile_ownership() {
        let owner = network(7);
        let with_ip = panu_owned_settings(owner, HOST, Some(prefix())).unwrap();
        let carrier = panu_owned_settings(owner, HOST, None).unwrap();
        assert_eq!(profile_owner(&carrier).unwrap(), Some(owner));
        assert_eq!(panu_profile_target(&carrier), Some(HOST));
        assert_eq!(
            &with_ip[CONNECTION_SETTING]["uuid"],
            &carrier[CONNECTION_SETTING]["uuid"]
        );
        let ipv4 = &carrier[IPV4_SETTING];
        assert_eq!(
            super::super::dbus::setting_string(ipv4, "method").unwrap(),
            "disabled"
        );
        assert!(!ipv4.contains_key("address-data"));
        assert!(!same_ipv4(&with_ip, &carrier));
        assert!(same_ipv4(&carrier, &carrier));
    }

    #[test]
    fn bridges_and_interfaces_are_not_panu_profiles() {
        let bridge = base_owned_settings(
            network(7),
            &crate::NetworkInterfaceHandle::new("brb-0").unwrap(),
            KIND_BRIDGE,
        )
        .unwrap();
        assert!(!is_panu_profile(&bridge));
        assert_eq!(panu_profile_target(&bridge), None);
    }

    #[test]
    fn owned_bridges_turn_stp_off_so_new_clients_forward_at_once() {
        let bridge = base_owned_settings(
            network(7),
            &crate::NetworkInterfaceHandle::new("brb-0").unwrap(),
            KIND_BRIDGE,
        )
        .unwrap();
        assert_eq!(bridge[KIND_BRIDGE]["stp"], OwnedValue::from(false));
    }

    #[test]
    fn host_addresses_print_as_networkmanager_names_bluetooth_devices() {
        assert_eq!(bd_address_text(HOST), "02:00:00:00:00:02");
    }
}
