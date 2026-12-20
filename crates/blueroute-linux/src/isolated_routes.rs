//! IPv4 route ownership inside a private, single-writer network namespace.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{File, Metadata};
use std::marker::PhantomData;
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, TcpListener, TcpStream};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use blueroute_core::{
    CoreError, ErrorKind, IpPrefix, NetworkId, SegmentId, ensure_ipv4_segment_available,
    normalized_ipv4_prefix,
};
use nix::sched::{CloneFlags, unshare};
use rustix::fd::OwnedFd;
use rustix::net::sockopt::{Timeout, set_socket_timeout};
use rustix::net::{
    AddressFamily, RecvFlags, SocketFlags, SocketType, bind, listen, netdevice, recv, socket_with,
};

use crate::forwarding::{IPV4_FORWARD_SYSCTL, read_forwarding_value, write_forwarding_value};
use crate::kernel_address::has_ipv4_address;
use crate::kernel_routes::{KernelIpv4Route, observe_kernel_ipv4_routes};
use crate::macvlan::{MacvlanAttachment, THREAD_NETWORK_NAMESPACE, ethernet_link_is_up};
use crate::route_netlink::{netlink_message, read_u32, route_socket, send_exact};
use crate::route_projection::private_prefix;
use crate::tcp_connect::{PendingIpv4Connect, start_tcp_connect};
use crate::{
    LinuxOwnedRouteOperator, LinuxRoute, LinuxRouteExecutionReport, LocalSegmentAttachment,
    NetworkInterfaceHandle, PanCarrier, execute_linux_route_reconciliation,
    observe_kernel_ipv4_route_destinations,
};

const MAIN_TABLE: u8 = 254;
// Linux RTPROT_STATIC. Ownership comes from the live ledger, never the protocol alone.
const STATIC_PROTOCOL: u8 = 4;
const UNICAST: u8 = 1;
const RTM_NEWROUTE: u16 = 24;
const RTM_DELROUTE: u16 = 25;
const NLMSG_ERROR: u16 = 2;
const REQUEST_ACK: u16 = 0x005;
const CREATE_EXCLUSIVE: u16 = 0x600;
const REPLACE: u16 = 0x100;
const REQUEST_SEQUENCE: u32 = 1;
const RTA_DST: u16 = 1;
const RTA_OIF: u16 = 4;
const RTA_GATEWAY: u16 = 5;
const RTA_PRIORITY: u16 = 6;
const RTNH_F_LINKDOWN: u32 = 16;

/// The only topology route writer for one network and one fresh Linux network namespace.
/// Its ledger lives for the lifetime of the namespace worker.
pub struct IsolatedIpv4Routes {
    network: NetworkId,
    namespace: File,
    parent_namespace: Metadata,
    attachments: BTreeMap<SegmentId, MacvlanAttachment>,
    /// The kernel index of the child a control listener was bound to, per segment. The listener
    /// is bound to that device, so once the child is rebuilt it is deaf (see `pan_control_address`).
    /// An entry is kept after its child goes: a new child has a new index, which is what shows
    /// the old listener is stale, and the next bind replaces the entry.
    listener_devices: BTreeMap<SegmentId, u32>,
    owned: BTreeMap<IpPrefix, OwnedRoute>,
    write_outcome_unknown: bool,
    // Netlink sockets opened for observations must belong to the namespace of this thread.
    thread_bound: PhantomData<Rc<()>>,
}

#[derive(Clone)]
struct OwnedRoute {
    route: LinuxRoute,
    interface_index: u32,
    gateway: Ipv4Addr,
}

