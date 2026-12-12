//! Disconnecting the PANU clients bridged into a BlueRoute host's own bridge (RIG-02).
//!
//! BlueZ 5.82 never records the NAP sessions it accepts: `bnep_setup()` in
//! `profiles/network/server.c` hands each one to the kernel and then drops it, so unregistering
//! the NAP (or the daemon's D-Bus connection closing) disconnects nobody. A client stays attached
//! to a link that no longer leads anywhere. The rig showed this on the first physical removal.
//!
//! So a host disconnects its clients itself. The kernel's BNEP control socket names each
//! session's network interface and peer address exactly (`BNEPGETCONNLIST`); only NAP sessions
//! whose interface is a port of the network's own bridge are this network's, so a session
//! BlueRoute did not accept (a PANU link of this computer, another NAP's client) is never
//! touched. `BNEPCONNDEL` ends each of those sessions, which detaches it from the bridge at once.
//! That alone does not always drop the client: BlueZ also leaks its own handle on the session's
//! L2CAP channel. So while `bluetoothd` runs, the caller first lists the clients
//! ([`bridged_clients`]), disconnects each device through BlueZ
//! (`BluezBackend::disconnect_device`), and only then ends the kernel sessions of the clients
//! BlueZ dropped ([`end_client_sessions`]). A client BlueZ failed to drop keeps its session, so it
//! is still a port of the bridge and a retry finds it again. When `bluetoothd` is not running its
//! handle is gone with it, and ending the kernel session closes the channel.
//!
//! This module holds the workspace's only `unsafe` code: the two `ioctl` calls, whose
//! argument layouts are the kernel's fixed `struct bnep_connlist_req`, `struct bnep_conninfo`
//! and `struct bnep_conndel_req`.

use std::num::NonZeroU32;
use std::time::{Duration, Instant};

use async_io::Timer;
use blueroute_core::{CoreError, ErrorKind};
use rustix::ioctl::{Opcode, Updater, ioctl, opcode};
use rustix::net::{AddressFamily, Protocol, SocketType, socket};

use crate::{NetworkInterfaceHandle, PeerHandle};

/// `BTPROTO_BNEP`.
const BTPROTO_BNEP: u32 = 4;
/// `BNEPCONNDEL`: `_IOW('B', 201, int)`. The kernel ignores the encoded size.
const BNEPCONNDEL: Opcode = opcode::write::<i32>(b'B', 201);
/// `BNEPGETCONNLIST`: `_IOR('B', 210, int)`.
const BNEPGETCONNLIST: Opcode = opcode::read::<i32>(b'B', 210);
/// The NAP service class, the role BlueZ gives a session it accepted for a NAP server.
pub const BNEP_ROLE_NAP: u16 = 0x1116;
/// More sessions than any adapter carries; the kernel fills at most this many.
const MAX_SESSIONS: usize = 64;
/// How long ended sessions may take to disappear from the kernel's list.
const DISCONNECT_SETTLE: Duration = Duration::from_secs(3);
const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// `struct bnep_conninfo`.
#[repr(C)]
#[derive(Clone, Copy)]
struct ConnInfo {
    flags: u32,
    role: u16,
    state: u16,
    dst: [u8; 6],
    device: [u8; 16],
}

/// `struct bnep_connlist_req`.
#[repr(C)]
struct ConnListRequest {
    cnum: u32,
    ci: *mut ConnInfo,
}

/// `struct bnep_conndel_req`.
#[repr(C)]
struct ConnDelRequest {
    flags: u32,
    dst: [u8; 6],
}

/// One kernel BNEP session: its network interface, the peer's address and the session role.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BnepSession {
    pub interface: String,
    pub peer: [u8; 6],
    pub role: u16,
}

/// A client whose session [`disconnect_bridged_clients`] ended: its adapter and address.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BridgedClient {
    /// The local adapter, such as `hci0`.
    pub adapter: String,
    pub peer: [u8; 6],
}

impl BridgedClient {
    /// The client's BlueZ device object, such as `/org/bluez/hci0/dev_98_5F_41_11_AB_74`.
    pub fn device(&self) -> Result<PeerHandle, CoreError> {
        let address: Vec<String> = self.peer.iter().map(|byte| format!("{byte:02X}")).collect();
        PeerHandle::new(format!(
            "/org/bluez/{}/dev_{}",
            self.adapter,
            address.join("_")
        ))
    }
}

