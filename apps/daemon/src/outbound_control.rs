//! Outbound PANU control bootstrap, bound to an independently owned IPv4 lease.
//!
//! The endpoint comes from the deterministic network plan, never a Bluetooth
//! advertisement or a peer-provided address. An outbound TCP socket remains
//! untrusted until durable approval, pinned TLS 1.3, exporter-bound Hello and
//! registry admission all succeed. This seam does not enable JoinNetwork:
//! production PANU discovery, pre-join enrollment and reconnect are still open.

use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddrV4, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use blueroute_core::{
    CoreError, ErrorKind, Ipv4AddressPool, NetworkId, NodeId, normalized_ipv4_prefix,
};
use blueroute_linux::{
    ActiveIpv4Prefix, BluezBackend, BluezLinkChanges, InterfaceAddress, IpNetworkBackend,
    IpNetworkObservationBackend, NetworkInterfaceHandle, NetworkManagerBackend,
    NetworkManagerChanges, PeerHandle, connect_tcp_from_ipv4_on_device,
};
use blueroute_protocol::control::ControlMessage;
use blueroute_protocol::session::ControlSessionRegistry;
use futures_lite::future;

use crate::control_tls::ControlSessionRead;
use crate::{
    ApprovedControlSetup, CONTROL_TCP_PORT, ControlSessionError, ControlTlsError,
    DurablePeerTrustOperations, JoinIpLease, JoinPanLink, LocalControlTlsIdentity,
    PinnedControlTlsPeer, RegisteredControlSession, RegisteredControlSetupError,
    connect_registered_control_session,
};

/// One bounded socket-read slice per inbound read on the PANU side, as on the host.
const INBOUND_READ_SLICE: Duration = Duration::from_millis(10);
/// At most this many reads per supervision tick, so a flood of frames cannot starve the
/// ownership checks and the outbound Heartbeat.
const MAX_INBOUND_READS_PER_TICK: usize = 16;
/// The Active stage's logical clock starts here (TlsHandshake 1, Hello 2, Active 3).
const ACTIVE_CLOCK_BASE_MS: u64 = 3;

/// Resolve the exact NAP TCP target only from a verified PANU lease.
///
/// This guard must be applied again at the outbound dial boundary even when
/// the join coordinator previously checked the lease: callers must not
/// substitute a foreign interface, network, or IP between setup and TLS.
pub fn planned_panu_control_endpoint(
    network: NetworkId,
    node: NodeId,
    segment: Option<blueroute_core::IpPrefix>,
    link: &JoinPanLink,
    lease: &JoinIpLease,
    pool: Ipv4AddressPool,
) -> Result<SocketAddrV4, CoreError> {
    if network == NetworkId::from_bytes([0; 16]) {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "zero NetworkId cannot select a PANU control endpoint",
        ));
    }
    let star = blueroute_core::star_addresses(network, pool, segment, node)?;
    if lease.address().owner != network || lease.carrier() != link.interface() {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU control lease has foreign network or interface ownership",
        ));
    }
    if lease.address().prefix != star.client {
        return Err(CoreError::new(
            ErrorKind::AddressConflict,
            "PANU control lease does not match the deterministic client address",
        ));
    }
    let IpAddr::V4(host) = star.hub.address else {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU control target must be IPv4",
        ));
    };
    Ok(SocketAddrV4::new(host, CONTROL_TCP_PORT))
}

/// Require a fresh NetworkManager ownership snapshot *and* a kernel-facing
/// active-prefix observation for the exact PANU lease. A configured but inactive
/// profile, a duplicate source address on another interface or network, or
/// unknown interface provenance must never authorize a TCP dial.
/// This is a pre-dial guard, not a substitute
/// for continuous link supervision or binding the socket to a device.
fn require_live_panu_lease(
    lease: &JoinIpLease,
    owned: &[InterfaceAddress],
    active: &[ActiveIpv4Prefix],
) -> Result<(), CoreError> {
    if !owned.iter().any(|address| address == lease.address()) {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU control source address is not currently owned by BlueRoute",
        ));
    }
    // A matching lease does not prove exclusive ownership: the same address
    // may also be assigned to a foreign network or interface. Reject such
    // ambiguous snapshots rather than allowing a source-bound SYN to escape
    // through an unintended route. Compare the host IP, not the full prefix:
    // an overlapping /24 and /32 can assign the same IPv4 source address.
    if owned.iter().any(|address| {
        address.prefix.address == lease.address().prefix.address && address != lease.address()
    }) {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU control source address has conflicting NetworkManager ownership",
        ));
    }
    // NetworkManager's active observation reports each address as its network (and each route
    // by its destination), not the host address, so the exact host address is proven by the
    // ownership snapshot above and the active side is compared by segment (RIG-07: comparing
    // the host address against network prefixes could never match).
    let lease_address = lease.address().prefix.address;
    let segment = normalized_ipv4_prefix(lease.address().prefix)?;
    let is_lease_segment = |prefix: &ActiveIpv4Prefix| {
        prefix.interface.as_ref() == Some(lease.interface())
            && normalized_ipv4_prefix(prefix.prefix).ok() == Some(segment)
    };
    if !active.iter().any(is_lease_segment) {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU control source address is not active on the owned interface",
        ));
    }
    // The expected interface may be present alongside an unexpected (or
    // unidentifiable) interface carrying the same source. Presence alone is not
    // sufficient evidence of a unique PANU source: anything else active that covers the
    // lease address, other than a default route, makes it ambiguous.
    if active.iter().any(|prefix| {
        prefix.prefix.prefix_len > 0
            && ipv4_prefix_contains(prefix.prefix, lease_address)
            && !is_lease_segment(prefix)
    }) {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "PANU control source address has ambiguous active interface or prefix",
        ));
    }
    Ok(())
}

fn ipv4_prefix_contains(prefix: blueroute_core::IpPrefix, address: IpAddr) -> bool {
    match (prefix.address, address) {
        (IpAddr::V4(network), IpAddr::V4(address)) if prefix.prefix_len <= 32 => {
            let mask = u32::MAX
                .checked_shl(32 - u32::from(prefix.prefix_len))
                .unwrap_or(0);
            u32::from(network) & mask == u32::from(address) & mask
        }
        _ => false,
    }
}

/// What a control dial is given: the owned source address, the planned endpoint, the PANU
/// device it must leave from, and the handshake deadline (T7c slice 2).
pub struct ControlDial<'a> {
    pub source: Ipv4Addr,
    pub endpoint: SocketAddrV4,
    pub interface: &'a NetworkInterfaceHandle,
    pub deadline: Instant,
}

/// The two things that differ between the default mode and routes mode (T7c slice 3): how the
/// source-bound TCP connection is made, and how the lease is proven live. Every other guard, the
/// post-connect source check and the TLS session are the same in both.
pub trait ControlTransport: Send + Sync {
    /// Make the connection. The caller refuses a socket that did not leave from `dial.source`.
    fn connect(&self, dial: ControlDial<'_>) -> Result<TcpStream, CoreError>;

    /// `None`: prove the lease from NetworkManager, as always. `Some`: this transport proves it
    /// itself, because the address is not in NetworkManager.
    fn prove_lease(&self, _route: &PanuControlRoute<'_>) -> Option<Result<(), CoreError>> {
        None
    }
}

/// The default: a socket made in the daemon's own namespace, bound to the PANU device, and a
/// lease proven by NetworkManager.
pub struct HostNamespaceTransport;

pub static HOST_TRANSPORT: HostNamespaceTransport = HostNamespaceTransport;

impl ControlTransport for HostNamespaceTransport {
    fn connect(&self, dial: ControlDial<'_>) -> Result<TcpStream, CoreError> {
        connect_in_host_namespace(dial)
    }
}

/// A socket made in the daemon's own namespace, bound to the PANU device.
pub fn connect_in_host_namespace(dial: ControlDial<'_>) -> Result<TcpStream, CoreError> {
    connect_tcp_from_ipv4_on_device(dial.source, dial.endpoint, dial.interface, dial.deadline)
        .map_err(|error| {
            CoreError::with_diagnostic(
                ErrorKind::PanFailure,
                "unable to dial the planned NAP control endpoint from the owned PANU address and device",
                error.to_string(),
            )
        })
}

/// Prove the route's lease live: by the transport when it does so itself, else from the
/// NetworkManager snapshot `snapshot` reads.
fn prove_live_lease(
    route: &PanuControlRoute<'_>,
    snapshot: impl FnOnce() -> Result<(Vec<InterfaceAddress>, Vec<ActiveIpv4Prefix>), CoreError>,
) -> Result<(), CoreError> {
    if let Some(proof) = route.transport.prove_lease(route) {
        return proof;
    }
    let (owned, active) = snapshot()?;
    require_live_panu_lease(route.lease, &owned, &active)
}

fn network_manager_snapshot() -> Result<(Vec<InterfaceAddress>, Vec<ActiveIpv4Prefix>), CoreError> {
    let backend = future::block_on(NetworkManagerBackend::connect_system())?;
    let owned = future::block_on(backend.addresses())?;
    let active = future::block_on(backend.active_ipv4_prefixes_with_interfaces())?;
    Ok((owned, active))
}

/// PANU route provenance supplied by the join runtime, not a remote peer.
/// This is revalidated at every outbound dial.
pub struct PanuControlRoute<'a> {
    pub link: &'a JoinPanLink,
    pub lease: &'a JoinIpLease,
    pub pool: Ipv4AddressPool,
    /// This node: the lease must be its own client address (P9-004 T6d3c2).
    pub node: NodeId,
    /// The hub's segment when the hub is not the network's first host (T6d3c2b); `None` for
    /// the bootstrap star.
    pub segment: Option<blueroute_core::IpPrefix>,
    /// How the socket is made and, in routes mode, how the lease is proven (T7c slice 3).
    pub transport: &'a dyn ControlTransport,
}