/// Run work on a dedicated thread in a newly created network namespace.
///
/// The callback may configure the namespace's attachments between reconciliations. It must
/// keep privileged link, address, and route mutations under the same worker's control. Ordinary
/// applications may be admitted without network-administration privileges. The namespace is
/// anonymous, with no host interfaces, rules, or routes inherited. The caller needs the Linux
/// privileges to create network namespaces and administer networking in the new namespace.
pub fn with_isolated_ipv4_routes<T: Send>(
    network: NetworkId,
    run: impl FnOnce(&mut IsolatedIpv4Routes) -> Result<T, CoreError> + Send,
) -> Result<T, CoreError> {
    if *network.as_bytes() == [0; 16] {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "isolated routing requires a network identity",
        ));
    }
    thread::scope(|scope| {
        let worker = thread::Builder::new()
            .name("blueroute-routes".to_owned())
            .spawn_scoped(scope, move || {
                let parent_namespace =
                    std::fs::metadata(THREAD_NETWORK_NAMESPACE).map_err(|error| {
                        route_failure("could not identify the parent namespace", error)
                    })?;
                unshare(CloneFlags::CLONE_NEWNET).map_err(|error| {
                    CoreError::with_diagnostic(
                        ErrorKind::NetworkBackendUnavailable,
                        "could not create an isolated BlueRoute network namespace",
                        error.to_string(),
                    )
                })?;
                let mut routes = IsolatedIpv4Routes {
                    network,
                    namespace: File::open(THREAD_NETWORK_NAMESPACE).map_err(|error| {
                        route_failure("could not hold isolated namespace", error)
                    })?,
                    parent_namespace,
                    attachments: BTreeMap::new(),
                    listener_devices: BTreeMap::new(),
                    owned: BTreeMap::new(),
                    write_outcome_unknown: false,
                    thread_bound: PhantomData,
                };
                // Linux can initialize a new namespace with forwarding enabled. Establish a
                // disabled baseline before its first attachment can be provisioned.
                routes.set_forwarding(false)?;
                let result = run(&mut routes);
                let cleanup = routes.shutdown();
                cleanup.and(result)
            })
            .map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::NetworkBackendUnavailable,
                    "could not start the isolated route worker",
                    error.to_string(),
                )
            })?;
        worker
            .join()
            .map_err(|_| CoreError::new(ErrorKind::Internal, "isolated route worker panicked"))?
    })
}

impl IsolatedIpv4Routes {
    /// The network for which this namespace was created.
    pub const fn network(&self) -> NetworkId {
        self.network
    }

