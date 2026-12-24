//! P9-004 T5b: exchanging origin-signed topology records over control sessions.
//!
//! Each node signs a `LinkState` record about itself every [`RECORD_REFRESH`]. A host also signs
//! a `MemberVouch` for every client it serves (D6). Every session offers the peer this node's
//! records and every record it has verified from others, unchanged (P8-005 D2, D3). Received
//! records count only after their signature verifies against the key pinned for their signer (a
//! session peer) or vouched for it through a bounded chain; then they go into forward-only stores.
//!
//! Read-only: nothing here changes a link, route or membership. What the stores hold is shown
//! in diagnostics (T5c) and planned from later (T6). Sending is off unless the daemon enables it
//! ([`TopologyExchange::enable_sending`]), which only an `experimental-join` build with
//! `BLUEROUTE_TOPOLOGY_RECORDS=1` does: a peer from before T5a ends the session on a record.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use blueroute_core::{
    IpPrefix, LinkHealth, LocalApproval, MemberReport, NetworkId, NodeCapabilities, NodeId,
    ReportOutcome, ReportStore, SegmentId, VouchStore, build_policy_inputs, connect_nap_stars,
};
use blueroute_protocol::control::ControlMessage;
use blueroute_protocol::peer_pin::SpkiSha256;
use blueroute_protocol::topology_record::{
    LinkStateBody, MAX_RECORD_ENTRIES, MemberVouchBody, RecordCandidate, RecordCapabilities,
    RecordError, RecordLink, RecordSigner, SignedLinkState, SignedMemberVouch, sign_record,
    verify_record,
};
use blueroute_protocol::{DiagnosticPlannedLink, DiagnosticProposedTopology};
use sha2::{Digest, Sha256};

use crate::control_tls::ControlRecordVerifier;

/// How often a node re-signs its records and offers them to each peer.
pub const RECORD_REFRESH: Duration = Duration::from_secs(20);
/// The lifetime each record claims: three refreshes, so one lost refresh does not drop it.
pub const RECORD_LIFETIME_SECONDS: u16 = 60;
/// Record frames accepted from one session per refresh interval; the rest are ignored.
pub const MAX_RECORDS_PER_SENDER: u32 = 128;
/// Path cost reported for a peer with a live session, until radio metrics exist.
pub const SESSION_PATH_COST: u32 = 100;
/// The switch an `experimental-join` build reads to enable sending.
pub const TOPOLOGY_RECORDS_ENV: &str = "BLUEROUTE_TOPOLOGY_RECORDS";

/// The segment a hub hosts in a network: the same on every node, so a client names its hub's
/// segment without being told.
pub fn segment_id(network: NetworkId, hub: NodeId) -> SegmentId {
    let mut digest = Sha256::new();
    digest.update(b"blueroute/segment/v1\0");
    digest.update(network.as_bytes());
    digest.update(hub.as_bytes());
    let digest = digest.finalize();
    let mut id = [0_u8; 16];
    id.copy_from_slice(&digest[..16]);
    SegmentId::from_bytes(id)
}

/// What this node knows about itself, from local state and its live authenticated sessions.
#[derive(Clone, Debug)]
pub struct LocalTopology {
    pub network: NetworkId,
    pub node: NodeId,
    pub capabilities: NodeCapabilities,
    /// The prefix of the segment this node hosts, if it is a host.
    pub hosted: Option<IpPrefix>,
    /// The hub this node is attached to as a client.
    pub uplink: Option<NodeId>,
    /// Peers with a live mutually authenticated session, and the key TLS verified for each.
    pub peers: BTreeMap<NodeId, SpkiSha256>,
    /// The members this node approved itself, with their pinned keys (P9-004 T4b): the only
    /// roots of vouch chains, and the only members a host vouches for. A member admitted by a
    /// vouch is a session peer but never one of these.
    pub approved: BTreeMap<NodeId, SpkiSha256>,
    /// Of `approved`, the members this node approved as routers (P9-004 T6a). Carried as the
    /// router flag of this host's vouch for each.
    pub routers: BTreeSet<NodeId>,
    /// The members this node revoked: never admitted or counted as routers through any vouch.
    pub revoked: BTreeSet<NodeId>,
    /// This node's adapter address, signed into its record as a locator hint (T6d2).
    pub radio: Option<[u8; 6]>,
}

#[derive(Debug, Default)]
struct State {
    network: Option<NetworkId>,
    node: Option<NodeId>,
    reports: ReportStore,
    vouches: VouchStore,
    signed_reports: BTreeMap<NodeId, HeldLinkState>,
    signed_vouches: BTreeMap<(NodeId, NodeId), (SignedMemberVouch, u64)>,
    /// This node's own approvals, with their pinned keys and router flags: the vouch-chain roots.
    approvals: BTreeMap<NodeId, LocalApproval>,
    /// This node's revocations, as of its last refresh.
    revoked: BTreeSet<NodeId>,
    last_sequence: u64,
    refreshed_at_ms: Option<u64>,
    /// Per sending peer: the start of its current window and the frames counted in it.
    windows: BTreeMap<NodeId, (u64, u32)>,
}

#[derive(Debug)]
struct HeldLinkState {
    record: SignedLinkState,
    key: SpkiSha256,
    expires_at_ms: u64,
}

/// What the topology actuator acts on, from the verified records (T6d3b).
#[derive(Clone, Debug)]
pub struct PlanningView {
    pub inputs: blueroute_core::TopologyPolicyInputs,
    pub proposed: blueroute_core::NapSelection,
    /// The stars the records show now: each hosting member with the members reporting it as
    /// their uplink.
    pub active: blueroute_core::NapSelection,
    /// Each member's reported uplink.
    pub uplinks: BTreeMap<NodeId, NodeId>,
}

/// One network's record exchange, shared by the host worker, the joiner and diagnostics.
#[derive(Debug, Default)]
pub struct TopologyExchange {
    sending: AtomicBool,
    state: Mutex<State>,
    /// What each path of this node notes about its own role (T6e2c3a), for the one that signs.
    roles: Mutex<LocalRoles>,
}

/// How long a role note lasts unless renewed: both paths renew theirs on every pass, so a path
/// that stops lets its note lapse without a teardown hook.
pub const ROLE_NOTE_LIFETIME: Duration = Duration::from_secs(15);

/// A node's role notes (T6e2c3a). A node that hosts and also has an uplink (a member hub) has
/// one record, signed by its control worker: the outbound session notes its uplink there and
/// signs nothing while hosting is noted.
#[derive(Debug, Default)]
struct LocalRoles {
    /// Until when the control worker last noted that it holds a listener.
    hosting_until_ms: Option<u64>,
    /// The uplink hub and the key this node pinned for it, and until when.
    uplink: Option<(NodeId, SpkiSha256, u64)>,
}

fn claims(capabilities: &NodeCapabilities) -> RecordCapabilities {
    let value = |claim: &Option<blueroute_core::Sourced<bool>>| claim.as_ref().map(|c| c.value);
    RecordCapabilities {
        adapter_usable: value(&capabilities.adapter_usable),
        nap: value(&capabilities.nap),
        panu: value(&capabilities.panu),
        routing: value(&capabilities.routing),
        ceiling: capabilities
            .connection_policy_ceiling
            .as_ref()
            .map(|ceiling| ceiling.value)
            .filter(|ceiling| *ceiling != 0),
        power: capabilities.power_state.as_ref().map(|power| power.value),
    }
}

impl TopologyExchange {
    /// Turn sending on (daemon start-up, `experimental-join` builds with the switch set).
    pub fn enable_sending(&self) {
        self.sending.store(true, Ordering::Release);
    }