/// Dial the planned NAP endpoint and return a registered, authenticated
/// control session, never an unverified TCP socket.
///
/// Durable peer approval and the exact enrolled SPKI pin are checked *before*
/// dialing. The connected socket must also use the owned PANU lease's source
/// address. TLS, exporter-bound Hello and active registration independently
/// recheck identity and approval. No caller may treat a successful TCP dial
/// alone as network membership.
///
/// The socket is additionally bound to the PANU device before connecting;
/// link-loss supervision and joiner enrollment are still required
/// before wiring this into production JoinNetwork.
pub fn connect_registered_panu_control_session<'a>(
    route: PanuControlRoute<'_>,
    local: &LocalControlTlsIdentity,
    expected: PinnedControlTlsPeer,
    trust: &'a DurablePeerTrustOperations,
    setup: ApprovedControlSetup,
    registry: Arc<Mutex<ControlSessionRegistry>>,
) -> Result<RegisteredControlSession<'a>, CoreError> {
    if route.node != local.node() {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "the PANU control route is for another node",
        ));
    }
    let endpoint = planned_panu_control_endpoint(
        setup.network,
        route.node,
        route.segment,
        route.link,
        route.lease,
        route.pool,
    )?;
    if expected.network() != setup.network || expected.node() == local.node() {
        return Err(CoreError::new(
            ErrorKind::AuthenticationFailed,
            "outbound control pin is not scoped to the requested remote peer and network",
        ));
    }
    trust.require_approved_pinned_tls_peer(
        setup.network,
        expected.node(),
        expected.fingerprint(),
    )?;
    if setup.handshake_deadline <= Instant::now() {
        return Err(CoreError::new(
            ErrorKind::AuthenticationFailed,
            "outbound control handshake deadline expired before TCP dial",
        ));
    }
    // A remembered JoinIpLease alone is not proof that the source address
    // remains applied to the PANU interface. Fail closed before any SYN if
    // NetworkManager no longer owns it or the active interface changed.
    prove_live_lease(&route, network_manager_snapshot)?;
    // A stale NetworkManager address does not establish a live Bluetooth PANU.
    // Re-observe the exact BlueZ peer/interface before allowing any TCP SYN.
    // Do this after potentially blocking NetworkManager observations so a
    // detached or replaced PANU cannot be accepted from the old join handle.
    let bluez = future::block_on(BluezBackend::connect_system())?;
    future::block_on(bluez.require_matching_panu(route.link.attachment()))?;
    // NetworkManager and BlueZ observations may block. Approval or the enrolled key
    // could have been revoked while those backend calls were pending. Recheck
    // durable authorization immediately before allowing any TCP SYN.
    trust.require_approved_pinned_tls_peer(
        setup.network,
        expected.node(),
        expected.fingerprint(),
    )?;

    let IpAddr::V4(source_ip) = route.lease.address().prefix.address else {
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "outbound PANU control requires an owned IPv4 source",
        ));
    };
    // Bind the source *before* connect. A post-connect source-address check
    // alone could already have sent an untrusted SYN over another interface.
    let socket = dial_owned_source(
        route.transport,
        ControlDial {
            source: source_ip,
            endpoint,
            interface: route.link.interface(),
            deadline: setup.handshake_deadline,
        },
    )?;
    let network = setup.network;
    let peer = expected.node();
    let fingerprint = expected.fingerprint();
    let deadline = setup.handshake_deadline;
    let session =
        connect_registered_control_session(socket, local, expected, trust, setup, registry)
            .map_err(|error| control_setup_failure(&error, Instant::now() >= deadline))?;

    // A PANU can disappear or be replaced during TLS/Hello. The pre-dial
    // snapshot cannot authorize retaining an authenticated session after that
    // transition. Dropping the owner on any failure closes the TLS socket and
    // retires its exact registry generation.
    retain_after_post_auth_checks(session, || {
        if Instant::now() >= deadline {
            return Err(CoreError::new(
                ErrorKind::AuthenticationFailed,
                "outbound PANU control deadline expired before post-authentication validation",
            ));
        }
        prove_live_lease(&route, network_manager_snapshot)?;
        let bluez = future::block_on(BluezBackend::connect_system())?;
        future::block_on(bluez.require_matching_panu(route.link.attachment()))?;
        // The backend queries can block, and peer authorization can be
        // revoked during them. Recheck the exact enrolled key last.
        trust.require_approved_pinned_tls_peer(network, peer, fingerprint)?;
        if Instant::now() >= deadline {
            return Err(CoreError::new(
                ErrorKind::AuthenticationFailed,
                "outbound PANU control deadline expired during post-authentication validation",
            ));
        }
        Ok(())
    })
}

/// Dial with `connector`, then refuse a socket that did not leave from `dial.source`: the
/// connector is trusted to bind, but a mistake must not become an authenticated session.
fn dial_owned_source(
    transport: &dyn ControlTransport,
    dial: ControlDial<'_>,
) -> Result<TcpStream, CoreError> {
    let source = dial.source;
    let socket = transport.connect(dial)?;
    let local = socket.local_addr().map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::PanFailure,
            "unable to inspect outbound PANU control source address",
            error.to_string(),
        )
    })?;
    if local.ip() != IpAddr::V4(source) {
        let _ = socket.shutdown(Shutdown::Both);
        return Err(CoreError::new(
            ErrorKind::InvalidState,
            "outbound control TCP source does not match the owned PANU address",
        ));
    }
    Ok(socket)
}

/// Keep a registered transport only after all post-handshake ownership and
/// authorization checks succeed. Error unwinding drops the registered owner,
/// which shuts down its socket before retiring the session generation.
fn retain_after_post_auth_checks<T>(
    session: T,
    validate: impl FnOnce() -> Result<(), CoreError>,
) -> Result<T, CoreError> {
    validate()?;
    Ok(session)
}

/**
 * Revalidate an already registered outbound PANU TLS generation during active
 * supervision. The caller must invoke this on each bounded worker tick, not
 * just once after Hello: neither the original source lease nor a successful
 * TLS handshake is a permanent Bluetooth attachment ownership lease.
 *
 * Any failed check closes the owned TLS socket and retires its exact registry
 * generation. This is a reusable supervision seam; the daemon's outbound
 * PANU worker and reconnect orchestration are not yet wired to call it.
 */
/// A supervised PANU session rereads NetworkManager to prove its address lease is still live as
/// soon as NetworkManager reports a change, and at least this often in case a notice is lost.
/// Reading every profile's settings and every device cost about 15 ms of CPU on the rig's client;
/// on a timer it was the largest part of a joined client's idle CPU (RIG-23, RIG-27). The
/// approval, frame and heartbeat checks still run every second.
const LEASE_RECHECK_INTERVAL: Duration = Duration::from_secs(30);

/// Likewise the BlueZ link check: as soon as BlueZ reports a change to the peer, its network
/// profile or its adapter, and at least this often in case a notice is lost (RIG-28). Three
/// property reads every second were the largest remaining part of a joined client's idle CPU.
const LINK_RECHECK_INTERVAL: Duration = Duration::from_secs(10);

/// The system-bus connections a supervised PANU session observes NetworkManager and BlueZ
/// through, opened once per session instead of every tick. Any failed tick drops them, so the
/// next session starts on fresh connections and rereads NetworkManager at once.
pub struct PanuObservationBackends {
    network_manager: NetworkManagerBackend,
    network_manager_changes: NetworkManagerChanges,
    bluez: BluezBackend,
    bluez_changes: BluezLinkChanges,
    lease_observed_at: Option<Instant>,
    link_observed_at: Option<Instant>,
}

impl PanuObservationBackends {
    fn connect(peer: &PeerHandle) -> Result<Self, CoreError> {
        // Subscribe before the first reads (due at once), so no change in between is missed.
        let network_manager_changes = future::block_on(NetworkManagerChanges::connect_system())?;
        let bluez_changes = future::block_on(BluezLinkChanges::connect_system(peer))?;
        Ok(Self {
            network_manager: future::block_on(NetworkManagerBackend::connect_system())?,
            network_manager_changes,
            bluez: future::block_on(BluezBackend::connect_system())?,
            bluez_changes,
            lease_observed_at: None,
            link_observed_at: None,
        })
    }
}

