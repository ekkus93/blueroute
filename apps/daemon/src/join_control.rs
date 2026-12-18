//! Production body of the supervised join control session (P6-004, D3 + D4).
//!
//! Runs on the worker thread owned by `ControlSupervisors`: dial the planned NAP endpoint from the
//! owned PANU address with the operator-confirmed host pin, authenticate over mutual TLS 1.3 with
//! the exporter-bound Hello, report establishment, then revalidate ownership and send heartbeats
//! until asked to stop. Every authorization decision goes through the pinned-TLS checks, which
//! for a node in no network accept only the recorded pending host (see `peer_trust`).
//!
//! This talks to real BlueZ, NetworkManager and TCP, so it has no hardware-free test; the
//! lifecycle around it is covered with fakes in `control_supervisor`. It is reachable only
//! through `LinuxJoinRuntime`, which stays closed until hardware acceptance (P6-004).

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use blueroute_core::{CoreError, Ipv4AddressPool, NetworkId, NodeCapabilities};
use blueroute_protocol::control::HelloFacts;
use blueroute_protocol::session::{ConnectionDeadline, ConnectionStage, ControlSessionRegistry};

use crate::{
    ApprovedControlSetup, AuthenticatedControlPeers, DurablePeerTrustOperations, Established,
    JoinIpLease, JoinPanLink, LocalControlTlsIdentity, PanuControlRoute, PinnedControlTlsPeer,
    connect_registered_panu_control_session, run_registered_panu_supervision_until_stopped,
};

/// TLS 1.3 plus the Hello exchange take about three round trips. Over a loaded Bluetooth PAN a
/// round trip can take seconds (deep queues), so 5 s was too tight (RIG-13).
const HANDSHAKE_BUDGET: Duration = Duration::from_secs(15);

/// Everything the worker needs besides the per-join link, lease and host pin.
#[derive(Clone)]
pub struct JoinControlConfig {
    pub local: Arc<LocalControlTlsIdentity>,
    pub trust: Arc<DurablePeerTrustOperations>,
    pub registry: Arc<Mutex<ControlSessionRegistry>>,
    pub capabilities: NodeCapabilities,
    /// Lists the host (with its reported Hello facts) while the session is up.
    pub peers: AuthenticatedControlPeers,
}

fn setup(network: NetworkId, capabilities: NodeCapabilities) -> ApprovedControlSetup {
    let mut active_deadline = ConnectionDeadline::new(0);
    active_deadline
        .advance(ConnectionStage::TlsHandshake, 1)
        .expect("stage");
    active_deadline
        .advance(ConnectionStage::Hello, 2)
        .expect("stage");
    active_deadline
        .advance(ConnectionStage::Active, 3)
        .expect("stage");
    ApprovedControlSetup {
        network,
        facts: HelloFacts {
            software_version: env!("CARGO_PKG_VERSION").to_owned(),
            capabilities,
            segment: None,
            direct_neighbors: Vec::new(),
        },
        handshake_deadline: Instant::now() + HANDSHAKE_BUDGET,
        active_deadline,
    }
}

/// Worker-thread body. Returns when stopped (`Ok`) or when authentication or an ownership check
/// fails (`Err`); the session is always closed on the way out by dropping its owner.
#[allow(clippy::too_many_arguments)]
pub fn run_join_control(
    config: &JoinControlConfig,
    expected: PinnedControlTlsPeer,
    link: &JoinPanLink,
    lease: &JoinIpLease,
    pool: Ipv4AddressPool,
    segment: Option<blueroute_core::IpPrefix>,
    transport: &dyn crate::ControlTransport,
    stop: &AtomicBool,
    established: &Established,
) -> Result<(), CoreError> {
    let node = config.local.node();
    let route = || PanuControlRoute {
        link,
        lease,
        pool,
        node,
        segment,
        transport,
    };
    let mut session = match connect_registered_panu_control_session(
        route(),
        &config.local,
        expected,
        &config.trust,
        setup(expected.network(), config.capabilities.clone()),
        config.registry.clone(),
    ) {
        Ok(session) => session,
        Err(error) => {
            established.report(Err(error.clone()));
            return Err(error);
        }
    };
    established.report(Ok(()));
    let _listed = config
        .peers
        .publish_joined_host(session.peer(), session.facts().into());
    run_registered_panu_supervision_until_stopped(
        &mut session,
        route(),
        &config.trust,
        &expected,
        stop,
        crate::JoinerTopology {
            exchange: config.peers.topology(),
            identity: &config.local,
            capabilities: &config.capabilities,
            radio: crate::acting_requested()
                .then(|| link_radio(link))
                .flatten(),
        },
    )
}

/// The address of the adapter `link` uses, read from BlueZ. A failure signs no hint: the hub
/// then cannot name this client's link, and its plan admits it only while unrestricted.
fn link_radio(link: &JoinPanLink) -> Option<[u8; 6]> {
    let read = futures_lite::future::block_on(async {
        blueroute_linux::BluezBackend::connect_system()
            .await?
            .local_address_for_peer(link.peer())
            .await
    });
    match read {
        Ok(radio) => Some(radio),
        Err(error) => {
            eprintln!(
                "{}",
                serde_json::json!({
                    "component": "join_control",
                    "event": "radio_hint",
                    "outcome": "failed",
                    "failure_class": format!("{:?}", error.kind()),
                })
            );
            None
        }
    }
}
