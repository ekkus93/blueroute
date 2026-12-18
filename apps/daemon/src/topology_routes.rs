//! P9-004 T7c: apply one verified topology snapshot to an isolated routing domain.

use std::collections::BTreeSet;

use blueroute_core::{
    CoreError, ErrorKind, Ipv4AddressPool, Ipv4StarAddressPlan, MemberReport, NetworkId, NodeId,
    build_reported_topology, forwarding_segments, plan_segment_routes, star_addresses,
};
use blueroute_linux::{
    IsolatedIpv4Routes, LinuxRoute, LinuxRouteExecutionReport, LocalSegmentAttachment,
    project_ipv4_segment_routes,
};

use crate::TopologyExchange;

pub(crate) struct RoutingInputs {
    pub local: NodeId,
    pub reports: Vec<MemberReport>,
    pub routers: BTreeSet<NodeId>,
}

impl TopologyExchange {
    /// Reconcile one tick against the live attachments owned by the route worker.
    /// A disabled acting switch, an expired local record or a network change withdraws the
    /// previous state. Callers shut down the namespace worker on leave.
    pub fn reconcile_isolated_routing(
        &self,
        domain: &mut IsolatedIpv4Routes,
        pool: Ipv4AddressPool,
        now_ms: u64,
    ) -> Result<LinuxRouteExecutionReport, CoreError> {
        let network = domain.network();
        let inputs = crate::acting_requested()
            .then(|| self.routing_inputs(network, now_ms))
            .flatten();
        let Some(inputs) = inputs else {
            return domain.reconcile_with_forwarding(&[], &[], &[]);
        };
        let result = domain.pan_attachments().and_then(|attachments| {
            if attachments.is_empty() {
                return domain.reconcile_with_forwarding(&[], &[], &[]);
            }
            let (desired, forwarding) = route_plan(network, pool, inputs, &attachments)?;
            domain.reconcile_with_forwarding(&desired, &attachments, &forwarding)
        });
        if let Err(error) = &result
            && let Err(cleanup) = domain.reconcile_with_forwarding(&[], &[], &[])
        {
            return Err(CoreError::with_diagnostic(
                cleanup.kind(),
                "could not withdraw isolated routing after a failed tick",
                format!("tick={error}; withdrawal={cleanup}"),
            ));
        }
        result
    }
}

pub(super) fn route_plan(
    network: NetworkId,
    pool: Ipv4AddressPool,
    inputs: RoutingInputs,
    attachments: &[LocalSegmentAttachment],
) -> Result<(Vec<LinuxRoute>, Vec<LocalSegmentAttachment>), CoreError> {
    let topology = build_reported_topology(&inputs.reports)?;
    let routes = plan_segment_routes(&topology, &inputs.routers, inputs.local);
    let desired =
        project_ipv4_segment_routes(network, pool, inputs.local, &topology, &routes, attachments)?;
    let mut remaining = forwarding_segments(&topology, &inputs.routers, inputs.local);
    let mut forwarding = Vec::new();
    if !remaining.is_empty() {
        let bootstrap = Ipv4StarAddressPlan::for_network(network, pool)?;
        for (id, star) in topology.graph.segments() {
            if !remaining.remove(id) {
                continue;
            }
            let segment = topology.prefixes[id];
            let addresses = star_addresses(
                network,
                pool,
                (segment != bootstrap.segment).then_some(segment),
                inputs.local,
            )?;
            let expected = if star.nap == inputs.local {
                addresses.hub
            } else {
                addresses.client
            };
            let attachment = attachments
                .iter()
                .find(|attachment| attachment.segment == *id && attachment.network == network)
                .filter(|attachment| attachment.address == expected)
                .ok_or_else(|| {
                    CoreError::new(
                        ErrorKind::InvalidState,
                        "an approved forwarding segment lacks its verified attachment",
                    )
                })?;
            forwarding.push(attachment.clone());
        }
    }
    Ok((desired, forwarding))
}
