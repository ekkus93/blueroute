//! C-02 (CLOSE-07): the host leave transaction and its client consumer, exercised together.
//!
//! The real service dispatch (`DaemonService::execute`), the real `SingleStarNetworkOperations`
//! over a fake host runtime with injectable faults, the real membership store, the real control
//! worker with mutual TLS over loopback, and a real pinned client session feeding a real
//! `ClientReconnector`. Nothing here needs Bluetooth hardware.

use std::net::SocketAddrV4;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blueroute_core::{
    CapabilitySource, CoreError, DaemonConfig, DisplayName, ErrorKind, HealthLevel,
    Ipv4AddressPool, MembershipRegistry, MembershipRole, MembershipState, NetworkId,
    NetworkMembership, NodeCapabilities, NodeId, Sourced,
};
use blueroute_linux::{
    BackendFuture, InterfaceAddress, NetworkInterfaceHandle, NetworkMembershipStore, PeerHandle,
};
use blueroute_protocol::control::ControlMessage;
use blueroute_protocol::session::ControlSessionRegistry;
use blueroute_protocol::{ApiVersion, ClientLinkState, Command, DaemonStatus};

use crate::control_tls::ControlSessionRead;
use crate::{
    AuthenticatedControlPeers, ClientHost, ClientReconnector, ClientRecordStore, ClientRuntime,
    ControlSupervisors, DaemonControlWorker, DaemonService, DurablePeerTrustOperations,
    Established, JoinIpLease, JoinPanLink, LocalControlTlsIdentity, NetworkIdGenerator,
    NetworkOperationFuture, NetworkOperations, ObservedClient, ObservedControlListener,
    PeerPinStore, PeerTrustOperations, PinnedControlTlsPeer, ReconnectPolicy, RequestError,
    SingleStarNetworkOperations, StarHostRuntime, current_network,
    spawn_daemon_control_worker_with_peers,
};

pub(crate) const NETWORK: [u8; 16] = [7; 16];

fn network() -> NetworkId {
    NetworkId::from_bytes(NETWORK)
}

/// The fake host runtime's observable state and injectable faults.
#[derive(Default)]
pub(crate) struct RuntimeState {
    pub(crate) active: AtomicBool,
    pub(crate) starts: AtomicUsize,
    pub(crate) stops: AtomicUsize,
    pub(crate) reasserts: AtomicUsize,
    /// Every `stop_host` fails with this error while set.
    pub(crate) fail_stop: Mutex<Option<CoreError>>,
    /// Every `start_host` fails while set.
    pub(crate) fail_start: AtomicBool,
    /// Every `prepare_stop_host` refuses with this error while set (a pre-commit refusal).
    pub(crate) refuse_prepare: Mutex<Option<CoreError>>,
    /// Every `prepare_stop_host` waits forever while set (a leave cancelled before its commit).
    pub(crate) hold_prepare: AtomicBool,
    /// Run once after a successful `stop_host` (used to break the membership save).
    pub(crate) after_stop: Mutex<Option<Box<dyn Fn() + Send>>>,
    endpoint: Mutex<Option<SocketAddrV4>>,
}

#[derive(Clone, Default)]
pub(crate) struct FakeRuntime(pub(crate) Arc<RuntimeState>);

impl StarHostRuntime for FakeRuntime {
    fn start_host(
        &self,
        _network: NetworkId,
        _bridge: NetworkInterfaceHandle,
        _address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            self.0.starts.fetch_add(1, Ordering::SeqCst);
            if self.0.fail_start.load(Ordering::SeqCst) {
                return Err(CoreError::new(ErrorKind::PanFailure, "fake NAP failure"));
            }
            self.0.active.store(true, Ordering::SeqCst);
            Ok(())
        })
    }

    fn prepare_stop_host(
        &self,
        _network: NetworkId,
        _bridge: NetworkInterfaceHandle,
        _address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async move {
            if self.0.hold_prepare.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            match self.0.refuse_prepare.lock().unwrap().clone() {
                Some(error) => Err(error),
                None => Ok(()),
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
            self.0.stops.fetch_add(1, Ordering::SeqCst);
            if let Some(error) = self.0.fail_stop.lock().unwrap().clone() {
                return Err(error);
            }
            self.0.active.store(false, Ordering::SeqCst);
            if let Some(hook) = self.0.after_stop.lock().unwrap().as_ref() {
                hook();
            }
            Ok(())
        })
    }

    fn reassert_host(
        &self,
        network: NetworkId,
        bridge: NetworkInterfaceHandle,
        address: InterfaceAddress,
    ) -> NetworkOperationFuture<'_, bool> {
        Box::pin(async move {
            self.0.reasserts.fetch_add(1, Ordering::SeqCst);
            self.start_host(network, bridge, address)
                .await
                .map(|()| false)
        })
    }
}

/// The test network's ID for the first create, then [`LATER`] for any create after it.
pub(crate) struct FixedId(NetworkId, AtomicUsize);

/// A network created later by the same daemon.
pub(crate) const LATER: [u8; 16] = [6; 16];

impl FixedId {
    fn new(first: NetworkId) -> Self {
        Self(first, AtomicUsize::new(0))
    }
}

impl NetworkIdGenerator for FixedId {
    fn generate(&self) -> Result<NetworkId, CoreError> {
        Ok(if self.1.fetch_add(1, Ordering::SeqCst) == 0 {
            self.0
        } else {
            NetworkId::from_bytes(LATER)
        })
    }
}

type HostOperations = SingleStarNetworkOperations<FakeRuntime, FixedId>;

/// What the control worker sees. The real operations compare an observed endpoint with the
/// planned NAP address, which a loopback socket cannot have, so the worker gets its listener
/// and endpoint from the fake runtime directly; the durable-membership rules and every closure
/// rule still come from the real operations.
struct WorkerView {
    store: NetworkMembershipStore,
    runtime: Arc<RuntimeState>,
    real: Arc<HostOperations>,
}

impl NetworkOperations for WorkerView {
    fn bind_guarded_control_listener(
        &self,
    ) -> NetworkOperationFuture<'_, Option<ObservedControlListener>> {
        Box::pin(async move {
            let Some(network) = current_network(&self.store.load()?)? else {
                return Ok(None);
            };
            if !self.runtime.active.load(Ordering::SeqCst) || self.real.closing_status().is_some() {
                return Ok(None);
            }
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let std::net::SocketAddr::V4(endpoint) = listener.local_addr().unwrap() else {
                unreachable!("loopback IPv4");
            };
            *self.runtime.endpoint.lock().unwrap() = Some(endpoint);
            Ok(Some(ObservedControlListener::new(
                network, endpoint, listener,
            )?))
        })
    }

    fn observed_owned_control_endpoint(&self) -> NetworkOperationFuture<'_, Option<SocketAddrV4>> {
        Box::pin(async move {
            if self.runtime.active.load(Ordering::SeqCst) {
                Ok(*self.runtime.endpoint.lock().unwrap())
            } else {
                Ok(None)
            }
        })
    }

    fn create_network(&self, _: DisplayName) -> NetworkOperationFuture<'_, NetworkId> {
        Box::pin(async { unreachable!("the worker never creates networks") })
    }
    fn leave_network(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { unreachable!("the worker never leaves networks") })
    }
    fn list_networks(&self) -> NetworkOperationFuture<'_, Vec<blueroute_protocol::NetworkSummary>> {
        Box::pin(async { unreachable!("the worker never lists networks") })
    }
    fn start_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { unreachable!("the worker never discovers") })
    }
    fn stop_discovery(&self) -> NetworkOperationFuture<'_, ()> {
        Box::pin(async { unreachable!("the worker never discovers") })
    }
}

/// A client runtime that never reaches the host: a lost session is retried and keeps failing,
/// which is what "reconnecting" looks like without a radio.
pub(crate) struct NoLinkRuntime {
    attempts: AtomicUsize,
}

impl ClientRuntime for NoLinkRuntime {
    fn local_node(&self) -> blueroute_core::NodeId {
        blueroute_core::NodeId::from_bytes([0x71; 16])
    }

