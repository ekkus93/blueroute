//! Read the IPv4 route destinations Linux actually holds, including unmanaged routes.

use std::net::Ipv4Addr;
use std::time::Duration;

use blueroute_core::{CoreError, ErrorKind, IpPrefix, normalized_ipv4_prefix};
use rustix::net::sockopt::{Timeout, set_socket_timeout};
use rustix::net::{AddressFamily, RecvFlags, recv};

use crate::route_netlink::{
    NETLINK_HEADER_LEN, align4, netlink_message, protocol_error, read_u16, read_u32, route_socket,
    send_exact,
};

const NLMSG_ERROR: u16 = 2;
const NLMSG_DONE: u16 = 3;
const RTM_NEWROUTE: u16 = 24;
const RTM_GETROUTE: u16 = 26;
const NLM_F_REQUEST: u16 = 0x0001;
const NLM_F_DUMP_INTR: u16 = 0x0010;
const NLM_F_DUMP: u16 = 0x0300;
const REQUEST_SEQUENCE: u32 = 1;
const RTMSG_LEN: usize = 12;
const ATTRIBUTE_HEADER_LEN: usize = 4;
const RTA_DST: u16 = 1;
const RTA_OIF: u16 = 4;
const RTA_GATEWAY: u16 = 5;
const RTA_PRIORITY: u16 = 6;
const RTA_TABLE: u16 = 15;
const NLA_TYPE_MASK: u16 = 0x3fff;

/// Destination in an IPv4 routing table. This does not carry ownership or next-hop information.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct KernelIpv4RouteDestination {
    pub table: u32,
    pub prefix: IpPrefix,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct KernelIpv4Route {
    pub destination: KernelIpv4RouteDestination,
    pub output: Option<u32>,
    pub gateway: Option<Ipv4Addr>,
    pub metric: Option<u32>,
    pub protocol: u8,
    pub scope: u8,
    pub kind: u8,
    pub tos: u8,
    pub flags: u32,
    pub plain: bool,
}

/// Dump IPv4 route destinations across all tables in the current network namespace. A failed,
/// interrupted or truncated dump returns an error. The result is for read-side collision checks.
/// A route entry alone cannot prove ownership or prevent subsequent routing changes.
pub fn observe_kernel_ipv4_route_destinations() -> Result<Vec<KernelIpv4RouteDestination>, CoreError>
{
    let mut destinations: Vec<_> = observe_kernel_ipv4_routes()?
        .into_iter()
        .map(|route| route.destination)
        .collect();
    destinations.sort_unstable();
    destinations.dedup();
    Ok(destinations)
}

pub(crate) fn observe_kernel_ipv4_routes() -> Result<Vec<KernelIpv4Route>, CoreError> {
    let socket = route_socket()?;
    set_socket_timeout(&socket, Timeout::Recv, Some(Duration::from_secs(2)))
        .map_err(|error| dump_error(error.to_string()))?;
    let mut request = [0; NETLINK_HEADER_LEN + RTMSG_LEN];
    let length = request.len() as u32;
    request[0..4].copy_from_slice(&length.to_ne_bytes());
    request[4..6].copy_from_slice(&RTM_GETROUTE.to_ne_bytes());
    request[6..8].copy_from_slice(&(NLM_F_REQUEST | NLM_F_DUMP).to_ne_bytes());
    request[8..12].copy_from_slice(&REQUEST_SEQUENCE.to_ne_bytes());
    request[NETLINK_HEADER_LEN] = AddressFamily::INET.as_raw() as u8;
    send_exact(&socket, &request)?;

    let mut routes = Vec::new();
    let mut buffer = vec![0; 65_536];
    loop {
        // With MSG_TRUNC, recv returns the original datagram length even if the buffer is shorter.
        let (_, length) = recv(&socket, &mut buffer[..], RecvFlags::TRUNC)
            .map_err(|error| dump_error(error.to_string()))?;
        if length == 0 || length > buffer.len() {
            return Err(dump_error("empty or truncated netlink datagram"));
        }
        if append_routes(&buffer[..length], &mut routes)? {
            return Ok(routes);
        }
    }
}

/// Returns true after a successful multipart terminator.
fn append_routes(
    mut datagram: &[u8],
    routes: &mut Vec<KernelIpv4Route>,
) -> Result<bool, CoreError> {
    while !datagram.is_empty() {
        let message = netlink_message(datagram)?;
        if message.sequence != REQUEST_SEQUENCE {
            return Err(protocol_error("unexpected sequence in IPv4 route dump"));
        }
        if message.flags & NLM_F_DUMP_INTR != 0 {
            return Err(dump_error("kernel interrupted IPv4 route dump"));
        }
        let aligned_length = align4(message.length).min(datagram.len());
        datagram = &datagram[aligned_length..];
        match message.message_type {
            RTM_NEWROUTE => routes.push(parse_route(message.payload)?),
            NLMSG_DONE => {
                let status = read_u32(message.payload.get(..4).unwrap_or_default())? as i32;
                if status != 0 || !datagram.is_empty() {
                    return Err(dump_error(format!(
                        "invalid dump completion (status {status})"
                    )));
                }
                return Ok(true);
            }
            NLMSG_ERROR => return Err(dump_error("kernel rejected IPv4 route dump")),
            _ => return Err(protocol_error("unexpected message in IPv4 route dump")),
        }
    }
    Ok(false)
}