    /// Give one observed, BlueRoute-controlled PAN carrier an IPv4 endpoint in this namespace.
    /// The carrier remains in its original namespace. Callers must present a fresh observation
    /// for every attachment attempt.
    pub fn attach_pan(
        &mut self,
        carrier: PanCarrier,
        attachment: LocalSegmentAttachment,
    ) -> Result<(), CoreError> {
        self.ensure_namespace()?;
        let segment = attachment.segment;
        if attachment.network != self.network
            || *segment.as_bytes() == [0; 16]
            || !carrier.belongs_to(&self.parent_namespace)
        {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "isolated PAN attachment belongs to another network or namespace",
            ));
        }
        let subnet = normalized_ipv4_prefix(attachment.address)?;
        private_prefix(subnet)?;
        let (IpAddr::V4(address), IpAddr::V4(base)) = (attachment.address.address, subnet.address)
        else {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "expected IPv4 PAN address",
            ));
        };
        let broadcast = u32::from(base)
            | u32::MAX
                .checked_shr(u32::from(subnet.prefix_len))
                .unwrap_or(0);
        if subnet.prefix_len > 30 || address == base || u32::from(address) == broadcast {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "isolated PAN attachment requires a usable IPv4 host address",
            ));
        }
        // An attachment that is no longer live (its carrier was replaced, its child is gone or
        // lost its address) is rebuilt from this fresh observation: it must not keep the
        // segment, the carrier or the name occupied, and it is never reused.
        self.evict_stale(segment, carrier.index(), &attachment.interface)?;
        if self.attachments.contains_key(&segment)
            || self.attachments.values().any(|owned| {
                owned.carrier.index() == carrier.index()
                    || owned.attachment.interface == attachment.interface
            })
        {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "PAN segment, carrier, or interface already has an isolated attachment",
            ));
        }
        ensure_ipv4_segment_available(
            subnet,
            observe_kernel_ipv4_route_destinations()?
                .into_iter()
                .map(|route| route.prefix),
        )?;
        let mut owned = MacvlanAttachment::new(attachment, carrier)?;
        owned.verify_name_available()?;
        self.set_forwarding(false)?;
        if let Err(error) = owned.create(&self.namespace) {
            if let Err(cleanup) = owned.remove() {
                self.attachments.insert(segment, owned);
                return Err(CoreError::with_diagnostic(
                    cleanup.kind(),
                    "could not clean up failed isolated PAN attachment",
                    format!("create={error}; cleanup={cleanup}"),
                ));
            }
            return Err(error);
        }
        self.attachments.insert(segment, owned);
        Ok(())
    }

    /// Remove the attachments that conflict with a new one by segment, carrier or name and are
    /// no longer live. A live conflict stays, and the caller refuses it. A stale child that
    /// cannot be removed is an error: the new attachment must not be built over it.
    fn evict_stale(
        &mut self,
        segment: SegmentId,
        carrier_index: u32,
        interface: &NetworkInterfaceHandle,
    ) -> Result<(), CoreError> {
        let mut stale = Vec::new();
        for (existing, owned) in &self.attachments {
            let conflicts = *existing == segment
                || owned.carrier.index() == carrier_index
                || owned.attachment.interface == *interface;
            if conflicts && !owned.is_live()? {
                stale.push(*existing);
            }
        }
        for existing in stale {
            if let Some(owned) = self.attachments.get(&existing) {
                owned.remove()?;
            }
            self.attachments.remove(&existing);
        }
        Ok(())
    }

    /// Live, still-owned MACVLAN bindings in this namespace. A disappeared, renamed or
    /// unaddressed child cannot satisfy a new route or forwarding plan.
    pub fn pan_attachments(&self) -> Result<Vec<LocalSegmentAttachment>, CoreError> {
        self.ensure_namespace()?;
        let mut current = Vec::new();
        for owned in self.attachments.values() {
            if owned.is_live()? {
                current.push(owned.attachment.clone());
            }
        }
        Ok(current)
    }

    /// Create a nonblocking control listener bound to the exact live PAN attachment. A TLS
    /// worker outside this namespace can own and accept on the resulting socket.
    pub fn bind_pan_control(
        &mut self,
        segment: SegmentId,
        port: u16,
    ) -> Result<TcpListener, CoreError> {
        let (attachment, source) = self
            .pan_control_source(segment)?
            .ok_or_else(missing_control_attachment)?;
        let device = self
            .attachments
            .get(&segment)
            .map(MacvlanAttachment::current_index)
            .transpose()?
            .flatten()
            .ok_or_else(missing_control_attachment)?;
        let operation = || {
            let socket = socket_with(
                AddressFamily::INET,
                SocketType::STREAM,
                SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
                None,
            )?;
            socket2::SockRef::from(&socket)
                .bind_device(Some(attachment.interface.as_str().as_bytes()))?;
            bind(&socket, &SocketAddrV4::new(source, port))?;
            listen(&socket, 128)?;
            Ok::<_, std::io::Error>(TcpListener::from(socket))
        };
        let listener = operation().map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "could not bind isolated PAN control listener",
                error.to_string(),
            )
        })?;
        self.listener_devices.insert(segment, device);
        Ok(listener)
    }

    /// Dial a directly attached peer from the exact PAN address and interface. The returned
    /// stream is suitable for the existing pinned TLS handshake on another thread.
    pub fn connect_pan_control(
        &self,
        segment: SegmentId,
        destination: SocketAddrV4,
        deadline: Instant,
    ) -> Result<TcpStream, CoreError> {
        self.start_pan_control(segment, destination, deadline)?
            .finish()
            .map_err(control_connect_failure)
    }

    /// Start a dial on the owned attachment without holding the route owner through TCP setup.
    pub fn start_pan_control(
        &self,
        segment: SegmentId,
        destination: SocketAddrV4,
        deadline: Instant,
    ) -> Result<PendingIpv4Connect, CoreError> {
        let (attachment, source) = self
            .pan_control_source(segment)?
            .ok_or_else(missing_control_attachment)?;
        let peer = IpPrefix::new((*destination.ip()).into(), attachment.address.prefix_len)?;
        let subnet = normalized_ipv4_prefix(attachment.address)?;
        if destination.ip() == &source || normalized_ipv4_prefix(peer)? != subnet {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "isolated PAN control peer is not on the attached segment",
            ));
        }
        start_tcp_connect(
            source,
            destination,
            Some(attachment.interface.as_str()),
            deadline,
        )
        .map_err(control_connect_failure)
    }

    /// The address of an owned listener attachment, including an idle NAP bridge.
    pub fn pan_control_address(&self, segment: SegmentId) -> Result<Option<Ipv4Addr>, CoreError> {
        let Some(address) = self.pan_control_binding_address(segment)? else {
            return Ok(None);
        };
        // A listener is bound to the child device it was created on. If the child was rebuilt
        // since, the address is the same but nothing reaches that listener any more: report the
        // address as not current, so the owner retires the listener and binds a new one.
        if let Some(bound) = self.listener_devices.get(&segment)
            && self
                .attachments
                .get(&segment)
                .map(MacvlanAttachment::current_index)
                .transpose()?
                .flatten()
                != Some(*bound)
        {
            return Ok(None);
        }
        Ok(Some(address))
    }

    /// The address a new control listener would bind to now, whatever an earlier listener was
    /// bound to.
    pub fn pan_control_binding_address(
        &self,
        segment: SegmentId,
    ) -> Result<Option<Ipv4Addr>, CoreError> {
        Ok(self
            .pan_control_source(segment)?
            .map(|(_, address)| address))
    }

    fn pan_control_source(
        &self,
        segment: SegmentId,
    ) -> Result<Option<(&LocalSegmentAttachment, Ipv4Addr)>, CoreError> {
        self.ensure_namespace()?;
        let Some(owned) = self.attachments.get(&segment) else {
            return Ok(None);
        };
        if owned.is_live()?
            && let IpAddr::V4(source) = owned.attachment.address.address
        {
            return Ok(Some((&owned.attachment, source)));
        }
        Ok(None)
    }

    /// Release the MACVLAN for a segment. Losing the carrier can remove the child first.
    pub fn detach_pan(&mut self, segment: SegmentId) -> Result<(), CoreError> {
        self.ensure_namespace()?;
        let Some(owned) = self.attachments.get(&segment) else {
            return Ok(());
        };
        let forwarding = self.set_forwarding(false);
        owned.remove()?;
        self.attachments.remove(&segment);
        forwarding
    }

    fn shutdown(&mut self) -> Result<(), CoreError> {
        let mut outcome = self.reconcile_with_forwarding(&[], &[], &[]).map(|_| ());
        for segment in self.attachments.keys().copied().collect::<Vec<_>>() {
            outcome = outcome.and(self.detach_pan(segment));
        }
        outcome
    }

    /// Reconcile routes and the namespace's forwarding lease. The caller supplies only the
    /// attachments authorized by the current policy. Forwarding waits for successful route
    /// reconciliation and at least two distinct live segment attachments.
    pub fn reconcile_with_forwarding(
        &mut self,
        desired: &[LinuxRoute],
        attachments: &[LocalSegmentAttachment],
        forwarding_attachments: &[LocalSegmentAttachment],
    ) -> Result<LinuxRouteExecutionReport, CoreError> {
        self.ensure_namespace()?;
        if forwarding_attachments.is_empty() {
            self.set_forwarding(false)?;
            return self.reconcile(desired, attachments);
        }

        let result = self
            .verify_forwarding_attachments(attachments, forwarding_attachments)
            .and_then(|()| self.reconcile(desired, attachments))
            .and_then(|report| {
                self.set_forwarding(true)?;
                Ok(report)
            });
        if result.is_err() {
            self.set_forwarding(false)?;
        }
        result
    }

    fn verify_forwarding_attachments(
        &self,
        attachments: &[LocalSegmentAttachment],
        forwarding_attachments: &[LocalSegmentAttachment],
    ) -> Result<(), CoreError> {
        if attachments.len() != forwarding_attachments.len() {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "isolated forwarding requires approval for every attached segment",
            ));
        }
        let mut segments = BTreeSet::new();
        let mut interfaces = BTreeSet::new();
        for attachment in forwarding_attachments {
            if !attachments.contains(attachment)
                || attachment.network != self.network
                || !segments.insert(attachment.segment)
                || !interfaces.insert(&attachment.interface)
            {
                return Err(CoreError::new(
                    ErrorKind::InvalidInput,
                    "foreign, missing, or duplicate forwarding attachment",
                ));
            }
            verify_live_attachment(attachment)?;
        }
        if segments.len() < 2 {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "isolated forwarding requires two live segment attachments",
            ));
        }
        Ok(())
    }

    /// Apply the projected routes for this network. An empty desired set withdraws owned routes
    /// even after the corresponding attachment is gone. Route changes never leave this namespace.
    pub fn reconcile(
        &mut self,
        desired: &[LinuxRoute],
        attachments: &[LocalSegmentAttachment],
    ) -> Result<LinuxRouteExecutionReport, CoreError> {
        self.ensure_namespace()?;
        if self.write_outcome_unknown {
            return Err(CoreError::new(
                ErrorKind::RouteFailure,
                "isolated route write outcome is unknown; recreate the routing namespace",
            ));
        }
        let mut by_interface = BTreeMap::new();
        for attachment in attachments {
            if attachment.network != self.network
                || by_interface
                    .insert(&attachment.interface, attachment)
                    .is_some()
            {
                return Err(CoreError::new(
                    ErrorKind::InvalidInput,
                    "foreign or duplicate isolated routing attachment",
                ));
            }
        }
        execute_linux_route_reconciliation(
            self.network,
            desired,
            &mut RouteOperator {
                domain: self,
                attachments: by_interface,
            },
        )
    }

    fn ensure_namespace(&self) -> Result<(), CoreError> {
        let current = std::fs::metadata(THREAD_NETWORK_NAMESPACE).map_err(|error| {
            route_failure("could not identify current network namespace", error)
        })?;
        let isolated = self.namespace.metadata().map_err(|error| {
            route_failure("could not identify isolated network namespace", error)
        })?;
        if (current.dev(), current.ino()) != (isolated.dev(), isolated.ino()) {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "isolated route worker is outside its network namespace",
            ));
        }
        Ok(())
    }

    fn set_forwarding(&self, enabled: bool) -> Result<(), CoreError> {
        self.ensure_namespace()?;
        let path = Path::new(IPV4_FORWARD_SYSCTL);
        if read_forwarding_value(path)? != enabled {
            write_forwarding_value(path, enabled)?;
            if read_forwarding_value(path)? != enabled {
                return Err(CoreError::new(
                    ErrorKind::NetworkBackendUnavailable,
                    "isolated IPv4 forwarding did not reach the requested state",
                ));
            }
        }
        Ok(())
    }

    fn owned_entry(&self, kernel: &KernelIpv4Route) -> Option<&OwnedRoute> {
        self.owned
            .get(&kernel.destination.prefix)
            .filter(|owned| owned.matches(kernel))
    }

    fn change(
        &mut self,
        message_type: u16,
        operation: u16,
        route: &OwnedRoute,
    ) -> Result<(), CoreError> {
        let socket = bounded_route_socket()?;
        let request = route_request(message_type, operation, route)?;
        self.write_outcome_unknown = true;
        send_exact(&socket, &request)?;
        let mut reply = [0; 4096];
        let (_, len) = recv(&socket, &mut reply[..], RecvFlags::TRUNC).map_err(|error| {
            route_failure("could not read isolated route acknowledgement", error)
        })?;
        let bytes = reply.get(..len).ok_or_else(|| {
            CoreError::new(
                ErrorKind::ProtocolError,
                "isolated route acknowledgement truncated",
            )
        })?;
        let message = netlink_message(bytes)?;
        if message.message_type != NLMSG_ERROR
            || message.sequence != REQUEST_SEQUENCE
            || message.length != bytes.len()
        {
            return Err(CoreError::new(
                ErrorKind::ProtocolError,
                "unexpected isolated route acknowledgement",
            ));
        }
        let status = read_u32(message.payload.get(..4).unwrap_or_default())? as i32;
        self.write_outcome_unknown = false;
        if status != 0 {
            return Err(route_failure(
                "kernel rejected isolated IPv4 route mutation",
                std::io::Error::from_raw_os_error(status.saturating_neg()),
            ));
        }
        Ok(())
    }
}