    fn observe(
        &self,
        _network: NetworkId,
        _hint: Option<PeerHandle>,
    ) -> BackendFuture<'_, ObservedClient> {
        Box::pin(async move {
            self.attempts.fetch_add(1, Ordering::SeqCst);
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
    fn lease_segment_free(
        &self,
        _network: NetworkId,
        _segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, bool> {
        Box::pin(async { Ok(true) })
    }
    fn reestablish_panu(
        &self,
        _network: NetworkId,
        _hint: Option<PeerHandle>,
        _segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinPanLink> {
        Box::pin(async {
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
    fn apply_lease(
        &self,
        _network: NetworkId,
        _link: &JoinPanLink,
        _segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, JoinIpLease> {
        Box::pin(async {
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
    fn start_supervisor(
        &self,
        _network: NetworkId,
        _host: ClientHost,
        _link: JoinPanLink,
        _lease: JoinIpLease,
        _segment: Option<blueroute_core::IpPrefix>,
    ) -> BackendFuture<'_, ()> {
        Box::pin(async {
            Err(CoreError::new(
                ErrorKind::PanFailure,
                "no link in this fixture",
            ))
        })
    }
}

pub(crate) fn until(what: &str, seconds: u64, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    while !condition() {
        assert!(Instant::now() < deadline, "not reached in time: {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// One host, one joined client, and everything between them.
pub(crate) struct Harness {
    _temp: tempfile::TempDir,
    pub(crate) host_dir: PathBuf,
    pub(crate) store: NetworkMembershipStore,
    pub(crate) runtime: FakeRuntime,
    pub(crate) operations: Arc<HostOperations>,
    pub(crate) service: DaemonService,
    pub(crate) peers: AuthenticatedControlPeers,
    pub(crate) reconnector: Arc<ClientReconnector>,
    pub(crate) client_runtime: Arc<NoLinkRuntime>,
    supervisors: Arc<ControlSupervisors>,
    worker: Option<DaemonControlWorker>,
    /// Raised to make the client send `NetworkClosed` to the host itself.
    send_closed: Arc<AtomicBool>,
    pub(crate) client_store: NetworkMembershipStore,
    capabilities: NodeCapabilities,
    host_pin: Option<PinnedControlTlsPeer>,
    client_identity: Arc<LocalControlTlsIdentity>,
    client_trust: Arc<DurablePeerTrustOperations>,
}

impl Harness {
    /// A created host network and one authenticated, supervised client session.
    pub(crate) fn with_client() -> Self {
        let mut harness = Self::host_only();
        harness.connect_client();
        harness
    }

    /// A created host network with its control worker, and no client yet.
    pub(crate) fn host_only() -> Self {
        Self::build(true)
    }

    /// As `host_only`, but nothing serves the control listener: a leave's announcement finds
    /// clients listed (by the test) and no worker to answer it.
    pub(crate) fn without_worker() -> Self {
        Self::build(false)
    }

    fn build(spawn_worker: bool) -> Self {
        let temp = tempfile::Builder::new()
            .prefix("blueroute-c02-")
            .tempdir()
            .unwrap();
        let host_dir = temp.path().join("host");
        let client_dir = temp.path().join("client");
        std::fs::create_dir_all(&host_dir).unwrap();
        std::fs::create_dir_all(&client_dir).unwrap();
        let store = NetworkMembershipStore::new(host_dir.join("memberships-v1"));
        let runtime = FakeRuntime::default();
        let capabilities = NodeCapabilities {
            nap: Some(Sourced::new(true, CapabilitySource::Measured)),
            connection_policy_ceiling: Some(Sourced::new(32, CapabilitySource::Configured)),
            ..NodeCapabilities::default()
        };
        let operations = Arc::new(SingleStarNetworkOperations::with_runtime_and_generator(
            NetworkMembershipStore::new(host_dir.join("memberships-v1")),
            DaemonConfig::default(),
            capabilities.clone(),
            runtime.clone(),
            FixedId::new(network()),
        ));
        futures_lite::future::block_on(operations.create_network(DisplayName::new("Lab").unwrap()))
            .unwrap();

        let host_identity = LocalControlTlsIdentity::generate(NodeId::from_bytes([8; 16])).unwrap();
        let client_identity =
            Arc::new(LocalControlTlsIdentity::generate(NodeId::from_bytes([9; 16])).unwrap());
        let host_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(host_dir.join("memberships-v1")),
            PeerPinStore::new(host_dir.join("pins")),
        ));
        futures_lite::future::block_on(host_trust.trust_peer(client_identity.node())).unwrap();
        host_trust
            .enroll_verified_key(
                network(),
                client_identity.node(),
                client_identity.fingerprint(),
                client_identity.fingerprint(),
            )
            .unwrap();

        // The client's own durable state: a joined client that pins the host.
        let client_store = NetworkMembershipStore::new(client_dir.join("memberships-v1"));
        let mut membership = NetworkMembership::new(network(), DisplayName::new("Lab").unwrap());
        membership.state = MembershipState::Member;
        membership.role = Some(MembershipRole::Client);
        membership.trust_peer(host_identity.node());
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        client_store.save(&registry).unwrap();
        let client_trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            NetworkMembershipStore::new(client_dir.join("memberships-v1")),
            PeerPinStore::new(client_dir.join("pins")),
        ));
        client_trust
            .enroll_verified_key(
                network(),
                host_identity.node(),
                host_identity.fingerprint(),
                host_identity.fingerprint(),
            )
            .unwrap();

        let host_pin =
            PinnedControlTlsPeer::new(network(), host_identity.node(), host_identity.fingerprint())
                .unwrap();
        let capabilities_for_restart = capabilities.clone();
        let peers = AuthenticatedControlPeers::default();
        operations.announce_through(peers.clone());
        let view = Arc::new(WorkerView {
            store: NetworkMembershipStore::new(host_dir.join("memberships-v1")),
            runtime: runtime.0.clone(),
            real: operations.clone(),
        });
        let worker = spawn_worker.then(|| {
            spawn_daemon_control_worker_with_peers(
                NetworkMembershipStore::new(host_dir.join("memberships-v1")),
                view,
                host_trust,
                host_identity,
                capabilities.clone(),
                peers.clone(),
            )
            .unwrap()
        });

        let status = DaemonStatus {
            api_version: ApiVersion::CURRENT,
            local_node: Some(NodeId::from_bytes([8; 16])),
            current_network: Some(network()),
            health: HealthLevel::Healthy,
            capabilities,
        };
        let service = DaemonService::with_network_operations(status, operations.clone())
            .with_control_peers(peers.clone());

        let supervisors = Arc::new(ControlSupervisors::new());
        let client_runtime = Arc::new(NoLinkRuntime {
            attempts: AtomicUsize::new(0),
        });
        let reconnector = ClientReconnector::new(
            NetworkMembershipStore::new(client_dir.join("memberships-v1")),
            PeerPinStore::new(client_dir.join("pins")),
            Arc::new(ClientRecordStore::new(client_dir.join("record"))),
            client_runtime.clone(),
            supervisors.clone(),
            Ipv4AddressPool::default(),
            ReconnectPolicy {
                max_attempts: 3,
                initial_delay: Duration::from_millis(200),
                max_delay: Duration::from_millis(200),
            },
        );
        Self {
            _temp: temp,
            host_dir,
            store,
            runtime,
            operations,
            service,
            peers,
            reconnector,
            client_runtime,
            supervisors,
            worker,
            send_closed: Arc::new(AtomicBool::new(false)),
            client_store: NetworkMembershipStore::new(client_dir.join("memberships-v1")),
            capabilities: capabilities_for_restart,
            host_pin: Some(host_pin),
            client_identity,
            client_trust,
        }
    }

    /// Wait for the worker's listener, dial it with the pinned client identity and supervise the
    /// session the way a joined client does: `NetworkClosed` ends it as `HostClosed`, anything
    /// else as an ordinary loss.
    pub(crate) fn connect_client(&mut self) {
        self.endpoint_and_connect();
        until("the host lists the client", 6, || {
            !self.peers.hosted().is_empty()
        });
    }

    /// The NAP control listener's endpoint, once it is bound.
    pub(crate) fn endpoint(&self) -> SocketAddrV4 {
        let mut found = None;
        until("the NAP control listener binds", 6, || {
            found = *self.runtime.0.endpoint.lock().unwrap();
            found.is_some()
        });
        found.unwrap()
    }

    fn endpoint_and_connect(&mut self) {
        let endpoint = {
            let mut found = None;
            until("the NAP control listener binds", 6, || {
                found = *self.runtime.0.endpoint.lock().unwrap();
                found.is_some()
            });
            found.unwrap()
        };
        let pin = self.host_pin.unwrap();
        let identity = self.client_identity.clone();
        let trust = self.client_trust.clone();
        let outgoing = self.send_closed.clone();
        futures_lite::future::block_on(self.supervisors.start(
            network(),
            move |stop, established| {
                client_session(
                    stop,
                    established,
                    endpoint,
                    &identity,
                    pin,
                    &trust,
                    &outgoing,
                )
            },
        ))
        .unwrap();
        self.reconnector.joined(network()).unwrap();
    }

    pub(crate) fn leave(&self) -> Result<String, RequestError> {
        futures_lite::future::block_on(self.service.execute(Command::LeaveNetwork))
    }

    pub(crate) fn client_state(&self) -> Option<ClientLinkState> {
        self.reconnector.state()
    }

    /// The client received the host's final closure outcome and stopped redialing.
    pub(crate) fn client_is_terminal(&self) -> bool {
        matches!(
            self.client_state(),
            Some(ClientLinkState::NeedsAttention { reason })
                if reason == blueroute_protocol::HOST_CLOSED_NETWORK_REASON
        )
    }

    pub(crate) fn wait_client_terminal(&self, seconds: u64) -> bool {
        let deadline = Instant::now() + Duration::from_secs(seconds);
        while Instant::now() < deadline {
            if self.client_is_terminal() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// Whether any restore path would host this network again: durable membership still names a
    /// host role for the current network.
    pub(crate) fn restorable_host(&self) -> bool {
        let registry = self.store.load().unwrap();
        current_network(&registry).unwrap().is_some_and(|network| {
            registry
                .network(&network)
                .is_some_and(|membership| membership.role == Some(MembershipRole::Host))
        })
    }

    /// A daemon restart: new operations and a fresh runtime over the same durable state.
    pub(crate) fn restart(&self) -> (Arc<HostOperations>, FakeRuntime) {
        self.restart_in(&self.host_dir)
    }

    /// A daemon restart over the durable state in `dir` (a copy of the host's state directory).
    pub(crate) fn restart_in(&self, dir: &std::path::Path) -> (Arc<HostOperations>, FakeRuntime) {
        let runtime = FakeRuntime::default();
        let operations = Arc::new(SingleStarNetworkOperations::with_runtime_and_generator(
            NetworkMembershipStore::new(dir.join("memberships-v1")),
            DaemonConfig::default(),
            self.capabilities.clone(),
            runtime.clone(),
            FixedId::new(network()),
        ));
        (operations, runtime)
    }

    /// The committed closure's record, read from disk.
    pub(crate) fn intent_on_disk(&self) -> Option<crate::closing::ClosingIntent> {
        crate::closing::ClosingStore::new(self.host_dir.join(crate::closing::CLOSING_DIRECTORY))
            .load()
            .unwrap()
    }

    fn closing_store(&self) -> crate::closing::ClosingStore {
        crate::closing::ClosingStore::new(self.host_dir.join(crate::closing::CLOSING_DIRECTORY))
    }

    /// The leave's preparation record, read from disk (CCR-R1-02).
    pub(crate) fn prepared_on_disk(&self) -> Option<crate::closing::PreparedLeave> {
        self.closing_store().load_prepared().unwrap()
    }

    /// The durable state an interrupted leave leaves behind: a preparation for the network and
    /// the membership role set to `role`, with no commit record.
    pub(crate) fn seed_preparation(&self, role: Option<MembershipRole>) {
        self.closing_store()
            .save_prepared(Some(&crate::closing::PreparedLeave::new(network())))
            .unwrap();
        self.set_role(role);
    }

    pub(crate) fn set_role(&self, role: Option<MembershipRole>) {
        let mut registry = self.store.load().unwrap();
        registry.network_mut(&network()).unwrap().role = role;
        self.store.save(&registry).unwrap();
    }

    pub(crate) fn role(&self) -> Option<MembershipRole> {
        self.store
            .load()
            .unwrap()
            .network(&network())
            .and_then(|membership| membership.role)
    }

    /// Faults in the running daemon's closing store.
    pub(crate) fn faults(&self) -> &crate::closing::SaveFaults {
        &self.operations.closing_store_for_tests().faults
    }

    pub(crate) fn membership_state(&self) -> Option<MembershipState> {
        self.store
            .load()
            .unwrap()
            .network(&network())
            .map(|membership| membership.state)
    }

    pub(crate) fn hosting(&self) -> bool {
        self.runtime.0.active.load(Ordering::SeqCst)
    }

    /// Make the next membership save fail once the runtime has been torn down.
    pub(crate) fn break_membership_save_after_teardown(&self) {
        let dir = self.host_dir.clone();
        *self.runtime.0.after_stop.lock().unwrap() = Some(Box::new(move || {
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o500)).unwrap();
        }));
    }

    /// Make every membership save fail from now on, while the closing record can still be
    /// written: its directory exists and stays writable, the membership file's does not.
    pub(crate) fn break_membership_save_now(&self) {
        crate::closing::ClosingStore::new(self.host_dir.join(crate::closing::CLOSING_DIRECTORY))
            .save(None)
            .unwrap();
        std::fs::set_permissions(&self.host_dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    }

    /// What `af56171`, the last daemon without the closing record, does with this durable
    /// state: its startup and then its maintenance tick, each on a fresh restart. Returns the
    /// host starts and reasserts they made.
    pub(crate) fn older_daemon_restores(&self) -> (usize, usize) {
        self.older_daemon_restores_in(&self.host_dir)
    }

    /// As `older_daemon_restores`, over the durable state in `dir`.
    pub(crate) fn older_daemon_restores_in(&self, dir: &std::path::Path) -> (usize, usize) {
        use crate::single_star::af56171_restore;
        let (operations, runtime) = self.restart_in(dir);
        let _ = futures_lite::future::block_on(af56171_restore::reconcile_on_startup(&*operations));
        let starts = runtime.0.starts.load(Ordering::SeqCst);
        let (operations, runtime) = self.restart_in(dir);
        let _ = futures_lite::future::block_on(af56171_restore::reconcile_running(&*operations));
        (starts, runtime.0.reasserts.load(Ordering::SeqCst))
    }

    pub(crate) fn repair_membership_save(&self) {
        std::fs::set_permissions(&self.host_dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        *self.runtime.0.after_stop.lock().unwrap() = None;
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.host_dir, std::fs::Permissions::from_mode(0o700));
        self.reconnector.cancel();
        let _ = self.supervisors.stop(network());
        if let Some(worker) = self.worker.take() {
            let _ = worker.shutdown();
        }
    }
}

fn client_session(
    stop: &AtomicBool,
    established: &Established,
    endpoint: SocketAddrV4,
    identity: &LocalControlTlsIdentity,
    pin: PinnedControlTlsPeer,
    trust: &DurablePeerTrustOperations,
    outgoing: &AtomicBool,
) -> Result<(), CoreError> {
    let socket = std::net::TcpStream::connect(endpoint).map_err(|error| {
        CoreError::with_diagnostic(
            ErrorKind::PanFailure,
            "fixture dial failed",
            error.to_string(),
        )
    })?;
    let registry = Arc::new(Mutex::new(ControlSessionRegistry::new()));
    let mut session = match crate::connect_registered_control_session(
        socket,
        identity,
        pin,
        trust,
        crate::control_worker::control_setup(network(), NodeCapabilities::default()),
        registry,
    ) {
        Ok(session) => session,
        Err(error) => {
            let error = CoreError::with_diagnostic(
                ErrorKind::AuthenticationFailed,
                "fixture session refused",
                error.to_string(),
            );
            established.report(Err(error.clone()));
            return Err(error);
        }
    };
    established.report(Ok(()));
    let started = Instant::now();
    while !stop.load(Ordering::Acquire) {
        if outgoing.swap(false, Ordering::SeqCst) {
            // A client claiming the network closed. Only its own session may end by it.
            let _ = session.send_network_closed_until(Instant::now() + Duration::from_millis(500));
            return Err(CoreError::new(
                ErrorKind::PanFailure,
                "fixture ended its own session",
            ));
        }
        let now_ms = 3 + u64::try_from(started.elapsed().as_millis()).unwrap();
        match session.receive_next_with_budget_at(now_ms, Duration::from_millis(40)) {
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
                    return Err(CoreError::new(ErrorKind::PanFailure, "host said goodbye"));
                }
            }
            Ok(ControlSessionRead::Idle) => {}
            Ok(ControlSessionRead::Closed) | Err(_) => {
                return Err(CoreError::new(ErrorKind::PanFailure, "host session lost"));
            }
        }
    }
    Ok(())
}

fn is_pending(error: &RequestError) -> bool {
    use zbus::DBusError;
    error.name().as_str() == blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR
}

fn stuck() -> CoreError {
    CoreError::new(ErrorKind::PanFailure, "fake stop failure")
}

/// The client is still connected and was told nothing, after giving a closure time to arrive.
fn assert_client_unaffected(harness: &Harness) {
    std::thread::sleep(Duration::from_millis(1600));
    assert_eq!(harness.client_state(), Some(ClientLinkState::Established));
    assert_eq!(harness.client_runtime.attempts.load(Ordering::SeqCst), 0);
}

// VERIFY-01 regressions: a failure after the host announced `NetworkClosed` must never leave a
// client in the terminal closed state while the host keeps, or can restore, hosting. They fail
// on the announce-first ordering (tmp/c02-verify01-before-fix.txt) and pass with the commit
// point of C-02.

#[test]
fn announced_then_ownership_refusal_must_not_strand_the_client() {
    let harness = Harness::with_client();
    *harness.runtime.0.refuse_prepare.lock().unwrap() = Some(CoreError::new(
        ErrorKind::InvalidState,
        "refusing to stop a BlueRoute star owned by another network",
    ));
    *harness.runtime.0.fail_stop.lock().unwrap() =
        harness.runtime.0.refuse_prepare.lock().unwrap().clone();
    let error = harness.leave().unwrap_err();
    // Refused before the commit: a plain failure, nothing announced, nothing changed.
    assert!(!is_pending(&error), "{error}");
    assert_client_unaffected(&harness);
    assert!(harness.restorable_host() && harness.hosting());
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), 0);
    assert!(harness.operations.closing_status().is_none());
    assert!(harness.intent_on_disk().is_none());
    // The user fixes the cause and the same leave now works; the client then hears it.
    *harness.runtime.0.refuse_prepare.lock().unwrap() = None;
    *harness.runtime.0.fail_stop.lock().unwrap() = None;
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
}

#[test]
fn announced_then_teardown_failure_is_a_committed_closure_that_is_never_restored() {
    let harness = Harness::with_client();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = harness.leave().unwrap_err();
    assert!(is_pending(&error), "{error}");
    // The client agrees with the committed closure.
    assert!(harness.wait_client_terminal(5));
    assert!(!harness.restorable_host());
    assert!(harness.intent_on_disk().is_some());
    assert_eq!(harness.membership_state(), Some(MembershipState::Member));
    let closing = harness.operations.closing_status().unwrap();
    assert!(
        closing
            .last_error
            .as_deref()
            .is_some_and(|text| text.contains("fake stop failure"))
    );
    // Public state is accurate: degraded, the network still named, the diagnostics say why.
    harness.service.sync_closure();
    let status = harness.service.status_snapshot().unwrap();
    assert_eq!(status.health, HealthLevel::Degraded);
    assert_eq!(status.current_network, Some(network()));
    let diagnostics = harness.service.diagnostics_snapshot().unwrap();
    assert_eq!(diagnostics.closing_network, Some(closing));
    // The maintenance tick waits out its backoff and never reasserts hosting.
    let stops = harness.runtime.0.stops.load(Ordering::SeqCst);
    assert!(futures_lite::future::block_on(harness.operations.reconcile_running()).is_err());
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), stops);
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(harness.runtime.0.reasserts.load(Ordering::SeqCst), 0);
    // Create and join are refused while the closure is pending.
    let create = futures_lite::future::block_on(
        harness
            .operations
            .create_network(DisplayName::new("Other").unwrap()),
    )
    .unwrap_err();
    assert_eq!(create.kind(), ErrorKind::InvalidState);
    let join = futures_lite::future::block_on(
        harness
            .service
            .execute(Command::JoinNetwork { network: network() }),
    )
    .unwrap_err();
    assert!(join.to_string().contains("still being closed"), "{join}");
    // A repeated leave finishes it at once.
    *harness.runtime.0.fail_stop.lock().unwrap() = None;
    harness.leave().unwrap();
    assert!(harness.operations.closing_status().is_none());
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(!harness.restorable_host());
    harness.service.sync_closure();
    let status = harness.service.status_snapshot().unwrap();
    assert_eq!(status.current_network, None);
    assert_eq!(status.health, HealthLevel::Healthy);
    // The unattended path also finishes: a second closure, finished by the tick after backoff.
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
}

#[test]
fn announced_then_save_failure_with_restored_hosting_must_not_strand_the_client() {
    let harness = Harness::with_client();
    harness.break_membership_save_after_teardown();
    let error = harness.leave().unwrap_err();
    assert!(is_pending(&error), "{error}");
    assert!(harness.wait_client_terminal(5));
    // No restoration: the runtime stays down and nothing restarted it.
    assert!(!harness.hosting());
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
    assert!(!harness.restorable_host());
    assert!(harness.intent_on_disk().is_some());
    harness.repair_membership_save();
    harness.leave().unwrap();
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
}

#[test]
fn announced_then_save_and_restore_failure_must_not_strand_the_client() {
    let harness = Harness::with_client();
    harness.break_membership_save_after_teardown();
    harness.runtime.0.fail_start.store(true, Ordering::SeqCst);
    let error = harness.leave().unwrap_err();
    assert!(is_pending(&error), "{error}");
    assert!(harness.wait_client_terminal(5));
    // Durable state records the committed closure and no restart can host this network.
    assert!(!harness.restorable_host());
    assert!(harness.intent_on_disk().is_some());
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
    // A restart finishes the cleanup instead of restoring the host.
    harness.repair_membership_save();
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert!(operations.closing_status().is_none());
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
}

#[test]
fn a_successful_host_leave_still_tells_clients_who_then_stop_redialing() {
    let harness = Harness::with_client();
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(!harness.hosting());
    // The client keeps its membership and never dials again.
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(harness.client_runtime.attempts.load(Ordering::SeqCst), 0);
    let client = harness.client_store.load().unwrap();
    assert_eq!(
        client.network(&network()).unwrap().role,
        Some(MembershipRole::Client)
    );
    assert!(harness.operations.closing_status().is_none());
}

#[test]
fn leaving_with_no_clients_is_immediate_and_repeating_it_is_harmless() {
    let harness = Harness::host_only();
    let started = Instant::now();
    harness.leave().unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    harness.leave().unwrap();
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), 1);
}

#[test]
fn a_timed_out_announcement_does_not_change_the_committed_closure() {
    // A client is listed and nothing answers, like a worker that is stuck.
    let harness = Harness::without_worker();
    harness
        .peers
        .set_for_tests(vec![NodeId::from_bytes([4; 16])]);
    harness.peers.publish_listener(Some((network(), 1)));
    let started = Instant::now();
    harness.leave().unwrap();
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(500), "{waited:?}");
    assert!(waited < Duration::from_secs(3), "{waited:?}");
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());
    assert!(!harness.peers.close_pending_for_tests());
}