    pub fn sending(&self) -> bool {
        self.sending.load(Ordering::Acquire)
    }

    fn lock(&self) -> Option<std::sync::MutexGuard<'_, State>> {
        self.state.lock().ok()
    }

    /// The control worker holds a listener now (T6e2c3a); renewed on every pass.
    pub fn note_hosting(&self, now_ms: u64) {
        if let Ok(mut roles) = self.roles.lock() {
            roles.hosting_until_ms = Some(now_ms + ROLE_NOTE_LIFETIME.as_millis() as u64);
        }
    }

    /// The control worker's listener is gone.
    pub fn clear_hosting(&self) {
        if let Ok(mut roles) = self.roles.lock() {
            roles.hosting_until_ms = None;
        }
    }

    /// Whether hosting is noted and current: the outbound session then signs nothing.
    pub fn hosting_noted(&self, now_ms: u64) -> bool {
        self.roles
            .lock()
            .ok()
            .and_then(|roles| roles.hosting_until_ms)
            .is_some_and(|until| now_ms < until)
    }

    /// The outbound session's live uplink and its pinned key; renewed on every pass.
    pub fn note_uplink(&self, hub: NodeId, key: SpkiSha256, now_ms: u64) {
        if let Ok(mut roles) = self.roles.lock() {
            roles.uplink = Some((hub, key, now_ms + ROLE_NOTE_LIFETIME.as_millis() as u64));
        }
    }

    /// The noted uplink, if current: what the control worker signs into a member hub's record.
    pub fn noted_uplink(&self, now_ms: u64) -> Option<(NodeId, SpkiSha256)> {
        let roles = self.roles.lock().ok()?;
        let (hub, key, until) = roles.uplink?;
        (now_ms < until).then_some((hub, key))
    }

    /// Bind the exchange to `network` and `node`, clearing everything held for another.
    fn bind(state: &mut State, network: NetworkId, node: NodeId) -> &mut State {
        if state.network != Some(network) || state.node != Some(node) {
            *state = State {
                network: Some(network),
                node: Some(node),
                ..State::default()
            };
        }
        state
    }

    /// Re-sign this node's record, and a vouch for each peer it hosts, when a refresh is due, and
    /// store them like any verified record. Returns whether anything was signed.
    pub fn refresh(
        &self,
        local: &LocalTopology,
        signer: &impl RecordSigner,
        now_ms: u64,
    ) -> Result<bool, RecordError> {
        let mut guard = self.lock().ok_or(RecordError::Signing)?;
        let state = Self::bind(&mut guard, local.network, local.node);
        state.approvals = local
            .approved
            .iter()
            .map(|(peer, key)| {
                (
                    *peer,
                    LocalApproval {
                        key: *key.as_bytes(),
                        router: local.routers.contains(peer),
                    },
                )
            })
            .collect();
        state.revoked = local.revoked.clone();
        let refresh_ms = RECORD_REFRESH.as_millis() as u64;
        if state
            .refreshed_at_ms
            .is_some_and(|at| now_ms >= at && now_ms - at < refresh_ms)
        {
            return Ok(false);
        }
        // Sequences only move forward, across restarts too while the clock does; a clock that
        // went back makes peers refuse records until it catches up (fail closed).
        let sequence = state.last_sequence.saturating_add(1).max(now_ms);
        state.last_sequence = sequence;
        let own_segment = local.hosted.map(|_| segment_id(local.network, local.node));
        let uplink_segment = local.uplink.map(|hub| segment_id(local.network, hub));
        let peers: Vec<NodeId> = local
            .peers
            .keys()
            .copied()
            .filter(|peer| *peer != local.node)
            .take(MAX_RECORD_ENTRIES)
            .collect();
        let body = LinkStateBody {
            network: local.network,
            origin: local.node,
            sequence,
            expires_in_seconds: RECORD_LIFETIME_SECONDS,
            capabilities: claims(&local.capabilities),
            hosted_segment: own_segment.zip(local.hosted).map(|(segment, prefix)| {
                blueroute_protocol::topology_record::HostedSegment { segment, prefix }
            }),
            uplink: local.uplink,
            links: peers
                .iter()
                .filter_map(|peer| {
                    let segment = if Some(*peer) == local.uplink {
                        uplink_segment
                    } else {
                        own_segment
                    }?;
                    Some(RecordLink {
                        peer: *peer,
                        segment,
                        health: LinkHealth::Healthy,
                    })
                })
                .collect(),
            radio_address: local
                .radio
                .map(blueroute_protocol::topology_record::encode_radio_address),
            candidates: peers
                .iter()
                .map(|peer| RecordCandidate {
                    peer: *peer,
                    path_cost: SESSION_PATH_COST,
                    quality: None,
                    stable: true,
                })
                .collect(),
        };
        let expires_at = now_ms + u64::from(RECORD_LIFETIME_SECONDS) * 1_000;
        let record = sign_record(body, signer)?;
        let verified = verify_own(&record, signer)?;
        let key = verified.signer_key();
        let report = verified.into_member_report(now_ms);
        if state.reports.accept(report, now_ms).is_ok() {
            state.signed_reports.insert(
                local.node,
                HeldLinkState {
                    record,
                    key,
                    expires_at_ms: expires_at,
                },
            );
        }
        if local.hosted.is_some() {
            // D6: a host vouches only for members it approved itself, with the key it pinned
            // and the live session proved; never for one admitted through someone else's vouch.
            let approved_peers = local
                .peers
                .iter()
                .filter(|(member, key)| local.approved.get(member) == Some(key));
            for (member, key) in approved_peers {
                let body = MemberVouchBody {
                    network: local.network,
                    voucher: local.node,
                    member: *member,
                    member_key: key.to_canonical_hex(),
                    sequence,
                    expires_in_seconds: RECORD_LIFETIME_SECONDS,
                    router: local.routers.contains(member),
                    withdrawn: false,
                };
                let record = sign_record(body, signer)?;
                let vouch = verify_own(&record, signer)?.into_member_vouch(now_ms)?;
                if state.vouches.accept(vouch, now_ms).is_ok() {
                    state
                        .signed_vouches
                        .insert((local.node, *member), (record, expires_at));
                }
            }
        }
        state.refreshed_at_ms = Some(now_ms);
        Ok(true)
    }

    /// The frames to offer `peer`: every unexpired vouch and report this node holds, except those
    /// the peer signed itself. Vouches come first, so the peer can admit the origins of the
    /// reports that follow.
    pub fn outgoing_for(&self, peer: NodeId, now_ms: u64) -> Vec<ControlMessage> {
        let Some(mut state) = self.lock() else {
            return Vec::new();
        };
        Self::expire(&mut state, now_ms);
        let vouches = state
            .signed_vouches
            .iter()
            .filter(|((voucher, _), _)| *voucher != peer)
            .map(|(_, (record, _))| ControlMessage::MemberVouch {
                record: record.clone(),
            });
        let reports = state
            .signed_reports
            .iter()
            .filter(|(origin, _)| **origin != peer)
            .map(|(_, held)| ControlMessage::LinkState {
                record: held.record.clone(),
            });
        vouches
            .chain(reports)
            .take(MAX_RECORDS_PER_SENDER as usize)
            .collect()
    }

    fn expire(state: &mut State, now_ms: u64) {
        state.reports.expire(now_ms);
        state.vouches.expire(now_ms);
        state
            .signed_reports
            .retain(|_, held| held.expires_at_ms > now_ms);
        state
            .signed_vouches
            .retain(|_, (_, expires_at)| *expires_at > now_ms);
    }

    /// Handle one frame from the authenticated session with `from`, whose key TLS verified as
    /// `from_key`. Records this node cannot verify yet (no pin or vouch for their signer), its
    /// own records echoed back, and frames over the sender's budget are ignored, not fatal: an
    /// honest relay may forward a record before the vouch that admits its origin.
    pub fn receive(
        &self,
        message: &ControlMessage,
        from: NodeId,
        from_key: SpkiSha256,
        now_ms: u64,
    ) -> Option<ReportOutcome> {
        let mut state = self.lock()?;
        let network = state.network?;
        let own = state.node?;
        let window_ms = RECORD_REFRESH.as_millis() as u64;
        let window = state.windows.entry(from).or_insert((now_ms, 0));
        if now_ms < window.0 || now_ms - window.0 >= window_ms {
            *window = (now_ms, 0);
        }
        if window.1 >= MAX_RECORDS_PER_SENDER {
            return None;
        }
        window.1 += 1;
        let signer_key = |state: &State, signer: NodeId| -> Option<SpkiSha256> {
            if signer == from {
                return Some(from_key);
            }
            let admission =
                state
                    .vouches
                    .admission(signer, &state.approvals, &state.revoked, now_ms)?;
            SpkiSha256::from_verified_certificate_digest(admission.key).ok()
        };
        let expires_at = now_ms + u64::from(RECORD_LIFETIME_SECONDS) * 1_000;
        match message {
            ControlMessage::LinkState { record } => {
                let origin = record.body.origin;
                if origin == own {
                    return None;
                }
                let key = signer_key(&state, origin)?;
                let verified = verify_record(record, network, key, &ControlRecordVerifier).ok()?;
                let outcome = state
                    .reports
                    .accept(verified.into_member_report(now_ms), now_ms)
                    .ok()?;
                if outcome == ReportOutcome::Stored {
                    state.signed_reports.insert(
                        origin,
                        HeldLinkState {
                            record: record.clone(),
                            key,
                            expires_at_ms: expires_at,
                        },
                    );
                }
                Some(outcome)
            }
            ControlMessage::MemberVouch { record } => {
                let voucher = record.body.voucher;
                if voucher == own {
                    return None;
                }
                let key = signer_key(&state, voucher)?;
                let verified = verify_record(record, network, key, &ControlRecordVerifier).ok()?;
                let vouch = verified.into_member_vouch(now_ms).ok()?;
                let pair = (vouch.voucher, vouch.member);
                let outcome = state.vouches.accept(vouch, now_ms).ok()?;
                if outcome == ReportOutcome::Stored {
                    state
                        .signed_vouches
                        .insert(pair, (record.clone(), expires_at));
                }
                Some(outcome)
            }
            _ => None,
        }
    }

    /// Where to find `node` by radio (P9-004 T6d2): the address hint in its current verified
    /// record. A hint only: whoever answers there must still prove `node`'s key over TLS.
    pub fn radio_hint(&self, node: NodeId, now_ms: u64) -> Option<[u8; 6]> {
        let mut state = self.lock()?;
        Self::expire(&mut state, now_ms);
        let held = state.signed_reports.get(&node)?;
        if held.expires_at_ms <= now_ms {
            return None;
        }
        held.record.body.radio_address().ok().flatten()
    }

    /// Every radio address hint in the current verified records, this node's own included.
    pub fn radio_directory(&self, now_ms: u64) -> BTreeMap<NodeId, [u8; 6]> {
        let Some(mut state) = self.lock() else {
            return BTreeMap::new();
        };
        Self::expire(&mut state, now_ms);
        state
            .signed_reports
            .iter()
            .filter(|(_, held)| held.expires_at_ms > now_ms)
            .filter_map(|(node, held)| {
                Some((*node, held.record.body.radio_address().ok().flatten()?))
            })
            .collect()
    }

    /// The segment each hub's current verified record announces (T6e2c2): what a member that
    /// starts hosting must avoid, and what tells it whether it must yield.
    pub fn hub_segments(&self, now_ms: u64) -> BTreeMap<NodeId, IpPrefix> {
        let Some(mut state) = self.lock() else {
            return BTreeMap::new();
        };
        Self::expire(&mut state, now_ms);
        state
            .reports
            .current(now_ms)
            .filter_map(|report| Some((report.origin, report.hosted_segment?.1)))
            .collect()
    }

    /// The reporting members this node holds a router approval for (T6a).
    fn routers(state: &State, reports: &[MemberReport], now_ms: u64) -> BTreeSet<NodeId> {
        reports
            .iter()
            .map(|report| report.origin)
            .filter(|origin| {
                state
                    .vouches
                    .router_approved(*origin, &state.approvals, &state.revoked, now_ms)
            })
            .collect()
    }

    /// What the topology actuator acts on (T6d3b): the planning inputs, the proposed connected
    /// selection, the links the records show as up now, and each member's reported uplink.
    /// `None` without records or when no plan can be made from them.
    pub fn planning_view(&self, now_ms: u64) -> Option<PlanningView> {
        let mut state = self.lock()?;
        Self::expire(&mut state, now_ms);
        let reports: Vec<MemberReport> = state.reports.current(now_ms).cloned().collect();
        if reports.is_empty() {
            return None;
        }
        let routers = Self::routers(&state, &reports, now_ms);
        drop(state);
        let inputs = build_policy_inputs(&reports).ok()?;
        let proposed = connect_nap_stars(&inputs, &routers).ok()?.selection;
        let uplinks: BTreeMap<NodeId, NodeId> = reports
            .iter()
            .filter_map(|report| Some((report.origin, report.uplink?)))
            .collect();
        let hubs: BTreeSet<NodeId> = reports
            .iter()
            .filter(|report| report.hosted_segment.is_some())
            .map(|report| report.origin)
            .collect();
        let active = blueroute_core::NapSelection {
            stars: hubs
                .iter()
                .map(|hub| blueroute_core::NapAssignment {
                    hub: *hub,
                    clients: uplinks
                        .iter()
                        .filter(|(_, uplink)| *uplink == hub)
                        .map(|(client, _)| *client)
                        .collect(),
                })
                .collect(),
            unserved: BTreeSet::new(),
        };
        Some(PlanningView {
            inputs,
            proposed,
            active,
            uplinks,
        })
    }

    /// The current reports, this node's own included, for planning and diagnostics (T5c).
    pub fn current_reports(&self, now_ms: u64) -> Vec<MemberReport> {
        self.lock()
            .map(|state| state.reports.current(now_ms).cloned().collect())
            .unwrap_or_default()
    }

    /// Snapshot reports and router grants together. A still-unexpired report loses its place in
    /// the routing graph as soon as its origin's admission or matching key is no longer current.
    pub(crate) fn routing_inputs(
        &self,
        network: NetworkId,
        now_ms: u64,
    ) -> Option<crate::topology_routes::RoutingInputs> {
        let mut state = self.lock()?;
        if state.network != Some(network) {
            return None;
        }
        let local = state.node?;
        Self::expire(&mut state, now_ms);
        let mut reports = Vec::new();
        let mut routers = BTreeSet::new();
        for report in state.reports.current(now_ms) {
            let Some(held) = state.signed_reports.get(&report.origin) else {
                continue;
            };
            let current_key = state
                .vouches
                .admission(report.origin, &state.approvals, &state.revoked, now_ms)
                .is_some_and(|admission| &admission.key == held.key.as_bytes());
            if report.origin != local && !current_key {
                continue;
            }
            reports.push(report.clone());
            if current_key
                && state.vouches.router_approved(
                    report.origin,
                    &state.approvals,
                    &state.revoked,
                    now_ms,
                )
            {
                routers.insert(report.origin);
            }
        }
        reports
            .iter()
            .any(|report| report.origin == local)
            .then_some(crate::topology_routes::RoutingInputs {
                local,
                reports,
                routers,
            })
    }

    /// The plan this node computes from the verified records it holds (P9-004 T5c), for
    /// diagnostics. `None` when it holds none. Uplinks are planned only through routers: members
    /// whose admission here, by this node's own approval or a vouch chain from it, carries the
    /// router flag (T6a).
    pub fn proposed(&self, now_ms: u64) -> Option<DiagnosticProposedTopology> {
        let mut state = self.lock()?;
        Self::expire(&mut state, now_ms);
        let reports: Vec<MemberReport> = state.reports.current(now_ms).cloned().collect();
        if reports.is_empty() {
            return None;
        }
        let mut digest = Sha256::new();
        digest.update(b"blueroute/topology-inputs/v1\0");
        for report in &reports {
            // Without sequence and lifetime, so the digest is unchanged while the facts are.
            let body = state.signed_reports.get(&report.origin).map(|held| {
                let mut body = held.record.body.clone();
                body.sequence = 0;
                body.expires_in_seconds = 0;
                serde_json::to_vec(&body).unwrap_or_default()
            });
            let body = body.unwrap_or_default();
            digest.update((body.len() as u64).to_be_bytes());
            digest.update(&body);
        }
        // Router approvals are inputs too: the plan depends on them.
        let routers = Self::routers(&state, &reports, now_ms);
        digest.update(b"routers\0");
        for router in &routers {
            digest.update(router.as_bytes());
        }
        let inputs_digest = digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let reporting = reports.iter().map(|report| report.origin).collect();
        let link = |link: &blueroute_core::NapLink| DiagnosticPlannedLink {
            hub: link.hub,
            client: link.client,
        };
        let plan =
            build_policy_inputs(&reports).and_then(|inputs| connect_nap_stars(&inputs, &routers));
        // This node's own hub reports an uplink to another hub but is no router here: the
        // host's approval for it reaches this node only through that hub, which never counts.
        let uncounted_router_hub = self.noted_uplink(now_ms).map(|(hub, _)| hub).filter(|hub| {
            !routers.contains(hub)
                && reports
                    .iter()
                    .any(|report| report.origin == *hub && report.uplink.is_some())
        });
        let routers: Vec<NodeId> = routers.into_iter().collect();
        Some(match plan {
            Ok(plan) => DiagnosticProposedTopology {
                inputs_digest,
                reporting,
                hubs: plan.selection.stars.iter().map(|star| star.hub).collect(),
                links: plan
                    .selection
                    .stars
                    .iter()
                    .flat_map(|star| {
                        star.clients.iter().map(|client| DiagnosticPlannedLink {
                            hub: star.hub,
                            client: *client,
                        })
                    })
                    .collect(),
                uplinks: plan.uplinks.iter().map(link).collect(),
                routers,
                unserved: plan.selection.unserved.into_iter().collect(),
                partitions: plan
                    .partitions
                    .into_iter()
                    .map(|group| group.into_iter().collect())
                    .collect(),
                plan_error: None,
                uncounted_router_hub,
            },
            Err(error) => DiagnosticProposedTopology {
                inputs_digest,
                reporting,
                hubs: Vec::new(),
                links: Vec::new(),
                uplinks: Vec::new(),
                routers,
                unserved: Vec::new(),
                partitions: Vec::new(),
                plan_error: Some(error.message().to_owned()),
                uncounted_router_hub,
            },
        })
    }

    /// Whether [`Self::refresh`] would re-sign now: lets a caller skip loading its approvals.
    pub fn refresh_due(&self, now_ms: u64) -> bool {
        let refresh_ms = RECORD_REFRESH.as_millis() as u64;
        self.lock().is_some_and(|state| {
            !state
                .refreshed_at_ms
                .is_some_and(|at| now_ms >= at && now_ms - at < refresh_ms)
        })
    }

    /// Forget everything (the node left its network).
    pub fn clear(&self) {
        if let Some(mut state) = self.lock() {
            *state = State::default();
        }
    }
}