impl Drop for IsolatedIpv4Routes {
    fn drop(&mut self) {
        // A callback can panic. Its consumers may still hold the namespace open.
        let _ = self.shutdown();
    }
}

impl OwnedRoute {
    fn matches(&self, kernel: &KernelIpv4Route) -> bool {
        kernel.destination.table == u32::from(MAIN_TABLE)
            && kernel.destination.prefix == self.route.destination
            && kernel.output == Some(self.interface_index)
            && kernel.gateway == Some(self.gateway)
            && kernel.metric == Some(self.route.metric)
            && kernel.protocol == STATIC_PROTOCOL
            && kernel.kind == UNICAST
            && kernel.scope == 0
            && kernel.tos == 0
            // Carrier loss changes this kernel-observed flag without replacing the route.
            && kernel.flags & !RTNH_F_LINKDOWN == 0
            && kernel.plain
    }
}

struct RouteOperator<'a, 'b> {
    domain: &'a mut IsolatedIpv4Routes,
    attachments: BTreeMap<&'b NetworkInterfaceHandle, &'b LocalSegmentAttachment>,
}

impl RouteOperator<'_, '_> {
    fn verify_replacement(&self, replacement: &LinuxRoute) -> Result<OwnedRoute, CoreError> {
        let Some(attachment) = self.attachments.get(&replacement.interface) else {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "isolated route has no local attachment",
            ));
        };
        let Some(IpAddr::V4(gateway)) = replacement.via else {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "isolated segment routes require an IPv4 gateway",
            ));
        };
        let gateway_prefix = IpPrefix::new(gateway.into(), attachment.address.prefix_len)?;
        let local_prefix = normalized_ipv4_prefix(attachment.address)?;
        if attachment.address.address == IpAddr::V4(gateway)
            || local_prefix != normalized_ipv4_prefix(gateway_prefix)?
        {
            return Err(CoreError::new(
                ErrorKind::InvalidInput,
                "isolated route gateway is not a peer on its attachment",
            ));
        }
        Ok(OwnedRoute {
            route: replacement.clone(),
            interface_index: verify_live_attachment(attachment)?,
            gateway,
        })
    }

    fn verify_previous(&self, previous: &LinuxRoute) -> Result<OwnedRoute, CoreError> {
        let owned = self
            .domain
            .owned
            .get(&previous.destination)
            .filter(|owned| owned.route == *previous)
            .cloned()
            .ok_or_else(stale_route)?;
        let snapshot = observe_kernel_ipv4_routes()?;
        if snapshot.iter().filter(|route| owned.matches(route)).count() != 1 {
            return Err(stale_route());
        }
        Ok(owned)
    }
}