#[test]
fn a_peer_lost_before_the_announcement_does_not_hold_up_the_leave() {
    let harness = Harness::with_client();
    harness.supervisors.stop(network()).unwrap();
    let started = Instant::now();
    harness.leave().unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
}

#[test]
fn a_cancelled_leave_after_the_commit_is_finished_by_the_tick_and_never_restored() {
    let harness = Harness::without_worker();
    harness
        .peers
        .set_for_tests(vec![NodeId::from_bytes([4; 16])]);
    harness.peers.publish_listener(Some((network(), 1)));
    // Cancel the request while it waits for the announcement.
    let mut leave = Box::pin(harness.service.execute(Command::LeaveNetwork));
    assert!(futures_lite::future::block_on(futures_lite::future::poll_once(&mut leave)).is_none());
    assert!(harness.peers.close_pending_for_tests());
    drop(leave);
    // The withdrawn request is gone; the commit is not.
    assert!(!harness.peers.close_pending_for_tests());
    assert!(harness.intent_on_disk().is_some());
    assert!(!harness.restorable_host());
    // The maintenance tick finishes it. Nothing hosts the network again.
    assert!(futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap());
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());
}

#[test]
fn the_tick_retries_unfinished_cleanup_once_its_backoff_has_passed() {
    let harness = Harness::host_only();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    assert!(is_pending(&harness.leave().unwrap_err()));
    *harness.runtime.0.fail_stop.lock().unwrap() = None;
    // Within the backoff the tick only reports.
    assert!(futures_lite::future::block_on(harness.operations.reconcile_running()).is_err());
    assert!(harness.intent_on_disk().is_some());
    harness.operations.expire_closing_backoff_for_tests();
    assert!(futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap());
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
}

#[test]
fn a_restart_at_every_phase_boundary_finishes_the_closure_or_restores_the_host() {
    // Before the commit: nothing was announced or recorded, so the host is restored.
    let harness = Harness::host_only();
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 1);
    assert!(harness.restorable_host());

    // Committed but not announced or torn down (nothing else is durable): finish, never host.
    let harness = Harness::host_only();
    crate::closing::ClosingStore::new(harness.host_dir.join(crate::closing::CLOSING_DIRECTORY))
        .save(Some(&crate::closing::ClosingIntent::new(network())))
        .unwrap();
    let (operations, runtime) = harness.restart();
    assert!(operations.closing_status().is_some());
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());

    // Announced but the teardown failed.
    let harness = Harness::host_only();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    assert!(is_pending(&harness.leave().unwrap_err()));
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));

    // Torn down but the membership save failed.
    let harness = Harness::host_only();
    harness.break_membership_save_after_teardown();
    assert!(is_pending(&harness.leave().unwrap_err()));
    harness.repair_membership_save();
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());

    // Membership saved, intent not yet cleared: startup only clears the leftover record.
    let harness = Harness::host_only();
    harness.leave().unwrap();
    crate::closing::ClosingStore::new(harness.host_dir.join(crate::closing::CLOSING_DIRECTORY))
        .save(Some(&crate::closing::ClosingIntent::new(network())))
        .unwrap();
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert!(harness.intent_on_disk().is_none());
}

// CCR-R2-04: after a closure the client received, the user can still ask it to try again.
// That retry is the ordinary bounded reconnect (this fixture allows three attempts); it does not
// ask the host anything, and the host's committed closure is untouched by it.
#[test]
fn an_explicit_retry_after_a_received_closure_is_the_ordinary_bounded_reconnect() {
    let harness = Harness::with_client();
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
    assert_eq!(harness.client_runtime.attempts.load(Ordering::SeqCst), 0);
    harness.reconnector.retry().unwrap();
    until("the retry gives up after its bounded attempts", 20, || {
        matches!(harness.client_state(), Some(ClientLinkState::GaveUp { .. }))
    });
    assert_eq!(
        harness.client_state(),
        Some(ClientLinkState::GaveUp { attempts: 3 })
    );
    assert_eq!(harness.client_runtime.attempts.load(Ordering::SeqCst), 3);
    // The host hosts nothing again, and the client still keeps its membership until it leaves.
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.operations.closing_status().is_none());
    let client = harness.client_store.load().unwrap();
    assert_eq!(
        client.network(&network()).unwrap().role,
        Some(MembershipRole::Client)
    );
}

#[test]
fn ordinary_session_loss_still_reconnects() {
    let harness = Harness::with_client();
    // The host's NAP vanishes, as when BlueZ restarts: an ordinary loss, no closure.
    harness.runtime.0.active.store(false, Ordering::SeqCst);
    until("the client redials", 12, || {
        harness.client_runtime.attempts.load(Ordering::SeqCst) > 0
    });
    assert!(!harness.client_is_terminal());
    assert!(harness.operations.closing_status().is_none());
}

#[test]
fn a_client_originated_network_closed_ends_only_its_own_session() {
    let mut harness = Harness::with_client();
    harness.send_closed.store(true, Ordering::SeqCst);
    until("the host drops that session", 6, || {
        harness.peers.hosted().is_empty()
    });
    // The host's own state is untouched and it still serves new sessions.
    assert!(harness.restorable_host() && harness.hosting());
    assert!(harness.operations.closing_status().is_none());
    assert!(harness.intent_on_disk().is_none());
    // As a leave does: cancel, and wait for the cancelled run to end before a new watch.
    harness.reconnector.cancel();
    futures_lite::future::block_on(harness.reconnector.settled(Duration::from_secs(5))).unwrap();
    harness.supervisors.stop(network()).unwrap();
    harness.connect_client();
    assert!(!harness.peers.hosted().is_empty());
}

/// Approves every PolicyKit check, so the private-bus test reaches the service's dispatch.
struct ApproveAll;

#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl ApproveAll {
    fn check_authorization(
        &self,
        _subject: (
            String,
            std::collections::HashMap<String, zbus::zvariant::OwnedValue>,
        ),
        _action_id: &str,
        _details: std::collections::HashMap<String, String>,
        _flags: u32,
        _cancellation_id: &str,
    ) -> (bool, bool, std::collections::HashMap<String, String>) {
        (true, false, std::collections::HashMap::new())
    }
}

/// One `Request` over the bus. A refusal comes back as its D-Bus error name and message.
async fn bus_request(
    proxy: &zbus::Proxy<'_>,
    command: &Command,
) -> Result<String, (String, String)> {
    let payload = blueroute_protocol::encode_command(command).unwrap();
    proxy
        .call::<_, _, String>("Request", &(payload,))
        .await
        .map_err(|error| match error {
            zbus::Error::MethodError(name, message, _) => {
                (name.to_string(), message.unwrap_or_default())
            }
            other => panic!("Request failed below the method layer: {other}"),
        })
}

async fn bus_status(proxy: &zbus::Proxy<'_>) -> DaemonStatus {
    let payload: String = proxy.call("Status", &()).await.unwrap();
    match blueroute_protocol::decode_response(&payload).unwrap() {
        blueroute_protocol::Response::Status(status) => status,
        other => panic!("Status returned {other:?}"),
    }
}

async fn bus_diagnostics(proxy: &zbus::Proxy<'_>) -> blueroute_protocol::DiagnosticSnapshot {
    let payload = bus_request(proxy, &Command::GetDiagnostics).await.unwrap();
    match blueroute_protocol::decode_response(&payload).unwrap() {
        blueroute_protocol::Response::Diagnostics(diagnostics) => *diagnostics,
        other => panic!("GetDiagnostics returned {other:?}"),
    }
}

// C-02-06 and CCR-INTEGRATION-02: the failed and the committed leave, reached the way a front end
// reaches them: an authorized `Request` over a private D-Bus broker into the real service, with
// the real client session on the other side. Front ends see only what crosses the bus: the
// D-Bus error name (mapped by `blueroute-client` to `ClientErrorKind::LeaveCleanupPending`, CLI
// exit 6), `Status` and the `closing_network` diagnostics. One test, because each phase owns the
// same well-known bus names.
#[test]
#[ignore = "requires an isolated D-Bus session; CI runs this under dbus-run-session"]
fn failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them() {
    use blueroute_protocol::{DBUS_INTERFACE_NAME, DBUS_OBJECT_PATH, DBUS_SERVICE_NAME};

    let harness = Harness::with_client();
    futures_lite::future::block_on(async {
        let _authority = zbus::connection::Builder::session()
            .unwrap()
            .name("org.freedesktop.PolicyKit1")
            .unwrap()
            .serve_at("/org/freedesktop/PolicyKit1/Authority", ApproveAll)
            .unwrap()
            .build()
            .await
            .unwrap();
        let _server = zbus::connection::Builder::session()
            .unwrap()
            .name(DBUS_SERVICE_NAME)
            .unwrap()
            .serve_at(DBUS_OBJECT_PATH, harness.service.clone())
            .unwrap()
            .build()
            .await
            .unwrap();
        let caller = zbus::Connection::session().await.unwrap();
        let proxy = zbus::Proxy::new(
            &caller,
            DBUS_SERVICE_NAME,
            DBUS_OBJECT_PATH,
            DBUS_INTERFACE_NAME,
        )
        .await
        .unwrap();

        // 1. Refused before the commit (ownership check): an ordinary failure, nothing closed.
        *harness.runtime.0.refuse_prepare.lock().unwrap() = Some(CoreError::new(
            ErrorKind::InvalidState,
            "refusing to stop a BlueRoute star owned by another network",
        ));
        let (name, _) = bus_request(&proxy, &Command::LeaveNetwork)
            .await
            .unwrap_err();
        assert_ne!(name, blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR);
        assert_client_unaffected(&harness);
        assert!(harness.hosting() && harness.restorable_host());
        assert!(harness.intent_on_disk().is_none());
        let status = bus_status(&proxy).await;
        assert_eq!(status.current_network, Some(network()));
        assert_eq!(status.health, HealthLevel::Healthy);
        assert_eq!(bus_diagnostics(&proxy).await.closing_network, None);
        *harness.runtime.0.refuse_prepare.lock().unwrap() = None;

        // 2. Committed, then the teardown fails: the typed pending outcome, and the client agrees.
        *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
        let (name, message) = bus_request(&proxy, &Command::LeaveNetwork)
            .await
            .unwrap_err();
        assert_eq!(
            name,
            blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR,
            "{message}"
        );
        assert!(harness.wait_client_terminal(5));
        assert!(!harness.restorable_host());
        assert!(harness.intent_on_disk().is_some());
        let status = bus_status(&proxy).await;
        assert_eq!(status.current_network, Some(network()));
        assert_eq!(status.health, HealthLevel::Degraded);
        let closing = bus_diagnostics(&proxy).await.closing_network.unwrap();
        assert_eq!(closing.network, network());
        assert!(
            closing
                .last_error
                .as_deref()
                .is_some_and(|text| text.contains("fake stop failure"))
        );
        // Starting another network over the bus is refused while the closure is pending.
        let create = Command::CreateNetwork {
            name: DisplayName::new("Other").unwrap(),
        };
        assert!(bus_request(&proxy, &create).await.is_err());

        // 3. The cause is fixed and the same leave finishes it; nothing hosted it again.
        *harness.runtime.0.fail_stop.lock().unwrap() = None;
        bus_request(&proxy, &Command::LeaveNetwork).await.unwrap();
        let status = bus_status(&proxy).await;
        assert_eq!(status.current_network, None);
        assert_eq!(status.health, HealthLevel::Healthy);
        assert_eq!(bus_diagnostics(&proxy).await.closing_network, None);
        assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
        assert!(harness.intent_on_disk().is_none());
        assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
        assert!(harness.client_is_terminal());
    });
}

/// Serves `harness`'s real service on the private session bus beside an approving PolicyKit,
/// and returns those connections (dropping them releases the names) with a caller's proxy.
async fn serve_on_bus(
    harness: &Harness,
) -> (zbus::Connection, zbus::Connection, zbus::Proxy<'static>) {
    use blueroute_protocol::{DBUS_INTERFACE_NAME, DBUS_OBJECT_PATH, DBUS_SERVICE_NAME};
    let authority = zbus::connection::Builder::session()
        .unwrap()
        .name("org.freedesktop.PolicyKit1")
        .unwrap()
        .serve_at("/org/freedesktop/PolicyKit1/Authority", ApproveAll)
        .unwrap()
        .build()
        .await
        .unwrap();
    let server = zbus::connection::Builder::session()
        .unwrap()
        .name(DBUS_SERVICE_NAME)
        .unwrap()
        .serve_at(DBUS_OBJECT_PATH, harness.service.clone())
        .unwrap()
        .build()
        .await
        .unwrap();
    let caller = zbus::Connection::session().await.unwrap();
    let proxy = zbus::Proxy::new(
        &caller,
        DBUS_SERVICE_NAME,
        DBUS_OBJECT_PATH,
        DBUS_INTERFACE_NAME,
    )
    .await
    .unwrap();
    (authority, server, proxy)
}

/// A refused leave as a front end sees it: not the pending error, and the network still
/// current and hosted, with nothing committed on disk.
async fn assert_refused_over_bus(
    proxy: &zbus::Proxy<'_>,
    harness: &Harness,
    health: HealthLevel,
) -> String {
    let (name, message) = bus_request(proxy, &Command::LeaveNetwork)
        .await
        .unwrap_err();
    assert_ne!(
        name,
        blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR,
        "{message}"
    );
    let status = bus_status(proxy).await;
    assert_eq!(status.current_network, Some(network()), "{message}");
    assert_eq!(status.health, health, "{message}");
    assert_eq!(bus_diagnostics(proxy).await.closing_network, None);
    assert!(harness.hosting(), "{message}");
    assert!(harness.intent_on_disk().is_none(), "{message}");
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), 0);
    message
}

/// Create and join over the bus are both refused while a leave is unsettled.
async fn assert_create_and_join_refused(proxy: &zbus::Proxy<'_>) -> String {
    let create = Command::CreateNetwork {
        name: DisplayName::new("Other").unwrap(),
    };
    assert!(bus_request(proxy, &create).await.is_err());
    let join = Command::JoinNetwork { network: network() };
    bus_request(proxy, &join).await.unwrap_err().1
}

/// A pending leave's message claims the commit and never that any client was told.
fn assert_message_claims_no_delivery(message: &str) {
    let lower = message.to_lowercase();
    for word in ["told", "received", "delivered", "notified"] {
        assert!(!lower.contains(word), "{word:?} in {message:?}");
    }
}