impl crate::peer_trust::VouchedAdmissions for TopologyExchange {
    fn vouched_members(
        &self,
        network: NetworkId,
        revoked: &BTreeSet<NodeId>,
    ) -> BTreeMap<NodeId, SpkiSha256> {
        self.vouched_members_at(network, revoked, crate::unix_time_ms())
    }
}

impl TopologyExchange {
    /// [`crate::peer_trust::VouchedAdmissions::vouched_members`] at `now_ms`.
    fn vouched_members_at(
        &self,
        network: NetworkId,
        revoked: &BTreeSet<NodeId>,
        now_ms: u64,
    ) -> BTreeMap<NodeId, SpkiSha256> {
        let Some(mut state) = self.lock() else {
            return BTreeMap::new();
        };
        if state.network != Some(network) {
            return BTreeMap::new();
        }
        Self::expire(&mut state, now_ms);
        let revoked: BTreeSet<NodeId> = revoked.union(&state.revoked).copied().collect();
        state
            .vouches
            .members()
            .into_iter()
            .filter(|member| Some(*member) != state.node)
            .filter_map(|member| {
                let admission =
                    state
                        .vouches
                        .admission(member, &state.approvals, &revoked, now_ms)?;
                // Chain zero is this node's own approval, which the direct path handles.
                if admission.chain == 0 {
                    return None;
                }
                let key = SpkiSha256::from_verified_certificate_digest(admission.key).ok()?;
                Some((member, key))
            })
            .collect()
    }
}