impl LinuxOwnedRouteOperator for RouteOperator<'_, '_> {
    fn observe_all_routes(&mut self) -> Result<Vec<LinuxRoute>, CoreError> {
        let kernel = observe_kernel_ipv4_routes()?;
        let socket = bounded_route_socket()?;
        let mut observed = Vec::with_capacity(kernel.len());
        for route in &kernel {
            if let Some(owned) = self.domain.owned_entry(route) {
                observed.push(owned.route.clone());
                continue;
            }
            let interface = match route.output {
                Some(index) => netdevice::index_to_name(&socket, index).map_err(|error| {
                    route_failure("could not resolve observed isolated route interface", error)
                })?,
                // Routes such as unreachable or multipath have no single output interface.
                None => "kernel".to_owned(),
            };
            observed.push(LinuxRoute {
                owner: NetworkId::from_bytes([0; 16]),
                destination: route.destination.prefix,
                interface: NetworkInterfaceHandle::new(interface)?,
                via: route.gateway.map(IpAddr::V4),
                metric: route.metric.unwrap_or_default(),
            });
        }
        // Link loss can remove a route from the kernel independently. Never reclaim it later
        // based only on a route that happens to have the same prefix or protocol.
        self.domain
            .owned
            .retain(|_, owned| kernel.iter().any(|route| owned.matches(route)));
        Ok(observed)
    }

