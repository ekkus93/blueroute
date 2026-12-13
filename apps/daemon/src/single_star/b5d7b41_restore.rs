//! CCR-R1-08 / CF-DOWN-09: the host restore and closure finishing of `b5d7b41`, the last C-02
//! daemon before CCR-R1, kept so tests can ask what that daemon does with today's durable state.
//!
//! Source: `git show b5d7b41:apps/daemon/src/single_star.rs`, `finish_closing` (lines 998-1046),
//! `reconcile_on_startup` (lines 1346-1372) and `reconcile_running` (lines 1374-1415).
//! Adaptations, and nothing else:
//! - free functions over `SingleStarNetworkOperations` instead of methods. The bodies use the
//!   same fields and the same helpers (`cleanup_pending`, `show_closing`, `announcer`,
//!   `current_capabilities`, `current_network`, `require_host_role`, `ensure_nap_capability`,
//!   `bridge_name`, `local_star_address`, `lock_error`), each byte-identical to `b5d7b41`
//!   (checked when this file was written);
//! - the closing store is today's. Its `closing-host-v1` format is unchanged since `b5d7b41`;
//!   what was added (the preparation record and test hooks) is never read here, because
//!   `b5d7b41` had no preparation record. The membership store is unchanged since `b5d7b41`.
//!
//! What this does not run: the older binary, its D-Bus service, its control worker, its leave
//! or its package maintainer scripts. It is a simulated older reader, not an installed downgrade.

use std::time::Instant;

use blueroute_core::{CoreError, ErrorKind, MembershipRole, MembershipState};

use super::{
    NetworkIdGenerator, SingleStarNetworkOperations, StarHostRuntime, TransitionGuard, bridge_name,
    current_network, ensure_nap_capability, local_star_address, lock_error, require_host_role,
};
use crate::closing::ClosingIntent;

/// `b5d7b41`'s `finish_closing`: tear down any `Member` row the record names, save `NotMember`,
/// clear the record. Never starts hosting.
async fn finish_closing<R, G>(
    operations: &SingleStarNetworkOperations<R, G>,
    mut intent: ClosingIntent,
) -> Result<(), CoreError>
where
    R: StarHostRuntime,
    G: NetworkIdGenerator,
{
    let network = intent.network;
    let mut registry = match operations.store.load() {
        Ok(registry) => registry,
        Err(error) => return Err(operations.cleanup_pending(&mut intent, error)),
    };
    let active = registry
        .network(&network)
        .is_some_and(|membership| membership.state == MembershipState::Member);
    if active {
        let steps = async {
            let bridge = bridge_name(network)?;
            let address = local_star_address(network, &operations.config)?;
            operations
                .runtime
                .stop_host(network, bridge, address)
                .await?;
            let membership = registry.network_mut(&network).ok_or_else(|| {
                CoreError::new(
                    ErrorKind::InvalidState,
                    "BlueRoute membership changed during leave",
                )
            })?;
            membership.state = membership
                .state
                .transition(MembershipState::Leaving)?
                .transition(MembershipState::NotMember)?;
            membership.role = None;
            for peer in membership
                .peers()
                .map(|peer| peer.node_id)
                .collect::<Vec<_>>()
            {
                membership.set_peer_member(peer, false);
            }
            operations.store.save(&registry)
        };
        if let Err(error) = steps.await {
            return Err(operations.cleanup_pending(&mut intent, error));
        }
    }
    if let Err(error) = operations.closing.save(None) {
        return Err(operations.cleanup_pending(&mut intent, error));
    }
    operations.show_closing(None);
    if let Ok(mut retry) = operations.closing_retry_at.lock() {
        *retry = None;
    }
    if let Some(announcer) = operations.announcer() {
        announcer.finished(network);
    }
    Ok(())
}

/// `b5d7b41`'s startup: a closing record is finished; otherwise a current membership whose role
/// is Host is started as a host.
pub(crate) async fn reconcile_on_startup<R, G>(
    operations: &SingleStarNetworkOperations<R, G>,
) -> Result<(), CoreError>
where
    R: StarHostRuntime,
    G: NetworkIdGenerator,
{
    let _transition = TransitionGuard::claim(&operations.creating)?;
    if let Some(intent) = operations.closing.load()? {
        return finish_closing(operations, intent).await;
    }
    let registry = operations.store.load()?;
    let Some(network) = current_network(&registry)? else {
        return Ok(());
    };
    let role = registry
        .network(&network)
        .and_then(|membership| membership.role);
    require_host_role(role, "restore")?;
    ensure_nap_capability(&operations.current_capabilities()?)?;
    operations
        .runtime
        .start_host(
            network,
            bridge_name(network)?,
            local_star_address(network, &operations.config)?,
        )
        .await
}

/// `b5d7b41`'s maintenance tick: a closing record is finished after its backoff; otherwise a
/// current membership whose role is Host is reasserted.
pub(crate) async fn reconcile_running<R, G>(
    operations: &SingleStarNetworkOperations<R, G>,
) -> Result<bool, CoreError>
where
    R: StarHostRuntime,
    G: NetworkIdGenerator,
{
    let Ok(_transition) = TransitionGuard::claim(&operations.creating) else {
        return Ok(false);
    };
    if let Some(intent) = operations.closing.load()? {
        let wait = operations
            .closing_retry_at
            .lock()
            .map_err(lock_error)?
            .and_then(|at| at.checked_duration_since(Instant::now()));
        if wait.is_some() {
            return Err(CoreError::with_diagnostic(
                ErrorKind::LeaveCleanupPending,
                "the network is closing and its cleanup is still pending",
                intent.last_error.unwrap_or_default(),
            ));
        }
        return finish_closing(operations, intent).await.map(|()| true);
    }
    let registry = operations.store.load()?;
    let Some(network) = current_network(&registry)? else {
        return Ok(false);
    };
    let hosting = registry
        .network(&network)
        .is_some_and(|membership| membership.role == Some(MembershipRole::Host));
    if !hosting {
        return Ok(false);
    }
    operations
        .runtime
        .reassert_host(
            network,
            bridge_name(network)?,
            local_star_address(network, &operations.config)?,
        )
        .await
}