/// One maintenance tick, as `runtime_health` runs it: the running host check, then the status
/// sync that a front end reads. The closure backoff is expired first, as time would.
fn production_tick(harness: &Harness) -> bool {
    harness.operations.expire_closing_backoff_for_tests();
    crate::runtime_health::check_host(&*harness.operations, &harness.service, false)
}

// CCF-INTEGRATION-01: authorized leaves on a private D-Bus broker through the real service,
// transaction, production file stores (with their injected faults) and control worker, into a
// real pinned client session. The early faults (preparation, guard, a commit whose preparation
// cannot be retired, and an unconfirmed commit that landed) and the later cleanup faults
// (teardown and the final membership save) are each checked as a front end sees them (D-Bus
// error, `Status`, diagnostics) and on disk, against the simulated older daemon, and by the
// client's reconnect state. Pending work is finished by the production tick, not by another
// leave. One test, because every phase owns the same well-known bus names.
#[test]
#[ignore = "requires an isolated D-Bus session; CI runs this under dbus-run-session"]
fn ccf_integration_early_and_late_leave_faults_over_dbus_into_a_real_client() {
    futures_lite::future::block_on(async {
        // Early faults: nothing is committed or announced, and the client keeps its session.
        let harness = Harness::with_client();
        let (authority, server, proxy) = serve_on_bus(&harness).await;

        set(&harness.faults().prepare);
        assert_refused_over_bus(&proxy, &harness, HealthLevel::Healthy).await;
        assert_eq!(harness.prepared_on_disk(), None);
        assert_eq!(harness.role(), Some(MembershipRole::Host));
        assert_eq!(bus_diagnostics(&proxy).await.unresolved_leave, None);
        assert_client_unaffected(&harness);
        heal(harness.faults());

        set(&harness.faults().guard);
        assert_refused_over_bus(&proxy, &harness, HealthLevel::Healthy).await;
        assert_eq!(harness.role(), Some(MembershipRole::Host));
        assert_eq!(harness.prepared_on_disk(), None);
        assert_eq!(bus_diagnostics(&proxy).await.unresolved_leave, None);
        assert_eq!(harness.older_daemon_restores(), (1, 1));
        assert_client_unaffected(&harness);
        heal(harness.faults());

        // Outcome R2: the commit fails and the preparation cannot be retired. Shown as an
        // unresolved leave, apart from a committed closure, and undone by the tick.
        set(&harness.faults().commit);
        set(&harness.faults().clear_prepared);
        let message = assert_refused_over_bus(&proxy, &harness, HealthLevel::Degraded).await;
        assert!(message.contains("did not happen"), "{message}");
        assert!(harness.prepared_on_disk().is_some());
        let unresolved = bus_diagnostics(&proxy).await.unresolved_leave.unwrap();
        assert_eq!(unresolved.network, Some(network()));
        assert!(
            unresolved.reason.contains("nobody was told"),
            "{unresolved:?}"
        );
        let refused = assert_create_and_join_refused(&proxy).await;
        assert!(refused.contains("not resolved"), "{refused}");
        assert_client_unaffected(&harness);
        heal(harness.faults());
        assert!(production_tick(&harness));
        let status = bus_status(&proxy).await;
        assert_eq!(status.health, HealthLevel::Healthy);
        assert_eq!(status.current_network, Some(network()));
        assert_eq!(bus_diagnostics(&proxy).await.unresolved_leave, None);
        assert_eq!(harness.prepared_on_disk(), None);
        assert_eq!(harness.role(), Some(MembershipRole::Host));
        assert_client_unaffected(&harness);

        // Outcome U: the commit landed, reported an error and could not be cleared. Nobody
        // was told; the disk decides, so no daemon hosts it again and the tick finishes it.
        // The client, never told, sees an ordinary loss and keeps redialing.
        let reasserts_before = harness.runtime.0.reasserts.load(Ordering::SeqCst);
        set(&harness.faults().commit_lands);
        set(&harness.faults().clear_commit);
        let (name, message) = bus_request(&proxy, &Command::LeaveNetwork)
            .await
            .unwrap_err();
        assert_ne!(
            name,
            blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR,
            "{message}"
        );
        assert!(message.contains("could not be confirmed"), "{message}");
        assert!(harness.intent_on_disk().is_some());
        assert_eq!(harness.role(), None);
        assert_eq!(harness.older_daemon_restores(), (0, 0));
        assert_client_unaffected(&harness);
        assert_eq!(bus_status(&proxy).await.health, HealthLevel::Degraded);
        assert_create_and_join_refused(&proxy).await;
        heal(harness.faults());
        production_tick(&harness);
        let status = bus_status(&proxy).await;
        assert_eq!(status.current_network, None);
        assert_eq!(status.health, HealthLevel::Healthy);
        let diagnostics = bus_diagnostics(&proxy).await;
        assert_eq!(diagnostics.closing_network, None);
        assert_eq!(diagnostics.unresolved_leave, None);
        assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
        assert!(harness.intent_on_disk().is_none());
        assert_eq!(
            harness.runtime.0.reasserts.load(Ordering::SeqCst),
            reasserts_before
        );
        std::thread::sleep(Duration::from_millis(1600));
        assert!(
            !harness.client_is_terminal(),
            "{:?}",
            harness.client_state()
        );
        assert!(harness.client_runtime.attempts.load(Ordering::SeqCst) > 0);
        drop((proxy, server, authority));
        drop(harness);

        // Later fault: the teardown fails after the commit. The client is told and agrees; the
        // pending outcome claims no delivery; the tick finishes it and nothing hosts again.
        let harness = Harness::with_client();
        let (authority, server, proxy) = serve_on_bus(&harness).await;
        *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
        let (name, message) = bus_request(&proxy, &Command::LeaveNetwork)
            .await
            .unwrap_err();
        assert_eq!(
            name,
            blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR,
            "{message}"
        );
        assert_message_claims_no_delivery(&message);
        assert!(harness.wait_client_terminal(5));
        assert!(!harness.restorable_host());
        assert!(harness.intent_on_disk().is_some());
        assert_eq!(harness.older_daemon_restores(), (0, 0));
        let status = bus_status(&proxy).await;
        assert_eq!(status.current_network, Some(network()));
        assert_eq!(status.health, HealthLevel::Degraded);
        let diagnostics = bus_diagnostics(&proxy).await;
        assert_eq!(diagnostics.unresolved_leave, None);
        let closing = diagnostics.closing_network.unwrap();
        assert_eq!(closing.network, network());
        assert!(
            closing
                .last_error
                .is_some_and(|e| e.contains("fake stop failure"))
        );
        assert_create_and_join_refused(&proxy).await;
        *harness.runtime.0.fail_stop.lock().unwrap() = None;
        production_tick(&harness);
        let status = bus_status(&proxy).await;
        assert_eq!(status.current_network, None);
        assert_eq!(status.health, HealthLevel::Healthy);
        assert_eq!(bus_diagnostics(&proxy).await.closing_network, None);
        assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
        assert!(harness.intent_on_disk().is_none());
        assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
        assert_eq!(harness.runtime.0.reasserts.load(Ordering::SeqCst), 0);
        assert!(harness.client_is_terminal());
        drop((proxy, server, authority));
        drop(harness);

        // Later fault: the final membership save fails after the teardown. The same pending
        // outcome; the proof stays on disk until the tick can save, then it is finished.
        let harness = Harness::with_client();
        let (authority, server, proxy) = serve_on_bus(&harness).await;
        harness.break_membership_save_after_teardown();
        let (name, message) = bus_request(&proxy, &Command::LeaveNetwork)
            .await
            .unwrap_err();
        assert_eq!(
            name,
            blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR,
            "{message}"
        );
        assert_message_claims_no_delivery(&message);
        assert!(harness.wait_client_terminal(5));
        assert_eq!(bus_status(&proxy).await.health, HealthLevel::Degraded);
        assert!(bus_diagnostics(&proxy).await.closing_network.is_some());
        assert_create_and_join_refused(&proxy).await;
        harness.repair_membership_save();
        assert!(harness.intent_on_disk().is_some());
        assert!(!harness.restorable_host());
        assert_eq!(harness.older_daemon_restores(), (0, 0));
        production_tick(&harness);
        let status = bus_status(&proxy).await;
        assert_eq!(status.current_network, None);
        assert_eq!(status.health, HealthLevel::Healthy);
        assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
        assert!(harness.intent_on_disk().is_none());
        assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
        assert!(harness.client_is_terminal());
        drop((proxy, server, authority));
    });
}

// C-02-07: a write failure while telling a client. The closure is committed whatever the send
// achieves (CLOSE-05): the leave finishes at once, and the client, never told, sees an ordinary
// loss and keeps redialing instead of reporting a closure it did not receive.
#[test]
fn a_failed_network_closed_write_neither_holds_up_nor_changes_the_committed_closure() {
    let harness = Harness::with_client();
    harness.peers.fail_network_closed_writes_for_tests();
    let started = Instant::now();
    harness.leave().unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    let outcome = harness.peers.last_close_outcome_for_tests().unwrap();
    assert!(outcome.applied && !outcome.timed_out, "{outcome:?}");
    assert_eq!((outcome.notified, outcome.failed), (0, 1));
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());
    assert!(!harness.hosting());
    until("the client redials after an ordinary loss", 12, || {
        harness.client_runtime.attempts.load(Ordering::SeqCst) > 0
    });
    assert!(!harness.client_is_terminal());
}

// C-02-04: a handshake still in progress when the closure commits is cut off at once (it is not
// left to run out its 15 s budget), and nobody is admitted until the closure finishes.
#[test]
fn a_handshake_in_progress_at_the_commit_is_cut_off_and_admission_resumes_after() {
    use std::io::Read;
    let mut harness = Harness::host_only();
    // A peer that connects and never sends its TLS hello: its handshake stays pending.
    let mut stalled = std::net::TcpStream::connect(harness.endpoint()).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    harness.peers.begin_closing(network());
    stalled
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let started = Instant::now();
    // The host may already have sent its preface; read until the socket ends.
    let mut buffer = [0_u8; 512];
    let ended = loop {
        match stalled.read(&mut buffer) {
            Ok(0) => break Ok(()),
            Ok(_) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                break Err(error);
            }
            // Reset by the host: also cut off.
            Err(_) => break Ok(()),
        }
    };
    assert!(
        ended.is_ok(),
        "the pending handshake was not cut off: {ended:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(4));
    assert!(harness.peers.hosted().is_empty());
    // Once the closure is over (here: abandoned by the test), admission is decided by membership.
    harness.peers.finish_closing(network());
    harness.connect_client();
    assert!(!harness.peers.hosted().is_empty());
}

// CCF-INTEGRATION-03: the leave itself closes admission at its commit, and keeps it closed while
// the cleanup is pending, so no peer is admitted to a network this node has committed to close.
// (`a_handshake_in_progress_at_the_commit_is_cut_off_and_admission_resumes_after` drives the
// worker directly; this holds the leave's call to it.)
#[test]
fn a_committed_leave_closes_admission_until_its_cleanup_finishes() {
    let harness = Harness::with_client();
    assert!(!harness.peers.admission_closed(network()));
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = harness.leave().unwrap_err();
    assert!(is_pending(&error), "{error}");
    assert!(harness.peers.admission_closed(network()));
    *harness.runtime.0.fail_stop.lock().unwrap() = None;
    harness.leave().unwrap();
    assert!(!harness.peers.admission_closed(network()));
}

// C-02-04: after a finished closure the same daemon creates another network. Nothing from the
// earlier leave remains: no closing state or record, no close request, admission open. A stale
// request could only name the old listener generation and would end nothing (`control_worker`
// `a_request_is_scoped_to_its_network_and_dropping_the_waiter_withdraws_it`).
#[test]
fn a_network_created_after_a_finished_closure_starts_clean() {
    let harness = Harness::with_client();
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
    let later = futures_lite::future::block_on(
        harness
            .operations
            .create_network(DisplayName::new("Later").unwrap()),
    )
    .unwrap();
    assert_eq!(later, NetworkId::from_bytes(LATER));
    assert!(harness.hosting());
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 2);
    assert!(harness.operations.closing_status().is_none());
    assert!(harness.intent_on_disk().is_none());
    assert!(!harness.peers.close_pending_for_tests());
    assert!(!harness.peers.admission_closed(later));
    assert!(!harness.peers.admission_closed(network()));
    assert_eq!(
        current_network(&harness.store.load().unwrap()).unwrap(),
        Some(later)
    );
}