/// A record this node just signed, verified with its own key as any receiver would: a signer
/// that produced a bad signature is caught here rather than by every peer.
fn verify_own<B: blueroute_protocol::topology_record::RecordBody>(
    record: &blueroute_protocol::topology_record::SignedRecord<B>,
    signer: &impl RecordSigner,
) -> Result<blueroute_protocol::topology_record::Verified<B>, RecordError> {
    use blueroute_protocol::topology_record::RecordVerifier;
    let key = ControlRecordVerifier
        .key_digest(&signer.signer_key())
        .ok_or(RecordError::Signing)?;
    verify_record(record, record.body.network(), key, &ControlRecordVerifier)
}

/// Feed the records among `frames`, read from the session with `from`, to the exchange.
pub fn receive_frames(
    exchange: &TopologyExchange,
    frames: &[blueroute_protocol::control::ControlEnvelope],
    from: NodeId,
    from_key: SpkiSha256,
) {
    let now_ms = crate::unix_time_ms();
    for frame in frames {
        exchange.receive(&frame.message, from, from_key, now_ms);
    }
}

/// When sending is on and the session's last offer is a refresh old: offer the peer its records,
/// each within `write_budget`. A failed write ends the session, like a failed heartbeat.
pub fn offer_records_if_due(
    exchange: &TopologyExchange,
    session: &mut crate::RegisteredControlSession<'_>,
    offered_at: &mut Option<std::time::Instant>,
    write_budget: Duration,
) -> Result<(), crate::ControlSessionError> {
    if !exchange.sending() {
        return Ok(());
    }
    let now = std::time::Instant::now();
    if offered_at.is_some_and(|at| now.saturating_duration_since(at) < RECORD_REFRESH) {
        return Ok(());
    }
    *offered_at = Some(now);
    for message in exchange.outgoing_for(session.peer(), crate::unix_time_ms()) {
        let deadline = std::time::Instant::now() + write_budget;
        session.send_record_until(message, deadline)?;
    }
    Ok(())
}