/// Whether to reread now: on a change notice, at first, and once `interval` has passed.
fn observation_due(
    observed_at: Option<Instant>,
    now: Instant,
    changed: bool,
    interval: Duration,
) -> bool {
    changed || observed_at.is_none_or(|last| now.saturating_duration_since(last) >= interval)
}

pub fn supervise_registered_panu_control_session(
    session: &mut RegisteredControlSession<'_>,
    route: PanuControlRoute<'_>,
    trust: &DurablePeerTrustOperations,
    expected: &PinnedControlTlsPeer,
    backends: &mut Option<PanuObservationBackends>,
) -> Result<(), CoreError> {
    let result = supervise_with_backends(session, route, trust, expected, backends);
    if result.is_err() {
        *backends = None;
    }
    result
}

fn supervise_with_backends(
    session: &mut RegisteredControlSession<'_>,
    route: PanuControlRoute<'_>,
    trust: &DurablePeerTrustOperations,
    expected: &PinnedControlTlsPeer,
    backends: &mut Option<PanuObservationBackends>,
) -> Result<(), CoreError> {
    cancel_on_failed_supervision(
        session,
        |session| {
            if session.network() != expected.network() || session.peer() != expected.node() {
                return Err(CoreError::new(
                    ErrorKind::AuthenticationFailed,
                    "outbound PANU supervisor expected a different authenticated peer",
                ));
            }
            planned_panu_control_endpoint(
                session.network(),
                route.node,
                route.segment,
                route.link,
                route.lease,
                route.pool,
            )?;
            // A revoked peer should lose its transport without waiting for
            // a potentially blocking NetworkManager or BlueZ observation.
            session.revalidate_approval().map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::AuthenticationFailed,
                    "outbound PANU TLS session no longer has durable approval",
                    error.to_string(),
                )
            })?;
            if backends.is_none() {
                *backends = Some(PanuObservationBackends::connect(route.link.peer())?);
            }
            let Some(observed) = backends.as_mut() else {
                return Err(CoreError::new(
                    ErrorKind::InvalidState,
                    "PANU observation backends are not connected",
                ));
            };
            let now = Instant::now();
            // Drain the notices before reading: a change during the read is seen next tick.
            let changed = observed.network_manager_changes.take_changed()?;
            if let Some(proof) = route.transport.prove_lease(&route) {
                // The address is not in NetworkManager, so there is no change notice to wait
                // for: the transport proves it every tick.
                proof?;
            } else if observation_due(
                observed.lease_observed_at,
                now,
                changed,
                LEASE_RECHECK_INTERVAL,
            ) {
                let owned = future::block_on(observed.network_manager.addresses())?;
                let active = future::block_on(
                    observed
                        .network_manager
                        .active_ipv4_prefixes_with_interfaces(),
                )?;
                require_live_panu_lease(route.lease, &owned, &active)?;
                observed.lease_observed_at = Some(now);
            }
            let changed = observed.bluez_changes.take_changed()?;
            if observation_due(
                observed.link_observed_at,
                now,
                changed,
                LINK_RECHECK_INTERVAL,
            ) {
                future::block_on(
                    observed
                        .bluez
                        .require_matching_panu(route.link.attachment()),
                )?;
                observed.link_observed_at = Some(now);
            }
            // Approval may change during backend observations. Check again
            // before the caller is permitted to perform more session I/O.
            trust.require_approved_pinned_tls_peer(
                session.network(),
                session.peer(),
                expected.fingerprint(),
            )?;
            session.revalidate_approval().map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::AuthenticationFailed,
                    "outbound PANU TLS approval changed during supervision",
                    error.to_string(),
                )
            })
        },
        RegisteredControlSession::cancel,
    )
}

/// A failed observation must retire its owned transport before the caller
/// can schedule a replacement. Keep this contract independently testable
/// without requiring a physical Bluetooth controller or system D-Bus.
fn cancel_on_failed_supervision<T>(
    owner: &mut T,
    validate: impl FnOnce(&mut T) -> Result<(), CoreError>,
    cancel: impl FnOnce(&mut T),
) -> Result<(), CoreError> {
    let result = validate(owner);
    if result.is_err() {
        cancel(owner);
    }
    result
}

/// Revalidate an already authenticated PANU owner once per bounded interval
/// until the daemon requests shutdown or an ownership check fails.
///
/// This is a blocking worker-thread entry point, not a spawned daemon worker.
/// It closes the exact registered TLS generation on *all* exit paths,
/// including shutdown requested before the first tick or during observation.
/// The caller must still implement bounded authenticated frame I/O, heartbeat
/// handling, link-loss wakeups and reconnect orchestration separately; this
/// function alone does not enable production JoinNetwork.
pub fn run_registered_panu_supervision_until_stopped(
    session: &mut RegisteredControlSession<'_>,
    route: PanuControlRoute<'_>,
    trust: &DurablePeerTrustOperations,
    expected: &PinnedControlTlsPeer,
    stop: &AtomicBool,
    topology: JoinerTopology<'_>,
) -> Result<(), CoreError> {
    let mut last_heartbeat = Instant::now();
    let admitted = last_heartbeat;
    let mut backends = None;
    let mut records_offered_at = None;
    run_bounded_supervision_until_stopped(
        session,
        stop,
        Duration::from_secs(1),
        |session| {
            supervise_registered_panu_control_session(
                session,
                PanuControlRoute {
                    link: route.link,
                    lease: route.lease,
                    pool: route.pool,
                    node: route.node,
                    segment: route.segment,
                    transport: route.transport,
                },
                trust,
                expected,
                &mut backends,
            )?;
            // A stop requested during a blocking backend observation must
            // never cause another outbound TLS write.
            if stop.load(Ordering::Acquire) {
                return Ok(());
            }
            drain_inbound_control_frames(session, |session| {
                let now_ms = active_clock_ms(admitted, Instant::now()).ok_or_else(|| {
                    ControlSessionError::Transport(std::io::Error::other(
                        "outbound PANU session clock regressed",
                    ))
                })?;
                let read = session.receive_next_with_budget_at(now_ms, INBOUND_READ_SLICE);
                if let Ok(ControlSessionRead::Frames(frames)) = &read {
                    crate::topology_exchange::receive_frames(
                        topology.exchange,
                        frames,
                        session.peer(),
                        session.peer_key(),
                    );
                }
                read
            })?;
            if stop.load(Ordering::Acquire) {
                return Ok(());
            }
            send_supervised_heartbeat_if_due(
                session,
                &mut last_heartbeat,
                Instant::now(),
                Duration::from_secs(5),
                Duration::from_millis(100),
                |session, deadline| {
                    session.send_heartbeat_until(deadline).map_err(|error| {
                        CoreError::with_diagnostic(
                            ErrorKind::PanFailure,
                            "authenticated outbound PANU heartbeat failed",
                            error.to_string(),
                        )
                    })
                },
            )?;
            // P9-004 T5b: this client's own record, offered to its host with what it relays.
            let local = joined_client_topology(
                session.network(),
                topology.identity.node(),
                topology.capabilities,
                (session.peer(), session.peer_key()),
                topology.radio,
            );
            // T6e2c3a: a member hub's control worker signs its record, with this uplink noted.
            let now_ms = crate::unix_time_ms();
            topology
                .exchange
                .note_uplink(session.peer(), session.peer_key(), now_ms);
            if !topology.exchange.hosting_noted(now_ms) {
                crate::topology_exchange::refresh_if_sending(
                    topology.exchange,
                    &local,
                    topology.identity,
                );
            }
            crate::topology_exchange::offer_records_if_due(
                topology.exchange,
                session,
                &mut records_offered_at,
                Duration::from_millis(100),
            )
            .map_err(|error| {
                CoreError::with_diagnostic(
                    ErrorKind::PanFailure,
                    "authenticated outbound PANU topology record failed",
                    error.to_string(),
                )
            })
        },
        RegisteredControlSession::cancel,
    )
}

/// What the joiner's supervision needs for the topology record exchange (P9-004 T5b).
#[derive(Clone, Copy)]
pub struct JoinerTopology<'a> {
    pub exchange: &'a crate::topology_exchange::TopologyExchange,
    pub identity: &'a LocalControlTlsIdentity,
    pub capabilities: &'a blueroute_core::NodeCapabilities,
    /// With acting on, the address of the adapter this client's link uses, signed into its
    /// record as a radio hint so its hub can tell which link is this client's. `None` signs none.
    pub radio: Option<[u8; 6]>,
}