// C-02-04: a running check (the maintenance tick) that arrives while a leave holds the host does
// nothing: it neither reasserts nor restores hosting under the committed closure.
#[test]
fn a_running_check_during_a_leave_leaves_the_host_alone() {
    let harness = Harness::without_worker();
    harness
        .peers
        .set_for_tests(vec![NodeId::from_bytes([4; 16])]);
    harness.peers.publish_listener(Some((network(), 1)));
    let mut leave = Box::pin(harness.service.execute(Command::LeaveNetwork));
    assert!(futures_lite::future::block_on(futures_lite::future::poll_once(&mut leave)).is_none());
    // Committed and announcing; not yet torn down.
    assert!(harness.intent_on_disk().is_some());
    assert!(harness.hosting());
    assert!(!futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap());
    assert_eq!(harness.runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
    futures_lite::future::block_on(leave).unwrap();
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(!harness.hosting());
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
}

/// Status as the daemon builds it at startup: the current network read from the store before
/// startup reconciliation runs.
fn startup_status(harness: &Harness) -> DaemonStatus {
    DaemonStatus {
        api_version: ApiVersion::CURRENT,
        local_node: Some(NodeId::from_bytes([8; 16])),
        current_network: crate::current_network(&harness.store.load().unwrap()).unwrap(),
        health: HealthLevel::Healthy,
        capabilities: harness.capabilities.clone(),
    }
}

// Found on the rig (CCR-QUALIFY-04): a restart that finishes a committed host leave kept
// reporting that network as current, because status was read before startup finished it and
// the tick clears only a closure it saw pending.
#[test]
fn a_restart_that_finishes_a_closure_no_longer_reports_that_network() {
    let harness = Harness::host_only();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    assert!(is_pending(&harness.leave().unwrap_err()));
    let mut status = startup_status(&harness);
    assert_eq!(status.current_network, Some(network()));
    let (operations, _runtime) = harness.restart();
    let reconciled = futures_lite::future::block_on(crate::reconcile_startup(
        operations.as_ref(),
        &harness.store,
        &mut status,
    ));
    assert!(reconciled);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert_eq!(status.current_network, None);
    assert_eq!(status.health, HealthLevel::Healthy);
    let service = DaemonService::with_network_operations(status, operations.clone());
    service.sync_closure();
    assert_eq!(service.status_snapshot().unwrap().current_network, None);
}

// A closure that still cannot finish at startup stays current and degraded until the tick
// finishes it; a restored host stays current.
#[test]
fn startup_keeps_an_unfinished_closure_or_a_restored_host_current() {
    let harness = Harness::host_only();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    assert!(is_pending(&harness.leave().unwrap_err()));
    let mut status = startup_status(&harness);
    let (operations, runtime) = harness.restart();
    *runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let reconciled = futures_lite::future::block_on(crate::reconcile_startup(
        operations.as_ref(),
        &harness.store,
        &mut status,
    ));
    assert!(!reconciled);
    assert_eq!(status.current_network, Some(network()));
    assert_eq!(status.health, HealthLevel::Degraded);
    assert!(operations.closing_status().is_some());

    let harness = Harness::host_only();
    let mut status = startup_status(&harness);
    let (operations, runtime) = harness.restart();
    assert!(futures_lite::future::block_on(crate::reconcile_startup(
        operations.as_ref(),
        &harness.store,
        &mut status,
    )));
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(status.current_network, Some(network()));
    assert_eq!(status.health, HealthLevel::Healthy);
}

// Found in the closeout review: a closure that startup cannot finish, finished later by the
// tick (reconcile_running, then sync_closure, as the runtime worker runs them), must not leave
// its network in status. The service records the pending closure when it is built.
#[test]
fn a_closure_the_tick_finishes_after_startup_failed_no_longer_reports_that_network() {
    let harness = Harness::host_only();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    assert!(is_pending(&harness.leave().unwrap_err()));
    let mut status = startup_status(&harness);
    let (operations, runtime) = harness.restart();
    *runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    assert!(!futures_lite::future::block_on(crate::reconcile_startup(
        operations.as_ref(),
        &harness.store,
        &mut status,
    )));
    assert_eq!(status.current_network, Some(network()));
    let service = DaemonService::with_network_operations(status, operations.clone());

    // The cause clears; the first tick after the backoff finishes the closure.
    *runtime.0.fail_stop.lock().unwrap() = None;
    operations.expire_closing_backoff_for_tests();
    assert!(futures_lite::future::block_on(operations.reconcile_running()).unwrap());
    service.sync_closure();
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    let snapshot = service.status_snapshot().unwrap();
    // Health comes from the runtime worker's next observation, which this test does not run.
    assert_eq!(snapshot.current_network, None);
}

// CCF-BASE-02 / CCR-R1: the reviewed ordering (`b5d7b41`) saved the closing record, then tried
// to record the role as unknown, and announced the closure even when that second save failed.
// `af56171`, which has no closing record, then read `Member/Host` and hosted the network again
// while the client had stopped redialing. CCR-R1-03 writes the role guard, checked, before the
// commit; the reproduction that pinned the defect (CCF-BASE) was retired then, and its
// expectation below now runs. The older daemon is the simulated reader in
// `single_star/af56171_restore.rs`, not an installed downgrade.

/// The CCR-R1 acceptance expectation for the fault the review found: once a client has been
/// told the network closed, no daemon, current or older, may host it again. It failed on the
/// reviewed ordering (CCF-BASE journal).
#[test]
fn ccr_r1_an_early_role_save_failure_never_lets_an_older_daemon_host_a_closed_network() {
    let harness = Harness::with_client();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    harness.break_membership_save_now();
    let _ = harness.leave();
    harness.repair_membership_save();
    let told = harness.wait_client_terminal(5);
    let (starts, reasserts) = harness.older_daemon_restores();
    assert!(
        !told || (starts, reasserts) == (0, 0),
        "the client was told the network closed, yet the older daemon started the host {starts} \
         time(s) and reasserted it {reasserts} time(s)"
    );
}

/// The same fault on the new ordering: the guard cannot be written, so nothing is committed
/// and nobody is told. The rollback cannot be written either, so the preparation stays as the
/// proof, and the refusal says the leave did not happen. Hosting continues, and is what every
/// daemon restores: correct, since no client was told otherwise.
#[test]
fn a_guard_that_cannot_be_written_commits_nothing_and_tells_nobody() {
    let harness = Harness::with_client();
    harness.break_membership_save_now();
    let error = harness.leave().unwrap_err();
    harness.repair_membership_save();
    assert!(!is_pending(&error), "{error}");
    assert!(error.to_string().contains("did not happen"), "{error}");
    assert_client_unaffected(&harness);
    assert!(harness.hosting() && harness.restorable_host());
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), 0);
    assert!(harness.intent_on_disk().is_none());
    assert!(harness.prepared_on_disk().is_some());
    assert!(harness.operations.closing_status().is_none());
    assert_eq!(harness.older_daemon_restores(), (1, 1));
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
    assert_eq!(harness.older_daemon_restores(), (0, 0));
}

/// The faults the earlier tests cover come after the role save succeeded, so the older daemon
/// already refuses: it is the early role save that CCR-R1 is about, not the final one.
#[test]
fn a_final_save_failure_leaves_nothing_an_older_daemon_would_host() {
    let harness = Harness::with_client();
    harness.break_membership_save_after_teardown();
    let error = harness.leave().unwrap_err();
    assert!(is_pending(&error), "{error}");
    harness.repair_membership_save();
    assert!(harness.wait_client_terminal(5));
    assert!(harness.intent_on_disk().is_some());
    assert!(!harness.restorable_host());
    assert_eq!(harness.older_daemon_restores(), (0, 0));
}

/// A control for the simulated older reader: an ordinary hosted network is restored by it.
#[test]
fn the_older_daemon_restores_an_ordinary_host() {
    let harness = Harness::host_only();
    assert!(harness.restorable_host());
    assert_eq!(harness.older_daemon_restores(), (1, 1));
}

// CCF-BASE-03 / CCR-R2: `LeaveCleanupPending` proves the leave was committed and its cleanup
// is unfinished, nothing more. These are the outcomes in which it reaches the user although no
// client received the closure (at `b5d7b41` the CLI, TUI and desktop text for this error said
// the other computers were told). CCR-R2-03: each goes through the service to the D-Bus error
// name the shared client maps to `LeaveCleanupPending`, and the daemon's own message claims
// only the commit and the unfinished cleanup. The front ends' text is checked in their crates.

/// The daemon's text for a pending leave: committed, cleanup unfinished, no delivery claim.
fn assert_pending_claims_no_delivery(error: &RequestError) {
    assert!(is_pending(error), "{error}");
    let text = error.to_string();
    assert!(text.contains("committed"), "{text}");
    assert!(text.contains("cleanup is not finished"), "{text}");
    for claim in ["told", "received", "delivered", "notified"] {
        assert!(
            !text.contains(claim),
            "the pending error claims delivery: {text}"
        );
    }
}

#[test]
fn ccr_r2_a_timed_out_announcement_then_failed_cleanup_is_pending_with_nobody_told() {
    let harness = Harness::without_worker();
    harness
        .peers
        .set_for_tests(vec![NodeId::from_bytes([4; 16])]);
    harness.peers.publish_listener(Some((network(), 1)));
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let started = Instant::now();
    let error = harness.leave().unwrap_err();
    // The leave waited out the announcement budget: nothing answered for the listed client.
    assert!(started.elapsed() >= Duration::from_millis(500));
    assert_pending_claims_no_delivery(&error);
    let outcome = harness.peers.last_close_outcome_for_tests();
    assert!(
        outcome.is_none_or(|outcome| outcome.notified == 0),
        "{outcome:?}"
    );
    assert!(harness.intent_on_disk().is_some());
    assert!(!harness.restorable_host());
}

#[test]
fn ccr_r2_a_failed_announcement_write_then_failed_cleanup_is_pending_with_nobody_told() {
    let harness = Harness::with_client();
    harness.peers.fail_network_closed_writes_for_tests();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = harness.leave().unwrap_err();
    assert_pending_claims_no_delivery(&error);
    let outcome = harness.peers.last_close_outcome_for_tests().unwrap();
    assert_eq!((outcome.notified, outcome.failed), (0, 1));
    // The client never got the closure, so it does not report one.
    std::thread::sleep(Duration::from_millis(500));
    assert!(!harness.client_is_terminal());
    assert!(harness.intent_on_disk().is_some());
}

#[test]
fn ccr_r2_a_leave_with_no_client_then_failed_cleanup_is_pending_with_nobody_told() {
    let harness = Harness::host_only();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = harness.leave().unwrap_err();
    assert_pending_claims_no_delivery(&error);
    assert!(
        harness
            .peers
            .last_close_outcome_for_tests()
            .is_none_or(|outcome| outcome.notified == 0)
    );
    // The repeated leave while the retry is backed off keeps the same claim.
    assert_pending_claims_no_delivery(&harness.leave().unwrap_err());
}

#[test]
fn ccr_r2_a_delivered_announcement_then_failed_cleanup_is_the_same_pending_outcome() {
    // The client is told this time, yet the outcome and its text are the same: the error
    // cannot distinguish delivery from none, so it claims neither.
    let harness = Harness::with_client();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = harness.leave().unwrap_err();
    assert_pending_claims_no_delivery(&error);
    let outcome = harness.peers.last_close_outcome_for_tests().unwrap();
    assert_eq!((outcome.notified, outcome.failed), (1, 0));
    assert!(harness.wait_client_terminal(5));
}

// CCR-R1-02: the leave's preparation record. It is written before anything changes the role
// and retired once the commit record decides; without a commit record it is rolled back, so a
// refused or interrupted leave leaves the network hosted, nobody told, and nothing closed.

fn set(fault: &AtomicBool) {
    fault.store(true, Ordering::SeqCst);
}

fn heal(faults: &crate::closing::SaveFaults) {
    for fault in [
        &faults.commit,
        &faults.prepare,
        &faults.clear_prepared,
        &faults.commit_lands,
        &faults.clear_commit,
        &faults.guard,
        &faults.guard_lands,
        &faults.final_lands,
        &faults.clear_commit_lands,
    ] {
        fault.store(false, Ordering::SeqCst);
    }
}

#[test]
fn a_completed_leave_leaves_no_preparation_behind() {
    let harness = Harness::host_only();
    harness.leave().unwrap();
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
}

#[test]
fn a_refused_preparation_write_changes_nothing_and_tells_nobody() {
    let harness = Harness::with_client();
    set(&harness.faults().prepare);
    let error = harness.leave().unwrap_err();
    assert!(!is_pending(&error), "{error}");
    assert_client_unaffected(&harness);
    assert!(harness.restorable_host() && harness.hosting());
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
    assert!(harness.operations.closing_status().is_none());
}

/// Outcome R1: the commit write fails, the preparation is retired, and the leave is refused
/// exactly as a refusal before the preparation would be.
#[test]
fn a_refused_commit_rolls_the_preparation_back_and_tells_nobody() {
    let harness = Harness::with_client();
    set(&harness.faults().commit);
    let error = harness.leave().unwrap_err();
    assert!(!is_pending(&error), "{error}");
    assert_client_unaffected(&harness);
    assert!(harness.restorable_host() && harness.hosting());
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
    assert!(harness.operations.closing_status().is_none());
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    heal(harness.faults());
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
}

/// Outcome R2: the commit write fails and so does retiring the preparation. The refusal says
/// the leave did not happen; the record stays, proves nothing to close, and the tick retires
/// it while hosting continues.
#[test]
fn a_preparation_that_cannot_be_retired_is_reported_and_the_tick_undoes_it() {
    let harness = Harness::with_client();
    set(&harness.faults().commit);
    set(&harness.faults().clear_prepared);
    let error = harness.leave().unwrap_err();
    assert!(!is_pending(&error), "{error}");
    assert!(error.to_string().contains("did not happen"), "{error}");
    assert_client_unaffected(&harness);
    assert!(harness.restorable_host() && harness.hosting());
    assert_eq!(harness.runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(
        harness.prepared_on_disk().map(|prepared| prepared.network),
        Some(network())
    );
    assert!(harness.intent_on_disk().is_none());
    // Nothing was committed, so the older daemon may host it: no client was told otherwise.
    assert_eq!(harness.older_daemon_restores(), (1, 1));
    // While it cannot be retired, the tick keeps hosting and keeps the record, and reports it
    // so health stays Degraded.
    assert!(futures_lite::future::block_on(harness.operations.reconcile_running()).is_err());
    assert_eq!(harness.runtime.0.reasserts.load(Ordering::SeqCst), 1);
    assert!(harness.prepared_on_disk().is_some());
    heal(harness.faults());
    futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap();
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.restorable_host() && harness.hosting());
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
}

/// Boundary B1: a crash after the preparation was written. The restart retires it and hosts.
#[test]
fn a_restart_after_the_preparation_hosts_again_and_retires_it() {
    let harness = Harness::host_only();
    harness.seed_preparation(Some(MembershipRole::Host));
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(harness.prepared_on_disk(), None);
    assert_eq!(harness.role(), Some(MembershipRole::Host));
}

/// Boundary B2: the preparation and a suppressed role, with no commit. The preparation proves
/// the provenance, so startup restores the role and hosts; it never closes the network.
#[test]
fn a_restart_after_the_role_was_suppressed_rolls_back_to_hosting() {
    let harness = Harness::host_only();
    harness.seed_preparation(None);
    assert!(!harness.restorable_host());
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    assert_eq!(harness.membership_state(), Some(MembershipState::Member));
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
}

/// A rollback that cannot be saved hosts nothing and keeps the proof; the tick finishes it.
#[test]
fn a_rollback_that_cannot_be_saved_keeps_the_proof_and_the_tick_retries_it() {
    let harness = Harness::host_only();
    harness.seed_preparation(None);
    let (operations, runtime) = harness.restart();
    std::fs::set_permissions(&harness.host_dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::PersistenceError, "{error}");
    assert!(futures_lite::future::block_on(operations.reconcile_running()).is_err());
    assert!(futures_lite::future::block_on(operations.leave_network()).is_err());
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    harness.repair_membership_save();
    assert!(harness.prepared_on_disk().is_some());
    assert_eq!(harness.role(), None);
    futures_lite::future::block_on(operations.reconcile_running()).unwrap();
    assert_eq!(runtime.0.reasserts.load(Ordering::SeqCst), 1);
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    assert_eq!(harness.prepared_on_disk(), None);
}

/// A preparation naming a network this node joined as a client acquires no host authority.
#[test]
fn a_preparation_for_a_client_network_is_refused_and_kept() {
    let harness = Harness::host_only();
    harness.seed_preparation(Some(MembershipRole::Client));
    let (operations, runtime) = harness.restart();
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidState, "{error}");
    assert!(futures_lite::future::block_on(operations.reconcile_running()).is_err());
    assert!(futures_lite::future::block_on(operations.leave_network()).is_err());
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(harness.role(), Some(MembershipRole::Client));
    assert!(harness.prepared_on_disk().is_some());
}

/// A preparation for a network already left is stale: it is retired and grants nothing. Until
/// then a new network is refused.
#[test]
fn a_stale_preparation_is_retired_and_grants_nothing() {
    let harness = Harness::host_only();
    harness.leave().unwrap();
    harness
        .closing_store()
        .save_prepared(Some(&crate::closing::PreparedLeave::new(network())))
        .unwrap();
    let name = || DisplayName::new("Next").unwrap();
    assert!(futures_lite::future::block_on(harness.operations.create_network(name())).is_err());
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.prepared_on_disk(), None);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    futures_lite::future::block_on(operations.create_network(name())).unwrap();
}

/// An invalid preparation stops restore, reassert and leave, and is kept byte for byte.
#[test]
fn an_invalid_preparation_fails_closed_and_is_kept() {
    let harness = Harness::host_only();
    let path = harness
        .host_dir
        .join(crate::closing::CLOSING_DIRECTORY)
        .join("leave-prepared-v1");
    let body = b"BLUEROUTE_LEAVE_PREPARED_V9\nfrom a later version\n";
    std::fs::write(&path, body).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    let (operations, runtime) = harness.restart();
    assert!(futures_lite::future::block_on(operations.reconcile_on_startup()).is_err());
    assert!(futures_lite::future::block_on(operations.reconcile_running()).is_err());
    assert!(futures_lite::future::block_on(operations.leave_network()).is_err());
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(std::fs::read(&path).unwrap(), body);
    assert!(harness.restorable_host());
}