/// The system calls behind [`disconnect_bridged_clients`], fakeable so its decisions are tested
/// without a radio.
pub trait BnepControl: Send + Sync {
    /// The names of the interfaces enslaved to `bridge`; empty when it is not a bridge or is gone.
    fn bridge_ports(&self, bridge: &NetworkInterfaceHandle) -> Result<Vec<String>, CoreError>;
    /// The Bluetooth adapter a BNEP interface runs on, such as `hci0`.
    fn port_adapter(&self, port: &str) -> Result<String, CoreError>;
    /// Every BNEP session the kernel holds.
    fn sessions(&self) -> Result<Vec<BnepSession>, CoreError>;
    /// End the session with `peer`.
    fn disconnect(&self, peer: [u8; 6]) -> Result<(), CoreError>;
}

/// The kernel: sysfs for bridge ports, the BNEP control socket for sessions.
#[derive(Clone, Copy, Debug, Default)]
pub struct KernelBnep;

impl BnepControl for KernelBnep {
    fn bridge_ports(&self, bridge: &NetworkInterfaceHandle) -> Result<Vec<String>, CoreError> {
        let name = bridge.as_str();
        if !valid_interface_name(name) {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "the BlueRoute bridge name is not a valid interface name",
            ));
        }
        let directory = format!("/sys/class/net/{name}/brif");
        let entries = match std::fs::read_dir(&directory) {
            Ok(entries) => entries,
            // No such interface, or not a bridge: nothing is bridged into it.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => {
                return Err(CoreError::with_diagnostic(
                    ErrorKind::NetworkBackendUnavailable,
                    "the BlueRoute bridge ports could not be read",
                    error.to_string(),
                ));
            }
        };
        let mut ports = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::NetworkBackendUnavailable,
                    "the BlueRoute bridge ports could not be read",
                    error.to_string(),
                )
            })?;
            if let Some(port) = entry.file_name().to_str() {
                ports.push(port.to_owned());
            }
        }
        Ok(ports)
    }

    fn port_adapter(&self, port: &str) -> Result<String, CoreError> {
        let unavailable = |diagnostic: String| {
            CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "the Bluetooth adapter of a BlueRoute client link could not be read",
                diagnostic,
            )
        };
        if !valid_interface_name(port) {
            return Err(unavailable("invalid interface name".to_owned()));
        }
        // A BNEP interface's device is its ACL link, named `<adapter>:<handle>`.
        let link = std::fs::read_link(format!("/sys/class/net/{port}/device"))
            .map_err(|error| unavailable(error.to_string()))?;
        let name = link
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| unavailable("no link name".to_owned()))?;
        match name.split_once(':') {
            Some((adapter, _))
                if adapter.starts_with("hci")
                    && adapter[3..].bytes().all(|b| b.is_ascii_digit())
                    && adapter.len() > 3 =>
            {
                Ok(adapter.to_owned())
            }
            _ => Err(unavailable(format!("unexpected link {name}"))),
        }
    }

    fn sessions(&self) -> Result<Vec<BnepSession>, CoreError> {
        let control = bnep_socket()?;
        let mut infos = [ConnInfo {
            flags: 0,
            role: 0,
            state: 0,
            dst: [0; 6],
            device: [0; 16],
        }; MAX_SESSIONS];
        let mut request = ConnListRequest {
            cnum: MAX_SESSIONS as u32,
            ci: infos.as_mut_ptr(),
        };
        // SAFETY: BNEPGETCONNLIST reads a `struct bnep_connlist_req` and writes at most `cnum`
        // `struct bnep_conninfo` records to `ci`. `ConnListRequest` and `ConnInfo` have those
        // layouts, `ci` points at `MAX_SESSIONS` records that outlive the call, and the kernel
        // stores the number written back into `cnum`.
        #[allow(unsafe_code)]
        unsafe {
            ioctl(
                &control,
                Updater::<BNEPGETCONNLIST, ConnListRequest>::new(&mut request),
            )
        }
        .map_err(|errno| {
            CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "the kernel Bluetooth network sessions could not be listed",
                errno.to_string(),
            )
        })?;
        let count = (request.cnum as usize).min(MAX_SESSIONS);
        Ok(infos[..count]
            .iter()
            .map(|info| BnepSession {
                interface: c_name(&info.device),
                peer: info.dst,
                role: info.role,
            })
            .collect())
    }

    fn disconnect(&self, peer: [u8; 6]) -> Result<(), CoreError> {
        let control = bnep_socket()?;
        let mut request = ConnDelRequest {
            flags: 0,
            dst: peer,
        };
        // SAFETY: BNEPCONNDEL reads one `struct bnep_conndel_req`, which `ConnDelRequest`
        // matches, from memory that outlives the call. It writes nothing.
        #[allow(unsafe_code)]
        unsafe {
            ioctl(
                &control,
                Updater::<BNEPCONNDEL, ConnDelRequest>::new(&mut request),
            )
        }
        .map_err(|errno| {
            CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "a Bluetooth network client could not be disconnected",
                errno.to_string(),
            )
        })
    }
}

