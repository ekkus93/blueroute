//! Attach a private MACVLAN to a verified, IPv4-free Ethernet carrier.

use std::fs::{File, Metadata};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::time::Duration;

use blueroute_core::{CoreError, ErrorKind};
use rustix::fd::OwnedFd;
use rustix::net::sockopt::{Timeout, set_socket_timeout};
use rustix::net::{RecvFlags, netdevice, recv};

use crate::kernel_address::{has_any_ipv4_address, has_ipv4_address};
use crate::route_netlink::{
    NETLINK_HEADER_LEN, align4, netlink_message, protocol_error, read_u16, read_u32, route_socket,
    send_exact,
};
use crate::{
    InterfaceAddress, KernelAddressBackend, LocalSegmentAttachment, NetworkInterfaceHandle,
};

pub(super) const THREAD_NETWORK_NAMESPACE: &str = "/proc/thread-self/ns/net";
const RTM_NEWLINK: u16 = 16;
const RTM_DELLINK: u16 = 17;
const RTM_GETLINK: u16 = 18;
const NLMSG_ERROR: u16 = 2;
const NLM_F_REQUEST: u16 = 1;
const NLM_F_ACK: u16 = 4;
const NLM_F_CREATE_EXCLUSIVE: u16 = 0x600;
const NLA_F_NESTED: u16 = 1 << 15;
const NLA_TYPE_MASK: u16 = 0x3fff;
const SEQUENCE: u32 = 1;
const IFINFO_LEN: usize = 16;
const ATTR_HEADER_LEN: usize = 4;
const ARPHRD_ETHER: u16 = 1;
const IFF_UP: u32 = 1;
const IFF_LOWER_UP: u32 = 1 << 16;
const IFLA_ADDRESS: u16 = 1;
const IFLA_IFNAME: u16 = 3;
const IFLA_LINK: u16 = 5;
const IFLA_LINKINFO: u16 = 18;
const IFLA_NET_NS_FD: u16 = 28;
const IFLA_INFO_KIND: u16 = 1;
const IFLA_INFO_DATA: u16 = 2;
const IFLA_MACVLAN_MODE: u16 = 1;
const MACVLAN_MODE_BRIDGE: u32 = 4;
const MACVLAN_KIND: &[u8] = b"macvlan\0";

/// A single-use observation of the PAN carrier and its original namespace.
///
/// The caller must independently verify that its BlueRoute-controlled PAN link or bridge owns
/// this interface. Obtain this handle in the carrier's namespace after its IPv4 configuration
/// has been removed. Provisioning rechecks the index, carrier, and IPv4 state before creation.
pub struct PanCarrier {
    socket: OwnedFd,
    namespace: Metadata,
    name: NetworkInterfaceHandle,
    index: u32,
    mac_address: [u8; 6],
    host_bridge: bool,
}

impl PanCarrier {
    pub fn observe(name: NetworkInterfaceHandle) -> Result<Self, CoreError> {
        Self::observe_kind(name, false)
    }

    /// An administered NAP bridge may have zero clients when its listener starts.
    pub fn observe_bridge(name: NetworkInterfaceHandle) -> Result<Self, CoreError> {
        Self::observe_kind(name, true)
    }

    fn observe_kind(name: NetworkInterfaceHandle, host_bridge: bool) -> Result<Self, CoreError> {
        let socket = link_socket()?;
        let index = find_index(&socket, &name)?.ok_or_else(|| {
            CoreError::new(ErrorKind::InvalidState, "PAN carrier interface is missing")
        })?;
        let mac_address = get_link(&socket, index)?
            .and_then(|link| link.address)
            .ok_or_else(|| {
                CoreError::new(
                    ErrorKind::InvalidState,
                    "PAN carrier has no Ethernet MAC address",
                )
            })?;
        let carrier = Self {
            socket,
            namespace: std::fs::metadata(THREAD_NETWORK_NAMESPACE).map_err(|error| {
                link_error("could not identify the PAN carrier namespace", error)
            })?,
            name,
            index,
            mac_address,
            host_bridge,
        };
        carrier.verify()?;
        Ok(carrier)
    }

    pub(super) const fn index(&self) -> u32 {
        self.index
    }

    pub(super) const fn is_host_bridge(&self) -> bool {
        self.host_bridge
    }

    pub(super) fn belongs_to(&self, namespace: &Metadata) -> bool {
        (self.namespace.dev(), self.namespace.ino()) == (namespace.dev(), namespace.ino())
    }