    fn replace_if_current(
        &mut self,
        previous: Option<&LinuxRoute>,
        replacement: &LinuxRoute,
    ) -> Result<(), CoreError> {
        let next = self.verify_replacement(replacement)?;
        let current = observe_kernel_ipv4_routes()?;
        ensure_ipv4_segment_available(
            replacement.destination,
            current
                .iter()
                .filter(|route| self.domain.owned_entry(route).is_none())
                .map(|route| route.destination.prefix),
        )?;
        let operation = match previous {
            Some(old) if old.metric == replacement.metric => {
                self.verify_previous(old)?;
                REPLACE
            }
            Some(old) => {
                // Metrics are part of the kernel key, so a metric change needs a new entry.
                // Exact deletion and exclusive insertion leave an observable state if the add fails.
                self.remove_if_current(old)?;
                CREATE_EXCLUSIVE
            }
            None if self.domain.owned.contains_key(&replacement.destination) => {
                return Err(stale_route());
            }
            None => CREATE_EXCLUSIVE,
        };
        self.domain.change(RTM_NEWROUTE, operation, &next)?;
        self.domain.owned.insert(replacement.destination, next);
        Ok(())
    }

    fn remove_if_current(&mut self, previous: &LinuxRoute) -> Result<(), CoreError> {
        let owned = self.verify_previous(previous)?;
        self.domain.change(RTM_DELROUTE, 0, &owned)?;
        self.domain.owned.remove(&previous.destination);
        Ok(())
    }
}

