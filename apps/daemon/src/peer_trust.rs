use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long durable authorization waits for the peer approval lock (RIG-32, RIG-33).
const TRUST_LOCK_WAIT: Duration = Duration::from_secs(1);

use blueroute_core::{CoreError, ErrorKind, NetworkId, NodeId};
use blueroute_linux::{BluetoothBackend, BluezBackend, NetworkMembershipStore, PeerHandle};
use blueroute_protocol::peer_pin::SpkiSha256;

use crate::peer_pin_store::PeerPinFileLock;
use crate::{PeerPinStore, PendingJoinOperations, PinnedControlTlsPeer, current_network};

/// Members admitted through a vouch chain (P9-004 D6): the topology exchange, in a build with
/// vouched admission. A chain must end at a member this node approved itself, and no member or
/// voucher in it may be revoked.
pub trait VouchedAdmissions: Send + Sync {
    /// Each member vouched into `network` (not one this node approved itself) and its key.
    fn vouched_members(
        &self,
        network: NetworkId,
        revoked: &std::collections::BTreeSet<NodeId>,
    ) -> std::collections::BTreeMap<NodeId, SpkiSha256>;
}

pub type PeerTrustFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, CoreError>> + Send + 'a>>;

pub trait PeerTrustOperations: Send + Sync {
    fn trust_peer(&self, node: NodeId) -> PeerTrustFuture<'_, ()>;
    fn forget_peer(&self, node: NodeId) -> PeerTrustFuture<'_, ()>;

    /// Trust `node` in the current network and pin the key the operator typed from that peer's
    /// own `peer local-key`. `Ok(false)` when exactly that pin already existed.
    fn enroll_peer_key(&self, node: NodeId, fingerprint: SpkiSha256) -> PeerTrustFuture<'_, bool> {
        let _ = (node, fingerprint);
        Box::pin(async {
            Err(CoreError::new(
                ErrorKind::CapabilityUnavailable,
                "peer key enrollment is not available in this daemon instance",
            ))
        })
    }

    /// Approve (or withdraw) `node` as a router (P9-004 T6a). Off unless vouched admission is.
    fn set_router_approval(&self, node: NodeId, approved: bool) -> PeerTrustFuture<'_, ()> {
        let _ = (node, approved);
        Box::pin(async { Err(router_approval_unavailable()) })
    }
}

fn router_approval_unavailable() -> CoreError {
    CoreError::new(
        ErrorKind::CapabilityUnavailable,
        "router approval needs an experimental-join build with topology records enabled",
    )
}

pub struct DurablePeerTrustOperations {
    store: NetworkMembershipStore,
    pin_store: Option<PeerPinStore>,
    // Joiner-side fallback (P6-004 option A), used only while this node is in no network.
    pending_join: Option<Arc<PendingJoinOperations>>,
    // P9-004 T4b, `experimental-join` builds only: ForgetPeer records a durable revocation, and
    // a member with no local record may be admitted by a vouch chain.
    record_revocations: bool,
    vouched: Option<Arc<dyn VouchedAdmissions>>,
    // Serialize read/modify/write state transitions within the one D-Bus
    // daemon. This does not protect against unauthorized external file edits
    // or independently running daemon processes.
    state_lock: Mutex<()>,
}

/// Both RAII guards live through a complete trust/pin transaction.
/// This is advisory cooperation between BlueRoute instances, not a defense
/// against arbitrary privileged file tampering or actual TLS authentication.
struct PeerTrustStateGuard<'a> {
    // Drop the process lock before the thread mutex, otherwise the next
    // local worker may acquire the mutex while the previous OS lock is held.
    _process_lock: Option<PeerPinFileLock>,
    _thread_guard: MutexGuard<'a, ()>,
}

impl DurablePeerTrustOperations {
    pub fn new(store: NetworkMembershipStore) -> Self {
        Self {
            store,
            pin_store: None,
            pending_join: None,
            record_revocations: false,
            vouched: None,
            state_lock: Mutex::new(()),
        }
    }

    /// Enable durable key enrollment lookups. Legacy trust-only construction
    /// remains valid for P6-003, but cannot grant cryptographic P7 access.
    pub fn with_peer_pin_store(store: NetworkMembershipStore, pins: PeerPinStore) -> Self {
        Self {
            store,
            pin_store: Some(pins),
            pending_join: None,
            record_revocations: false,
            vouched: None,
            state_lock: Mutex::new(()),
        }
    }

    /// Let a node that is in **no** network authorize exactly the operator-confirmed pending
    /// join host (network, node and key) for pinned TLS. Every member-side decision, including
    /// approval lists for inbound sessions, keeps its original member-only behavior; the
    /// fallback never applies once this node has a current network.
    pub fn with_pending_join(mut self, pending_join: Arc<PendingJoinOperations>) -> Self {
        self.pending_join = Some(pending_join);
        self
    }

    /// Record a durable revocation on every ForgetPeer (P9-004 T4b), so a vouch from elsewhere
    /// can never admit a member this node revoked. Only `experimental-join` builds call this.
    pub fn with_member_revocations(mut self) -> Self {
        self.record_revocations = true;
        self
    }

    /// Admit a member this node has no record of when a vouch chain from its own approvals
    /// covers the exact key TLS verified (P9-004 D6). Needs [`Self::with_member_revocations`],
    /// so a local revocation always overrides. Only `experimental-join` builds call this.
    pub fn with_vouched_admission(mut self, vouched: Arc<dyn VouchedAdmissions>) -> Self {
        self.record_revocations = true;
        self.vouched = Some(vouched);
        self
    }

    /// The members of `network` this node approved as routers, among those it still approves
    /// and pins itself (P9-004 T6a).
    pub fn router_approvals(
        &self,
        network: NetworkId,
    ) -> Result<std::collections::BTreeSet<NodeId>, CoreError> {
        let approved: std::collections::BTreeSet<NodeId> = self
            .approved_control_pins(network)?
            .iter()
            .map(PinnedControlTlsPeer::node)
            .collect();
        let Some(store) = &self.pin_store else {
            return Ok(std::collections::BTreeSet::new());
        };
        let _guard = self.lock_state()?;
        Ok(store
            .load_router_approvals()?
            .into_iter()
            .filter_map(|(router_network, node)| {
                (router_network == network && approved.contains(&node)).then_some(node)
            })
            .collect())
    }

    /// The members this node revoked in `network`, for the topology exchange (P9-004 T6a).
    pub fn revocations(
        &self,
        network: NetworkId,
    ) -> Result<std::collections::BTreeSet<NodeId>, CoreError> {
        let _guard = self.lock_state()?;
        self.revoked_in(network)
    }

    /// The members this node revoked in `network`.
    fn revoked_in(
        &self,
        network: NetworkId,
    ) -> Result<std::collections::BTreeSet<NodeId>, CoreError> {
        let Some(store) = &self.pin_store else {
            return Ok(std::collections::BTreeSet::new());
        };
        Ok(store
            .load_revocations()?
            .into_iter()
            .filter_map(|(revoked_network, node)| (revoked_network == network).then_some(node))
            .collect())
    }