    fn is_current(&self, require_observed_mac: bool) -> Result<bool, CoreError> {
        if find_index(&self.socket, &self.name)? != Some(self.index)
            || !get_link(&self.socket, self.index)?.is_some_and(|link| {
                link.ethernet_up
                    && (if self.host_bridge {
                        link.bridge
                    } else {
                        link.carrier
                    })
                    && (!require_observed_mac || link.address == Some(self.mac_address))
            })
        {
            return Ok(false);
        }
        Ok(!has_any_ipv4_address(&self.socket, self.index)?)
    }

    fn verify(&self) -> Result<(), CoreError> {
        if self.is_current(true)? {
            Ok(())
        } else {
            Err(CoreError::new(
                ErrorKind::InvalidState,
                "PAN carrier is no longer the expected Layer 2 interface",
            ))
        }
    }
}

pub(super) struct MacvlanAttachment {
    pub(super) attachment: LocalSegmentAttachment,
    pub(super) carrier: PanCarrier,
    mac_address: [u8; 6],
    index: Option<u32>,
}

impl MacvlanAttachment {
    pub(super) fn new(
        attachment: LocalSegmentAttachment,
        carrier: PanCarrier,
    ) -> Result<Self, CoreError> {
        // Choose the address before creation so a lost acknowledgement can still be resolved
        // against the intended child. Linux does not apply IFLA_IFALIAS on link creation.
        let mut mac_address = [0; 6];
        File::open("/dev/urandom")
            .and_then(|mut file| file.read_exact(&mut mac_address))
            .map_err(|error| link_error("could not generate a local MACVLAN address", error))?;
        mac_address[0] = (mac_address[0] & 0xfc) | 0x02;
        Ok(Self {
            attachment,
            carrier,
            mac_address,
            index: None,
        })
    }