fn route_request(
    message_type: u16,
    operation: u16,
    route: &OwnedRoute,
) -> Result<[u8; 60], CoreError> {
    let IpAddr::V4(destination) = route.route.destination.address else {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "expected IPv4 route destination",
        ));
    };
    let mut message = [0; 60];
    let len = message.len() as u32;
    let flags = REQUEST_ACK | operation;
    message[..4].copy_from_slice(&len.to_ne_bytes());
    message[4..6].copy_from_slice(&message_type.to_ne_bytes());
    message[6..8].copy_from_slice(&flags.to_ne_bytes());
    message[8..12].copy_from_slice(&REQUEST_SEQUENCE.to_ne_bytes());
    message[16] = AddressFamily::INET.as_raw() as u8;
    message[17] = route.route.destination.prefix_len;
    message[20] = MAIN_TABLE;
    message[21] = STATIC_PROTOCOL;
    message[23] = UNICAST;
    for (attribute, (kind, value)) in message[28..].chunks_exact_mut(8).zip([
        (RTA_DST, destination.octets()),
        (RTA_OIF, route.interface_index.to_ne_bytes()),
        (RTA_GATEWAY, route.gateway.octets()),
        (RTA_PRIORITY, route.route.metric.to_ne_bytes()),
    ]) {
        attribute[..2].copy_from_slice(&8_u16.to_ne_bytes());
        attribute[2..4].copy_from_slice(&kind.to_ne_bytes());
        attribute[4..].copy_from_slice(&value);
    }
    Ok(message)
}

fn bounded_route_socket() -> Result<OwnedFd, CoreError> {
    let socket = route_socket()?;
    set_socket_timeout(&socket, Timeout::Recv, Some(Duration::from_secs(2)))
        .map_err(|error| route_failure("could not bound isolated route socket timeout", error))?;
    Ok(socket)
}

fn verify_live_attachment(attachment: &LocalSegmentAttachment) -> Result<u32, CoreError> {
    let socket = bounded_route_socket()?;
    let index = netdevice::name_to_index(&socket, attachment.interface.as_str())
        .map_err(|error| route_failure("could not resolve isolated IPv4 route interface", error))?;
    if !has_ipv4_address(&socket, index, attachment.address)? || !ethernet_link_is_up(index)? {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "isolated route attachment lacks its verified address or carrier",
        ));
    }
    Ok(index)
}

fn route_failure(message: &'static str, error: impl ToString) -> CoreError {
    CoreError::with_diagnostic(ErrorKind::RouteFailure, message, error.to_string())
}

fn stale_route() -> CoreError {
    CoreError::new(
        ErrorKind::InvalidState,
        "isolated IPv4 route changed; replan",
    )
}

fn missing_control_attachment() -> CoreError {
    CoreError::new(
        ErrorKind::InvalidState,
        "isolated PAN control socket requires an owned attachment",
    )
}

fn control_connect_failure(error: std::io::Error) -> CoreError {
    CoreError::with_diagnostic(
        ErrorKind::PanFailure,
        "could not connect isolated PAN control socket",
        error.to_string(),
    )
}
