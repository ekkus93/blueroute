//! CCF-INTEGRATION-02: the package-removal classification of the two earlier daemons, kept so
//! tests can ask what an older removal program does with today's durable state after a
//! downgrade.
//!
//! Sources, lifted unchanged except as listed:
//! - `af56171` (before C-02): `git show af56171:apps/daemon/src/removal.rs`, `removal_scope`.
//!   It reads the membership file and the client record only; it has no closing or preparation
//!   record, so it reads neither.
//! - `b5d7b41` (C-02, the reviewed source): `git show b5d7b41:apps/daemon/src/removal.rs`,
//!   `removal_scope`. It also reads the closing record, and not the preparation record.
//!
//! Adaptations, and nothing else: each returns the class only (the `recorded` and `host_hint`
//! provenance does not decide what is cleaned), and the classes are today's `ScopeClass`, of
//! which each earlier enum is a subset with the same meanings. The stores they call are today's:
//! `NetworkMembershipStore` is byte-identical since `af56171`, `ClientRecordStore` has not
//! changed since either, and `ClosingStore::load` accepts and returns exactly what `b5d7b41`'s
//! did (only an error message's wording differs). The golden-byte tests in `closing.rs` and
//! `membership_store.rs` fail if a format changes.
//!
//! What this does not run: the older binary, its `--remove-owned-networking` mode, its instance
//! lock and marker, its NetworkManager removal or its maintainer scripts. It decides which
//! networks the older program would clean, and as what; refusing to clean is a class
//! (`role_unresolved`), and an unreadable record is an error that fails the whole removal.

use std::collections::BTreeMap;

use blueroute_core::{CoreError, MembershipRole, MembershipState, NetworkId};
use blueroute_linux::NetworkMembershipStore;

use super::{RemovalPaths, ScopeClass};
use crate::client_record::ClientRecordStore;
use crate::closing::{CLOSING_DIRECTORY, ClosingStore};

/// `af56171`'s `removal_scope`, classes only.
pub(crate) fn af56171_removal_scope(
    paths: &RemovalPaths,
) -> Result<BTreeMap<NetworkId, ScopeClass>, CoreError> {
    let registry = NetworkMembershipStore::new(paths.memberships.clone()).load()?;
    let mut known: BTreeMap<NetworkId, ScopeClass> = registry
        .networks()
        .map(|membership| {
            let class = match (membership.state, membership.role) {
                (MembershipState::Member, Some(MembershipRole::Host)) => ScopeClass::Host,
                (MembershipState::Member, Some(MembershipRole::Client)) => ScopeClass::Client,
                (MembershipState::NotMember, None) => ScopeClass::CompletedLeave,
                _ => ScopeClass::UnknownRole,
            };
            (membership.network_id, class)
        })
        .collect();
    if let Some(record) = ClientRecordStore::new(paths.client_record.clone()).load()? {
        known
            .entry(record.network())
            .or_insert(ScopeClass::OrphanClientRecord);
    }
    Ok(known)
}

/// `b5d7b41`'s `removal_scope`, classes only.
pub(crate) fn b5d7b41_removal_scope(
    paths: &RemovalPaths,
) -> Result<BTreeMap<NetworkId, ScopeClass>, CoreError> {
    let registry = NetworkMembershipStore::new(paths.memberships.clone()).load()?;
    let closing = ClosingStore::new(paths.memberships.with_file_name(CLOSING_DIRECTORY))
        .load()?
        .map(|intent| intent.network);
    let mut known: BTreeMap<NetworkId, ScopeClass> = registry
        .networks()
        .map(|membership| {
            let class = match (membership.state, membership.role) {
                (MembershipState::Member, Some(MembershipRole::Host)) => ScopeClass::Host,
                (MembershipState::Member, Some(MembershipRole::Client)) => ScopeClass::Client,
                (MembershipState::Member, None) if closing == Some(membership.network_id) => {
                    ScopeClass::ClosingHost
                }
                (MembershipState::NotMember, None) => ScopeClass::CompletedLeave,
                _ => ScopeClass::UnknownRole,
            };
            (membership.network_id, class)
        })
        .collect();
    if let Some(record) = ClientRecordStore::new(paths.client_record.clone()).load()? {
        known
            .entry(record.network())
            .or_insert(ScopeClass::OrphanClientRecord);
    }
    Ok(known)
}