    pub(super) fn verify_name_available(&self) -> Result<(), CoreError> {
        let name = self.attachment.interface.as_str();
        if name.is_empty()
            || name.len() >= 16
            || matches!(name, "." | "..")
            || name.bytes().any(|byte| {
                // A percent sign lets the kernel allocate a different name from a pattern.
                matches!(byte, 0 | b'/' | b':' | b'%') || byte.is_ascii_whitespace()
            })
        {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "invalid isolated MACVLAN interface name",
            ));
        }
        if find_index(&link_socket()?, &self.attachment.interface)?.is_some() {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "isolated MACVLAN interface name is already occupied",
            ));
        }
        Ok(())
    }

    /// The child is created directly in the destination namespace. The request uses the
    /// source-namespace socket to select the parent but never changes the parent's address.
    pub(super) fn create(&mut self, namespace: &File) -> Result<(), CoreError> {
        self.carrier.verify()?;
        let socket = link_socket()?;
        let name = self.attachment.interface.as_str();
        let mut packet = link_request(RTM_NEWLINK, NLM_F_ACK | NLM_F_CREATE_EXCLUSIVE, 0);
        append_attr(&mut packet, IFLA_IFNAME, format!("{name}\0").as_bytes());
        append_attr(&mut packet, IFLA_LINK, &self.carrier.index.to_ne_bytes());
        append_attr(
            &mut packet,
            IFLA_NET_NS_FD,
            &namespace.as_raw_fd().to_ne_bytes(),
        );
        append_attr(&mut packet, IFLA_ADDRESS, &self.mac_address);
        let mut options = Vec::new();
        append_attr(
            &mut options,
            IFLA_MACVLAN_MODE,
            &MACVLAN_MODE_BRIDGE.to_ne_bytes(),
        );
        let mut info = Vec::new();
        append_attr(&mut info, IFLA_INFO_KIND, MACVLAN_KIND);
        append_attr(&mut info, IFLA_INFO_DATA | NLA_F_NESTED, &options);
        append_attr(&mut packet, IFLA_LINKINFO | NLA_F_NESTED, &info);
        mutate_link(&self.carrier.socket, packet)?;

        let index = self.present_index(&socket)?.ok_or_else(|| {
            CoreError::new(
                ErrorKind::InvalidState,
                "created isolated MACVLAN is missing",
            )
        })?;
        self.index = Some(index);
        let mut up = link_request(RTM_NEWLINK, NLM_F_ACK, index);
        up[24..28].copy_from_slice(&IFF_UP.to_ne_bytes());
        up[28..32].copy_from_slice(&IFF_UP.to_ne_bytes());
        mutate_link(&socket, up)?;
        if !get_link(&socket, index)?
            .is_some_and(|link| link.ethernet_up && (self.carrier.is_host_bridge() || link.carrier))
        {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "isolated MACVLAN is not ready",
            ));
        }
        KernelAddressBackend.ensure_panu_address(InterfaceAddress {
            interface: self.attachment.interface.clone(),
            prefix: self.attachment.address,
            owner: self.attachment.network,
        })?;
        Ok(())
    }

    pub(super) fn remove(&self) -> Result<(), CoreError> {
        let socket = link_socket()?;
        let Some(index) = self.present_index(&socket)? else {
            return Ok(());
        };
        match mutate_link(&socket, link_request(RTM_DELLINK, NLM_F_ACK, index)) {
            Ok(()) => Ok(()),
            Err(error) if self.present_index(&link_socket()?)?.is_some() => Err(error),
            Err(_) => Ok(()), // The kernel already removed the child, e.g. when the carrier went.
        }
    }

    /// Present, addressed and up. A PAN carrier also needs its carrier: no carrier means the
    /// link is down. A host bridge does not: with no client port, or after the last one left,
    /// the bridge and the MACVLAN on it report no carrier, which is the idle state of a hub and
    /// not a lost attachment. Treating it as lost made the running host's repair rebuild the
    /// MACVLAN every few seconds and orphan the control listener bound to the old one.
    pub(super) fn is_live(&self) -> Result<bool, CoreError> {
        self.is_ready(!self.carrier.is_host_bridge())
    }

    /// The child's kernel index now, if it exists. A rebuilt child has a new one, and a socket
    /// bound to the old child's device never hears the new one.
    pub(super) fn current_index(&self) -> Result<Option<u32>, CoreError> {
        self.present_index(&link_socket()?)
    }

    fn is_ready(&self, require_carrier: bool) -> Result<bool, CoreError> {
        let socket = link_socket()?;
        let Some(index) = self.present_index(&socket)? else {
            return Ok(false);
        };
        // A bridge can adopt the MAC of a newly enslaved port. The child's kernel parent
        // and ownership marker still identify the attachment across that change.
        Ok(self.carrier.is_current(!self.carrier.is_host_bridge())?
            && find_index(&socket, &self.attachment.interface)? == Some(index)
            && get_link(&socket, index)?
                .is_some_and(|link| link.ethernet_up && (!require_carrier || link.carrier))
            && has_ipv4_address(&socket, index, self.attachment.address)?)
    }

    fn present_index(&self, socket: &OwnedFd) -> Result<Option<u32>, CoreError> {
        let index = match self.index {
            Some(index) => Some(index),
            None => find_index(socket, &self.attachment.interface)?,
        };
        let Some(index) = index else {
            return Ok(None);
        };
        let Some(observed) = get_link(socket, index)? else {
            return Ok(None);
        };
        if observed.address != Some(self.mac_address)
            || observed.parent != Some(self.carrier.index())
            || !observed.macvlan
        {
            return Err(CoreError::with_diagnostic(
                ErrorKind::InvalidState,
                "refusing to act on an isolated interface without its MACVLAN ownership marker",
                format!(
                    "address_matches={} parent_matches={} macvlan={}",
                    observed.address == Some(self.mac_address),
                    observed.parent == Some(self.carrier.index()),
                    observed.macvlan
                ),
            ));
        }
        Ok(Some(index))
    }
}

pub(super) fn ethernet_link_is_up(index: u32) -> Result<bool, CoreError> {
    Ok(get_link(&link_socket()?, index)?.is_some_and(|link| link.ethernet_up && link.carrier))
}

fn find_index(
    socket: &OwnedFd,
    interface: &NetworkInterfaceHandle,
) -> Result<Option<u32>, CoreError> {
    match netdevice::name_to_index(socket, interface.as_str()) {
        Ok(index) => Ok(Some(index)),
        Err(rustix::io::Errno::NODEV) => Ok(None),
        Err(error) => Err(link_error(
            "could not resolve the PAN interface index",
            error,
        )),
    }
}

fn link_socket() -> Result<OwnedFd, CoreError> {
    let socket = route_socket()?;
    set_socket_timeout(&socket, Timeout::Recv, Some(Duration::from_secs(2)))
        .map_err(|error| link_error("could not bound the link observation timeout", error))?;
    Ok(socket)
}

fn link_request(kind: u16, flags: u16, index: u32) -> Vec<u8> {
    let mut packet = vec![0; NETLINK_HEADER_LEN + IFINFO_LEN];
    packet[4..6].copy_from_slice(&kind.to_ne_bytes());
    packet[6..8].copy_from_slice(&(NLM_F_REQUEST | flags).to_ne_bytes());
    packet[8..12].copy_from_slice(&SEQUENCE.to_ne_bytes());
    packet[20..24].copy_from_slice(&index.to_ne_bytes());
    packet
}