/// Re-sign this node's records when due, if sending is on. A signing failure is logged, never
/// fatal to the session: records are advisory.
pub fn refresh_if_sending(
    exchange: &TopologyExchange,
    local: &LocalTopology,
    identity: &crate::LocalControlTlsIdentity,
) {
    if !exchange.sending() {
        return;
    }
    let signed = crate::control_tls::ControlRecordSigner::new(identity)
        .map_err(|_| RecordError::Signing)
        .and_then(|signer| exchange.refresh(local, &signer, crate::unix_time_ms()));
    if let Err(error) = signed {
        eprintln!("BlueRoute topology record not signed: {error}");
    }
}

/// Whether this build and environment turn sending on.
pub fn sending_requested() -> bool {
    cfg!(feature = "experimental-join")
        && std::env::var_os(TOPOLOGY_RECORDS_ENV).is_some_and(|value| value == "1")
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use blueroute_core::{CapabilitySource, Sourced};

    use super::*;
    use crate::LocalControlTlsIdentity;
    use crate::control_tls::ControlRecordSigner;

    fn network() -> NetworkId {
        NetworkId::from_bytes([0x42; 16])
    }

    fn caps(nap: bool) -> NodeCapabilities {
        NodeCapabilities {
            adapter_usable: Some(Sourced::new(true, CapabilitySource::Measured)),
            nap: Some(Sourced::new(nap, CapabilitySource::Measured)),
            panu: Some(Sourced::new(true, CapabilitySource::Measured)),
            connection_policy_ceiling: nap.then(|| Sourced::new(4, CapabilitySource::Measured)),
            ..NodeCapabilities::default()
        }
    }

    fn prefix() -> IpPrefix {
        IpPrefix {
            address: IpAddr::V4(Ipv4Addr::new(10, 44, 1, 0)),
            prefix_len: 24,
        }
    }

    struct Node {
        identity: LocalControlTlsIdentity,
        exchange: TopologyExchange,
    }

    impl Node {
        fn new(id: u8) -> Self {
            Self {
                identity: LocalControlTlsIdentity::generate(NodeId::from_bytes([id; 16])).unwrap(),
                exchange: TopologyExchange::default(),
            }
        }

        fn id(&self) -> NodeId {
            self.identity.node()
        }

        fn key(&self) -> SpkiSha256 {
            self.identity.fingerprint()
        }

        fn refresh(&self, hosted: bool, uplink: Option<&Node>, peers: &[&Node], now: u64) {
            let local = LocalTopology {
                network: network(),
                node: self.id(),
                capabilities: caps(hosted),
                hosted: hosted.then(prefix),
                uplink: uplink.map(Node::id),
                peers: peers.iter().map(|peer| (peer.id(), peer.key())).collect(),
                approved: peers.iter().map(|peer| (peer.id(), peer.key())).collect(),
                routers: Default::default(),
                revoked: Default::default(),
                radio: None,
            };
            let signer = ControlRecordSigner::new(&self.identity).unwrap();
            self.exchange.refresh(&local, &signer, now).unwrap();
        }

        /// Deliver everything `self` offers `to`, as the session would.
        fn offer(&self, to: &Node, now: u64) -> Vec<Option<ReportOutcome>> {
            self.exchange
                .outgoing_for(to.id(), now)
                .iter()
                .map(|message| to.exchange.receive(message, self.id(), self.key(), now))
                .collect()
        }
    }

    #[test]
    fn a_member_hub_reports_both_segments_and_loses_forwarding_when_approval_is_withdrawn() {
        use blueroute_core::{Ipv4AddressPool, Ipv4StarAddressPlan, star_addresses};
        use blueroute_linux::{LocalSegmentAttachment, NetworkInterfaceHandle};

        let (host, router, client) = (Node::new(1), Node::new(2), Node::new(3));
        let pool = Ipv4AddressPool {
            network: Ipv4Addr::new(10, 44, 0, 0),
            pool_prefix_len: 16,
            segment_prefix_len: 24,
        };
        let bootstrap = Ipv4StarAddressPlan::for_network(network(), pool).unwrap();
        let router_segment = if bootstrap.segment == prefix() {
            IpPrefix {
                address: IpAddr::V4(Ipv4Addr::new(10, 44, 2, 0)),
                ..prefix()
            }
        } else {
            prefix()
        };
        let now = 1_000;
        let mut host_state = LocalTopology {
            network: network(),
            node: host.id(),
            capabilities: caps(true),
            hosted: Some(bootstrap.segment),
            uplink: None,
            peers: [(router.id(), router.key())].into(),
            approved: [(router.id(), router.key())].into(),
            routers: [router.id()].into(),
            revoked: BTreeSet::new(),
            radio: None,
        };
        let router_state = LocalTopology {
            network: network(),
            node: router.id(),
            capabilities: NodeCapabilities {
                routing: Some(Sourced::new(true, CapabilitySource::Configured)),
                ..caps(true)
            },
            hosted: Some(router_segment),
            uplink: Some(host.id()),
            peers: [(host.id(), host.key()), (client.id(), client.key())].into(),
            approved: [(host.id(), host.key()), (client.id(), client.key())].into(),
            routers: BTreeSet::new(),
            revoked: BTreeSet::new(),
            radio: None,
        };
        let host_signer = ControlRecordSigner::new(&host.identity).unwrap();
        let router_signer = ControlRecordSigner::new(&router.identity).unwrap();
        host.exchange
            .refresh(&host_state, &host_signer, now)
            .unwrap();
        router
            .exchange
            .refresh(&router_state, &router_signer, now)
            .unwrap();
        client.refresh(false, Some(&router), &[&router], now);
        host.offer(&router, now + 1);
        client.offer(&router, now + 1);
        router.offer(&host, now + 2);

        let router_view = router.exchange.routing_inputs(network(), now + 3).unwrap();
        let graph = blueroute_core::build_reported_topology(&router_view.reports).unwrap();
        assert_eq!(
            blueroute_core::forwarding_segments(&graph, &router_view.routers, router.id()),
            [
                segment_id(network(), host.id()),
                segment_id(network(), router.id())
            ]
            .into()
        );
        let attachments = [
            LocalSegmentAttachment {
                network: network(),
                segment: segment_id(network(), host.id()),
                interface: NetworkInterfaceHandle::new("pan-up").unwrap(),
                address: bootstrap.client(router.id()).unwrap(),
            },
            LocalSegmentAttachment {
                network: network(),
                segment: segment_id(network(), router.id()),
                interface: NetworkInterfaceHandle::new("pan-hub").unwrap(),
                address: star_addresses(network(), pool, Some(router_segment), router.id())
                    .unwrap()
                    .hub,
            },
        ];
        let (desired, forwarding) =
            crate::topology_routes::route_plan(network(), pool, router_view, &attachments).unwrap();
        assert!(desired.is_empty());
        assert_eq!(forwarding.len(), attachments.len());
        assert!(
            attachments
                .iter()
                .all(|attachment| forwarding.contains(attachment))
        );
        let host_view = host.exchange.routing_inputs(network(), now + 3).unwrap();
        let (routes, forwarding) = crate::topology_routes::route_plan(
            network(),
            pool,
            host_view,
            &[LocalSegmentAttachment {
                network: network(),
                segment: segment_id(network(), host.id()),
                interface: NetworkInterfaceHandle::new("pan-first").unwrap(),
                address: bootstrap.host,
            }],
        )
        .unwrap();
        assert!(forwarding.is_empty());
        assert_eq!(routes.len(), 1);
        assert_eq!(routes[0].destination, router_segment);
        assert_eq!(
            routes[0].via,
            Some(bootstrap.client(router.id()).unwrap().address)
        );

        host_state.routers.clear();
        host.exchange
            .refresh(&host_state, &host_signer, now + 20_000)
            .unwrap();
        host.offer(&router, now + 20_001);
        let router_view = router
            .exchange
            .routing_inputs(network(), now + 20_002)
            .unwrap();
        let (_, forwarding) =
            crate::topology_routes::route_plan(network(), pool, router_view, &attachments).unwrap();
        assert!(forwarding.is_empty());
    }

    /// A client of a member hub that enrolled only its hub holds the host's router approval for
    /// the hub as a vouch it cannot count, so it sees no router; once it has enrolled the
    /// approving host too, it sees the hub as one (SPEC, router approval).
    #[test]
    fn a_client_that_enrolled_only_its_hub_sees_no_router_until_it_enrols_the_host() {
        let (host, router, client) = (Node::new(1), Node::new(2), Node::new(3));
        let bootstrap = prefix();
        let router_segment = IpPrefix {
            address: IpAddr::V4(Ipv4Addr::new(10, 44, 2, 0)),
            ..prefix()
        };
        let now = 1_000;
        let host_state = LocalTopology {
            network: network(),
            node: host.id(),
            capabilities: caps(true),
            hosted: Some(bootstrap),
            uplink: None,
            peers: [(router.id(), router.key())].into(),
            approved: [(router.id(), router.key())].into(),
            routers: [router.id()].into(),
            revoked: BTreeSet::new(),
            radio: None,
        };
        let router_state = LocalTopology {
            network: network(),
            node: router.id(),
            capabilities: NodeCapabilities {
                routing: Some(Sourced::new(true, CapabilitySource::Configured)),
                ..caps(true)
            },
            hosted: Some(router_segment),
            uplink: Some(host.id()),
            peers: [(host.id(), host.key()), (client.id(), client.key())].into(),
            approved: [(host.id(), host.key()), (client.id(), client.key())].into(),
            routers: BTreeSet::new(),
            revoked: BTreeSet::new(),
            radio: None,
        };
        let host_signer = ControlRecordSigner::new(&host.identity).unwrap();
        let router_signer = ControlRecordSigner::new(&router.identity).unwrap();
        host.exchange
            .refresh(&host_state, &host_signer, now)
            .unwrap();
        router
            .exchange
            .refresh(&router_state, &router_signer, now)
            .unwrap();
        let enrol = |also_host: bool| {
            let mut approved: BTreeMap<NodeId, SpkiSha256> = [(router.id(), router.key())].into();
            if also_host {
                approved.insert(host.id(), host.key());
            }
            let signer = ControlRecordSigner::new(&client.identity).unwrap();
            client
                .exchange
                .refresh(
                    &LocalTopology {
                        network: network(),
                        node: client.id(),
                        capabilities: caps(false),
                        hosted: None,
                        uplink: Some(router.id()),
                        peers: [(router.id(), router.key())].into(),
                        approved,
                        routers: BTreeSet::new(),
                        revoked: BTreeSet::new(),
                        radio: None,
                    },
                    &signer,
                    now + 1,
                )
                .unwrap();
        };
        client.exchange.note_uplink(router.id(), router.key(), now);
        enrol(false);
        client.offer(&router, now + 2);
        host.offer(&router, now + 2);
        router.offer(&client, now + 3);
        let only_hub = client.exchange.proposed(now + 4).unwrap();
        assert!(
            only_hub.routers.is_empty(),
            "the hub is not a router at this client"
        );
        assert_eq!(
            only_hub.uncounted_router_hub,
            Some(router.id()),
            "the client is told its hub is not counted as a router"
        );
        enrol(true);
        router.offer(&client, now + 5);
        let both = client.exchange.proposed(now + 6).unwrap();
        assert_eq!(
            both.routers,
            vec![router.id()],
            "enrolling the host makes the hub one"
        );
        assert_eq!(
            both.uncounted_router_hub, None,
            "and the notice goes once the host is enrolled"
        );
    }

    /// P9-004 T6d3b: the actuator's view. The records show the host with both clients attached
    /// (the active star), each client's uplink, and a proposal over the same members.
    #[test]
    fn the_planning_view_shows_the_active_star_and_each_uplink() {
        let (host, a, b) = (Node::new(1), Node::new(2), Node::new(3));
        assert!(host.exchange.planning_view(1_000).is_none());
        host.refresh(true, None, &[&a, &b], 1_000);
        a.refresh(false, Some(&host), &[&host], 1_000);
        b.refresh(false, Some(&host), &[&host], 1_000);
        a.offer(&host, 1_100);
        b.offer(&host, 1_100);
        let view = host.exchange.planning_view(1_200).unwrap();
        assert_eq!(view.active.stars.len(), 1);
        assert_eq!(view.active.stars[0].hub, host.id());
        assert_eq!(view.active.stars[0].clients, vec![a.id(), b.id()]);
        assert_eq!(
            view.uplinks,
            BTreeMap::from([(a.id(), host.id()), (b.id(), host.id())])
        );
        let proposed: BTreeSet<NodeId> = view
            .proposed
            .stars
            .iter()
            .flat_map(|star| std::iter::once(star.hub).chain(star.clients.iter().copied()))
            .collect();
        assert_eq!(proposed, BTreeSet::from([host.id(), a.id(), b.id()]));
        // Gone with the records.
        let lifetime = u64::from(RECORD_LIFETIME_SECONDS) * 1_000;
        assert!(host.exchange.planning_view(1_200 + lifetime).is_none());
    }

    /// P9-004 T6d2: a hub's signed radio address reaches a member through a relay, and is gone
    /// once its record expires; a node with no hint, or unknown, has none.
    #[test]
    fn a_radio_hint_travels_with_the_record_and_expires_with_it() {
        let (host, a, b) = (Node::new(1), Node::new(2), Node::new(3));
        let address = [0x02, 0x10, 0x20, 0x30, 0x40, 0x50];
        let local = LocalTopology {
            network: network(),
            node: host.id(),
            capabilities: caps(true),
            hosted: Some(prefix()),
            uplink: None,
            peers: [(a.id(), a.key()), (b.id(), b.key())].into(),
            approved: [(a.id(), a.key()), (b.id(), b.key())].into(),
            routers: BTreeSet::new(),
            revoked: BTreeSet::new(),
            radio: Some(address),
        };
        let signer = ControlRecordSigner::new(&host.identity).unwrap();
        host.exchange.refresh(&local, &signer, 1_000).unwrap();
        a.refresh(false, Some(&host), &[&host], 1_000);
        b.refresh(false, Some(&host), &[&host], 1_000);
        a.offer(&host, 1_100);
        host.offer(&b, 1_200);
        assert_eq!(b.exchange.radio_hint(host.id(), 1_300), Some(address));
        assert_eq!(host.exchange.radio_hint(host.id(), 1_300), Some(address));
        // A's record, relayed to B, carries no hint.
        assert_eq!(b.exchange.radio_hint(a.id(), 1_300), None);
        assert_eq!(b.exchange.radio_hint(Node::new(9).id(), 1_300), None);
        assert_eq!(
            b.exchange.radio_directory(1_300),
            BTreeMap::from([(host.id(), address)])
        );
        let lifetime = u64::from(RECORD_LIFETIME_SECONDS) * 1_000;
        assert_eq!(b.exchange.radio_hint(host.id(), 1_200 + lifetime), None);
    }

    /// A host with two clients: each client's record reaches the other through the host, admitted
    /// by the host's vouch, so all three hold the same three reports. Nothing reaches a client
    /// that the host did not verify first.
    #[test]
    fn records_reach_every_member_through_the_host() {
        let (host, a, b) = (Node::new(1), Node::new(2), Node::new(3));
        host.refresh(true, None, &[&a, &b], 1_000);
        a.refresh(false, Some(&host), &[&host], 1_000);
        b.refresh(false, Some(&host), &[&host], 1_000);
        // Clients send theirs to the host; the host verifies them with their session pins.
        assert!(a.offer(&host, 1_100).iter().all(Option::is_some));
        assert!(b.offer(&host, 1_100).iter().all(Option::is_some));
        // The host relays: two vouches and three reports to each client, minus the client's own.
        let to_a = host.exchange.outgoing_for(a.id(), 1_200);
        assert_eq!(to_a.len(), 2 + 2);
        host.offer(&a, 1_200);
        host.offer(&b, 1_200);
        for node in [&host, &a, &b] {
            let origins: Vec<NodeId> = node
                .exchange
                .current_reports(1_300)
                .iter()
                .map(|report| report.origin)
                .collect();
            assert_eq!(origins, vec![host.id(), a.id(), b.id()]);
        }
        // The host's own record names its segment, and each client's link uses the same segment.
        let reports = a.exchange.current_reports(1_300);
        let hosted = reports[0].hosted_segment.unwrap().0;
        assert_eq!(hosted, segment_id(network(), host.id()));
        assert_eq!(reports[1].links[&host.id()].0, hosted);
        // T6e2c2: the hub segments a member must avoid are the hosts' announced ones only.
        let hubs = a.exchange.hub_segments(1_300);
        assert_eq!(hubs.keys().copied().collect::<Vec<_>>(), vec![host.id()]);
        assert_eq!(
            Some(hubs[&host.id()]),
            reports[0].hosted_segment.map(|(_, prefix)| prefix)
        );
        // Offering again changes nothing: duplicates are harmless.
        assert!(
            host.offer(&a, 1_400)
                .iter()
                .all(|outcome| *outcome == Some(ReportOutcome::Duplicate))
        );
    }

    /// P9-004 T5c: after the exchange every member computes the same plan, with the same inputs
    /// digest; re-signing with new sequences changes neither, and a changed fact changes both.
    #[test]
    fn every_member_proposes_the_same_plan_from_the_same_records() {
        let (host, a, b) = (Node::new(1), Node::new(2), Node::new(3));
        assert_eq!(host.exchange.proposed(1_000), None);
        let exchange_all = |now: u64, b_attached: bool| {
            host.refresh(true, None, &[&a, &b], now);
            a.refresh(false, Some(&host), &[&host], now);
            if b_attached {
                b.refresh(false, Some(&host), &[&host], now);
            } else {
                b.refresh(false, None, &[], now);
            }
            a.offer(&host, now + 1);
            b.offer(&host, now + 1);
            host.offer(&a, now + 2);
            host.offer(&b, now + 2);
        };
        exchange_all(1_000, true);
        let plans: Vec<_> = [&host, &a, &b]
            .iter()
            .map(|node| node.exchange.proposed(1_100).unwrap())
            .collect();
        assert!(plans.windows(2).all(|pair| pair[0] == pair[1]));
        let plan = &plans[0];
        assert_eq!(plan.plan_error, None);
        assert_eq!(plan.reporting, vec![host.id(), a.id(), b.id()]);
        assert_eq!(plan.hubs, vec![host.id()]);
        assert_eq!(
            plan.links,
            vec![
                DiagnosticPlannedLink {
                    hub: host.id(),
                    client: a.id(),
                },
                DiagnosticPlannedLink {
                    hub: host.id(),
                    client: b.id(),
                },
            ]
        );
        assert!(plan.uplinks.is_empty());
        assert!(plan.unserved.is_empty());
        assert_eq!(plan.partitions, vec![vec![host.id(), a.id(), b.id()]]);
        assert_eq!(plan.inputs_digest.len(), 64);

        // A routine refresh: new sequences, same facts, same digest.
        exchange_all(21_000, true);
        assert_eq!(a.exchange.proposed(21_100).unwrap(), *plan);

        // B stops naming the host: its edge is one-sided, so B is unserved and the digest moves.
        exchange_all(41_000, false);
        let changed = a.exchange.proposed(41_100).unwrap();
        assert_ne!(changed.inputs_digest, plan.inputs_digest);
        assert_eq!(changed.unserved, vec![b.id()]);
        assert_eq!(changed, host.exchange.proposed(41_100).unwrap());
    }

    /// P9-004 T4b: hub 2 approved only hub 1; hub 1 approved client C. Hub 1's vouch admits C
    /// at hub 2 with C's key. Revoking C, or the voucher, ends it. When C then joins hub 2, hub 2
    /// never vouches for it: it approved C through a vouch, not itself.
    #[test]
    fn a_vouch_from_an_approved_hub_admits_its_client_and_is_never_passed_on_as_ours() {
        let (hub1, hub2, client) = (Node::new(1), Node::new(2), Node::new(3));
        hub1.refresh(true, None, &[&client, &hub2], 1_000);
        hub2.refresh(true, Some(&hub1), &[&hub1], 1_000);
        hub1.offer(&hub2, 1_100);
        let now = 21_000;
        let members = hub2
            .exchange
            .vouched_members_at(network(), &BTreeSet::new(), 1_200);
        assert_eq!(members, BTreeMap::from([(client.id(), client.key())]));
        assert!(
            hub2.exchange
                .vouched_members_at(network(), &BTreeSet::from([client.id()]), 1_200)
                .is_empty()
        );
        assert!(
            hub2.exchange
                .vouched_members_at(network(), &BTreeSet::from([hub1.id()]), 1_200)
                .is_empty()
        );
        assert!(
            hub2.exchange
                .vouched_members_at(NetworkId::from_bytes([0x43; 16]), &BTreeSet::new(), 1_200)
                .is_empty()
        );
        // C attaches to hub 2, which approved hub 1 only: hub 2 signs no vouch for C.
        let local = LocalTopology {
            network: network(),
            node: hub2.id(),
            capabilities: caps(true),
            hosted: Some(prefix()),
            uplink: Some(hub1.id()),
            peers: [(hub1.id(), hub1.key()), (client.id(), client.key())].into(),
            approved: [(hub1.id(), hub1.key())].into(),
            routers: Default::default(),
            revoked: Default::default(),
            radio: None,
        };
        let signer = ControlRecordSigner::new(&hub2.identity).unwrap();
        hub2.exchange.refresh(&local, &signer, now).unwrap();
        let ours: Vec<NodeId> = hub2
            .exchange
            .outgoing_for(hub1.id(), now)
            .iter()
            .filter_map(|message| match message {
                ControlMessage::MemberVouch { record } if record.body.voucher == hub2.id() => {
                    Some(record.body.member)
                }
                _ => None,
            })
            .collect();
        assert_eq!(ours, vec![hub1.id()]);
        // A session peer is not a root: with no approvals, hub 1's vouch admits nobody.
        let local = LocalTopology {
            approved: BTreeMap::new(),
            ..local
        };
        hub2.exchange
            .refresh(&local, &signer, now + 20_000)
            .unwrap();
        assert!(
            hub2.exchange
                .vouched_members_at(network(), &BTreeSet::new(), now + 20_100)
                .is_empty()
        );
    }

    /// P9-004 T6a: two hubs, each with a client, that approved each other as routers. Each
    /// computes the same plan, joined by one uplink, with the same digest. When one withdraws its
    /// approval, the next refresh carries that, and both plans split into two partitions.
    #[test]
    fn mutual_router_approval_joins_two_stars_and_withdrawal_splits_them() {
        let (hub1, hub2, a, b) = (Node::new(1), Node::new(2), Node::new(3), Node::new(4));
        let router_caps = || NodeCapabilities {
            routing: Some(Sourced::new(true, CapabilitySource::Configured)),
            ..caps(true)
        };
        let local = |node: &Node, peers: &[&Node], routers: &[&Node]| LocalTopology {
            network: network(),
            node: node.id(),
            capabilities: router_caps(),
            hosted: Some(prefix()),
            uplink: None,
            peers: peers.iter().map(|peer| (peer.id(), peer.key())).collect(),
            approved: peers.iter().map(|peer| (peer.id(), peer.key())).collect(),
            routers: routers.iter().map(|router| router.id()).collect(),
            revoked: BTreeSet::new(),
            radio: None,
        };
        let exchange_all = |now: u64, hub1_routers: &[&Node]| {
            let sign = |node: &Node, local: &LocalTopology| {
                let signer = ControlRecordSigner::new(&node.identity).unwrap();
                node.exchange.refresh(local, &signer, now).unwrap();
            };
            sign(&hub1, &local(&hub1, &[&hub2, &a], hub1_routers));
            sign(&hub2, &local(&hub2, &[&hub1, &b], &[&hub1]));
            a.refresh(false, Some(&hub1), &[&hub1], now);
            b.refresh(false, Some(&hub2), &[&hub2], now);
            a.offer(&hub1, now + 1);
            b.offer(&hub2, now + 1);
            // Twice across the uplink session, so relayed records settle both ways.
            for step in [2, 3] {
                hub1.offer(&hub2, now + step);
                hub2.offer(&hub1, now + step);
            }
            hub1.offer(&a, now + 4);
            hub2.offer(&b, now + 4);
        };
        exchange_all(1_000, &[&hub2]);
        let plans: Vec<_> = [&hub1, &hub2, &a, &b]
            .iter()
            .map(|node| node.exchange.proposed(1_100).unwrap())
            .collect();
        assert_eq!(plans[0], plans[1]);
        let plan = &plans[0];
        assert_eq!(plan.plan_error, None);
        assert_eq!(plan.routers, vec![hub1.id(), hub2.id()]);
        assert_eq!(plan.uplinks.len(), 1, "{plan:?}");
        assert_eq!(plan.partitions.len(), 1, "{plan:?}");
        assert!(plan.unserved.is_empty());
        // Client A approved only hub 1. It confirms hub 2 as a router (hub 1 approved it), but
        // not hub 1: that flag comes from hub 2, which A admits only through hub 1, and a member
        // can never be made a router through itself. A client acts only on its own link, which
        // is the same in every view; the hubs, which would carry the uplink, agree.
        assert_eq!(plans[2].routers, vec![hub2.id()]);
        assert!(plans[2].uplinks.is_empty());
        assert_eq!(
            plans[2]
                .links
                .iter()
                .find(|link| link.client == a.id())
                .unwrap()
                .hub,
            hub1.id()
        );

        // Hub 1 withdraws hub 2's router approval: no uplink, two partitions, a new digest.
        exchange_all(21_000, &[]);
        let split = hub2.exchange.proposed(21_100).unwrap();
        assert_eq!(split.routers, vec![hub1.id()]);
        assert!(split.uplinks.is_empty());
        assert_eq!(split.partitions.len(), 2);
        assert_ne!(split.inputs_digest, plan.inputs_digest);
        assert_eq!(split, hub1.exchange.proposed(21_100).unwrap());
    }

    #[test]
    fn records_from_unvouched_or_wrong_signers_are_ignored() {
        let (host, a, stranger) = (Node::new(1), Node::new(2), Node::new(9));
        host.refresh(true, None, &[&a], 1_000);
        a.refresh(false, Some(&host), &[&host], 1_000);
        stranger.refresh(false, Some(&host), &[&host], 1_000);
        // The host relays a stranger's record it never vouched for: the client cannot admit it.
        let stranger_record = stranger.exchange.outgoing_for(a.id(), 1_000);
        for message in &stranger_record {
            assert_eq!(
                a.exchange.receive(message, host.id(), host.key(), 1_100),
                None
            );
        }
        // A record claimed by the session peer but signed by someone else does not verify.
        assert_eq!(
            a.exchange
                .receive(&stranger_record[0], host.id(), host.key(), 1_100),
            None
        );
        // A client's own record echoed back is ignored.
        let own = a.exchange.outgoing_for(host.id(), 1_000);
        assert_eq!(
            a.exchange.receive(&own[0], host.id(), host.key(), 1_100),
            None
        );
        // Only records: a heartbeat is not handled here.
        assert_eq!(
            a.exchange
                .receive(&ControlMessage::Heartbeat, host.id(), host.key(), 1_100),
            None
        );
    }

    #[test]
    fn refresh_is_rate_limited_and_sequences_move_forward() {
        let (host, a) = (Node::new(1), Node::new(2));
        host.refresh(true, None, &[&a], 50_000);
        let first = host.exchange.current_reports(50_000)[0].sequence;
        // Within the refresh interval nothing is re-signed.
        host.refresh(true, None, &[&a], 50_000 + 19_999);
        assert_eq!(host.exchange.current_reports(50_000)[0].sequence, first);
        // After it, a newer sequence, even if the clock went back.
        host.refresh(true, None, &[&a], 50_000 + 20_000);
        let second = host.exchange.current_reports(70_000)[0].sequence;
        assert!(second > first);
    }

    #[test]
    fn one_sender_is_limited_per_window() {
        let (host, a) = (Node::new(1), Node::new(2));
        host.refresh(true, None, &[&a], 1_000);
        a.refresh(false, Some(&host), &[&host], 1_000);
        let message = &host.exchange.outgoing_for(a.id(), 1_000)[0];
        let accepted = (0..MAX_RECORDS_PER_SENDER + 10)
            .filter(|_| {
                a.exchange
                    .receive(message, host.id(), host.key(), 1_500)
                    .is_some()
            })
            .count();
        assert_eq!(accepted, MAX_RECORDS_PER_SENDER as usize);
        // A new window accepts again.
        assert!(
            a.exchange
                .receive(message, host.id(), host.key(), 21_500)
                .is_some()
        );
    }

    #[test]
    fn sending_is_off_by_default() {
        assert!(!TopologyExchange::default().sending());
        if std::env::var_os(TOPOLOGY_RECORDS_ENV).is_none() {
            assert!(!sending_requested());
        }
    }

    /// T6e2c3a: role notes last `ROLE_NOTE_LIFETIME` unless renewed, and a cleared hosting
    /// note is gone at once.
    #[test]
    fn role_notes_lapse_unless_renewed() {
        let exchange = TopologyExchange::default();
        let lifetime = ROLE_NOTE_LIFETIME.as_millis() as u64;
        assert!(!exchange.hosting_noted(1_000));
        assert_eq!(exchange.noted_uplink(1_000), None);
        exchange.note_hosting(1_000);
        let hub = NodeId::from_bytes([0x11; 16]);
        let key = SpkiSha256::from_verified_certificate_digest([0x22; 32]).unwrap();
        exchange.note_uplink(hub, key, 1_000);
        assert!(exchange.hosting_noted(1_000 + lifetime - 1));
        assert_eq!(
            exchange.noted_uplink(1_000 + lifetime - 1),
            Some((hub, key))
        );
        assert!(!exchange.hosting_noted(1_000 + lifetime));
        assert_eq!(exchange.noted_uplink(1_000 + lifetime), None);
        exchange.note_hosting(5_000);
        exchange.clear_hosting();
        assert!(!exchange.hosting_noted(5_000));
    }

    #[test]
    fn segment_ids_are_stable_and_distinct() {
        let (one, two) = (NodeId::from_bytes([1; 16]), NodeId::from_bytes([2; 16]));
        assert_eq!(segment_id(network(), one), segment_id(network(), one));
        assert_ne!(segment_id(network(), one), segment_id(network(), two));
        assert_ne!(
            segment_id(network(), one),
            segment_id(NetworkId::from_bytes([0x43; 16]), one)
        );
    }
}