    /// The vouched members of `network` this node may admit: none it holds any record of (an
    /// approval, a pin or a revocation), so a local decision always wins over a vouch.
    fn vouched_admissible(
        &self,
        network: NetworkId,
    ) -> Result<std::collections::BTreeMap<NodeId, SpkiSha256>, CoreError> {
        let Some(vouched) = &self.vouched else {
            return Ok(std::collections::BTreeMap::new());
        };
        let registry = self.store.load()?;
        if current_network(&registry)? != Some(network) {
            return Ok(std::collections::BTreeMap::new());
        }
        let Some(membership) = registry.network(&network) else {
            return Ok(std::collections::BTreeMap::new());
        };
        let pins = match &self.pin_store {
            Some(store) => store.load()?,
            None => return Ok(std::collections::BTreeMap::new()),
        };
        let revoked = self.revoked_in(network)?;
        let mut members = vouched.vouched_members(network, &revoked);
        members.retain(|node, _| {
            *node != NodeId::from_bytes([0; 16])
                && !revoked.contains(node)
                && !membership.is_peer_known(node)
                && !pins
                    .entries()
                    .any(|(pin_network, pinned, _)| pin_network == network && pinned == *node)
        });
        Ok(members)
    }

    /// The inbound TLS allowlist with vouched admission: [`Self::approved_control_pins`] plus
    /// every admissible vouched member. Without vouched admission, exactly the approved pins.
    pub fn admitted_control_pins(
        &self,
        network: NetworkId,
    ) -> Result<Vec<PinnedControlTlsPeer>, CoreError> {
        let mut admitted = self.approved_control_pins(network)?;
        if self.vouched.is_none() {
            return Ok(admitted);
        }
        let _guard = self.lock_state()?;
        for (node, key) in self.vouched_admissible(network)? {
            let pinned = PinnedControlTlsPeer::new(network, node, key).map_err(|_| {
                CoreError::new(
                    ErrorKind::AuthenticationFailed,
                    "invalid vouched TLS peer key",
                )
            })?;
            admitted.push(pinned);
        }
        Ok(admitted)
    }

    /// The key to expect when dialling `node` (P9-004 T6c, the outbound side of a vouch): its
    /// direct approval and pin, or, with vouched admission, the key a chain from this node's own
    /// approvals vouches for. A member this node revoked, or holds any other record of without
    /// a current approval and pin, is refused, as is an unknown one. The TLS layer must still
    /// prove possession of the returned key, and every frame rechecks it.
    pub fn control_pin_for(
        &self,
        network: NetworkId,
        node: NodeId,
    ) -> Result<PinnedControlTlsPeer, CoreError> {
        require_nonzero_peer_identity(node)?;
        self.admitted_control_pins(network)?
            .into_iter()
            .find(|pinned| pinned.node() == node)
            .ok_or_else(|| {
                CoreError::new(
                    ErrorKind::AuthenticationFailed,
                    "no approved or vouched key for this peer; refusing to dial it",
                )
            })
    }