fn append_attr(packet: &mut Vec<u8>, kind: u16, value: &[u8]) {
    let len = ATTR_HEADER_LEN + value.len();
    packet.extend_from_slice(&(len as u16).to_ne_bytes());
    packet.extend_from_slice(&kind.to_ne_bytes());
    packet.extend_from_slice(value);
    packet.resize(packet.len() + align4(len) - len, 0);
}

fn link_reply(socket: &OwnedFd, mut request: Vec<u8>) -> Result<Vec<u8>, CoreError> {
    let length = request.len() as u32;
    request[..4].copy_from_slice(&length.to_ne_bytes());
    send_exact(socket, &request)?;
    let mut reply = vec![0; 65_536];
    let (_, len) = recv(socket, &mut reply[..], RecvFlags::TRUNC)
        .map_err(|error| link_error("could not read PAN link reply", error))?;
    if len > reply.len() {
        return Err(protocol_error("truncated PAN link reply"));
    }
    reply.truncate(len);
    let message = netlink_message(&reply)?;
    if message.length != reply.len() || message.sequence != SEQUENCE {
        return Err(protocol_error("invalid PAN link reply framing"));
    }
    Ok(reply)
}

fn mutate_link(socket: &OwnedFd, request: Vec<u8>) -> Result<(), CoreError> {
    let reply = link_reply(socket, request)?;
    let message = netlink_message(&reply)?;
    if message.message_type != NLMSG_ERROR {
        return Err(protocol_error("expected PAN link acknowledgement"));
    }
    let status = read_u32(message.payload.get(..4).unwrap_or_default())? as i32;
    if status == 0 {
        Ok(())
    } else {
        Err(link_error(
            "kernel refused PAN link mutation",
            std::io::Error::from_raw_os_error(status.saturating_neg()),
        ))
    }
}

#[derive(Default)]
struct Link {
    ethernet_up: bool,
    carrier: bool,
    bridge: bool,
    macvlan: bool,
    address: Option<[u8; 6]>,
    parent: Option<u32>,
}

fn get_link(socket: &OwnedFd, index: u32) -> Result<Option<Link>, CoreError> {
    let reply = link_reply(socket, link_request(RTM_GETLINK, 0, index))?;
    let message = netlink_message(&reply)?;
    if message.message_type == NLMSG_ERROR {
        let status = read_u32(message.payload.get(..4).unwrap_or_default())? as i32;
        let error = std::io::Error::from_raw_os_error(status.saturating_neg());
        if error.raw_os_error() == Some(rustix::io::Errno::NODEV.raw_os_error()) {
            return Ok(None);
        }
        return Err(link_error("kernel could not observe PAN link", error));
    }
    let header = message
        .payload
        .get(..IFINFO_LEN)
        .ok_or_else(|| protocol_error("missing PAN link header"))?;
    if message.message_type != RTM_NEWLINK || read_u32(&header[4..8])? != index {
        return Err(protocol_error("unexpected PAN link observation"));
    }
    let flags = read_u32(&header[8..12])?;
    let mut link = Link {
        ethernet_up: read_u16(&header[2..4])? == ARPHRD_ETHER && flags & IFF_UP != 0,
        carrier: flags & IFF_LOWER_UP != 0,
        ..Link::default()
    };
    parse_attrs(&message.payload[IFINFO_LEN..], |kind, value| {
        match kind {
            IFLA_ADDRESS => link.address = value.try_into().ok(),
            IFLA_LINK => link.parent = Some(read_u32(value)?),
            IFLA_LINKINFO => parse_attrs(value, |kind, value| {
                if kind == IFLA_INFO_KIND {
                    link.macvlan = value == MACVLAN_KIND;
                    link.bridge = value == b"bridge\0";
                }
                Ok(())
            })?,
            _ => {}
        }
        Ok(())
    })?;
    Ok(Some(link))
}

fn parse_attrs(
    mut bytes: &[u8],
    mut receive: impl FnMut(u16, &[u8]) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    while !bytes.is_empty() {
        if bytes.len() < ATTR_HEADER_LEN {
            return Err(protocol_error("truncated PAN link attribute header"));
        }
        let len = usize::from(read_u16(&bytes[..2])?);
        if len < ATTR_HEADER_LEN || len > bytes.len() {
            return Err(protocol_error("invalid PAN link attribute length"));
        }
        let kind = read_u16(&bytes[2..4])? & NLA_TYPE_MASK;
        receive(kind, &bytes[ATTR_HEADER_LEN..len])?;
        bytes = &bytes[align4(len).min(bytes.len())..];
    }
    Ok(())
}

fn link_error(message: &'static str, error: impl ToString) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::NetworkBackendUnavailable,
        message,
        error.to_string(),
    )
}