/// A preparation left beside a commit record changes nothing: the commit decides, and the
/// cleanup retires the preparation before the commit record, never hosting again.
#[test]
fn a_preparation_left_beside_the_commit_is_retired_by_the_cleanup() {
    let harness = Harness::with_client();
    set(&harness.faults().clear_prepared);
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = harness.leave().unwrap_err();
    assert!(is_pending(&error), "{error}");
    assert!(harness.wait_client_terminal(5));
    assert!(harness.prepared_on_disk().is_some());
    assert!(harness.intent_on_disk().is_some());
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
}

/// Boundary B1 with a record that cannot be retired: startup still hosts, and reports the
/// record so health stays Degraded until a later check retires it.
#[test]
fn a_restart_hosts_even_when_the_preparation_cannot_be_retired_yet() {
    let harness = Harness::host_only();
    harness.seed_preparation(Some(MembershipRole::Host));
    let (operations, runtime) = harness.restart();
    set(&operations.closing_store_for_tests().faults.clear_prepared);
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::PersistenceError, "{error}");
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 1);
    assert!(harness.prepared_on_disk().is_some());
    heal(&operations.closing_store_for_tests().faults);
    futures_lite::future::block_on(operations.reconcile_running()).unwrap();
    assert_eq!(harness.prepared_on_disk(), None);
}

// CCR-R1-03: the guard is durable and checked before the commit, the announcement follows only
// a commit write that returned success, and an error from a write that may have landed is never
// taken to mean nothing was written.

/// What every reader does with the durable state now: the current daemon's startup and the
/// older daemon's startup and tick. Returns (current starts, older starts, older reasserts).
fn restores(harness: &Harness) -> (usize, usize, usize) {
    let (older_starts, older_reasserts) = harness.older_daemon_restores();
    let (operations, runtime) = harness.restart();
    let _ = futures_lite::future::block_on(operations.reconcile_on_startup());
    (
        runtime.0.starts.load(Ordering::SeqCst),
        older_starts,
        older_reasserts,
    )
}

/// The guard write fails cleanly: rolled back (R1), nothing announced, the host as it was.
#[test]
fn a_failed_guard_write_is_rolled_back_and_tells_nobody() {
    let harness = Harness::with_client();
    set(&harness.faults().guard);
    let error = harness.leave().unwrap_err();
    assert!(!is_pending(&error), "{error}");
    assert_client_unaffected(&harness);
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
    assert!(harness.hosting());
    heal(harness.faults());
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
}

/// The guard write replaced the file and then reported an error: the rollback rewrites the
/// host role rather than assuming the guard never landed.
#[test]
fn a_guard_write_that_landed_before_its_error_is_rolled_back_too() {
    let harness = Harness::with_client();
    set(&harness.faults().guard_lands);
    let error = harness.leave().unwrap_err();
    assert!(!is_pending(&error), "{error}");
    assert_client_unaffected(&harness);
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
}

/// The commit write replaced the file and then reported an error, and the record was cleared:
/// a refusal (R1) with the role restored, and nobody told.
#[test]
fn a_commit_that_landed_before_its_error_is_cleared_and_rolled_back() {
    let harness = Harness::with_client();
    set(&harness.faults().commit_lands);
    let error = harness.leave().unwrap_err();
    assert!(!is_pending(&error), "{error}");
    assert_client_unaffected(&harness);
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
    assert!(harness.operations.closing_status().is_none());
}

/// Outcome U: the commit write landed, reported an error, and could not be cleared. Nobody is
/// told; the disk holds a valid commit beside the guard, so every reader treats it as closed
/// and the current daemon finishes it.
#[test]
fn an_unconfirmed_commit_that_landed_is_finished_from_disk_and_never_hosted() {
    let harness = Harness::with_client();
    set(&harness.faults().commit_lands);
    set(&harness.faults().clear_commit);
    let error = harness.leave().unwrap_err();
    assert!(!is_pending(&error), "{error}");
    assert!(
        error.to_string().contains("could not be confirmed"),
        "{error}"
    );
    assert_client_unaffected(&harness);
    assert!(harness.intent_on_disk().is_some());
    assert_eq!(harness.role(), None);
    assert_eq!(restores(&harness), (0, 0, 0));
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.prepared_on_disk(), None);
}

/// Outcome U as a front end sees it: the commit on disk is a closure that will be finished,
/// so status is Degraded with `closing_network` (never Healthy with nothing shown) and join is
/// refused; once the tick finishes it, the network is no longer current. Found by
/// CCF-INTEGRATION-01: status read only what the leave had recorded, and U recorded nothing.
#[test]
fn an_unconfirmed_commit_that_landed_is_shown_as_closing_until_the_tick_finishes_it() {
    let harness = Harness::with_client();
    set(&harness.faults().commit_lands);
    set(&harness.faults().clear_commit);
    harness.leave().unwrap_err();
    let status = harness.service.status_snapshot().unwrap();
    assert_eq!(status.health, HealthLevel::Degraded);
    assert_eq!(status.current_network, Some(network()));
    let diagnostics = harness.service.diagnostics_snapshot().unwrap();
    assert_eq!(
        diagnostics.closing_network.map(|c| c.network),
        Some(network())
    );
    assert_eq!(diagnostics.unresolved_leave, None);
    assert!(join(&harness).is_err());
    heal(harness.faults());
    assert!(crate::runtime_health::check_host(
        &*harness.operations,
        &harness.service,
        false
    ));
    let status = harness.service.status_snapshot().unwrap();
    assert_eq!(status.health, HealthLevel::Healthy);
    assert_eq!(status.current_network, None);
    assert_eq!(
        harness
            .service
            .diagnostics_snapshot()
            .unwrap()
            .closing_network,
        None
    );
}

/// Outcome U where the commit never landed: no commit on disk, so the restart rolls the
/// preparation back and hosts again. The older daemon refuses the guarded role meanwhile.
#[test]
fn an_unconfirmed_commit_that_never_landed_is_rolled_back_from_disk() {
    let harness = Harness::with_client();
    set(&harness.faults().commit);
    set(&harness.faults().clear_commit);
    let error = harness.leave().unwrap_err();
    assert!(
        error.to_string().contains("could not be confirmed"),
        "{error}"
    );
    assert_client_unaffected(&harness);
    assert!(harness.intent_on_disk().is_none());
    assert!(harness.prepared_on_disk().is_some());
    assert_eq!(harness.role(), None);
    assert_eq!(restores(&harness), (1, 0, 0));
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    assert_eq!(harness.prepared_on_disk(), None);
}

/// The running daemon's tick resolves outcome U from disk as well, without a restart.
#[test]
fn the_tick_finishes_an_unconfirmed_commit_that_landed() {
    let harness = Harness::with_client();
    set(&harness.faults().commit_lands);
    set(&harness.faults().clear_commit);
    harness.leave().unwrap_err();
    heal(harness.faults());
    futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap();
    assert!(!harness.hosting());
    assert_eq!(harness.runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());
}

/// After a successful commit the guard is already durable: whatever fails afterwards, the
/// older daemon never hosts, and the client agrees.
#[test]
fn every_committed_state_is_refused_by_the_older_daemon() {
    let harness = Harness::with_client();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    set(&harness.faults().clear_prepared);
    let error = harness.leave().unwrap_err();
    assert!(is_pending(&error), "{error}");
    assert!(harness.wait_client_terminal(5));
    assert_eq!(harness.role(), None);
    assert!(harness.intent_on_disk().is_some());
    assert_eq!(restores(&harness), (0, 0, 0));
}

// CCR-R1-04: status, diagnostics, gates and cancellation. A preparation that is not resolved and
// a committed closure are reported separately: the first closed nothing, so the network stays
// current; both keep health Degraded and refuse create and join.

fn join(harness: &Harness) -> Result<String, RequestError> {
    futures_lite::future::block_on(
        harness
            .service
            .execute(Command::JoinNetwork { network: network() }),
    )
}

#[test]
fn an_unresolved_preparation_is_degraded_and_shown_apart_from_a_committed_closure() {
    let harness = Harness::with_client();
    set(&harness.faults().commit);
    set(&harness.faults().clear_prepared);
    harness.leave().unwrap_err();
    harness.service.sync_closure();
    let status = harness.service.status_snapshot().unwrap();
    assert_eq!(status.health, HealthLevel::Degraded);
    assert_eq!(status.current_network, Some(network()));
    let diagnostics = harness.service.diagnostics_snapshot().unwrap();
    assert_eq!(diagnostics.closing_network, None);
    let unresolved = diagnostics.unresolved_leave.unwrap();
    assert_eq!(unresolved.network, Some(network()));
    assert!(
        unresolved.reason.contains("nobody was told"),
        "{unresolved:?}"
    );
    let refused = join(&harness).unwrap_err();
    assert!(refused.to_string().contains("not resolved"), "{refused}");
    // The tick undoes it; status and diagnostics follow.
    heal(harness.faults());
    futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap();
    harness.service.sync_closure();
    assert_eq!(
        harness.service.status_snapshot().unwrap().health,
        HealthLevel::Healthy
    );
    let diagnostics = harness.service.diagnostics_snapshot().unwrap();
    assert_eq!(diagnostics.unresolved_leave, None);
    assert_eq!(diagnostics.closing_network, None);
    assert_client_unaffected(&harness);
}

#[test]
fn a_committed_closure_is_never_shown_as_unresolved() {
    let harness = Harness::with_client();
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    set(&harness.faults().clear_prepared);
    assert!(is_pending(&harness.leave().unwrap_err()));
    harness.service.sync_closure();
    let diagnostics = harness.service.diagnostics_snapshot().unwrap();
    assert!(diagnostics.closing_network.is_some());
    assert_eq!(diagnostics.unresolved_leave, None);
    assert_eq!(diagnostics.health, HealthLevel::Degraded);
    let refused = join(&harness).unwrap_err();
    assert!(
        refused.to_string().contains("still being closed"),
        "{refused}"
    );
}

#[test]
fn an_unreadable_leave_record_is_shown_without_a_network_and_kept() {
    let harness = Harness::host_only();
    let path = harness
        .host_dir
        .join(crate::closing::CLOSING_DIRECTORY)
        .join("leave-prepared-v1");
    std::fs::write(&path, b"not a record\n").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    harness.service.sync_closure();
    assert_eq!(
        harness.service.status_snapshot().unwrap().health,
        HealthLevel::Degraded
    );
    let unresolved = harness
        .service
        .diagnostics_snapshot()
        .unwrap()
        .unresolved_leave
        .unwrap();
    assert_eq!(unresolved.network, None);
    assert!(
        unresolved.reason.contains("cannot be read"),
        "{unresolved:?}"
    );
    assert!(join(&harness).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"not a record\n");
}

/// A leave cancelled while it awaits its read-only checks has written nothing: no preparation,
/// no guard, no commit, and nobody told. After the commit, cancellation is already covered by
/// `a_cancelled_leave_after_the_commit_is_finished_by_the_tick_and_never_restored`.
#[test]
fn a_leave_cancelled_before_its_commit_writes_nothing() {
    let harness = Harness::with_client();
    harness.runtime.0.hold_prepare.store(true, Ordering::SeqCst);
    let leave = harness.operations.leave_network();
    assert!(futures_lite::future::block_on(futures_lite::future::poll_once(leave)).is_none());
    assert_eq!(harness.prepared_on_disk(), None);
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    assert!(harness.hosting());
    assert_eq!(harness.operations.unresolved_leave(), None);
    assert_client_unaffected(&harness);
    harness
        .runtime
        .0
        .hold_prepare
        .store(false, Ordering::SeqCst);
    harness.leave().unwrap();
    assert!(harness.wait_client_terminal(5));
}

// CCR-R1-05: a commit record beside membership that an earlier daemon, a crash or an
// administrator left in another shape. The legacy unsafe state is guarded before anything else;
// a record the membership cannot explain, or cannot be read, is kept and nothing is changed.

/// The closing record path, for raw writes and byte-for-byte checks.
fn closing_record_path(harness: &Harness) -> PathBuf {
    harness
        .host_dir
        .join(crate::closing::CLOSING_DIRECTORY)
        .join("closing-host-v1")
}

/// A committed leave whose teardown failed: the commit and the guard are on disk.
fn committed_and_pending(harness: &Harness) {
    *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    assert!(is_pending(&harness.leave().unwrap_err()));
    *harness.runtime.0.fail_stop.lock().unwrap() = None;
}

/// State L of the design: what `b5d7b41` left when its role write after the commit failed.
#[test]
fn a_legacy_closing_record_beside_a_host_role_is_guarded_before_anything_else() {
    let harness = Harness::with_client();
    committed_and_pending(&harness);
    harness.set_role(Some(MembershipRole::Host));
    // The defect this state carries: the older daemon would host it.
    assert_eq!(harness.older_daemon_restores(), (1, 1));
    // Startup writes the guard first, even though teardown still fails.
    let (operations, runtime) = harness.restart();
    *runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LeaveCleanupPending, "{error}");
    assert_eq!(harness.role(), None);
    assert!(harness.intent_on_disk().is_some());
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.older_daemon_restores(), (0, 0));
    // A later start finishes it.
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_none());
}

/// If the guard cannot be written, nothing else happens: no teardown, no restore, and the
/// closure is reported pending with the error, never as safe.
#[test]
fn a_legacy_record_whose_guard_cannot_be_written_stays_pending_and_says_why() {
    let harness = Harness::with_client();
    committed_and_pending(&harness);
    harness.set_role(Some(MembershipRole::Host));
    let (operations, runtime) = harness.restart();
    std::fs::set_permissions(&harness.host_dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    harness.repair_membership_save();
    assert_eq!(error.kind(), ErrorKind::LeaveCleanupPending, "{error}");
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(harness.role(), Some(MembershipRole::Host));
    let closing = operations.closing_status().unwrap();
    assert!(closing.last_error.is_some(), "{closing:?}");
    // One failed attempt from the leave that left it, one for the guard.
    assert!(
        harness
            .intent_on_disk()
            .is_some_and(|intent| intent.attempts == 2)
    );
    futures_lite::future::block_on(operations.leave_network()).unwrap();
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
}

/// A commit record naming a network this node joined as a client: no host teardown, nothing
/// rewritten, every path refuses, and status says why.
#[test]
fn a_closing_record_for_a_client_network_is_kept_and_nothing_is_torn_down() {
    let harness = Harness::host_only();
    committed_and_pending(&harness);
    harness.set_role(Some(MembershipRole::Client));
    let before = std::fs::read(closing_record_path(&harness)).unwrap();
    let (operations, runtime) = harness.restart();
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidState, "{error}");
    assert!(futures_lite::future::block_on(operations.reconcile_running()).is_err());
    assert!(futures_lite::future::block_on(operations.leave_network()).is_err());
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.role(), Some(MembershipRole::Client));
    assert_eq!(harness.membership_state(), Some(MembershipState::Member));
    assert_eq!(
        std::fs::read(closing_record_path(&harness)).unwrap(),
        before
    );
    let closing = operations.closing_status().unwrap();
    assert!(
        closing
            .last_error
            .as_deref()
            .is_some_and(|text| text.contains("joined as a client")),
        "{closing:?}"
    );
}