/// The clients whose NAP sessions are bridged into `bridge`: their adapters and addresses. Nothing
/// is changed. A session that ends on its own while it is being read is left out; any other
/// failure to read one is an error, so no client is silently skipped.
///
/// Call it after the NAP is unregistered, so no new client is bridged in meanwhile, and before
/// the bridge is removed, while its ports still prove which sessions are this network's.
pub fn bridged_clients(
    control: &dyn BnepControl,
    bridge: &NetworkInterfaceHandle,
) -> Result<Vec<BridgedClient>, CoreError> {
    let ports = control.bridge_ports(bridge)?;
    if ports.is_empty() {
        return Ok(Vec::new());
    }
    let ours =
        |session: &BnepSession| session.role == BNEP_ROLE_NAP && ports.contains(&session.interface);
    let targets: Vec<BnepSession> = control.sessions()?.into_iter().filter(ours).collect();
    let mut clients = Vec::with_capacity(targets.len());
    for session in &targets {
        match control.port_adapter(&session.interface) {
            Ok(adapter) => clients.push(BridgedClient {
                adapter,
                peer: session.peer,
            }),
            // Its interface went away with its session: the client left by itself.
            Err(_) if !nap_session_listed(control, session.peer)? => {}
            Err(error) => return Err(error),
        }
    }
    Ok(clients)
}

/// End the kernel NAP sessions of `clients` and wait until the kernel no longer lists them. Every
/// client is tried even when one fails; a session that is already gone counts as ended. Sessions
/// of any other peer, or with any other role, are never touched.
pub async fn end_client_sessions(
    control: &dyn BnepControl,
    clients: &[BridgedClient],
) -> Result<(), CoreError> {
    if clients.is_empty() {
        return Ok(());
    }
    let mut failures = Vec::new();
    for client in clients {
        if let Err(error) = control.disconnect(client.peer) {
            match nap_session_listed(control, client.peer) {
                // Gone between listing and ending it.
                Ok(false) => {}
                Ok(true) => failures.push(error.to_string()),
                Err(list_error) => failures.push(format!("{error}; {list_error}")),
            }
        }
    }
    let deadline = Instant::now() + DISCONNECT_SETTLE;
    loop {
        let remaining = control
            .sessions()?
            .into_iter()
            .filter(|session| {
                session.role == BNEP_ROLE_NAP
                    && clients.iter().any(|client| client.peer == session.peer)
            })
            .count();
        if remaining == 0 && failures.is_empty() {
            return Ok(());
        }
        if remaining == 0 || Instant::now() >= deadline {
            if remaining > 0 {
                failures.push(format!("{remaining} session(s) still listed"));
            }
            return Err(CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "a BlueRoute network client is still connected after disconnecting it",
                failures.join("; "),
            ));
        }
        Timer::after(POLL_INTERVAL).await;
    }
}

/// End every NAP session bridged into `bridge` ([`bridged_clients`], then
/// [`end_client_sessions`]). Returns the clients found. Used where `bluetoothd` is not running;
/// with it running, disconnect each client through BlueZ first (see the module docs).
pub async fn disconnect_bridged_clients(
    control: &dyn BnepControl,
    bridge: &NetworkInterfaceHandle,
) -> Result<Vec<BridgedClient>, CoreError> {
    let clients = bridged_clients(control, bridge)?;
    end_client_sessions(control, &clients).await?;
    Ok(clients)
}

fn nap_session_listed(control: &dyn BnepControl, peer: [u8; 6]) -> Result<bool, CoreError> {
    Ok(control
        .sessions()?
        .iter()
        .any(|session| session.role == BNEP_ROLE_NAP && session.peer == peer))
}

fn bnep_socket() -> Result<rustix::fd::OwnedFd, CoreError> {
    let protocol = Protocol::from_raw(NonZeroU32::new(BTPROTO_BNEP).expect("nonzero"));
    socket(AddressFamily::BLUETOOTH, SocketType::RAW, Some(protocol)).map_err(|errno| {
        CoreError::with_diagnostic(
            ErrorKind::PanFailure,
            "the kernel Bluetooth network control socket is unavailable",
            errno.to_string(),
        )
    })
}

