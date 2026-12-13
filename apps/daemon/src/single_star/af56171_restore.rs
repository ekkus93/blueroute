//! CCR-R1 / CF-DOWN-09: the host restore of `af56171`, the last daemon before C-02's closing
//! intent, kept so tests can ask what that older daemon does with today's durable state.
//!
//! Source: `git show af56171:apps/daemon/src/single_star.rs`, `reconcile_on_startup` (lines
//! 1157-1177) and `reconcile_running` (lines 1179-1202). Adaptations, and nothing else:
//! - free functions over `SingleStarNetworkOperations` instead of trait methods. The bodies use
//!   the same fields (`creating`, `store`, `runtime`, `config`) and the same helpers
//!   (`current_network`, `require_host_role`, `ensure_nap_capability`, `bridge_name`,
//!   `local_star_address`), which are byte-identical to `af56171`;
//! - `current_capabilities` is the current method, used where the older code used its own;
//! - nothing reads the closing record, because `af56171` had none. The membership store
//!   (`crates/blueroute-linux/src/membership_store.rs`) is unchanged since `af56171`, so the
//!   older daemon reads the same file the same way.
//!
//! What this does not run: the older binary, its D-Bus service, its control worker or its package
//! maintainer scripts. It is a simulated older reader, not an installed downgrade.

use blueroute_core::{CoreError, MembershipRole};

use super::{
    NetworkIdGenerator, SingleStarNetworkOperations, StarHostRuntime, TransitionGuard, bridge_name,
    current_network, ensure_nap_capability, local_star_address, require_host_role,
};

/// `af56171`'s startup: a current membership whose role is Host is started as a host.
pub(crate) async fn reconcile_on_startup<R, G>(
    operations: &SingleStarNetworkOperations<R, G>,
) -> Result<(), CoreError>
where
    R: StarHostRuntime,
    G: NetworkIdGenerator,
{
    let _transition = TransitionGuard::claim(&operations.creating)?;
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

/// `af56171`'s maintenance tick: a current membership whose role is Host is reasserted.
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