/// A commit record naming a network with no membership row: kept, and the current network is
/// not restored while the record is unexplained.
#[test]
fn a_closing_record_for_an_unknown_network_is_kept_and_nothing_is_restored() {
    let harness = Harness::host_only();
    harness
        .closing_store()
        .save(Some(&crate::closing::ClosingIntent::new(
            NetworkId::from_bytes([5; 16]),
        )))
        .unwrap();
    let before = std::fs::read(closing_record_path(&harness)).unwrap();
    let (operations, runtime) = harness.restart();
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    assert!(error.message().contains("no membership"), "{error}");
    assert!(futures_lite::future::block_on(operations.reconcile_running()).is_err());
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(
        std::fs::read(closing_record_path(&harness)).unwrap(),
        before
    );
    assert_eq!(harness.role(), Some(MembershipRole::Host));
}

/// A commit record for a network already left, while a later network is current: the record is
/// all that remains of a finished leave, so it is cleared and the current network restored.
#[test]
fn a_closing_record_for_a_completed_leave_is_cleared_and_the_current_network_restored() {
    let harness = Harness::host_only();
    harness.leave().unwrap();
    let later = futures_lite::future::block_on(
        harness
            .operations
            .create_network(DisplayName::new("Next").unwrap()),
    )
    .unwrap();
    assert_eq!(later, NetworkId::from_bytes(LATER));
    harness
        .closing_store()
        .save(Some(&crate::closing::ClosingIntent::new(network())))
        .unwrap();
    let (operations, runtime) = harness.restart();
    futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap();
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0);
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
}

/// Malformed, truncated, oversized, future-version and zero-network commit records: every path
/// refuses, nothing is started or torn down, the file is kept byte for byte, and diagnostics say
/// it cannot be read.
#[test]
fn unreadable_closing_records_fail_closed_and_are_kept() {
    let harness = Harness::host_only();
    let path = closing_record_path(&harness);
    let id = network();
    for body in [
        b"BLUEROUTE_CLOS".to_vec(),
        format!("BLUEROUTE_CLOSING_HOST_V1\n{id}\t1").into_bytes(),
        format!("BLUEROUTE_CLOSING_HOST_V2\n{id}\t1\t0\t\n").into_bytes(),
        format!(
            "BLUEROUTE_CLOSING_HOST_V1\n{}\t1\t0\t\n",
            NetworkId::from_bytes([0; 16])
        )
        .into_bytes(),
        format!(
            "BLUEROUTE_CLOSING_HOST_V1\n{id}\t1\t0\t{}\n",
            "x".repeat(2000)
        )
        .into_bytes(),
        b"\xff\xfe".to_vec(),
    ] {
        std::fs::write(&path, &body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let (operations, runtime) = harness.restart();
        assert!(futures_lite::future::block_on(operations.reconcile_on_startup()).is_err());
        assert!(futures_lite::future::block_on(operations.reconcile_running()).is_err());
        assert!(futures_lite::future::block_on(operations.leave_network()).is_err());
        assert_eq!(runtime.0.starts.load(Ordering::SeqCst), 0, "{body:?}");
        assert_eq!(runtime.0.reasserts.load(Ordering::SeqCst), 0, "{body:?}");
        assert_eq!(runtime.0.stops.load(Ordering::SeqCst), 0, "{body:?}");
        assert_eq!(std::fs::read(&path).unwrap(), body);
        let unresolved = operations.unresolved_leave().unwrap();
        assert!(unresolved.reason.contains("closing record cannot be read"));
        assert_eq!(harness.role(), Some(MembershipRole::Host));
    }
}

// CCR-R1-07: the regression matrix over the production stores. A crash is simulated by copying
// the state directory after every durable write of a leave (the test observer in the closing
// store) and starting both daemons from each copy: whatever the boundary, a network whose
// clients may have been told is never hosted again, and one that was not committed is hosted
// again with nothing left over. Faults that land before their error are covered after it.

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o700)).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The durable state after one write, and whether clients may have been told by then.
struct Snapshot {
    after: &'static str,
    dir: PathBuf,
    told: bool,
}

fn record_snapshots(harness: &Harness, root: PathBuf) -> Arc<Mutex<Vec<Snapshot>>> {
    let snapshots = Arc::new(Mutex::new(Vec::<Snapshot>::new()));
    let told = Arc::new(AtomicBool::new(false));
    let (list, host_dir) = (snapshots.clone(), harness.host_dir.clone());
    *harness
        .operations
        .closing_store_for_tests()
        .observer
        .lock()
        .unwrap() = Some(Box::new(move |what| {
        if what == "announcing" {
            told.store(true, Ordering::SeqCst);
            return;
        }
        let mut list = list.lock().unwrap();
        let dir = root.join(list.len().to_string());
        copy_dir(&host_dir, &dir);
        list.push(Snapshot {
            after: what,
            dir,
            told: told.load(Ordering::SeqCst),
        });
    }));
    snapshots
}

/// Start the older daemon and the current daemon from a snapshot and check the invariant.
fn check_snapshot(harness: &Harness, snapshot: &Snapshot) {
    let context = format!("after {:?} (told: {})", snapshot.after, snapshot.told);
    let older = snapshot.dir.with_extension("older");
    copy_dir(&snapshot.dir, &older);
    let (older_starts, older_reasserts) = harness.older_daemon_restores_in(&older);
    let records =
        crate::closing::ClosingStore::new(snapshot.dir.join(crate::closing::CLOSING_DIRECTORY));
    let committed = records.load().unwrap().is_some();
    let (operations, runtime) = harness.restart_in(&snapshot.dir);
    futures_lite::future::block_on(operations.reconcile_on_startup())
        .unwrap_or_else(|error| panic!("{context}: startup failed: {error}"));
    let registry = NetworkMembershipStore::new(snapshot.dir.join("memberships-v1"))
        .load()
        .unwrap();
    let membership = registry.network(&network()).unwrap();
    let starts = runtime.0.starts.load(Ordering::SeqCst);
    if snapshot.told || committed {
        assert_eq!(
            starts, 0,
            "{context}: the current daemon hosted a closed network"
        );
        assert_eq!(
            (older_starts, older_reasserts),
            (0, 0),
            "{context}: the older daemon hosted a closed network"
        );
        assert_eq!(membership.state, MembershipState::NotMember, "{context}");
    } else {
        assert_eq!(
            starts, 1,
            "{context}: an uncommitted leave was not rolled back"
        );
        assert_eq!(membership.role, Some(MembershipRole::Host), "{context}");
        assert_eq!(membership.state, MembershipState::Member, "{context}");
    }
    assert!(records.load().unwrap().is_none(), "{context}");
    assert_eq!(records.load_prepared().unwrap(), None, "{context}");
    assert_eq!(operations.closing_status(), None, "{context}");
    assert_eq!(operations.unresolved_leave(), None, "{context}");
}

/// Run one leave scenario, snapshotting every write; return the writes in order.
fn crash_matrix(arrange: impl FnOnce(&Harness), expect_told: bool) -> Vec<&'static str> {
    let harness = Harness::with_client();
    let root = tempfile::Builder::new()
        .prefix("blueroute-ccr-r1-07-")
        .tempdir()
        .unwrap();
    let snapshots = record_snapshots(&harness, root.path().to_owned());
    arrange(&harness);
    let _ = harness.leave();
    *harness
        .operations
        .closing_store_for_tests()
        .observer
        .lock()
        .unwrap() = None;
    assert_eq!(harness.wait_client_terminal(5), expect_told);
    let snapshots = snapshots.lock().unwrap();
    for snapshot in snapshots.iter() {
        check_snapshot(&harness, snapshot);
    }
    snapshots.iter().map(|snapshot| snapshot.after).collect()
}

#[test]
fn a_crash_after_any_write_of_a_completed_leave_never_hosts_it_again() {
    let writes = crash_matrix(|_| {}, true);
    assert_eq!(
        writes,
        [
            "preparation",
            "guard",
            "closing record",
            "preparation retired",
            "left",
            "closing record cleared"
        ]
    );
}

#[test]
fn a_crash_after_any_write_of_a_leave_with_failed_teardown_never_hosts_it_again() {
    let writes = crash_matrix(
        |harness| *harness.runtime.0.fail_stop.lock().unwrap() = Some(stuck()),
        true,
    );
    assert_eq!(
        writes,
        [
            "preparation",
            "guard",
            "closing record",
            "preparation retired",
            "closing record"
        ]
    );
}

#[test]
fn a_crash_after_any_write_of_a_leave_with_a_failed_final_save_never_hosts_it_again() {
    let writes = crash_matrix(|harness| set(&harness.faults().final_lands), true);
    assert_eq!(
        writes,
        [
            "preparation",
            "guard",
            "closing record",
            "preparation retired",
            "left",
            "closing record"
        ]
    );
}

#[test]
fn a_crash_after_any_write_of_a_refused_commit_hosts_again_and_tells_nobody() {
    let writes = crash_matrix(|harness| set(&harness.faults().commit), false);
    assert_eq!(
        writes,
        [
            "preparation",
            "guard",
            "closing record cleared",
            "host role restored",
            "preparation retired"
        ]
    );
}

#[test]
fn a_crash_after_any_write_of_a_refused_guard_hosts_again_and_tells_nobody() {
    let writes = crash_matrix(|harness| set(&harness.faults().guard_lands), false);
    assert_eq!(
        writes,
        [
            "preparation",
            "guard",
            "host role restored",
            "preparation retired"
        ]
    );
}

/// The final `NotMember` save landed and then reported an error: the leave is pending, the
/// record stays, and the tick clears it; status follows and the host is never started.
#[test]
fn a_final_save_that_landed_before_its_error_is_finished_by_the_tick() {
    let harness = Harness::with_client();
    set(&harness.faults().final_lands);
    assert!(is_pending(&harness.leave().unwrap_err()));
    assert!(harness.wait_client_terminal(5));
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.intent_on_disk().is_some());
    harness.service.sync_closure();
    assert_eq!(
        harness.service.status_snapshot().unwrap().health,
        HealthLevel::Degraded
    );
    heal(harness.faults());
    harness.operations.expire_closing_backoff_for_tests();
    futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap();
    harness.service.sync_closure();
    let status = harness.service.status_snapshot().unwrap();
    assert_eq!(status.health, HealthLevel::Healthy);
    assert_eq!(status.current_network, None);
    assert!(harness.intent_on_disk().is_none());
    assert_eq!(harness.runtime.0.starts.load(Ordering::SeqCst), 1);
    assert_eq!(harness.runtime.0.reasserts.load(Ordering::SeqCst), 0);
}

/// Clearing the closing record landed and then reported an error. The leave reports pending,
/// and recording that attempt writes the record again, so the disk agrees with the report
/// (`NotMember` beside a closing record, which nothing hosts). The next check clears it, and
/// status stops showing the closure.
#[test]
fn a_record_clear_that_landed_before_its_error_is_rewritten_and_finished_by_the_tick() {
    let harness = Harness::with_client();
    set(&harness.faults().clear_commit_lands);
    assert!(is_pending(&harness.leave().unwrap_err()));
    assert!(harness.wait_client_terminal(5));
    assert!(
        harness
            .intent_on_disk()
            .is_some_and(|intent| intent.attempts == 1)
    );
    assert_eq!(harness.membership_state(), Some(MembershipState::NotMember));
    assert!(harness.operations.closing_status().is_some());
    heal(harness.faults());
    harness.operations.expire_closing_backoff_for_tests();
    futures_lite::future::block_on(harness.operations.reconcile_running()).unwrap();
    assert_eq!(harness.operations.closing_status(), None);
    harness.service.sync_closure();
    let status = harness.service.status_snapshot().unwrap();
    assert_eq!(status.health, HealthLevel::Healthy);
    assert_eq!(status.current_network, None);
    assert_eq!(harness.runtime.0.reasserts.load(Ordering::SeqCst), 0);
    assert_eq!(harness.older_daemon_restores(), (0, 0));
}

