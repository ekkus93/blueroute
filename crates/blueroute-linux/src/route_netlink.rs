//! Shared transport and framing for NETLINK_ROUTE requests.

use blueroute_core::{CoreError, ErrorKind};
use rustix::fd::OwnedFd;
use rustix::net::netlink::SocketAddrNetlink;
use rustix::net::{
    AddressFamily, SendFlags, SocketFlags, SocketType, bind, connect, send, socket_with,
};

pub(super) const NETLINK_HEADER_LEN: usize = 16;

pub(super) fn route_socket() -> Result<OwnedFd, CoreError> {
    let socket = socket_with(
        AddressFamily::NETLINK,
        SocketType::RAW,
        SocketFlags::CLOEXEC,
        None,
    )
    .map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::NetworkBackendUnavailable,
            "failed to open a NETLINK_ROUTE socket",
            error.to_string(),
        )
    })?;
    let local = SocketAddrNetlink::new(0, 0);
    bind(&socket, &local).map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::NetworkBackendUnavailable,
            "failed to bind a NETLINK_ROUTE socket",
            error.to_string(),
        )
    })?;
    let kernel = SocketAddrNetlink::new(0, 0);
    connect(&socket, &kernel).map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::NetworkBackendUnavailable,
            "failed to connect a NETLINK_ROUTE socket to the kernel",
            error.to_string(),
        )
    })?;
    Ok(socket)
}

pub(super) fn send_exact(socket: &OwnedFd, request: &[u8]) -> Result<(), CoreError> {
    let sent = send(socket, request, SendFlags::empty()).map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::NetworkBackendUnavailable,
            "failed to send a NETLINK_ROUTE request",
            error.to_string(),
        )
    })?;
    if sent != request.len() {
        return Err(CoreError::with_diagnostic(
            ErrorKind::NetworkBackendUnavailable,
            "NETLINK_ROUTE request was only partially sent",
            format!("sent={sent} expected={}", request.len()),
        ));
    }
    Ok(())
}

pub(super) struct NetlinkMessage<'a> {
    pub(super) length: usize,
    pub(super) message_type: u16,
    pub(super) sequence: u32,
    pub(super) flags: u16,
    pub(super) payload: &'a [u8],
}

pub(super) fn netlink_message(bytes: &[u8]) -> Result<NetlinkMessage<'_>, CoreError> {
    if bytes.len() < NETLINK_HEADER_LEN {
        return Err(protocol_error("truncated netlink header"));
    }
    let length = read_u32(&bytes[0..4])? as usize;
    if length < NETLINK_HEADER_LEN || length > bytes.len() {
        return Err(protocol_error(format!(
            "invalid netlink message length {length} for {} available bytes",
            bytes.len()
        )));
    }
    Ok(NetlinkMessage {
        length,
        message_type: read_u16(&bytes[4..6])?,
        flags: read_u16(&bytes[6..8])?,
        sequence: read_u32(&bytes[8..12])?,
        payload: &bytes[NETLINK_HEADER_LEN..length],
    })
}

pub(super) fn read_u16(bytes: &[u8]) -> Result<u16, CoreError> {
    Ok(u16::from_ne_bytes(bytes.try_into().map_err(|_| {
        protocol_error("invalid two-byte netlink field")
    })?))
}

pub(super) fn read_u32(bytes: &[u8]) -> Result<u32, CoreError> {
    Ok(u32::from_ne_bytes(bytes.try_into().map_err(|_| {
        protocol_error("invalid four-byte netlink field")
    })?))
}

pub(super) const fn align4(length: usize) -> usize {
    (length + 3) & !3
}

pub(super) fn protocol_error(diagnostic: impl Into<String>) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::ProtocolError,
        "received malformed rtnetlink data from the kernel",
        diagnostic,
    )
}