    fn lock_state(&self) -> Result<PeerTrustStateGuard<'_>, CoreError> {
        let thread_guard = self.state_lock.lock().map_err(|_| {
            CoreError::new(
                ErrorKind::Internal,
                "peer trust state lock poisoned; refusing to use unverified approval state",
            )
        })?;
        // The local mutex MUST be taken before the shared on-disk lock so
        // operations cannot invert lock order in a single daemon process.
        // Every holder keeps the on-disk lock for one read-modify-write or frame
        // decision, so a short wait outlasts it; failing at once refused a client's
        // session on its host and ended a live one on the client (RIG-32, RIG-33).
        // A lock still held after the wait fails closed.
        let process_lock = self
            .pin_store
            .as_ref()
            .map(|store| store.lock_waiting(TRUST_LOCK_WAIT))
            .transpose()?;
        Ok(PeerTrustStateGuard {
            _thread_guard: thread_guard,
            _process_lock: process_lock,
        })
    }

    pub fn require_peer_approved(&self, network: NetworkId, node: NodeId) -> Result<(), CoreError> {
        require_nonzero_peer_identity(node)?;
        let registry = self.store.load()?;
        let current = current_network(&registry)?.ok_or_else(no_current_network)?;
        if current != network {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "refusing peer authorization for a network other than the current network",
            ));
        }
        let membership = registry.network(&network).ok_or_else(|| {
            CoreError::new(
                ErrorKind::InvalidState,
                "current BlueRoute network is missing from durable membership state",
            )
        })?;
        if membership.is_peer_trusted(&node) {
            Ok(())
        } else {
            Err(CoreError::new(
                ErrorKind::AuthenticationFailed,
                "BlueRoute peer has not been explicitly approved for this network",
            ))
        }
    }

    /// Read the inbound TLS allowlist directly from current, durable
    /// P6-003 peer approvals intersected with independently enrolled SPKI
    /// pins. A historical pin without current approval is never admitted.
    /// This snapshot is only a pre-handshake filter: successful TLS activation
    /// and every frame still recheck current approval.
    pub fn approved_control_pins(
        &self,
        network: NetworkId,
    ) -> Result<Vec<PinnedControlTlsPeer>, CoreError> {
        let _guard = self.lock_state()?;
        let registry = self.store.load()?;
        if current_network(&registry)? != Some(network) {
            return Err(CoreError::new(
                ErrorKind::InvalidState,
                "requested TLS pin snapshot does not match the active network",
            ));
        }
        let membership = registry.network(&network).ok_or_else(|| {
            CoreError::new(
                ErrorKind::InvalidState,
                "active network is missing from durable member registry",
            )
        })?;
        let pin_store = self.pin_store.as_ref().ok_or_else(|| {
            CoreError::new(
                ErrorKind::AuthenticationFailed,
                "no enrolled TLS peer key store is configured",
            )
        })?;
        let pins = pin_store.load()?;
        let mut approved = Vec::new();
        for (pin_network, node, fingerprint) in pins.entries() {
            if pin_network != network || !membership.is_peer_trusted(&node) {
                continue;
            }
            let pinned = PinnedControlTlsPeer::new(network, node, fingerprint).map_err(|_| {
                CoreError::new(
                    ErrorKind::AuthenticationFailed,
                    "invalid enrolled TLS peer key in durable snapshot",
                )
            })?;
            approved.push(pinned);
        }
        Ok(approved)
    }

    /// P7 key-binding gate over the existing durable P6-003 approval policy.
    ///
    /// The TLS layer must first validate the presented certificate and proof
    /// of private-key possession, then provide its verified SPKI-SHA256. A
    /// NodeId-only trust entry is insufficient: a separate explicit key pin
    /// must also exist for precisely this (NetworkId, NodeId).
    ///
    /// The verified pin is reloaded from protected storage on each decision;
    /// an old in-memory key cache must not resurrect revoked enrollment.
    /// This is a policy integration only: there is no TLS handshake or
    /// production JoinNetwork activation yet.
    pub fn require_approved_pinned_tls_peer(
        &self,
        network: NetworkId,
        node: NodeId,
        verified_spki_sha256: SpkiSha256,
    ) -> Result<(), CoreError> {
        self.with_approved_pinned_tls_peer(network, node, verified_spki_sha256, || ())
    }

    /// Serialize a trust/pin check and one local control-frame operation
    /// against in-process trust updates and revocations. The caller MUST
    /// supply a cryptographically verified TLS SPKI, not a peer claim.
    ///
    /// The state lock stays held through `operation`: a concurrent
    /// `forget_peer` cannot revoke approval in between the check and frame
    /// delivery. The operation must not block on network I/O or reenter
    /// peer-trust operations. This does not protect against external writers
    /// or authenticate a TLS certificate by itself.
    pub fn with_approved_pinned_tls_peer<T>(
        &self,
        network: NetworkId,
        node: NodeId,
        verified_spki_sha256: SpkiSha256,
        operation: impl FnOnce() -> T,
    ) -> Result<T, CoreError> {
        let _guard = self.lock_state()?;
        if let Some(pending) = &self.pending_join
            && current_network(&self.store.load()?)?.is_none()
        {
            // Joiner: only the recorded host and its confirmed key are acceptable. The TLS
            // layer has already proven possession of that key before this is consulted.
            pending.require_host_pin(network, node, verified_spki_sha256)?;
            return Ok(operation());
        }
        let direct = self.require_peer_approved(network, node).and_then(|()| {
            let store = self.pin_store.as_ref().ok_or_else(|| {
                CoreError::new(
                    ErrorKind::AuthenticationFailed,
                    "no durable peer key pin store is configured for authenticated control",
                )
            })?;
            let pins = store.load()?;
            pins.authorize(network, node, true, verified_spki_sha256)
                .map_err(|error| {
                    CoreError::with_diagnostic(
                        ErrorKind::AuthenticationFailed,
                        "peer has no matching explicitly enrolled BlueRoute cryptographic identity",
                        error.to_string(),
                    )
                })
        });
        if let Err(direct) = direct {
            // P9-004 D6: a member this node has no record of, vouched for with exactly this key
            // through a chain from this node's own approvals. Off unless enabled.
            let vouched = self.vouched.is_some()
                && self
                    .vouched_admissible(network)?
                    .get(&node)
                    .is_some_and(|key| *key == verified_spki_sha256);
            if !vouched {
                return Err(direct);
            }
        }
        Ok(operation())
    }

    /// Persist a key enrollment ONLY after an independently authenticated
    /// human has compared the remote peer's key fingerprint out of band.
    ///
    /// The opaque peer identity can only be created by the mutual TLS verifier.
    /// `confirmed_spki` MUST be independently verified by the operator. This
    /// helper is not itself an enrollment ceremony; a PolicyKit-protected UI
    /// must collect that confirmation before calling it.
    pub fn enroll_key_after_independent_confirmation(
        &self,
        verified_peer: &crate::VerifiedControlTlsPeer,
        confirmed_spki: SpkiSha256,
    ) -> Result<bool, CoreError> {
        self.enroll_key_inner(
            verified_peer.network(),
            verified_peer.node(),
            verified_peer.fingerprint(),
            confirmed_spki,
            None,
        )
    }

    /// Enforce the confirmation deadline under the durable trust/pin lock,
    /// including after any wait for an in-process enrollment transaction.
    /// Expired confirmation never authorizes a fresh persistent key pin.
    pub fn enroll_key_after_independent_confirmation_until(
        &self,
        verified_peer: &crate::VerifiedControlTlsPeer,
        confirmed_spki: SpkiSha256,
        deadline: Instant,
    ) -> Result<bool, CoreError> {
        self.enroll_key_inner(
            verified_peer.network(),
            verified_peer.node(),
            verified_peer.fingerprint(),
            confirmed_spki,
            Some(deadline),
        )
    }

    /// Synthetic policy seam for tests and internal callers. Production enrollment uses either
    /// the opaque TLS-verified peer entry point above or `enroll_peer_key`, where an operator
    /// types a key obtained out of band before first contact (P7-003, maintainer decision
    /// 2026-11-12); TLS then proves possession of that exact key on every connection.
    #[cfg(test)]
    pub(crate) fn enroll_verified_key(
        &self,
        network: NetworkId,
        node: NodeId,
        verified_tls_spki: SpkiSha256,
        confirmed_spki: SpkiSha256,
    ) -> Result<bool, CoreError> {
        self.enroll_key_inner(network, node, verified_tls_spki, confirmed_spki, None)
    }

    fn enroll_key_inner(
        &self,
        network: NetworkId,
        node: NodeId,
        verified_tls_spki: SpkiSha256,
        confirmed_spki: SpkiSha256,
        deadline: Option<Instant>,
    ) -> Result<bool, CoreError> {
        let _guard = self.lock_state()?;
        self.require_peer_approved(network, node)?;
        if verified_tls_spki != confirmed_spki {
            return Err(CoreError::new(
                ErrorKind::AuthenticationFailed,
                "independently confirmed peer key does not match verified TLS identity",
            ));
        }
        let store = self.pin_store.as_ref().ok_or_else(|| {
            CoreError::new(
                ErrorKind::AuthenticationFailed,
                "no durable peer key pin store is configured for enrollment",
            )
        })?;
        let mut pins = store.load()?;
        // The outer transport check can expire while this operation waits on
        // a concurrent trust/pin update. Recheck after locking and disk reads.
        if deadline.is_some_and(|limit| Instant::now() >= limit) {
            return Err(CoreError::new(
                ErrorKind::AuthenticationFailed,
                "confirmed enrollment deadline expired before durable key enrollment",
            ));
        }
        let changed = pins
            .enroll_verified(network, node, verified_tls_spki)
            .map_err(|_| {
                CoreError::new(
                    ErrorKind::AuthenticationFailed,
                    "peer identity or key conflicts with an existing enrollment",
                )
            })?;
        if changed {
            // Do not begin a persistent write using an expired confirmation.
            if deadline.is_some_and(|limit| Instant::now() >= limit) {
                return Err(CoreError::new(
                    ErrorKind::AuthenticationFailed,
                    "confirmed enrollment deadline expired before durable key enrollment",
                ));
            }
            store.save(&pins)?;
        }
        // An explicit re-enrollment lifts this node's earlier revocation of the member.
        if self.record_revocations {
            let mut revoked = store.load_revocations()?;
            if revoked.remove(&(network, node)) {
                store.save_revocations(&revoked)?;
            }
        }
        Ok(changed)
    }
}