/// A joined client's own record: its host is its uplink, the one member it approved itself,
/// and with `radio` its link's adapter address (P9-004; rig 2026-12-15).
pub(crate) fn joined_client_topology(
    network: NetworkId,
    node: blueroute_core::NodeId,
    capabilities: &blueroute_core::NodeCapabilities,
    host: (
        blueroute_core::NodeId,
        blueroute_protocol::peer_pin::SpkiSha256,
    ),
    radio: Option<[u8; 6]>,
) -> crate::topology_exchange::LocalTopology {
    crate::topology_exchange::LocalTopology {
        network,
        node,
        capabilities: capabilities.clone(),
        hosted: None,
        uplink: Some(host.0),
        peers: [host].into(),
        // The host is the one member a client pinned itself.
        approved: [host].into(),
        routers: Default::default(),
        revoked: Default::default(),
        radio,
    }
}

/// Classify a failed TLS/Hello/registry setup. Running out of time, or a transport error, is the
/// link being slow or briefly gone, not the host's key being wrong: it is retried (bounded) like
/// any other transport failure (RIG-13). Every other failure, such as a certificate that does not
/// match the enrolled key, stays an authentication failure that needs a person.
fn control_setup_failure(error: &RegisteredControlSetupError, deadline_passed: bool) -> CoreError {
    let timing = match error {
        RegisteredControlSetupError::Control(ControlSessionError::Transport(_)) => true,
        RegisteredControlSetupError::Control(ControlSessionError::Authentication(
            ControlTlsError::HandshakeDeadlineExpired,
        )) => true,
        // A Hello exchange cut off by the shared deadline reports a generic failure.
        RegisteredControlSetupError::Control(ControlSessionError::Authentication(
            ControlTlsError::HelloExchangeFailed,
        )) => deadline_passed,
        _ => false,
    };
    if timing {
        CoreError::with_diagnostic(
            ErrorKind::PanFailure,
            "the host did not complete the control handshake in time",
            error.to_string(),
        )
    } else {
        CoreError::with_diagnostic(
            ErrorKind::AuthenticationFailed,
            "outbound PANU control TLS/Hello/registry admission failed",
            error.to_string(),
        )
    }
}

/// Consume the host's verified inbound frames, at most `MAX_INBOUND_READS_PER_TICK` per tick.
/// Reading is what proves the host is alive: the ingress layer ends the session when the host's
/// idle deadline passes without a valid frame. Without it the host's Heartbeats pile up unread
/// until its own writes stall and it drops the session (RIG-13). A Goodbye, EOF or any read
/// failure ends this session; the caller reconnects.
fn drain_inbound_control_frames<T>(
    owner: &mut T,
    mut read: impl FnMut(&mut T) -> Result<ControlSessionRead, ControlSessionError>,
) -> Result<(), CoreError> {
    for _ in 0..MAX_INBOUND_READS_PER_TICK {
        match read(owner) {
            Ok(ControlSessionRead::Idle) => return Ok(()),
            Ok(ControlSessionRead::Frames(frames)) => {
                if frames
                    .iter()
                    .any(|frame| matches!(frame.message, ControlMessage::NetworkClosed))
                {
                    return Err(crate::control_supervisor::host_closed_network());
                }
                if frames
                    .iter()
                    .any(|frame| matches!(frame.message, ControlMessage::Goodbye))
                {
                    return Err(CoreError::new(
                        ErrorKind::PanFailure,
                        "the host ended the control session",
                    ));
                }
            }
            Ok(ControlSessionRead::Closed) => {
                return Err(CoreError::new(
                    ErrorKind::PanFailure,
                    "the host closed the control session",
                ));
            }
            Err(error) => {
                return Err(CoreError::with_diagnostic(
                    ErrorKind::PanFailure,
                    "the control session to the host ended",
                    error.to_string(),
                ));
            }
        }
    }
    Ok(())
}

/// Map wall time since this session was admitted onto the Active stage's logical clock. A
/// regressed or overflowing clock cannot grant extra session lifetime.
fn active_clock_ms(admitted: Instant, now: Instant) -> Option<u64> {
    let elapsed = now.checked_duration_since(admitted)?;
    u64::try_from(elapsed.as_millis())
        .ok()?
        .checked_add(ACTIVE_CLOCK_BASE_MS)
}

/// Emit an authenticated Heartbeat only after a successful ownership check.
/// The active TLS owner enforces the absolute write deadline and retires its
/// exact registry generation on a failed write. Never advance the schedule
/// after a failed send, and reject regressed clock observations.
fn send_supervised_heartbeat_if_due<T>(
    owner: &mut T,
    last_sent: &mut Instant,
    now: Instant,
    interval: Duration,
    budget: Duration,
    send: impl FnOnce(&mut T, Instant) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    let elapsed = now.checked_duration_since(*last_sent).ok_or_else(|| {
        CoreError::new(
            ErrorKind::InvalidState,
            "outbound PANU heartbeat clock regressed",
        )
    })?;
    if elapsed < interval {
        return Ok(());
    }
    let deadline = now.checked_add(budget).ok_or_else(|| {
        CoreError::new(
            ErrorKind::InvalidState,
            "outbound PANU heartbeat deadline overflow",
        )
    })?;
    send(owner, deadline)?;
    let completed_at = Instant::now();
    if completed_at > deadline {
        return Err(CoreError::new(
            ErrorKind::PanFailure,
            "authenticated outbound PANU heartbeat completed after its deadline",
        ));
    }
    *last_sent = completed_at;
    Ok(())
}