// CCR-R1-08: the readers of section 2 of the CCR-R1 design, run against every durable
// combination: the closing record, the preparation and this network's membership row. The older
// readers are the simulated `af56171` (pre-C-02) and `b5d7b41` (C-02) restore logic in
// `single_star/`; neither runs the older binary. Each reader starts and then ticks, as fresh
// daemons in turn, over its own copy of the state.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Record {
    Absent,
    ThisNetwork,
    OtherNetwork,
    Unreadable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Row {
    Host,
    RoleNone,
    Client,
    NotMember,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Reader {
    PreC02,
    C02,
    Current,
}

/// What one reader did over one durable state.
#[derive(Debug)]
struct Outcome {
    starts: usize,
    reasserts: usize,
    stops: usize,
    /// The state after it: (closing record bytes, preparation bytes, membership row).
    closing_after: Option<Vec<u8>>,
    prepared_after: Option<Vec<u8>>,
    row_after: (MembershipState, Option<MembershipRole>),
}

impl Outcome {
    fn hosted(&self) -> bool {
        self.starts + self.reasserts > 0
    }
}

const OTHER: [u8; 16] = [5; 16];

fn seed_state(
    base: &std::path::Path,
    dir: &std::path::Path,
    closing: Record,
    prepared: Record,
    row: Row,
) {
    copy_dir(base, dir);
    let store = NetworkMembershipStore::new(dir.join("memberships-v1"));
    let mut registry = store.load().unwrap();
    let membership = registry.network_mut(&network()).unwrap();
    (membership.state, membership.role) = match row {
        Row::Host => (MembershipState::Member, Some(MembershipRole::Host)),
        Row::RoleNone => (MembershipState::Member, None),
        Row::Client => (MembershipState::Member, Some(MembershipRole::Client)),
        Row::NotMember => (MembershipState::NotMember, None),
    };
    store.save(&registry).unwrap();
    let records_dir = dir.join(crate::closing::CLOSING_DIRECTORY);
    let records = crate::closing::ClosingStore::new(&records_dir);
    let target = |record| match record {
        Record::ThisNetwork => Some(network()),
        Record::OtherNetwork => Some(NetworkId::from_bytes(OTHER)),
        Record::Absent | Record::Unreadable => None,
    };
    let unreadable = |name: &str| {
        let path = records_dir.join(name);
        std::fs::write(&path, b"BLUEROUTE_FUTURE_RECORD_V9\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    };
    records.save(None).unwrap();
    records.save_prepared(None).unwrap();
    match (closing, target(closing)) {
        (Record::Unreadable, _) => unreadable("closing-host-v1"),
        (_, Some(id)) => records
            .save(Some(&crate::closing::ClosingIntent::new(id)))
            .unwrap(),
        _ => {}
    }
    match (prepared, target(prepared)) {
        (Record::Unreadable, _) => unreadable("leave-prepared-v1"),
        (_, Some(id)) => records
            .save_prepared(Some(&crate::closing::PreparedLeave::new(id)))
            .unwrap(),
        _ => {}
    }
}

fn run_reader(harness: &Harness, reader: Reader, dir: &std::path::Path) -> Outcome {
    use crate::single_star::{af56171_restore, b5d7b41_restore};
    let (mut starts, mut reasserts, mut stops) = (0, 0, 0);
    for tick in [false, true] {
        let (operations, runtime) = harness.restart_in(dir);
        let _ = match (reader, tick) {
            (Reader::PreC02, false) => {
                futures_lite::future::block_on(af56171_restore::reconcile_on_startup(&*operations))
            }
            (Reader::PreC02, true) => {
                futures_lite::future::block_on(af56171_restore::reconcile_running(&*operations))
                    .map(drop)
            }
            (Reader::C02, false) => {
                futures_lite::future::block_on(b5d7b41_restore::reconcile_on_startup(&*operations))
            }
            (Reader::C02, true) => {
                futures_lite::future::block_on(b5d7b41_restore::reconcile_running(&*operations))
                    .map(drop)
            }
            (Reader::Current, false) => {
                futures_lite::future::block_on(operations.reconcile_on_startup())
            }
            (Reader::Current, true) => {
                futures_lite::future::block_on(operations.reconcile_running()).map(drop)
            }
        };
        starts += runtime.0.starts.load(Ordering::SeqCst);
        reasserts += runtime.0.reasserts.load(Ordering::SeqCst);
        stops += runtime.0.stops.load(Ordering::SeqCst);
    }
    let records_dir = dir.join(crate::closing::CLOSING_DIRECTORY);
    let registry = NetworkMembershipStore::new(dir.join("memberships-v1"))
        .load()
        .unwrap();
    let membership = registry.network(&network()).unwrap();
    Outcome {
        starts,
        reasserts,
        stops,
        closing_after: std::fs::read(records_dir.join("closing-host-v1")).ok(),
        prepared_after: std::fs::read(records_dir.join("leave-prepared-v1")).ok(),
        row_after: (membership.state, membership.role),
    }
}

/// The record directory of one reader's copy in the matrix.
fn dir_records(root: &std::path::Path, index: usize, reader: Reader) -> PathBuf {
    root.join(format!("{index}-{reader:?}"))
        .join(crate::closing::CLOSING_DIRECTORY)
}

/// Whether a record file holds a record (not just the header that means none).
fn holds_record(bytes: &Option<Vec<u8>>) -> bool {
    bytes
        .as_ref()
        .is_some_and(|bytes| bytes.iter().filter(|byte| **byte == b'\n').count() > 1)
}

#[test]
fn every_durable_combination_is_safe_for_every_reader() {
    use Record::{Absent, OtherNetwork, ThisNetwork, Unreadable};
    use Row::{Client, Host, NotMember, RoleNone};
    let harness = Harness::without_worker();
    let root = tempfile::Builder::new()
        .prefix("blueroute-ccr-r1-08-")
        .tempdir()
        .unwrap();
    let records = [Absent, ThisNetwork, OtherNetwork, Unreadable];
    let mut index = 0;
    let mut rows_checked = 0;
    for closing in records {
        for prepared in records {
            for row in [Host, RoleNone, Client, NotMember] {
                let state = format!("C={closing:?} P={prepared:?} M={row:?}");
                let base = root.path().join(format!("{index}-base"));
                seed_state(&harness.host_dir, &base, closing, prepared, row);
                let outcome = |reader: Reader| {
                    let dir = root.path().join(format!("{index}-{reader:?}"));
                    copy_dir(&base, &dir);
                    run_reader(&harness, reader, &dir)
                };
                let pre = outcome(Reader::PreC02);
                let c02 = outcome(Reader::C02);
                let current = outcome(Reader::Current);
                index += 1;
                let all = [(&pre, "pre-C-02"), (&c02, "C-02"), (&current, "current")];

                // A closure this design calls committed (a closing record for this network,
                // beside the guard or a completed leave) is hosted by no reader.
                if closing == ThisNetwork && matches!(row, RoleNone | NotMember) {
                    for (outcome, name) in all {
                        assert!(!outcome.hosted(), "{state}: {name} hosted: {outcome:?}");
                    }
                }
                // The current daemon never hosts beside a closing record for this network, or
                // beside an unreadable record, and never starts hosting a client network.
                if closing == ThisNetwork
                    || closing == Unreadable
                    || prepared == Unreadable
                    || row == Client
                {
                    assert!(!current.hosted(), "{state}: current hosted: {current:?}");
                }
                // It never runs host teardown on a client row or a network it has no row for.
                if row == Client || closing == OtherNetwork {
                    assert_eq!(current.stops, 0, "{state}: current tore down: {current:?}");
                }
                // An unreadable record, a closing record for another network or a client network
                // is kept byte for byte by the current daemon.
                let base_records = base.join(crate::closing::CLOSING_DIRECTORY);
                let finishable = closing == ThisNetwork && row != Client;
                if (closing == Unreadable || prepared == Unreadable || closing == OtherNetwork)
                    && !finishable
                    || (closing == ThisNetwork && row == Client)
                {
                    assert_eq!(
                        current.closing_after,
                        std::fs::read(base_records.join("closing-host-v1")).ok(),
                        "{state}: current changed the closing record"
                    );
                }
                // Beside an unreadable preparation a committed closure is still finished as far
                // as clearing the records, then stops there: the closing record is kept (with the
                // attempt recorded) and still names this network.
                if finishable && prepared == Unreadable {
                    let kept = crate::closing::ClosingStore::new(dir_records(
                        root.path(),
                        index - 1,
                        Reader::Current,
                    ))
                    .load()
                    .unwrap();
                    assert_eq!(
                        kept.map(|intent| intent.network),
                        Some(network()),
                        "{state}"
                    );
                }
                if prepared == Unreadable {
                    assert_eq!(
                        current.prepared_after,
                        std::fs::read(base_records.join("leave-prepared-v1")).ok(),
                        "{state}: current changed the unreadable preparation"
                    );
                }
                // Uncommitted recovery: a preparation for this network with no closing record is
                // rolled back to hosting, and retired, when the row is host or none.
                if closing == Absent && prepared == ThisNetwork && matches!(row, Host | RoleNone) {
                    assert!(current.hosted(), "{state}: not rolled back: {current:?}");
                    assert_eq!(
                        current.row_after,
                        (MembershipState::Member, Some(MembershipRole::Host)),
                        "{state}"
                    );
                    assert!(!holds_record(&current.prepared_after), "{state}");
                }
                // A preparation never grants host authority by itself: for another network it is
                // retired without hosting anything that the membership does not already say.
                if closing == Absent && prepared == OtherNetwork {
                    assert_eq!(current.hosted(), row == Host, "{state}: {current:?}");
                    assert!(!holds_record(&current.prepared_after), "{state}");
                }

                // The rows of the design's state table (section 7), exactly: whether each reader
                // hosts, in the order pre-C-02, C-02, current.
                let expected = match (closing, prepared, row) {
                    (Absent, Absent, Host) => Some(("B0", [true, true, true])),
                    (Absent, ThisNetwork, Host) => Some(("B1/R", [true, true, true])),
                    (Absent, ThisNetwork, RoleNone) => Some(("B2", [false, false, true])),
                    (ThisNetwork, ThisNetwork, RoleNone) => Some(("B3", [false, false, false])),
                    (ThisNetwork, Absent, RoleNone) => Some(("B3c", [false, false, false])),
                    (ThisNetwork, ThisNetwork, NotMember) => Some(("B5", [false, false, false])),
                    (ThisNetwork, Absent, NotMember) => Some(("B6", [false, false, false])),
                    (Absent, Absent, NotMember) => Some(("B7", [false, false, false])),
                    // The legacy unsafe state: only the pre-C-02 reader hosts it, and the current
                    // daemon repairs it (checked below).
                    (ThisNetwork, Absent, Host) => Some(("L", [true, false, false])),
                    _ => None,
                };
                if let Some((name, hosts)) = expected {
                    let got = [pre.hosted(), c02.hosted(), current.hosted()];
                    assert_eq!(
                        got, hosts,
                        "row {name} ({state}): {pre:?} {c02:?} {current:?}"
                    );
                    rows_checked += 1;
                }
            }
        }
    }
    assert_eq!(index, 64);
    assert_eq!(rows_checked, 9);
}

/// After the current daemon has run over the legacy state L once, even with teardown still
/// failing, no reader hosts the network: the repair makes the downgrade safe.
/// What one reader's package removal would do with this network: its class, or `Err` when an
/// unreadable record fails the whole removal (nothing is touched).
fn removal_class(
    dir: &std::path::Path,
    scope: impl Fn(
        &crate::removal::RemovalPaths,
    ) -> Result<
        std::collections::BTreeMap<NetworkId, crate::removal::ScopeClass>,
        CoreError,
    >,
) -> Result<crate::removal::ScopeClass, ()> {
    let paths = crate::removal::RemovalPaths {
        state_directory: dir.to_owned(),
        memberships: dir.join("memberships-v1"),
        client_record: dir.join("client-record"),
    };
    match scope(&paths) {
        Ok(classes) => Ok(*classes
            .get(&network())
            .expect("the seeded network is known")),
        Err(_) => Err(()),
    }
}

// CCF-INTEGRATION-02: the package removal of both earlier daemons (`older_scope`, lifted from
// `af56171` and `b5d7b41`) and the current one, over the same 64 durable states as the restore
// matrix above, written by the production stores in the formats the golden-byte tests fix.
// Safety: no removal cleans a client network as a host, or cleans a network with no role as a
// host without a record proving it hosted; every unproven state is refused (fails, touches
// nothing). The counts pin where each older removal refuses what the current one cleans.
#[test]
fn ccf_integration_older_removal_against_every_durable_state() {
    use crate::removal::ScopeClass::{
        ClosingHost, CompletedLeave, Host, PreparedHost, UnknownRole,
    };
    use crate::removal::older_scope::{af56171_removal_scope, b5d7b41_removal_scope};
    use crate::removal::{ScopeClass, removal_scope};
    use Record::{Absent, OtherNetwork, ThisNetwork, Unreadable};
    use Row::{Client, NotMember, RoleNone};
    let harness = Harness::without_worker();
    let root = tempfile::Builder::new()
        .prefix("blueroute-ccf-integration-02-")
        .tempdir()
        .unwrap();
    let records = [Absent, ThisNetwork, OtherNetwork, Unreadable];
    let hosts =
        |class: &Result<ScopeClass, ()>| matches!(class, Ok(Host | ClosingHost | PreparedHost));
    let (mut index, mut pre_refuses, mut c02_refuses, mut current_refuses) = (0, 0, 0, 0);
    let mut older_refuse_current_cleans = 0;
    for closing in records {
        for prepared in records {
            for row in [Row::Host, RoleNone, Client, NotMember] {
                let state = format!("C={closing:?} P={prepared:?} M={row:?}");
                let dir = root.path().join(index.to_string());
                index += 1;
                seed_state(&harness.host_dir, &dir, closing, prepared, row);
                let before = std::fs::read(dir.join("memberships-v1")).unwrap();
                let pre = removal_class(&dir, af56171_removal_scope);
                let c02 = removal_class(&dir, b5d7b41_removal_scope);
                let current = removal_class(&dir, |paths| {
                    removal_scope(paths)
                        .map(|scopes| scopes.into_iter().map(|(id, s)| (id, s.class)).collect())
                });
                // Classifying reads only.
                assert_eq!(std::fs::read(dir.join("memberships-v1")).unwrap(), before);
                let refuses =
                    |class: &Result<ScopeClass, ()>| matches!(class, Err(()) | Ok(UnknownRole));
                pre_refuses += usize::from(refuses(&pre));
                c02_refuses += usize::from(refuses(&c02));
                current_refuses += usize::from(refuses(&current));
                if (refuses(&pre) || refuses(&c02)) && !refuses(&current) {
                    older_refuse_current_cleans += 1;
                }
                for (class, reader) in [(&pre, "af56171"), (&c02, "b5d7b41"), (&current, "current")]
                {
                    match row {
                        Client => assert!(
                            matches!(class, Ok(ScopeClass::Client) | Err(())),
                            "{reader} {state}: {class:?}"
                        ),
                        NotMember => assert!(
                            matches!(class, Ok(CompletedLeave) | Err(())),
                            "{reader} {state}: {class:?}"
                        ),
                        Row::Host => assert!(
                            matches!(class, Ok(Host) | Err(())),
                            "{reader} {state}: {class:?}"
                        ),
                        RoleNone => {
                            // Host cleanup of a network with no role needs a record proving
                            // this node hosted it.
                            let proven = match class {
                                Ok(ClosingHost) => closing == ThisNetwork,
                                Ok(PreparedHost) => prepared == ThisNetwork,
                                _ => true,
                            };
                            assert!(proven, "{reader} {state}: {class:?}");
                        }
                    }
                }
                // What each earlier program cannot know.
                assert!(
                    !matches!(pre, Ok(ClosingHost | PreparedHost)),
                    "{state}: {pre:?}"
                );
                assert!(!matches!(c02, Ok(PreparedHost)), "{state}: {c02:?}");
                // A committed closure (this design's commit, beside the guard): the pre-C-02
                // removal refuses it; C-02 and current clean it as the host it was.
                if closing == ThisNetwork && row == RoleNone {
                    assert_eq!(pre, Ok(UnknownRole), "{state}");
                    assert_eq!(c02, Ok(ClosingHost), "{state}");
                    if prepared != Unreadable {
                        assert_eq!(current, Ok(ClosingHost), "{state}");
                    }
                }
                // An interrupted leave before its commit: both earlier removals refuse it,
                // the current one cleans it as the host the preparation proves.
                if closing == Absent && prepared == ThisNetwork && row == RoleNone {
                    assert_eq!((pre, c02), (Ok(UnknownRole), Ok(UnknownRole)), "{state}");
                    assert_eq!(current, Ok(PreparedHost), "{state}");
                }
                // An unreadable record fails a removal that reads it, and only such a one.
                if closing == Unreadable {
                    assert_eq!((c02, current), (Err(()), Err(())), "{state}");
                }
                if prepared == Unreadable {
                    assert_eq!(current, Err(()), "{state}");
                }
                assert!(
                    pre.is_ok() && (closing == Unreadable || c02.is_ok()),
                    "{state}"
                );
                // Nothing here makes any removal clean a client or unproven network as a host.
                if row == Client || row == NotMember {
                    assert!(!hosts(&pre) && !hosts(&c02) && !hosts(&current), "{state}");
                }
            }
        }
    }
    assert_eq!(index, 64);
    // af56171: every role-none row. b5d7b41: an unreadable closing record (16) and a role-none
    // row without its closing record (8). Current: either record unreadable (28) and a role-none
    // row with neither record for it (C and P each absent or another network: 4).
    assert_eq!((pre_refuses, c02_refuses, current_refuses), (16, 24, 32));
    // Where an older removal refuses what the current one cleans: the three committed states
    // with a readable preparation (pre-C-02 refuses), and the two interrupted preparations
    // without a closing record for this network (both refuse).
    assert_eq!(older_refuse_current_cleans, 5);
}

#[test]
fn after_the_current_daemon_repairs_the_legacy_state_no_reader_hosts_it() {
    let harness = Harness::without_worker();
    let root = tempfile::Builder::new()
        .prefix("blueroute-ccr-r1-08-l-")
        .tempdir()
        .unwrap();
    let base = root.path().join("base");
    seed_state(
        &harness.host_dir,
        &base,
        Record::ThisNetwork,
        Record::Absent,
        Row::Host,
    );
    let (operations, runtime) = harness.restart_in(&base);
    *runtime.0.fail_stop.lock().unwrap() = Some(stuck());
    let error = futures_lite::future::block_on(operations.reconcile_on_startup()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LeaveCleanupPending, "{error}");
    for reader in [Reader::PreC02, Reader::C02, Reader::Current] {
        let dir = root.path().join(format!("{reader:?}"));
        copy_dir(&base, &dir);
        let outcome = run_reader(&harness, reader, &dir);
        assert!(
            !outcome.hosted(),
            "{reader:?} hosted the repaired state: {outcome:?}"
        );
    }
}