impl PeerTrustOperations for DurablePeerTrustOperations {
    fn enroll_peer_key(&self, node: NodeId, fingerprint: SpkiSha256) -> PeerTrustFuture<'_, bool> {
        Box::pin(async move {
            require_nonzero_peer_identity(node)?;
            let network = current_network(&self.store.load()?)?.ok_or_else(no_current_network)?;
            // Trust first: the pin requires current approval. Trust alone grants no TLS access,
            // so a refused pin (a different key already enrolled) leaves nothing usable.
            self.trust_peer(node).await?;
            // The operator-typed key stands in for both inputs: there is no connection yet, and
            // every later connection must prove possession of exactly this key.
            self.enroll_key_inner(network, node, fingerprint, fingerprint, None)
        })
    }

    fn trust_peer(&self, node: NodeId) -> PeerTrustFuture<'_, ()> {
        Box::pin(async move {
            require_nonzero_peer_identity(node)?;
            let _guard = self.lock_state()?;
            let mut registry = self.store.load()?;
            let network = current_network(&registry)?.ok_or_else(no_current_network)?;
            let membership = registry.network_mut(&network).ok_or_else(|| {
                CoreError::new(
                    ErrorKind::InvalidState,
                    "current BlueRoute network is missing from durable membership state",
                )
            })?;
            if membership.trust_peer(node) {
                self.store.save(&registry)?;
            }
            Ok(())
        })
    }

    fn set_router_approval(&self, node: NodeId, approved: bool) -> PeerTrustFuture<'_, ()> {
        Box::pin(async move {
            require_nonzero_peer_identity(node)?;
            if self.vouched.is_none() {
                return Err(router_approval_unavailable());
            }
            let pin_store = self
                .pin_store
                .as_ref()
                .ok_or_else(router_approval_unavailable)?;
            let _guard = self.lock_state()?;
            let network = current_network(&self.store.load()?)?.ok_or_else(no_current_network)?;
            let mut routers = pin_store.load_router_approvals()?;
            let changed = if approved {
                // Only a member this node approved and pinned itself: a router approval is
                // carried on this host's own vouch, which covers only its own approvals.
                self.require_peer_approved(network, node)?;
                if !pin_store
                    .load()?
                    .entries()
                    .any(|(pin_network, pinned, _)| pin_network == network && pinned == node)
                {
                    return Err(CoreError::new(
                        ErrorKind::AuthenticationFailed,
                        "a router must be a member whose key this node pinned itself",
                    ));
                }
                routers.insert((network, node))
            } else {
                routers.remove(&(network, node))
            };
            if changed {
                pin_store.save_router_approvals(&routers)?;
            }
            Ok(())
        })
    }

    fn forget_peer(&self, node: NodeId) -> PeerTrustFuture<'_, ()> {
        Box::pin(async move {
            require_nonzero_peer_identity(node)?;
            let _guard = self.lock_state()?;
            let mut registry = self.store.load()?;
            let network = current_network(&registry)?.ok_or_else(no_current_network)?;
            let membership = registry.network_mut(&network).ok_or_else(|| {
                CoreError::new(
                    ErrorKind::InvalidState,
                    "current BlueRoute network is missing from durable membership state",
                )
            })?;
            // P9-004 T4b: record the revocation before anything is removed, so no failure
            // part-way leaves a forgotten member admissible by a vouch from elsewhere.
            if self.record_revocations
                && let Some(pin_store) = &self.pin_store
            {
                let mut revoked = pin_store.load_revocations()?;
                if revoked.insert((network, node)) {
                    pin_store.save_revocations(&revoked)?;
                }
                // A forgotten member is no longer a router either.
                let mut routers = pin_store.load_router_approvals()?;
                if routers.remove(&(network, node)) {
                    pin_store.save_router_approvals(&routers)?;
                }
            }
            // Remove the durable cryptographic pin FIRST, so a failure or
            // crash during the following membership write cannot leave a
            // trusted old key after a completed revocation attempt.
            if let Some(pin_store) = &self.pin_store {
                let mut pins = pin_store.load()?;
                if pins.revoke(network, node) {
                    pin_store.save(&pins)?;
                }
            }
            if membership.forget_peer(&node) {
                self.store.save(&registry)?;
            }
            Ok(())
        })
    }
}

/// Establishes Bluetooth transport trust for a BlueZ peer selected by the caller.
///
/// This does not grant BlueRoute membership and must not be used to derive a `NodeId` from a
/// Bluetooth address, object path, or display name.
pub async fn pair_and_trust_bluetooth_peer(peer: PeerHandle) -> Result<(), CoreError> {
    let bluez = BluezBackend::connect_system().await?;
    bluez.pair(peer.clone()).await?;
    bluez.set_trusted(peer, true).await
}

/// A zero NodeId is an invalid sentinel, not a peer that may receive durable
/// trust or be used as an authorization target. Reject it before state I/O.
fn require_nonzero_peer_identity(node: NodeId) -> Result<(), CoreError> {
    if node == NodeId::from_bytes([0; 16]) {
        return Err(CoreError::new(
            ErrorKind::InvalidInput,
            "all-zero peer NodeId cannot be trusted or authorized",
        ));
    }
    Ok(())
}