/// The scheduler and cancellation contract can be exercised without BlueZ,
/// NetworkManager or real TLS. A spurious unpark cannot suppress the next
/// observation; cancellation is checked both before and after each tick.
fn run_bounded_supervision_until_stopped<T>(
    owner: &mut T,
    stop: &AtomicBool,
    interval: Duration,
    mut tick: impl FnMut(&mut T) -> Result<(), CoreError>,

    cancel: impl FnOnce(&mut T),
) -> Result<(), CoreError> {
    debug_assert!(!interval.is_zero());
    let outcome = loop {
        if stop.load(Ordering::Acquire) {
            break Ok(());
        }
        if let Err(error) = tick(owner) {
            break Err(error);
        }
        if stop.load(Ordering::Acquire) {
            break Ok(());
        }
        let next_tick = Instant::now() + interval;
        while !stop.load(Ordering::Acquire) {
            let remaining = next_tick.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            thread::park_timeout(remaining.min(Duration::from_millis(100)));
        }
    };
    // Cancel even if the caller had requested shutdown before the first tick.
    // For a real registered owner this shuts down TCP before registry removal.
    cancel(owner);
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use blueroute_core::Ipv4StarAddressPlan;

    #[test]
    fn the_lease_and_link_are_reread_at_first_on_change_and_then_every_interval() {
        for interval in [LEASE_RECHECK_INTERVAL, LINK_RECHECK_INTERVAL] {
            let due = |at, now, changed| observation_due(at, now, changed, interval);
            let start = Instant::now();
            assert!(due(None, start, false));
            assert!(!due(Some(start), start + Duration::from_secs(1), false));
            assert!(!due(
                Some(start),
                start + interval - Duration::from_millis(1),
                false
            ));
            assert!(due(Some(start), start + interval, false));
            // A change notice forces a reread at once.
            assert!(due(Some(start), start + Duration::from_secs(1), true));
            // A clock that appears to go backwards never forces or skips work unexpectedly.
            assert!(!due(Some(start + Duration::from_secs(1)), start, false));
        }
        // The link fallback stays short enough to notice a lost notice quickly.
        assert!(LINK_RECHECK_INTERVAL <= Duration::from_secs(10));
    }
    use blueroute_linux::{
        InterfaceAddress, NetworkInterfaceHandle, NetworkMembershipStore, PanAttachment, PanRole,
        PeerHandle,
    };
    use blueroute_protocol::control::HelloFacts;
    use blueroute_protocol::session::{ConnectionDeadline, ConnectionStage};

    #[test]
    fn post_auth_validation_drops_registered_owner_on_loss_or_revocation() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct Owner(Arc<AtomicUsize>);
        impl Drop for Owner {
            fn drop(&mut self) {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        }

        for kind in [ErrorKind::PanFailure, ErrorKind::AuthenticationFailed] {
            let dropped = Arc::new(AtomicUsize::new(0));
            let result = retain_after_post_auth_checks(Owner(Arc::clone(&dropped)), || {
                Err(CoreError::new(
                    kind,
                    "injected post-handshake ownership failure",
                ))
            });
            assert!(result.is_err());
            assert_eq!(dropped.load(Ordering::SeqCst), 1);
        }

        let dropped = Arc::new(AtomicUsize::new(0));
        let owner = retain_after_post_auth_checks(Owner(Arc::clone(&dropped)), || Ok(()))
            .expect("valid post-authentication checks retain the owner");
        assert_eq!(dropped.load(Ordering::SeqCst), 0);
        drop(owner);
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn active_supervision_cancels_owner_on_lease_loss_or_revocation() {
        struct Owner {
            live: bool,
            cancels: usize,
        }
        for kind in [
            ErrorKind::InvalidState,
            ErrorKind::PanFailure,
            ErrorKind::AuthenticationFailed,
        ] {
            let mut owner = Owner {
                live: true,
                cancels: 0,
            };
            let error = cancel_on_failed_supervision(
                &mut owner,
                |_| Err(CoreError::new(kind, "injected active PANU ownership loss")),
                |owner| {
                    owner.live = false;
                    owner.cancels += 1;
                },
            )
            .unwrap_err();
            assert_eq!(error.kind(), kind);
            assert!(!owner.live);
            assert_eq!(owner.cancels, 1);
        }
        let mut owner = Owner {
            live: true,
            cancels: 0,
        };
        cancel_on_failed_supervision(
            &mut owner,
            |_| Ok(()),
            |owner| {
                owner.live = false;
                owner.cancels += 1;
            },
        )
        .unwrap();
        assert!(owner.live);
        assert_eq!(owner.cancels, 0);
    }

    #[test]
    fn bounded_supervisor_retires_owner_on_prestart_and_mid_tick_stop() {
        struct Owner {
            ticks: usize,
            cancels: usize,
        }
        for initially_stopped in [true, false] {
            let stop = AtomicBool::new(initially_stopped);
            let mut owner = Owner {
                ticks: 0,
                cancels: 0,
            };
            run_bounded_supervision_until_stopped(
                &mut owner,
                &stop,
                Duration::from_millis(1),
                |owner| {
                    owner.ticks += 1;
                    stop.store(true, Ordering::Release);
                    Ok(())
                },
                |owner| owner.cancels += 1,
            )
            .unwrap();
            assert_eq!(owner.ticks, usize::from(!initially_stopped));
            assert_eq!(owner.cancels, 1);
        }
    }

    #[test]
    fn bounded_supervisor_rechecks_and_cancels_after_observation_failure() {
        struct Owner {
            ticks: usize,
            cancels: usize,
        }
        let stop = AtomicBool::new(false);
        let mut owner = Owner {
            ticks: 0,
            cancels: 0,
        };
        let error = run_bounded_supervision_until_stopped(
            &mut owner,
            &stop,
            Duration::from_millis(1),
            |owner| {
                owner.ticks += 1;
                if owner.ticks == 3 {
                    Err(CoreError::new(
                        ErrorKind::PanFailure,
                        "injected replacement PANU attachment",
                    ))
                } else {
                    Ok(())
                }
            },
            |owner| owner.cancels += 1,
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert_eq!(owner.ticks, 3);
        assert_eq!(owner.cancels, 1);
    }

    #[test]
    fn supervised_heartbeat_is_rate_limited_and_failure_does_not_renew_schedule() {
        let mut writes = 0_usize;
        let mut last_sent = Instant::now();
        let interval = Duration::from_secs(5);
        let budget = Duration::from_millis(100);
        let not_due = last_sent + Duration::from_secs(4);
        send_supervised_heartbeat_if_due(
            &mut writes,
            &mut last_sent,
            not_due,
            interval,
            budget,
            |writes, _| {
                *writes += 1;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(writes, 0);

        let due = last_sent + interval;
        let original_last_sent = last_sent;
        let error = send_supervised_heartbeat_if_due(
            &mut writes,
            &mut last_sent,
            due,
            interval,
            budget,
            |writes, deadline| {
                *writes += 1;
                assert_eq!(deadline, due + budget);
                Err(CoreError::new(
                    ErrorKind::PanFailure,
                    "injected TLS write failure",
                ))
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert_eq!(writes, 1);
        assert_eq!(last_sent, original_last_sent);

        // The next eligible tick may retry only after the caller has
        // supervised the owner again. In production the failed send causes
        // the outer supervisor to cancel the registered TLS generation.
        send_supervised_heartbeat_if_due(
            &mut writes,
            &mut last_sent,
            due,
            interval,
            budget,
            |writes, deadline| {
                *writes += 1;
                assert_eq!(deadline, due + budget);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(writes, 2);
        assert!(last_sent >= original_last_sent);
    }

    #[test]
    fn supervised_heartbeat_rejects_success_reported_after_deadline() {
        let mut writes = 0_usize;
        let mut last_sent = Instant::now() - Duration::from_secs(6);
        let original_last_sent = last_sent;
        let result = send_supervised_heartbeat_if_due(
            &mut writes,
            &mut last_sent,
            Instant::now(),
            Duration::from_secs(5),
            Duration::from_millis(1),
            |writes, deadline| {
                *writes += 1;
                while Instant::now() <= deadline {
                    std::thread::yield_now();
                }
                Ok(())
            },
        );
        assert_eq!(result.unwrap_err().kind(), ErrorKind::PanFailure);
        assert_eq!(writes, 1);
        assert_eq!(last_sent, original_last_sent);
    }

    #[test]
    fn supervised_heartbeat_rejects_regressed_clock_without_tls_write() {
        let mut writes = 0_usize;
        let mut last_sent = Instant::now();
        let before = last_sent - Duration::from_millis(1);
        let error = send_supervised_heartbeat_if_due(
            &mut writes,
            &mut last_sent,
            before,
            Duration::from_secs(5),
            Duration::from_millis(100),
            |writes, _| {
                *writes += 1;
                Ok(())
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert_eq!(writes, 0);
    }

    #[test]
    fn failed_supervised_heartbeat_retires_owner_without_another_tick() {
        struct Owner {
            ticks: usize,
            writes: usize,
            cancels: usize,
        }
        let stop = AtomicBool::new(false);
        let mut owner = Owner {
            ticks: 0,
            writes: 0,
            cancels: 0,
        };
        let mut last_sent = Instant::now() - Duration::from_secs(6);
        let error = run_bounded_supervision_until_stopped(
            &mut owner,
            &stop,
            Duration::from_millis(1),
            |owner| {
                owner.ticks += 1;
                send_supervised_heartbeat_if_due(
                    owner,
                    &mut last_sent,
                    Instant::now(),
                    Duration::from_secs(5),
                    Duration::from_millis(100),
                    |owner, _| {
                        owner.writes += 1;
                        Err(CoreError::new(
                            ErrorKind::PanFailure,
                            "injected TLS failure",
                        ))
                    },
                )
            },
            |owner| owner.cancels += 1,
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert_eq!(owner.ticks, 1);
        assert_eq!(owner.writes, 1);
        assert_eq!(owner.cancels, 1);
    }

    fn fixtures(network: NetworkId) -> (JoinPanLink, JoinIpLease, Ipv4AddressPool) {
        let pool = Ipv4AddressPool::default();
        let peer = PeerHandle::new("/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF").unwrap();
        let interface = NetworkInterfaceHandle::new("bnep-test").unwrap();
        let link = JoinPanLink::new(
            peer.clone(),
            PanAttachment {
                role: PanRole::Panu,
                interface: interface.clone(),
                peer: Some(peer),
            },
        )
        .unwrap();
        let plan = Ipv4StarAddressPlan::for_network(network, pool).unwrap();
        let lease = JoinIpLease::new(InterfaceAddress {
            interface,
            prefix: plan.client(CLIENT).unwrap(),
            owner: network,
        });
        (link, lease, pool)
    }

    /// The client node in these fixtures; its lease is its own client address.
    const CLIENT: NodeId = NodeId::from_bytes([0x71; 16]);

    #[test]

    fn planned_target_is_exact_host_port_for_owned_panu_lease() {
        let network = NetworkId::from_bytes([0x4a; 16]);

        let (link, lease, pool) = fixtures(network);
        let target =
            planned_panu_control_endpoint(network, CLIENT, None, &link, &lease, pool).unwrap();
        let plan = Ipv4StarAddressPlan::for_network(network, pool).unwrap();
        assert_eq!(IpAddr::V4(*target.ip()), plan.host.address);
        assert_eq!(target.port(), CONTROL_TCP_PORT);
    }

    /// T6d3c2b: with a member hub's segment the client dials that hub's `.1` from its own
    /// address there; its bootstrap lease no longer fits, and a segment the plan does not let a
    /// hub serve selects nothing.
    #[test]
    fn a_member_hubs_segment_selects_its_hub_and_the_clients_address_there() {
        let network = NetworkId::from_bytes([0x5a; 16]);
        let (link, bootstrap_lease, pool) = fixtures(network);
        let segment =
            blueroute_core::IpPrefix::new(IpAddr::V4(std::net::Ipv4Addr::new(10, 201, 91, 0)), 24)
                .unwrap();
        let lease = JoinIpLease::new(InterfaceAddress {
            prefix: blueroute_core::client_address(segment, CLIENT).unwrap(),
            ..bootstrap_lease.address().clone()
        });
        let target =
            planned_panu_control_endpoint(network, CLIENT, Some(segment), &link, &lease, pool)
                .unwrap();
        assert_eq!(*target.ip(), std::net::Ipv4Addr::new(10, 201, 91, 1));
        assert_eq!(target.port(), CONTROL_TCP_PORT);
        assert!(
            planned_panu_control_endpoint(
                network,
                CLIENT,
                Some(segment),
                &link,
                &bootstrap_lease,
                pool
            )
            .is_err()
        );
        let outside =
            blueroute_core::IpPrefix::new(IpAddr::V4(std::net::Ipv4Addr::new(192, 168, 5, 0)), 24)
                .unwrap();
        assert!(
            planned_panu_control_endpoint(network, CLIENT, Some(outside), &link, &lease, pool)
                .is_err()
        );
    }

    #[test]
    fn foreign_or_stale_panu_lease_never_selects_a_control_target() {
        let network = NetworkId::from_bytes([0x4b; 16]);
        let other = NetworkId::from_bytes([0x4c; 16]);
        let (link, lease, pool) = fixtures(network);
        assert!(
            planned_panu_control_endpoint(
                NetworkId::from_bytes([0; 16]),
                CLIENT,
                None,
                &link,
                &lease,
                pool
            )
            .is_err()
        );
        assert!(planned_panu_control_endpoint(other, CLIENT, None, &link, &lease, pool).is_err());

        let wrong_owner = JoinIpLease::new(InterfaceAddress {
            owner: other,
            ..lease.address().clone()
        });
        assert!(
            planned_panu_control_endpoint(network, CLIENT, None, &link, &wrong_owner, pool)
                .is_err()
        );

        let wrong_interface = JoinIpLease::new(InterfaceAddress {
            interface: NetworkInterfaceHandle::new("bnep-foreign").unwrap(),
            ..lease.address().clone()
        });
        assert!(
            planned_panu_control_endpoint(network, CLIENT, None, &link, &wrong_interface, pool)
                .is_err()
        );

        let other_plan = Ipv4StarAddressPlan::for_network(other, pool).unwrap();
        let wrong_ip = JoinIpLease::new(InterfaceAddress {
            prefix: other_plan.client(CLIENT).unwrap(),
            ..lease.address().clone()
        });
        assert!(
            planned_panu_control_endpoint(network, CLIENT, None, &link, &wrong_ip, pool).is_err()
        );
        // Another node's address in this segment is not this node's lease.
        let someone_else = JoinIpLease::new(InterfaceAddress {
            prefix: Ipv4StarAddressPlan::for_network(network, pool)
                .unwrap()
                .client(NodeId::from_bytes([0x72; 16]))
                .unwrap(),
            ..lease.address().clone()
        });
        assert_ne!(someone_else.address().prefix, lease.address().prefix);
        assert!(
            planned_panu_control_endpoint(network, CLIENT, None, &link, &someone_else, pool)
                .is_err()
        );
    }

    #[test]
    fn outbound_lease_requires_live_address_on_the_exact_owned_interface() {
        let network = NetworkId::from_bytes([0x51; 16]);
        let (_link, lease, _pool) = fixtures(network);
        let owned = vec![lease.address().clone()];
        let active = vec![ActiveIpv4Prefix {
            interface: Some(lease.interface().clone()),
            prefix: lease.address().prefix,
        }];
        assert!(require_live_panu_lease(&lease, &owned, &active).is_ok());

        assert!(require_live_panu_lease(&lease, &[], &active).is_err());
        assert!(require_live_panu_lease(&lease, &owned, &[]).is_err());
        assert!(
            require_live_panu_lease(
                &lease,
                &owned,
                &[ActiveIpv4Prefix {
                    interface: None,
                    prefix: lease.address().prefix,
                }],
            )
            .is_err()
        );
        assert!(
            require_live_panu_lease(
                &lease,
                &owned,
                &[ActiveIpv4Prefix {
                    interface: Some(NetworkInterfaceHandle::new("bnep-foreign").unwrap()),
                    prefix: lease.address().prefix,
                }],
            )
            .is_err()
        );
        assert!(
            require_live_panu_lease(
                &lease,
                &[InterfaceAddress {
                    owner: NetworkId::from_bytes([0x52; 16]),
                    ..lease.address().clone()
                }],
                &active,
            )
            .is_err()
        );
    }

    #[test]
    fn rig_07_the_live_lease_matches_networkmanagers_normalized_observation() {
        // What NetworkManager reports for a live PANU lease: the address as its network, the
        // connected route, and elsewhere a default route.
        let network = NetworkId::from_bytes([0x55; 16]);
        let (link, lease, _pool) = fixtures(network);
        let owned = vec![lease.address().clone()];
        let segment = normalized_ipv4_prefix(lease.address().prefix).unwrap();
        assert_ne!(
            segment,
            lease.address().prefix,
            "the fixture lease is a host address"
        );
        let active = vec![
            ActiveIpv4Prefix {
                interface: Some(link.interface().clone()),
                prefix: segment,
            },
            ActiveIpv4Prefix {
                interface: Some(NetworkInterfaceHandle::new("wlan0").unwrap()),
                prefix: blueroute_core::IpPrefix::new("0.0.0.0".parse().unwrap(), 0).unwrap(),
            },
        ];
        require_live_panu_lease(&lease, &owned, &active).unwrap();
        // The same segment active on another interface is still ambiguous.
        let mut duplicate = active.clone();
        duplicate.push(ActiveIpv4Prefix {
            interface: Some(NetworkInterfaceHandle::new("bnep-foreign").unwrap()),
            prefix: segment,
        });
        assert_eq!(
            require_live_panu_lease(&lease, &owned, &duplicate)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
    }

    #[test]
    fn ambiguous_duplicate_panu_source_fails_closed_even_when_expected_lease_is_present() {
        let network = NetworkId::from_bytes([0x53; 16]);
        let (link, lease, _pool) = fixtures(network);
        let owned = vec![lease.address().clone()];
        let active = vec![ActiveIpv4Prefix {
            interface: Some(link.interface().clone()),
            prefix: lease.address().prefix,
        }];
        assert!(require_live_panu_lease(&lease, &owned, &active).is_ok());

        let foreign_interface = NetworkInterfaceHandle::new("bnep-foreign").unwrap();
        let mut duplicate_owned = owned.clone();
        duplicate_owned.push(InterfaceAddress {
            interface: foreign_interface.clone(),
            ..lease.address().clone()
        });
        assert_eq!(
            require_live_panu_lease(&lease, &duplicate_owned, &active)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );

        let mut foreign_owner = owned.clone();
        foreign_owner.push(InterfaceAddress {
            owner: NetworkId::from_bytes([0x54; 16]),
            ..lease.address().clone()
        });
        assert_eq!(
            require_live_panu_lease(&lease, &foreign_owner, &active)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );

        for interface in [Some(foreign_interface), None] {
            let mut ambiguous_active = active.clone();
            ambiguous_active.push(ActiveIpv4Prefix {
                interface,
                prefix: lease.address().prefix,
            });
            assert_eq!(
                require_live_panu_lease(&lease, &owned, &ambiguous_active)
                    .unwrap_err()
                    .kind(),
                ErrorKind::InvalidState
            );
        }

        // A duplicate host IP with a different subnet mask is still a
        // duplicate source address. The old whole-IpPrefix comparison would
        // incorrectly accept both of these ambiguous snapshots.
        let overlapping_prefix =
            blueroute_core::IpPrefix::new(lease.address().prefix.address, 32).unwrap();
        assert_ne!(overlapping_prefix, lease.address().prefix);
        let mut different_mask_owned = owned.clone();
        different_mask_owned.push(InterfaceAddress {
            interface: NetworkInterfaceHandle::new("bnep-foreign-mask").unwrap(),
            prefix: overlapping_prefix,
            owner: network,
        });
        assert_eq!(
            require_live_panu_lease(&lease, &different_mask_owned, &active)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
        let mut different_mask_active = active.clone();
        different_mask_active.push(ActiveIpv4Prefix {
            interface: Some(NetworkInterfaceHandle::new("bnep-foreign-mask").unwrap()),
            prefix: overlapping_prefix,
        });
        assert_eq!(
            require_live_panu_lease(&lease, &owned, &different_mask_active)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );

        // Even if the duplicate is on the *same* PANU interface, an
        // additional /32 assignment of the same host IP is not the exact
        // exclusive lease we approved. The active observation must fail
        // closed instead of accepting the first matching /24 entry.
        let mut different_mask_same_interface = active.clone();
        different_mask_same_interface.push(ActiveIpv4Prefix {
            interface: Some(link.interface().clone()),
            prefix: overlapping_prefix,
        });
        assert_eq!(
            require_live_panu_lease(&lease, &owned, &different_mask_same_interface)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
    }

    #[test]

    fn wrong_network_pin_is_rejected_before_any_tcp_dial() {
        let network = NetworkId::from_bytes([0x4d; 16]);
        let other = NetworkId::from_bytes([0x4e; 16]);
        let (link, lease, pool) = fixtures(network);
        let local = LocalControlTlsIdentity::generate(CLIENT).unwrap();
        let remote =
            LocalControlTlsIdentity::generate(blueroute_core::NodeId::from_bytes([2; 16])).unwrap();
        let expected =
            PinnedControlTlsPeer::new(other, remote.node(), remote.fingerprint()).unwrap();
        let trust = DurablePeerTrustOperations::new(NetworkMembershipStore::new(
            std::env::temp_dir().join("blueroute-outbound-test-nonexistent-membership"),
        ));

        let mut deadline = ConnectionDeadline::new(0);
        deadline.advance(ConnectionStage::TlsHandshake, 1).unwrap();
        deadline.advance(ConnectionStage::Hello, 2).unwrap();
        deadline.advance(ConnectionStage::Active, 3).unwrap();
        let setup = ApprovedControlSetup {
            network,
            facts: HelloFacts {
                software_version: "outbound-test".to_owned(),
                capabilities: blueroute_core::NodeCapabilities::default(),
                segment: None,
                direct_neighbors: Vec::new(),
            },
            handshake_deadline: Instant::now() + std::time::Duration::from_secs(1),
            active_deadline: deadline,
        };
        let error = connect_registered_panu_control_session(
            PanuControlRoute {
                link: &link,
                lease: &lease,
                pool,
                node: local.node(),
                segment: None,
                transport: &HOST_TRANSPORT,
            },
            &local,
            expected,
            &trust,
            setup,
            Arc::new(Mutex::new(ControlSessionRegistry::new())),
        )
        .err()
        .expect("wrong network pin must be denied before dialing");
        assert_eq!(error.kind(), ErrorKind::AuthenticationFailed);
    }

    /// A transport whose connect step is a closure, and whose lease proof is optional.
    struct TestTransport<F> {
        connect: F,
        proof: Option<Result<(), CoreError>>,
        proofs: AtomicBool,
    }

    impl<F> TestTransport<F> {
        fn new(connect: F) -> Self {
            Self {
                connect,
                proof: None,
                proofs: AtomicBool::new(false),
            }
        }
    }

    impl<F> ControlTransport for TestTransport<F>
    where
        F: Fn(ControlDial<'_>) -> Result<TcpStream, CoreError> + Send + Sync,
    {
        fn connect(&self, dial: ControlDial<'_>) -> Result<TcpStream, CoreError> {
            (self.connect)(dial)
        }

        fn prove_lease(&self, _route: &PanuControlRoute<'_>) -> Option<Result<(), CoreError>> {
            self.proofs.store(true, Ordering::SeqCst);
            self.proof.clone()
        }
    }

    fn route_with<'a>(
        link: &'a JoinPanLink,
        lease: &'a JoinIpLease,
        pool: Ipv4AddressPool,
        transport: &'a dyn ControlTransport,
    ) -> PanuControlRoute<'a> {
        PanuControlRoute {
            link,
            lease,
            pool,
            node: CLIENT,
            segment: None,
            transport,
        }
    }

    #[test]
    fn a_transports_own_lease_proof_replaces_the_networkmanager_snapshot() {
        let (link, lease, pool) = fixtures(NetworkId::from_bytes([0x4d; 16]));
        let refuses = |_: ControlDial<'_>| -> Result<TcpStream, CoreError> { unreachable!() };
        let mut proves = TestTransport::new(refuses);
        proves.proof = Some(Ok(()));
        let snapshot_read = AtomicBool::new(false);
        prove_live_lease(&route_with(&link, &lease, pool, &proves), || {
            snapshot_read.store(true, Ordering::SeqCst);
            Err(CoreError::new(ErrorKind::Internal, "must not be read"))
        })
        .unwrap();
        assert!(!snapshot_read.load(Ordering::SeqCst));

        let mut rejects = TestTransport::new(refuses);
        rejects.proof = Some(Err(CoreError::new(ErrorKind::InvalidState, "not live")));
        let error = prove_live_lease(&route_with(&link, &lease, pool, &rejects), || {
            Err(CoreError::new(ErrorKind::Internal, "must not be read"))
        })
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
    }

    #[test]
    fn without_a_transport_proof_the_networkmanager_snapshot_decides() {
        let (link, lease, pool) = fixtures(NetworkId::from_bytes([0x4d; 16]));
        let transport = TestTransport::new(|_: ControlDial<'_>| -> Result<TcpStream, CoreError> {
            unreachable!()
        });
        // An empty snapshot cannot show the lease, so the default proof refuses.
        let error = prove_live_lease(&route_with(&link, &lease, pool, &transport), || {
            Ok((Vec::new(), Vec::new()))
        })
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        // And a snapshot read that fails is that failure.
        let error = prove_live_lease(&route_with(&link, &lease, pool, &transport), || {
            Err(CoreError::new(
                ErrorKind::NetworkBackendUnavailable,
                "no bus",
            ))
        })
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::NetworkBackendUnavailable);
    }

    #[test]
    fn a_namespace_lease_is_for_the_link_it_rides_on_and_no_other() {
        let network = NetworkId::from_bytes([0x4d; 16]);
        let (link, lease, pool) = fixtures(network);
        let star = blueroute_core::star_addresses(network, pool, None, CLIENT).unwrap();
        let macvlan = NetworkInterfaceHandle::new("brm-slice3").unwrap();
        let on = |carrier: &NetworkInterfaceHandle| {
            JoinIpLease::on_carrier(
                InterfaceAddress {
                    interface: macvlan.clone(),
                    prefix: star.client,
                    owner: network,
                },
                carrier.clone(),
            )
        };
        let planned = |lease: &JoinIpLease| {
            planned_panu_control_endpoint(network, CLIENT, None, &link, lease, pool)
        };
        // The address is on the MACVLAN, but the lease belongs to this link's interface.
        assert!(planned(&on(link.interface())).is_ok());
        // A lease riding on another interface is not this link's.
        let other = NetworkInterfaceHandle::new("bnep-other").unwrap();
        assert_eq!(
            planned(&on(&other)).unwrap_err().kind(),
            ErrorKind::InvalidState
        );
        // A lease without a carrier still has to be on the link itself.
        assert!(planned(&lease).is_ok());
    }

    fn loopback_pair() -> (std::net::TcpListener, SocketAddrV4) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let std::net::SocketAddr::V4(endpoint) = listener.local_addr().unwrap() else {
            unreachable!("bound to an IPv4 address");
        };
        (listener, endpoint)
    }

    #[test]
    fn the_connector_is_given_the_owned_dial_and_its_matching_socket_is_returned() {
        let (listener, endpoint) = loopback_pair();
        let interface = NetworkInterfaceHandle::new("bnep-slice2").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let seen = Mutex::new(None);
        let connector = |dial: ControlDial<'_>| {
            *seen.lock().unwrap() = Some((
                dial.source,
                dial.endpoint,
                dial.interface.clone(),
                dial.deadline,
            ));
            TcpStream::connect(dial.endpoint).map_err(|error| {
                CoreError::with_diagnostic(ErrorKind::PanFailure, "test dial", error.to_string())
            })
        };
        let socket = dial_owned_source(
            &TestTransport::new(connector),
            ControlDial {
                source: Ipv4Addr::LOCALHOST,
                endpoint,
                interface: &interface,
                deadline,
            },
        )
        .unwrap();
        assert_eq!(
            socket.peer_addr().unwrap(),
            std::net::SocketAddr::V4(endpoint)
        );
        assert_eq!(
            seen.lock().unwrap().clone().unwrap(),
            (Ipv4Addr::LOCALHOST, endpoint, interface, deadline)
        );
        drop(listener);
    }

    #[test]
    fn a_socket_that_left_from_another_source_is_shut_down_and_refused() {
        let (listener, endpoint) = loopback_pair();
        let interface = NetworkInterfaceHandle::new("bnep-slice2").unwrap();
        // The connector hands back a loopback socket although the owned source is another address.
        let connector = |dial: ControlDial<'_>| {
            TcpStream::connect(dial.endpoint)
                .map_err(|error| CoreError::new(ErrorKind::PanFailure, error.to_string()))
        };
        let error = dial_owned_source(
            &TestTransport::new(connector),
            ControlDial {
                source: Ipv4Addr::new(10, 201, 0, 2),
                endpoint,
                interface: &interface,
                deadline: Instant::now() + Duration::from_secs(5),
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        // The refused socket was closed: the listener's side reads end of stream.
        let (mut accepted, _) = listener.accept().unwrap();
        accepted
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let mut byte = [0_u8; 1];
        assert_eq!(std::io::Read::read(&mut accepted, &mut byte).unwrap(), 0);
    }

    #[test]
    fn a_connector_failure_is_returned_as_it_is() {
        let interface = NetworkInterfaceHandle::new("bnep-slice2").unwrap();
        let connector = |_: ControlDial<'_>| -> Result<TcpStream, CoreError> {
            Err(CoreError::new(ErrorKind::PanFailure, "no route"))
        };
        let error = dial_owned_source(
            &TestTransport::new(connector),
            ControlDial {
                source: Ipv4Addr::LOCALHOST,
                endpoint: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9),
                interface: &interface,
                deadline: Instant::now() + Duration::from_secs(1),
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert_eq!(error.message(), "no route");
    }

    #[test]
    fn the_host_namespace_connector_reports_a_failed_dial_as_a_pan_failure() {
        let (listener, endpoint) = loopback_pair();
        drop(listener);
        let interface = NetworkInterfaceHandle::new("lo").unwrap();
        let error = connect_in_host_namespace(ControlDial {
            source: Ipv4Addr::LOCALHOST,
            endpoint,
            interface: &interface,
            deadline: Instant::now() + Duration::from_secs(2),
        })
        .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::PanFailure);
        assert!(error.diagnostic().is_some());
    }

    #[test]
    fn a_guard_refusal_never_reaches_the_connector() {
        let network = NetworkId::from_bytes([0x4d; 16]);
        let other = NetworkId::from_bytes([0x4e; 16]);
        let (link, lease, pool) = fixtures(network);
        let local = LocalControlTlsIdentity::generate(CLIENT).unwrap();
        let remote =
            LocalControlTlsIdentity::generate(blueroute_core::NodeId::from_bytes([2; 16])).unwrap();
        let expected =
            PinnedControlTlsPeer::new(other, remote.node(), remote.fingerprint()).unwrap();
        let trust = DurablePeerTrustOperations::new(NetworkMembershipStore::new(
            std::env::temp_dir().join("blueroute-outbound-test-nonexistent-membership"),
        ));
        let mut deadline = ConnectionDeadline::new(0);
        deadline.advance(ConnectionStage::TlsHandshake, 1).unwrap();
        deadline.advance(ConnectionStage::Hello, 2).unwrap();
        deadline.advance(ConnectionStage::Active, 3).unwrap();
        let setup = ApprovedControlSetup {
            network,
            facts: HelloFacts {
                software_version: "outbound-test".to_owned(),
                capabilities: blueroute_core::NodeCapabilities::default(),
                segment: None,
                direct_neighbors: Vec::new(),
            },
            handshake_deadline: Instant::now() + Duration::from_secs(1),
            active_deadline: deadline,
        };
        let called = AtomicBool::new(false);
        let connector = |_: ControlDial<'_>| -> Result<TcpStream, CoreError> {
            called.store(true, Ordering::SeqCst);
            Err(CoreError::new(ErrorKind::Internal, "must not be called"))
        };
        let transport = TestTransport::new(connector);
        let error = connect_registered_panu_control_session(
            PanuControlRoute {
                link: &link,
                lease: &lease,
                pool,
                node: local.node(),
                segment: None,
                transport: &transport,
            },
            &local,
            expected,
            &trust,
            setup,
            Arc::new(Mutex::new(ControlSessionRegistry::new())),
        )
        .err()
        .expect("a wrong network pin is refused first");
        assert_eq!(error.kind(), ErrorKind::AuthenticationFailed);
        assert!(!called.load(Ordering::SeqCst));
    }

    fn envelope(message: ControlMessage) -> blueroute_protocol::control::ControlEnvelope {
        blueroute_protocol::control::ControlEnvelope {
            version: blueroute_protocol::control::CONTROL_VERSION,
            network: NetworkId::from_bytes([7; 16]),
            sender: blueroute_core::NodeId::from_bytes([8; 16]),
            session_id: [9; 16],
            sequence: 1,
            message,
        }
    }

    #[test]
    fn draining_stops_at_the_first_idle_read_and_keeps_the_session() {
        let mut reads = vec![
            Ok(ControlSessionRead::Idle),
            Ok(ControlSessionRead::Frames(vec![envelope(
                ControlMessage::Heartbeat,
            )])),
        ];
        let mut count = 0;
        drain_inbound_control_frames(&mut reads, |reads| {
            count += 1;
            reads.pop().unwrap()
        })
        .unwrap();
        assert_eq!(count, 2);
        assert!(reads.is_empty());
    }

    #[test]
    fn draining_is_bounded_per_tick() {
        let mut count = 0;
        drain_inbound_control_frames(&mut (), |()| {
            count += 1;
            Ok(ControlSessionRead::Frames(vec![envelope(
                ControlMessage::Heartbeat,
            )]))
        })
        .unwrap();
        assert_eq!(count, MAX_INBOUND_READS_PER_TICK);
    }

    #[test]
    fn a_goodbye_eof_or_read_failure_ends_the_session_for_a_reconnect() {
        let ended = [
            Ok(ControlSessionRead::Frames(vec![
                envelope(ControlMessage::Heartbeat),
                envelope(ControlMessage::Goodbye),
            ])),
            Ok(ControlSessionRead::Closed),
            Err(ControlSessionError::IdleDeadlineExpired),
            Err(ControlSessionError::Transport(std::io::Error::other(
                "reset",
            ))),
        ];
        for result in ended {
            let mut once = Some(result);
            let error =
                drain_inbound_control_frames(&mut (), |()| once.take().unwrap()).unwrap_err();
            // Retryable: the reconnect loop treats it as transport trouble, not a bad key.
            assert_eq!(error.kind(), ErrorKind::PanFailure);
        }
    }

    #[test]
    fn network_closed_from_the_host_ends_the_session_as_closed_not_lost() {
        let mut once = Some(Ok(ControlSessionRead::Frames(vec![
            envelope(ControlMessage::Heartbeat),
            envelope(ControlMessage::NetworkClosed),
        ])));
        let error = drain_inbound_control_frames(&mut (), |()| once.take().unwrap()).unwrap_err();
        assert_eq!(error, crate::control_supervisor::host_closed_network());
        // Not a retryable transport failure: the reconnect loop must not redial.
        assert!(!error.kind().is_retryable_transport_failure());
    }

    #[test]
    fn the_active_clock_starts_at_the_active_stage_and_never_runs_backwards() {
        let admitted = Instant::now();
        assert_eq!(
            active_clock_ms(admitted, admitted),
            Some(ACTIVE_CLOCK_BASE_MS)
        );
        assert_eq!(
            active_clock_ms(admitted, admitted + Duration::from_millis(2500)),
            Some(2500 + ACTIVE_CLOCK_BASE_MS)
        );
        assert_eq!(
            active_clock_ms(admitted + Duration::from_secs(1), admitted),
            None
        );
    }

    #[test]
    fn running_out_of_handshake_time_is_retried_but_a_key_mismatch_is_not() {
        let setup = |error: ControlTlsError| {
            RegisteredControlSetupError::Control(ControlSessionError::Authentication(error))
        };
        let retried = [
            (setup(ControlTlsError::HandshakeDeadlineExpired), false),
            (setup(ControlTlsError::HelloExchangeFailed), true),
            (
                RegisteredControlSetupError::Control(ControlSessionError::Transport(
                    std::io::Error::other("reset"),
                )),
                false,
            ),
        ];
        for (error, deadline_passed) in &retried {
            assert_eq!(
                control_setup_failure(error, *deadline_passed).kind(),
                ErrorKind::PanFailure,
                "{error}"
            );
        }
        let refused = [
            (setup(ControlTlsError::HandshakeFailed), true),
            (setup(ControlTlsError::FingerprintMismatch), false),
            (setup(ControlTlsError::CertificateIdentityMismatch), true),
            // A Hello failure inside the budget is a protocol failure, not slowness.
            (setup(ControlTlsError::HelloExchangeFailed), false),
        ];
        for (error, deadline_passed) in &refused {
            assert_eq!(
                control_setup_failure(error, *deadline_passed).kind(),
                ErrorKind::AuthenticationFailed,
                "{error}"
            );
        }
    }

    /// A joined client's record names its host as its uplink and only approved member, and
    /// carries the radio hint it is given (rig 2026-12-15).
    #[test]
    fn a_joined_clients_record_carries_its_links_radio() {
        let host = (
            blueroute_core::NodeId::from_bytes([1; 16]),
            blueroute_protocol::peer_pin::SpkiSha256::from_verified_certificate_digest([9; 32])
                .unwrap(),
        );
        let node = blueroute_core::NodeId::from_bytes([2; 16]);
        let network = NetworkId::from_bytes([7; 16]);
        let caps = blueroute_core::NodeCapabilities::default();
        let record = joined_client_topology(network, node, &caps, host, Some([2, 0, 0, 0, 0, 2]));
        assert_eq!(record.radio, Some([2, 0, 0, 0, 0, 2]));
        assert_eq!(record.uplink, Some(host.0));
        assert_eq!(record.approved, [host].into());
        assert_eq!(record.peers, [host].into());
        assert_eq!(record.hosted, None);
        assert!(record.routers.is_empty() && record.revoked.is_empty());
        assert_eq!(
            joined_client_topology(network, node, &caps, host, None).radio,
            None
        );
    }
}