/// A NUL-terminated kernel name as text.
fn c_name(raw: &[u8; 16]) -> String {
    let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).into_owned()
}

/// A Linux interface name that is safe to join into a sysfs path.
fn valid_interface_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 16
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'/' && byte != b':')
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    const CLIENT: [u8; 6] = [0x98, 0x5f, 0x41, 0x11, 0xab, 0x74];
    const OTHER: [u8; 6] = [0x74, 0x75, 0x48, 0xc5, 0x01, 0x38];

    fn bridge() -> NetworkInterfaceHandle {
        NetworkInterfaceHandle::new("brb-94bd7e05").unwrap()
    }

    fn session(interface: &str, peer: [u8; 6], role: u16) -> BnepSession {
        BnepSession {
            interface: interface.to_owned(),
            peer,
            role,
        }
    }

    /// The kernel as data. A disconnect removes the peer's session unless it is `stuck`. A peer
    /// in `leaves_while_read` ends its own session when its adapter is read; a peer in `refused`
    /// fails `BNEPCONNDEL` and keeps its session.
    #[derive(Default)]
    struct Fake {
        ports: Vec<String>,
        sessions: Mutex<Vec<BnepSession>>,
        disconnected: Mutex<Vec<[u8; 6]>>,
        stuck: bool,
        leaves_while_read: Vec<String>,
        refused: Vec<[u8; 6]>,
    }

    impl BnepControl for Fake {
        fn bridge_ports(&self, _bridge: &NetworkInterfaceHandle) -> Result<Vec<String>, CoreError> {
            Ok(self.ports.clone())
        }

        fn port_adapter(&self, port: &str) -> Result<String, CoreError> {
            if self.leaves_while_read.iter().any(|leaving| leaving == port) {
                self.sessions
                    .lock()
                    .unwrap()
                    .retain(|session| session.interface != port);
                return Err(CoreError::new(ErrorKind::PanFailure, "no such device"));
            }
            Ok("hci0".to_owned())
        }

        fn sessions(&self) -> Result<Vec<BnepSession>, CoreError> {
            Ok(self.sessions.lock().unwrap().clone())
        }

        fn disconnect(&self, peer: [u8; 6]) -> Result<(), CoreError> {
            self.disconnected.lock().unwrap().push(peer);
            if self.refused.contains(&peer) {
                return Err(CoreError::new(ErrorKind::PanFailure, "refused"));
            }
            if !self.sessions.lock().unwrap().iter().any(|s| s.peer == peer) {
                return Err(CoreError::new(ErrorKind::PanFailure, "no such session"));
            }
            if !self.stuck {
                self.sessions
                    .lock()
                    .unwrap()
                    .retain(|session| session.peer != peer);
            }
            Ok(())
        }
    }

    fn run(fake: &Fake) -> Result<Vec<BridgedClient>, CoreError> {
        futures_lite::future::block_on(disconnect_bridged_clients(fake, &bridge()))
    }

    #[test]
    fn only_nap_sessions_on_the_bridge_ports_are_ended_and_observed_gone() {
        let fake = Fake {
            ports: vec!["enx5076af6f41f3".to_owned()],
            sessions: Mutex::new(vec![
                session("enx5076af6f41f3", CLIENT, BNEP_ROLE_NAP),
                // This computer's own PANU link elsewhere: not a port of the bridge.
                session("bnep1", OTHER, 0x1115),
            ]),
            ..Fake::default()
        };
        let ended = run(&fake).unwrap();
        assert_eq!(
            ended,
            vec![BridgedClient {
                adapter: "hci0".to_owned(),
                peer: CLIENT
            }]
        );
        assert_eq!(
            ended[0].device().unwrap().as_str(),
            "/org/bluez/hci0/dev_98_5F_41_11_AB_74"
        );
        assert_eq!(*fake.disconnected.lock().unwrap(), vec![CLIENT]);
        assert_eq!(
            fake.sessions().unwrap(),
            vec![session("bnep1", OTHER, 0x1115)]
        );
    }

    #[test]
    fn a_session_with_another_role_on_a_bridge_port_is_left_alone() {
        let fake = Fake {
            ports: vec!["enx5076af6f41f3".to_owned()],
            sessions: Mutex::new(vec![session("enx5076af6f41f3", CLIENT, 0x1117)]),
            ..Fake::default()
        };
        assert!(run(&fake).unwrap().is_empty());
        assert!(fake.disconnected.lock().unwrap().is_empty());
    }

    #[test]
    fn a_bridge_without_ports_touches_no_session() {
        let fake = Fake {
            sessions: Mutex::new(vec![session("enx5076af6f41f3", CLIENT, BNEP_ROLE_NAP)]),
            ..Fake::default()
        };
        assert!(run(&fake).unwrap().is_empty());
        assert!(fake.disconnected.lock().unwrap().is_empty());
    }

    #[test]
    fn a_session_that_survives_the_disconnect_fails() {
        let fake = Fake {
            ports: vec!["enx5076af6f41f3".to_owned()],
            sessions: Mutex::new(vec![session("enx5076af6f41f3", CLIENT, BNEP_ROLE_NAP)]),
            stuck: true,
            ..Fake::default()
        };
        let error = run(&fake).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
    }

    const THIRD: [u8; 6] = [0x10, 0x20, 0x30, 0x40, 0x50, 0x60];

    #[test]
    fn a_client_that_leaves_mid_teardown_does_not_stop_the_others() {
        let fake = Fake {
            ports: vec!["enx1".to_owned(), "enx2".to_owned()],
            sessions: Mutex::new(vec![
                session("enx1", CLIENT, BNEP_ROLE_NAP),
                session("enx2", THIRD, BNEP_ROLE_NAP),
            ]),
            leaves_while_read: vec!["enx1".to_owned()],
            ..Fake::default()
        };
        let ended = run(&fake).unwrap();
        assert_eq!(
            ended.iter().map(|c| c.peer).collect::<Vec<_>>(),
            vec![THIRD]
        );
        assert!(fake.sessions().unwrap().is_empty());
    }

    #[test]
    fn an_already_ended_session_counts_as_ended() {
        let fake = Fake {
            sessions: Mutex::new(vec![session("enx2", THIRD, BNEP_ROLE_NAP)]),
            ..Fake::default()
        };
        let gone = BridgedClient {
            adapter: "hci0".to_owned(),
            peer: CLIENT,
        };
        let present = BridgedClient {
            adapter: "hci0".to_owned(),
            peer: THIRD,
        };
        futures_lite::future::block_on(end_client_sessions(&fake, &[gone, present])).unwrap();
        assert_eq!(*fake.disconnected.lock().unwrap(), vec![CLIENT, THIRD]);
        assert!(fake.sessions().unwrap().is_empty());
    }

    #[test]
    fn one_refused_session_does_not_stop_the_others_and_fails() {
        let fake = Fake {
            ports: vec!["enx1".to_owned(), "enx2".to_owned()],
            sessions: Mutex::new(vec![
                session("enx1", CLIENT, BNEP_ROLE_NAP),
                session("enx2", THIRD, BNEP_ROLE_NAP),
            ]),
            refused: vec![CLIENT],
            ..Fake::default()
        };
        let error = run(&fake).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert_eq!(*fake.disconnected.lock().unwrap(), vec![CLIENT, THIRD]);
        // The refused client is still a port's session, so a retry finds it.
        assert_eq!(
            fake.sessions().unwrap(),
            vec![session("enx1", CLIENT, BNEP_ROLE_NAP)]
        );
    }

    #[test]
    fn kernel_layouts_match_the_bnep_abi() {
        assert_eq!(std::mem::size_of::<ConnInfo>(), 32);
        assert_eq!(std::mem::offset_of!(ConnInfo, dst), 8);
        assert_eq!(std::mem::offset_of!(ConnInfo, device), 14);
        assert_eq!(std::mem::size_of::<ConnDelRequest>(), 12);
        assert_eq!(std::mem::offset_of!(ConnListRequest, ci), 8);
        assert_eq!(BNEPCONNDEL, 0x400442c9);
        assert_eq!(BNEPGETCONNLIST, 0x800442d2);
    }

    #[test]
    fn interface_names_that_could_leave_sysfs_are_refused() {
        for name in ["", ".", "..", "a/b", "../x", "a b", "brb-0123456789abcdef"] {
            assert!(!valid_interface_name(name), "{name:?}");
        }
        assert!(valid_interface_name("brb-94bd7e05"));
        assert!(
            KernelBnep
                .bridge_ports(&NetworkInterfaceHandle::new("../etc").unwrap())
                .is_err()
        );
    }

    #[test]
    fn kernel_names_stop_at_the_first_nul() {
        let mut raw = [0u8; 16];
        raw[..5].copy_from_slice(b"bnep0");
        assert_eq!(c_name(&raw), "bnep0");
        assert_eq!(c_name(b"enx5076af6f41f3\0"), "enx5076af6f41f3");
    }
}