fn no_current_network() -> CoreError {
    CoreError::new(
        ErrorKind::InvalidState,
        "this daemon does not currently belong to a BlueRoute network",
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use blueroute_core::{DisplayName, MembershipRegistry, MembershipState, NetworkMembership};
    use blueroute_protocol::peer_pin::PeerKeyPins;

    use super::*;

    /// A store in a private temporary directory. The returned guard removes the directory when
    /// dropped, even if the test panics, so callers keep it alive for the whole test.
    fn temp_store(
        label: &str,
    ) -> (
        tempfile::TempDir,
        std::path::PathBuf,
        NetworkMembershipStore,
    ) {
        let temp = tempfile::Builder::new()
            .prefix(&format!("blueroute-p6-003-{label}-"))
            .tempdir()
            .unwrap();
        let root = temp.path().join("root");
        fs::create_dir_all(&root).unwrap();
        let store = NetworkMembershipStore::new(root.join("memberships-v1"));
        (temp, root, store)
    }

    fn seed_current_network(store: &NetworkMembershipStore, network: NetworkId) {
        let mut membership =
            NetworkMembership::new(network, DisplayName::new("Approval test").unwrap());
        membership.state = MembershipState::Member;
        let mut registry = MembershipRegistry::default();
        registry.remember_network(membership);
        store.save(&registry).unwrap();
    }

    #[test]
    fn approval_persists_without_marking_peer_member() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("approve");
            let network = NetworkId::from_bytes([0x31; 16]);
            let peer = NodeId::from_bytes([0x42; 16]);
            seed_current_network(&store, network);
            let operations = DurablePeerTrustOperations::new(store);

            operations.trust_peer(peer).await.unwrap();
            operations.require_peer_approved(network, peer).unwrap();

            let registry = operations.store.load().unwrap();
            let membership = registry.network(&network).unwrap();
            assert!(membership.is_peer_trusted(&peer));
            assert!(!membership.is_peer_member(&peer));
        });
    }

    #[test]
    fn zero_peer_identity_is_rejected_before_any_durable_trust_mutation() {
        let (_temp, root, store) = temp_store("zero-peer-identity");
        let network = NetworkId::from_bytes([0x51; 16]);
        let zero = NodeId::from_bytes([0; 16]);
        let valid = NodeId::from_bytes([0x52; 16]);
        seed_current_network(&store, network);
        let trust = DurablePeerTrustOperations::with_peer_pin_store(
            store,
            PeerPinStore::new(root.join("peer-keys")),
        );
        for result in [
            futures_lite::future::block_on(trust.trust_peer(zero)),
            futures_lite::future::block_on(trust.forget_peer(zero)),
            trust.require_peer_approved(network, zero),
        ] {
            assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidInput);
        }
        let registry = trust.store.load().unwrap();
        let membership = registry.network(&network).unwrap();
        assert!(!membership.is_peer_trusted(&zero));
        assert!(trust.pin_store.as_ref().unwrap().load().unwrap().is_empty());
        // Rejecting the sentinel must not poison ordinary peer approval.
        futures_lite::future::block_on(trust.trust_peer(valid)).unwrap();
        trust.require_peer_approved(network, valid).unwrap();
        futures_lite::future::block_on(trust.forget_peer(valid)).unwrap();
    }

    #[test]
    fn unapproved_peer_fails_closed_and_forget_revokes_approval() {
        futures_lite::future::block_on(async {
            let (_temp, _, store) = temp_store("revoke");
            let network = NetworkId::from_bytes([0x51; 16]);
            let peer = NodeId::from_bytes([0x62; 16]);
            seed_current_network(&store, network);
            let operations = DurablePeerTrustOperations::new(store);

            let error = operations.require_peer_approved(network, peer).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::AuthenticationFailed);

            operations.trust_peer(peer).await.unwrap();
            operations.forget_peer(peer).await.unwrap();
            let error = operations.require_peer_approved(network, peer).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::AuthenticationFailed);
        });
    }

    #[test]
    fn key_pin_is_required_in_addition_to_durable_node_approval() {
        futures_lite::future::block_on(async {
            let (_temp, root, store) = temp_store("p7-key-enrollment");
            let network = NetworkId::from_bytes([0x11; 16]);
            let node = NodeId::from_bytes([0x22; 16]);
            let fingerprint = SpkiSha256::from_verified_certificate_digest([0x33; 32]).unwrap();
            let wrong_fingerprint =
                SpkiSha256::from_verified_certificate_digest([0x44; 32]).unwrap();
            seed_current_network(&store, network);
            let pin_store = PeerPinStore::new(root.join("peer-keys"));
            let trust = DurablePeerTrustOperations::with_peer_pin_store(store, pin_store);
            trust.trust_peer(node).await.unwrap();

            let check =
                |fingerprint| trust.require_approved_pinned_tls_peer(network, node, fingerprint);
            assert_eq!(
                check(fingerprint).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed,
            );
            let mut pins = PeerKeyPins::new();
            pins.enroll_verified(network, node, fingerprint).unwrap();
            trust.pin_store.as_ref().unwrap().save(&pins).unwrap();
            assert_eq!(
                check(wrong_fingerprint).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed,
            );
            check(fingerprint).unwrap();

            // Revoke clears the persistent pin before durable NodeId approval.
            trust.forget_peer(node).await.unwrap();
            assert!(trust.pin_store.as_ref().unwrap().load().unwrap().is_empty());
            assert_eq!(
                check(fingerprint).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed,
            );

            // Reapproving the old logical ID alone MUST NOT resurrect its key.
            trust.trust_peer(node).await.unwrap();
            assert_eq!(
                check(fingerprint).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed,
            );
        });
    }

    #[test]
    fn operator_typed_enrollment_trusts_and_pins_exactly_that_key() {
        futures_lite::future::block_on(async {
            let (_temp, root, store) = temp_store("p7-typed-enrollment");
            let network = NetworkId::from_bytes([0x61; 16]);
            let node = NodeId::from_bytes([0x62; 16]);
            let key = SpkiSha256::from_verified_certificate_digest([0x63; 32]).unwrap();
            let other_key = SpkiSha256::from_verified_certificate_digest([0x64; 32]).unwrap();

            // No current network: nothing to enroll into, and nothing is written.
            let pin_store = PeerPinStore::new(root.join("peer-keys"));
            let trust = DurablePeerTrustOperations::with_peer_pin_store(
                NetworkMembershipStore::new(root.join("memberships-v1")),
                pin_store,
            );
            assert_eq!(
                trust.enroll_peer_key(node, key).await.unwrap_err().kind(),
                ErrorKind::InvalidState
            );
            assert!(trust.pin_store.as_ref().unwrap().load().unwrap().is_empty());

            seed_current_network(&store, network);
            let check = |key| trust.require_approved_pinned_tls_peer(network, node, key);
            assert!(check(key).is_err());
            // One step trusts the peer and pins the typed key; the listener check now passes
            // for exactly that key and no other.
            assert!(trust.enroll_peer_key(node, key).await.unwrap());
            check(key).unwrap();
            assert_eq!(
                check(other_key).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed
            );
            assert_eq!(trust.approved_control_pins(network).unwrap().len(), 1);
            // Repeating it is idempotent; a different key for the same node is refused.
            assert!(!trust.enroll_peer_key(node, key).await.unwrap());
            assert_eq!(
                trust
                    .enroll_peer_key(node, other_key)
                    .await
                    .unwrap_err()
                    .kind(),
                ErrorKind::AuthenticationFailed
            );
            check(key).unwrap();
            // The all-zero identity is refused before any state change.
            assert!(
                trust
                    .enroll_peer_key(NodeId::from_bytes([0; 16]), key)
                    .await
                    .is_err()
            );
            // Forget removes both the trust and the pin.
            trust.forget_peer(node).await.unwrap();
            assert!(check(key).is_err());
        });
    }

    /// A vouched-member source for tests: a fixed list, filtered by the revocations it is given.
    struct FixedVouches(std::collections::BTreeMap<NodeId, SpkiSha256>);

    impl VouchedAdmissions for FixedVouches {
        fn vouched_members(
            &self,
            _network: NetworkId,
            revoked: &std::collections::BTreeSet<NodeId>,
        ) -> std::collections::BTreeMap<NodeId, SpkiSha256> {
            self.0
                .iter()
                .filter(|(node, _)| !revoked.contains(node))
                .map(|(node, key)| (*node, *key))
                .collect()
        }
    }

    /// P9-004 T4b: a member this node has no record of is admitted by a vouch for exactly the key
    /// TLS verified, and listed for the inbound allowlist. ForgetPeer revokes it durably, so the
    /// same vouch no longer admits it, even after a restart; an explicit enrollment lifts the
    /// revocation. A member with a local pin, another network and a build without vouched
    /// admission all ignore the vouch.
    #[test]
    fn vouched_admission_and_a_durable_local_revocation_that_overrides_it() {
        futures_lite::future::block_on(async {
            let (_temp, root, store) = temp_store("p9-vouched");
            let network = NetworkId::from_bytes([0x71; 16]);
            let vouched = NodeId::from_bytes([0x72; 16]);
            let pinned = NodeId::from_bytes([0x73; 16]);
            let key = SpkiSha256::from_verified_certificate_digest([0x74; 32]).unwrap();
            let other_key = SpkiSha256::from_verified_certificate_digest([0x75; 32]).unwrap();
            seed_current_network(&store, network);
            let source = Arc::new(FixedVouches([(vouched, key), (pinned, other_key)].into()));
            let build = || {
                DurablePeerTrustOperations::with_peer_pin_store(
                    NetworkMembershipStore::new(root.join("memberships-v1")),
                    PeerPinStore::new(root.join("peer-keys")),
                )
            };
            let trust = build().with_vouched_admission(source.clone());
            // `pinned` is approved locally with `key`; a vouch for another key changes nothing.
            trust.enroll_peer_key(pinned, key).await.unwrap();

            trust
                .require_approved_pinned_tls_peer(network, vouched, key)
                .unwrap();
            assert!(
                trust
                    .require_approved_pinned_tls_peer(network, vouched, other_key)
                    .is_err()
            );
            assert!(
                trust
                    .require_approved_pinned_tls_peer(network, pinned, other_key)
                    .is_err()
            );
            trust
                .require_approved_pinned_tls_peer(network, pinned, key)
                .unwrap();
            let listed = |trust: &DurablePeerTrustOperations| {
                trust
                    .admitted_control_pins(network)
                    .unwrap()
                    .iter()
                    .map(|pin| (pin.node(), pin.fingerprint()))
                    .collect::<Vec<_>>()
            };
            assert_eq!(listed(&trust), vec![(pinned, key), (vouched, key)]);
            // T6c: the key to dial is the pinned one, or the vouched one; never an unknown peer.
            assert_eq!(
                trust
                    .control_pin_for(network, pinned)
                    .unwrap()
                    .fingerprint(),
                key
            );
            assert_eq!(
                trust
                    .control_pin_for(network, vouched)
                    .unwrap()
                    .fingerprint(),
                key
            );
            let stranger = NodeId::from_bytes([0x77; 16]);
            assert!(trust.control_pin_for(network, stranger).is_err());
            assert!(
                trust
                    .control_pin_for(network, NodeId::from_bytes([0; 16]))
                    .is_err()
            );
            // Only the direct approvals are the roots of vouch chains.
            assert_eq!(trust.approved_control_pins(network).unwrap().len(), 1);
            let other_network = NetworkId::from_bytes([0x76; 16]);
            assert!(
                trust
                    .require_approved_pinned_tls_peer(other_network, vouched, key)
                    .is_err()
            );
            // Without vouched admission the same vouch admits nobody.
            let plain = build();
            assert!(
                plain
                    .require_approved_pinned_tls_peer(network, vouched, key)
                    .is_err()
            );
            assert_eq!(listed(&plain), vec![(pinned, key)]);
            assert!(plain.control_pin_for(network, vouched).is_err());

            // ForgetPeer on a member known only by vouch: revoked durably.
            trust.forget_peer(vouched).await.unwrap();
            assert!(
                trust
                    .require_approved_pinned_tls_peer(network, vouched, key)
                    .is_err()
            );
            assert_eq!(listed(&trust), vec![(pinned, key)]);
            assert!(trust.control_pin_for(network, vouched).is_err());
            let restarted = build().with_vouched_admission(source);
            assert!(
                restarted
                    .require_approved_pinned_tls_peer(network, vouched, key)
                    .is_err()
            );
            // Forgetting the locally approved member revokes it too; its vouch cannot return it.
            restarted.forget_peer(pinned).await.unwrap();
            assert!(
                restarted
                    .require_approved_pinned_tls_peer(network, pinned, other_key)
                    .is_err()
            );
            // An explicit enrollment lifts the revocation (and admits directly).
            restarted.enroll_peer_key(vouched, key).await.unwrap();
            restarted
                .require_approved_pinned_tls_peer(network, vouched, key)
                .unwrap();
            assert_eq!(
                PeerPinStore::new(root.join("peer-keys"))
                    .load_revocations()
                    .unwrap(),
                std::collections::BTreeSet::from([(network, pinned)])
            );
        });
    }

    /// P9-004 T6a: router approval is refused without vouched admission, and with it only for a
    /// member this node approved and pinned itself. It can be withdrawn, and ForgetPeer clears
    /// it with the member.
    #[test]
    fn router_approval_needs_the_feature_and_a_pinned_member() {
        futures_lite::future::block_on(async {
            let (_temp, root, store) = temp_store("p9-router");
            let network = NetworkId::from_bytes([0x81; 16]);
            let pinned = NodeId::from_bytes([0x82; 16]);
            let trusted_only = NodeId::from_bytes([0x83; 16]);
            let key = SpkiSha256::from_verified_certificate_digest([0x84; 32]).unwrap();
            seed_current_network(&store, network);
            let build = || {
                DurablePeerTrustOperations::with_peer_pin_store(
                    NetworkMembershipStore::new(root.join("memberships-v1")),
                    PeerPinStore::new(root.join("peer-keys")),
                )
            };
            let plain = build();
            plain.enroll_peer_key(pinned, key).await.unwrap();
            assert_eq!(
                plain
                    .set_router_approval(pinned, true)
                    .await
                    .unwrap_err()
                    .kind(),
                ErrorKind::CapabilityUnavailable
            );
            let trust = build()
                .with_vouched_admission(Arc::new(FixedVouches(std::collections::BTreeMap::new())));
            trust.trust_peer(trusted_only).await.unwrap();
            assert!(trust.set_router_approval(trusted_only, true).await.is_err());
            assert!(
                trust
                    .set_router_approval(NodeId::from_bytes([0x85; 16]), true)
                    .await
                    .is_err()
            );
            trust.set_router_approval(pinned, true).await.unwrap();
            assert_eq!(
                trust.router_approvals(network).unwrap(),
                std::collections::BTreeSet::from([pinned])
            );
            trust.set_router_approval(pinned, false).await.unwrap();
            assert!(trust.router_approvals(network).unwrap().is_empty());
            trust.set_router_approval(pinned, true).await.unwrap();
            trust.forget_peer(pinned).await.unwrap();
            assert!(trust.router_approvals(network).unwrap().is_empty());
            assert!(
                PeerPinStore::new(root.join("peer-keys"))
                    .load_router_approvals()
                    .unwrap()
                    .is_empty()
            );
        });
    }

    /// Without member revocations (every build but `experimental-join`), ForgetPeer writes no
    /// revocation file.
    #[test]
    fn forget_writes_no_revocation_unless_enabled() {
        futures_lite::future::block_on(async {
            let (_temp, root, store) = temp_store("p9-no-revocation");
            let network = NetworkId::from_bytes([0x77; 16]);
            let node = NodeId::from_bytes([0x78; 16]);
            let key = SpkiSha256::from_verified_certificate_digest([0x79; 32]).unwrap();
            seed_current_network(&store, network);
            let trust = DurablePeerTrustOperations::with_peer_pin_store(
                NetworkMembershipStore::new(root.join("memberships-v1")),
                PeerPinStore::new(root.join("peer-keys")),
            );
            trust.enroll_peer_key(node, key).await.unwrap();
            trust.forget_peer(node).await.unwrap();
            assert!(!root.join("peer-keys").join("revoked-members-v1").exists());
        });
    }

    #[test]
    fn legacy_trust_only_runtime_cannot_accept_cryptographic_membership() {
        let (_temp, _, store) = temp_store("p7-no-store");
        let network = NetworkId::from_bytes([0x51; 16]);
        let node = NodeId::from_bytes([0x61; 16]);
        let digest = SpkiSha256::from_verified_certificate_digest([0x71; 32]).unwrap();
        seed_current_network(&store, network);
        let trust = DurablePeerTrustOperations::new(store);
        futures_lite::future::block_on(trust.trust_peer(node)).unwrap();
        assert_eq!(
            trust
                .require_approved_pinned_tls_peer(network, node, digest)
                .unwrap_err()
                .kind(),
            ErrorKind::AuthenticationFailed,
        );
    }

    #[test]
    fn enrollment_requires_durable_approval_and_independent_matching_key() {
        futures_lite::future::block_on(async {
            let (_temp, root, store) = temp_store("p7-manual-confirmation");
            let network = NetworkId::from_bytes([0x31; 16]);
            let node = NodeId::from_bytes([0x32; 16]);
            let other = NodeId::from_bytes([0x33; 16]);
            let key = SpkiSha256::from_verified_certificate_digest([0x41; 32]).unwrap();
            let mismatch = SpkiSha256::from_verified_certificate_digest([0x42; 32]).unwrap();
            seed_current_network(&store, network);
            let trust = DurablePeerTrustOperations::with_peer_pin_store(
                store,
                PeerPinStore::new(root.join("enrollment-pins")),
            );
            let enroll = |node, verified, confirmed| {
                trust.enroll_verified_key(network, node, verified, confirmed)
            };
            assert_eq!(
                enroll(node, key, key).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed
            );
            trust.trust_peer(node).await.unwrap();
            assert_eq!(
                enroll(node, key, mismatch).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed
            );
            assert!(trust.pin_store.as_ref().unwrap().load().unwrap().is_empty());
            assert_eq!(enroll(node, key, key), Ok(true));
            assert_eq!(enroll(node, key, key), Ok(false));
            assert_eq!(
                enroll(other, key, key).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed
            );
            trust.trust_peer(other).await.unwrap();
            assert_eq!(
                enroll(other, key, key).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed
            );
            assert_eq!(
                enroll(node, mismatch, mismatch).unwrap_err().kind(),
                ErrorKind::AuthenticationFailed
            );
            assert_eq!(trust.pin_store.as_ref().unwrap().load().unwrap().len(), 1);
            trust.forget_peer(node).await.unwrap();
            assert!(trust.pin_store.as_ref().unwrap().load().unwrap().is_empty());
        });
    }

    #[test]
    fn key_pin_approval_is_scoped_to_active_network() {
        let (_temp, root, store) = temp_store("p7-network-scope");
        let network = NetworkId::from_bytes([0x51; 16]);
        let other = NetworkId::from_bytes([0x61; 16]);
        let node = NodeId::from_bytes([0x72; 16]);
        let fingerprint = SpkiSha256::from_verified_certificate_digest([0x73; 32]).unwrap();
        seed_current_network(&store, network);
        let pin_store = PeerPinStore::new(root.join("peer-keys"));
        let trust = DurablePeerTrustOperations::with_peer_pin_store(store, pin_store);
        let mut pins = PeerKeyPins::new();
        pins.enroll_verified(other, node, fingerprint).unwrap();
        trust.pin_store.as_ref().unwrap().save(&pins).unwrap();
        assert_eq!(
            trust
                .require_approved_pinned_tls_peer(other, node, fingerprint)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
    }

    #[test]
    fn concurrent_enrollments_do_not_lose_other_peer_pins_or_trust() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let (_temp, root, store) = temp_store("concurrent-enroll");
        let network = NetworkId::from_bytes([0x18; 16]);
        seed_current_network(&store, network);
        let trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            store,
            PeerPinStore::new(root.join("peer-keys")),
        ));
        let count = 12;
        let barrier = Arc::new(Barrier::new(count));
        let mut threads = Vec::new();
        for index in 1..=count {
            let operations = Arc::clone(&trust);
            let gate = Arc::clone(&barrier);
            threads.push(thread::spawn(move || {
                let node = NodeId::from_bytes([index as u8; 16]);
                let pin = SpkiSha256::from_verified_certificate_digest([index as u8; 32]).unwrap();
                gate.wait();
                futures_lite::future::block_on(operations.trust_peer(node)).unwrap();
                assert_eq!(
                    operations.enroll_verified_key(network, node, pin, pin),
                    Ok(true)
                );
            }));
        }
        for task in threads {
            task.join().unwrap();
        }
        let pins = trust.pin_store.as_ref().unwrap().load().unwrap();
        assert_eq!(pins.len(), count);
        for index in 1..=count {
            let node = NodeId::from_bytes([index as u8; 16]);
            let pin = SpkiSha256::from_verified_certificate_digest([index as u8; 32]).unwrap();
            trust
                .require_approved_pinned_tls_peer(network, node, pin)
                .unwrap();
        }

        // A completed revocation must erase the pin; reapproving a logical
        // node cannot revive it. The operation lock also protects this path.
        let revoked = NodeId::from_bytes([1; 16]);
        futures_lite::future::block_on(trust.forget_peer(revoked)).unwrap();
        futures_lite::future::block_on(trust.trust_peer(revoked)).unwrap();
        let pin = SpkiSha256::from_verified_certificate_digest([1; 32]).unwrap();
        assert_eq!(
            trust
                .require_approved_pinned_tls_peer(network, revoked, pin)
                .unwrap_err()
                .kind(),
            ErrorKind::AuthenticationFailed
        );
        assert_eq!(
            trust.pin_store.as_ref().unwrap().load().unwrap().len(),
            count - 1
        );
    }

    #[test]
    fn inbound_pin_snapshot_ignores_unapproved_and_foreign_network_enrollments() {
        let (_temp, root, store) = temp_store("inbound-allowlist");
        let network = NetworkId::from_bytes([0x81; 16]);
        let foreign_network = NetworkId::from_bytes([0x82; 16]);
        let approved = NodeId::from_bytes([0x83; 16]);
        let unapproved = NodeId::from_bytes([0x84; 16]);
        let foreign_node = NodeId::from_bytes([0x85; 16]);
        let approved_key = SpkiSha256::from_verified_certificate_digest([0x86; 32]).unwrap();
        let stale_key = SpkiSha256::from_verified_certificate_digest([0x87; 32]).unwrap();
        let foreign_key = SpkiSha256::from_verified_certificate_digest([0x88; 32]).unwrap();
        seed_current_network(&store, network);
        let trust = DurablePeerTrustOperations::with_peer_pin_store(
            store,
            PeerPinStore::new(root.join("peer-keys")),
        );
        futures_lite::future::block_on(trust.trust_peer(approved)).unwrap();

        // Simulate a historical/orphaned enrollment record: possession of a
        // persisted pin must not imply current approval or network membership.
        let mut pins = PeerKeyPins::new();
        pins.enroll_verified(network, approved, approved_key)
            .unwrap();
        pins.enroll_verified(network, unapproved, stale_key)
            .unwrap();
        pins.enroll_verified(foreign_network, foreign_node, foreign_key)
            .unwrap();
        trust.pin_store.as_ref().unwrap().save(&pins).unwrap();
        assert_eq!(
            trust.approved_control_pins(network).unwrap(),
            vec![PinnedControlTlsPeer::new(network, approved, approved_key).unwrap()]
        );
        assert_eq!(
            trust
                .approved_control_pins(foreign_network)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );

        // Revocation must remove the sole eligible pin; a subsequent
        // NodeId-only approval cannot silently re-enroll that key.
        futures_lite::future::block_on(trust.forget_peer(approved)).unwrap();
        futures_lite::future::block_on(trust.trust_peer(approved)).unwrap();
        assert!(trust.approved_control_pins(network).unwrap().is_empty());

        // Corrupt durable key material is an error, never an empty allowlist
        // that a caller could confuse with a successful authorization read.
        fs::write(
            root.join("peer-keys/peer-key-pins-v1"),
            b"invalid pin state",
        )
        .unwrap();
        assert!(trust.approved_control_pins(network).is_err());
    }

    #[test]
    fn approval_for_wrong_network_is_rejected() {
        let (_temp, _, store) = temp_store("wrong-network");
        let network = NetworkId::from_bytes([0x71; 16]);
        seed_current_network(&store, network);
        let operations = DurablePeerTrustOperations::new(store);
        let error = operations
            .require_peer_approved(
                NetworkId::from_bytes([0x72; 16]),
                NodeId::from_bytes([0x73; 16]),
            )
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
    }

    #[test]
    fn durable_trust_mutations_fail_closed_while_another_process_holds_lock() {
        let (_temp, root, store) = temp_store("process-lock");
        let network = NetworkId::from_bytes([0x21; 16]);
        let node = NodeId::from_bytes([0x22; 16]);
        seed_current_network(&store, network);
        let pin_path = root.join("peer-pins");
        let external = PeerPinStore::new(&pin_path);
        let guard = external.try_lock().unwrap();
        let trust =
            DurablePeerTrustOperations::with_peer_pin_store(store, PeerPinStore::new(pin_path));
        let error = futures_lite::future::block_on(trust.trust_peer(node)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidState);
        assert_eq!(
            trust
                .require_approved_pinned_tls_peer(
                    network,
                    node,
                    SpkiSha256::from_verified_certificate_digest([0x31; 32]).unwrap()
                )
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidState
        );
        drop(guard);
        futures_lite::future::block_on(trust.trust_peer(node)).unwrap();
        trust.require_peer_approved(network, node).unwrap();
    }
    /// Rig, 2026-12-15 (RIG-32, RIG-33): a lock another holder keeps only briefly is waited
    /// for, not taken as a failed authorization.
    #[test]
    fn durable_authorization_waits_out_a_briefly_held_lock() {
        let (_temp, root, store) = temp_store("brief-lock");
        let network = NetworkId::from_bytes([0x21; 16]);
        let node = NodeId::from_bytes([0x22; 16]);
        seed_current_network(&store, network);
        let pin_path = root.join("peer-pins");
        let trust =
            DurablePeerTrustOperations::with_peer_pin_store(store, PeerPinStore::new(&pin_path));
        futures_lite::future::block_on(trust.trust_peer(node)).unwrap();
        let external = PeerPinStore::new(&pin_path);
        let guard = external.try_lock().unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            drop(guard);
        });
        let started = Instant::now();
        futures_lite::future::block_on(trust.trust_peer(node)).unwrap();
        assert!(started.elapsed() >= Duration::from_millis(80));
        release.join().unwrap();
    }

    #[test]
    fn confirmed_enrollment_expiring_while_waiting_for_state_lock_writes_no_pin() {
        use std::sync::{Arc, mpsc};
        use std::thread;
        use std::time::Duration;

        let (_temp, root, store) = temp_store("expired-lock-wait");
        let network = NetworkId::from_bytes([0x91; 16]);
        let node = NodeId::from_bytes([0x92; 16]);
        let key = SpkiSha256::from_verified_certificate_digest([0x93; 32]).unwrap();
        seed_current_network(&store, network);
        let trust = Arc::new(DurablePeerTrustOperations::with_peer_pin_store(
            store,
            PeerPinStore::new(root.join("peer-keys")),
        ));
        futures_lite::future::block_on(trust.trust_peer(node)).unwrap();

        let guard = trust.state_lock.lock().unwrap();
        let expiry = Instant::now() + Duration::from_millis(25);
        let copy = Arc::clone(&trust);
        let (started_tx, started_rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            started_tx.send(()).unwrap();
            copy.enroll_key_inner(network, node, key, key, Some(expiry))
        });
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        thread::sleep(Duration::from_millis(70));
        drop(guard);

        assert_eq!(
            worker.join().unwrap().unwrap_err().kind(),
            ErrorKind::AuthenticationFailed
        );
        assert!(trust.pin_store.as_ref().unwrap().load().unwrap().is_empty());

        // Only a fresh deadline may authorize the same independently
        // approved and matching key after the contention clears.
        assert_eq!(
            trust.enroll_key_inner(
                network,
                node,
                key,
                key,
                Some(Instant::now() + Duration::from_secs(5))
            ),
            Ok(true)
        );
        assert_eq!(trust.pin_store.as_ref().unwrap().load().unwrap().len(), 1);
    }

    mod joiner {
        use super::*;
        use crate::{PendingJoinHost, PendingJoinStore};

        fn pin(value: u8) -> SpkiSha256 {
            SpkiSha256::from_verified_certificate_digest([value; 32]).unwrap()
        }

        struct Fixture {
            _temp: tempfile::TempDir,
            root: std::path::PathBuf,
            pending: Arc<PendingJoinOperations>,
            trust: DurablePeerTrustOperations,
            network: NetworkId,
            host: NodeId,
        }

        fn fixture(label: &str, with_pending: bool) -> Fixture {
            let (temp, root, store) = temp_store(label);
            let pending = Arc::new(PendingJoinOperations::new(
                NetworkMembershipStore::new(root.join("memberships-v1")),
                PendingJoinStore::new(root.join("pending")),
            ));
            let mut trust = DurablePeerTrustOperations::with_peer_pin_store(
                store,
                PeerPinStore::new(root.join("pins")),
            );
            if with_pending {
                trust = trust.with_pending_join(pending.clone());
            }
            Fixture {
                _temp: temp,
                root,
                pending,
                trust,
                network: NetworkId::from_bytes([0x51; 16]),
                host: NodeId::from_bytes([0x62; 16]),
            }
        }

        #[test]
        fn recorded_host_and_exact_key_authorize_a_node_in_no_network() {
            let f = fixture("joiner-ok", true);
            f.pending
                .record_host(PendingJoinHost::new(f.network, f.host, pin(7)).unwrap())
                .unwrap();
            assert_eq!(
                f.trust
                    .with_approved_pinned_tls_peer(f.network, f.host, pin(7), || 42)
                    .unwrap(),
                42
            );
            for (network, node, key) in [
                (NetworkId::from_bytes([0x52; 16]), f.host, pin(7)),
                (f.network, NodeId::from_bytes([0x63; 16]), pin(7)),
                (f.network, f.host, pin(8)),
            ] {
                assert_eq!(
                    f.trust
                        .require_approved_pinned_tls_peer(network, node, key)
                        .unwrap_err()
                        .kind(),
                    ErrorKind::AuthenticationFailed
                );
            }
        }

        #[test]
        fn without_a_record_or_without_the_fallback_a_non_member_is_refused() {
            let none = fixture("joiner-none", true);
            assert!(
                none.trust
                    .require_approved_pinned_tls_peer(none.network, none.host, pin(7))
                    .is_err()
            );
            let disabled = fixture("joiner-off", false);
            disabled
                .pending
                .record_host(PendingJoinHost::new(disabled.network, disabled.host, pin(7)).unwrap())
                .unwrap();
            // The trust object was built without the fallback, so the record is ignored.
            assert!(
                disabled
                    .trust
                    .require_approved_pinned_tls_peer(disabled.network, disabled.host, pin(7))
                    .is_err()
            );
        }

        #[test]
        fn once_a_member_only_member_rules_apply_and_the_record_is_ignored() {
            let f = fixture("joiner-member", true);
            f.pending
                .record_host(PendingJoinHost::new(f.network, f.host, pin(7)).unwrap())
                .unwrap();
            seed_current_network(
                &NetworkMembershipStore::new(f.root.join("memberships-v1")),
                f.network,
            );
            // Now a member: the host is neither approved nor pinned in the member stores.
            assert!(
                f.trust
                    .require_approved_pinned_tls_peer(f.network, f.host, pin(7))
                    .is_err()
            );
        }
    }
}