fn parse_route(payload: &[u8]) -> Result<KernelIpv4Route, CoreError> {
    if payload.len() < RTMSG_LEN || payload[0] != AddressFamily::INET.as_raw() as u8 {
        return Err(protocol_error("invalid IPv4 route header"));
    }
    let prefix_len = payload[1];
    let short_table = u32::from(payload[4]);
    let mut table = None;
    let mut destination = None;
    let mut output = None;
    let mut gateway = None;
    let mut metric = None;
    let mut plain = payload[2] == 0;
    let mut attributes = &payload[RTMSG_LEN..];
    while !attributes.is_empty() {
        if attributes.len() < ATTRIBUTE_HEADER_LEN {
            return Err(protocol_error("truncated IPv4 route attribute header"));
        }
        let length = usize::from(read_u16(&attributes[..2])?);
        if length < ATTRIBUTE_HEADER_LEN || length > attributes.len() {
            return Err(protocol_error("invalid IPv4 route attribute length"));
        }
        let attribute_type = read_u16(&attributes[2..4])? & NLA_TYPE_MASK;
        let value = &attributes[ATTRIBUTE_HEADER_LEN..length];
        let ipv4 = || {
            let octets: [u8; 4] = value
                .try_into()
                .map_err(|_| protocol_error("invalid IPv4 route address"))?;
            Ok(Ipv4Addr::from(octets))
        };
        match attribute_type {
            RTA_DST if destination.is_none() => destination = Some(ipv4()?),
            RTA_TABLE if table.is_none() => table = Some(read_u32(value)?),
            RTA_OIF if output.is_none() => output = Some(read_u32(value)?),
            RTA_GATEWAY if gateway.is_none() => gateway = Some(ipv4()?),
            RTA_PRIORITY if metric.is_none() => metric = Some(read_u32(value)?),
            RTA_DST | RTA_TABLE | RTA_OIF | RTA_GATEWAY | RTA_PRIORITY => {
                return Err(protocol_error("duplicate IPv4 route attribute"));
            }
            _ => plain = false,
        }
        attributes = &attributes[align4(length).min(attributes.len())..];
    }
    let address = match destination {
        Some(address) => address,
        None if prefix_len == 0 => Ipv4Addr::UNSPECIFIED,
        None => {
            return Err(protocol_error(
                "non-default IPv4 route missing its destination",
            ));
        }
    };
    let prefix = normalized_ipv4_prefix(IpPrefix::new(address.into(), prefix_len)?)?;
    let table = table.unwrap_or(short_table);
    if table == 0 {
        return Err(protocol_error("IPv4 route missing its table"));
    }
    Ok(KernelIpv4Route {
        destination: KernelIpv4RouteDestination { table, prefix },
        output,
        gateway,
        metric,
        protocol: payload[5],
        scope: payload[6],
        kind: payload[7],
        tos: payload[3],
        flags: read_u32(&payload[8..12])?,
        plain,
    })
}

fn dump_error(diagnostic: impl Into<String>) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::NetworkBackendUnavailable,
        "failed to obtain a complete IPv4 route dump",
        diagnostic,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_table_and_default_route_survive_projection() {
        let mut payload = [0; RTMSG_LEN];
        payload[0] = AddressFamily::INET.as_raw() as u8;
        payload[4] = 252; // RT_TABLE_COMPAT when the table number needs a full attribute.
        let mut payload = payload.to_vec();
        payload.extend_from_slice(&8_u16.to_ne_bytes());
        payload.extend_from_slice(&RTA_TABLE.to_ne_bytes());
        payload.extend_from_slice(&400_u32.to_ne_bytes());
        assert_eq!(
            parse_route(&payload).unwrap().destination,
            KernelIpv4RouteDestination {
                table: 400,
                prefix: IpPrefix::new(Ipv4Addr::UNSPECIFIED.into(), 0).unwrap(),
            }
        );

        payload[1] = 24;
        assert!(parse_route(&payload).is_err());
        payload.extend_from_slice(&8_u16.to_ne_bytes());
        payload.extend_from_slice(&RTA_DST.to_ne_bytes());
        payload.extend_from_slice(&[192, 0, 2, 0]);
        assert_eq!(
            parse_route(&payload).unwrap().destination.prefix.prefix_len,
            24
        );
        payload.truncate(payload.len() - 1);
        assert!(parse_route(&payload).is_err());
    }

    #[test]
    fn interrupted_or_failed_completion_is_rejected() {
        let mut msg = [0; NETLINK_HEADER_LEN + 4];
        let length = msg.len() as u32;
        msg[0..4].copy_from_slice(&length.to_ne_bytes());
        msg[4..6].copy_from_slice(&NLMSG_DONE.to_ne_bytes());
        msg[8..12].copy_from_slice(&REQUEST_SEQUENCE.to_ne_bytes());

        assert!(append_routes(&msg, &mut Vec::new()).unwrap());
        msg[6..8].copy_from_slice(&NLM_F_DUMP_INTR.to_ne_bytes());
        assert!(append_routes(&msg, &mut Vec::new()).is_err());
        msg[6..8].fill(0);
        msg[16..20].copy_from_slice(&(-4_i32).to_ne_bytes());
        assert!(append_routes(&msg, &mut Vec::new()).is_err());
    }
}
