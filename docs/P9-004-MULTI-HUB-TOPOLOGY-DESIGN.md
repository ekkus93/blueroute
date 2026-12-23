# P9-004 — Multi-hub topology in the daemon (design, PROPOSED)

**Status:** ACCEPTED 2026-12-14 (maintainer answers at the end). The pure stages T1 to T3 are built,
T5a (the wire), T5b (the read-only record exchange, sending opt-in) and T5c (the plan in
diagnostics) are in the daemon, and T4a (schema v4) and T4b (vouched admission) are built switched
off
(see the P9-004 entry in [TODO.md](TODO.md)); nothing acts on the records yet. It builds on the accepted direction in
[P8-005-TOPOLOGY-DISTRIBUTION.md](P8-005-TOPOLOGY-DISTRIBUTION.md) and the maintainer's answers
recorded there on 2026-11-12. Production `JoinNetwork` stays closed throughout: every node that
attaches to a hub is joining, so everything here runs only in `experimental-join` builds.

## Why this is needed

P9-004 (executor), P9-005 (hub-loss reformation) and the daemon side of P9-006 (anti-flap) all
need a running topology with more than one hub. The daemon runs a single star: one host, its
clients, and control sessions between the host and each client. Every topology piece in
`blueroute-core` is tested but has no daemon caller.

## Findings from reading the code

- **G1. The pieces exist and have no caller.** `select_nap_hubs` (P9-002), `diff_nap_topology`
  (P9-003), `execute_nap_plan` with `NapTopologyOperator` (P9-004), `HubLossTracker` and
  `execute_confirmed_hub_loss_recovery_with_backoff` (P9-005), `TopologyRebuildGate` (P9-006),
  `SegmentIpv4Allocator` (P8-002) and `desired_node_routes` (P8-004) are pure and tested.
- **G2. Selection does not join the stars on purpose.** `select_nap_hubs` picks hubs one at a
  time and gives each the best unserved clients. A hub-capable node can be taken as a client of
  an earlier star and then still be chosen as a hub, which joins two stars by accident and
  without router approval. Otherwise the result is a forest of separate stars, and routing
  between them is impossible. P9-002's acceptance covered assignments, not connectivity.
  *(Corrected 2026-12-14: the first draft said a hub is never a client; the T1 tests showed the
  incidental case.)*
- **G3. The inputs are richer than the wire.** `TopologyCandidate` needs, per neighbour, a path
  cost, a quality and a stability flag. `HelloFacts` carries capabilities, one node-wide
  `link_quality`, an optional segment and a bare list of `direct_neighbors` NodeIds. Nothing
  carries per-neighbour metrics.
- **G4. Nobody sees the whole network.** Hello facts reach only the other end of a control
  session. In a star the host hears each client, but a client never hears the other clients, and
  no node hears anything two hops away.
- **G5. Radio candidates are unauthenticated.** A nearby node is known first from its P6-002
  advertisement, which is a hint. Its identity is proven only after a PAN link and a pinned TLS
  session exist.
- **G6. The executor assumes one actor.** `NapTopologyOperator::observe_links` returns every link
  in the network and the operator connects and disconnects any of them. In the daemon a node can
  observe and change only the links it is an end of.
- **G7. Admission is local.** A host admits a client only with its own durable approval, a pinned
  key and a NAP admission ticket (`NapAdmissionLedger`). A second hub holds none of these for
  clients approved elsewhere.
- **G8. One role per network.** `MembershipRole` is `Host` or `Client`. A hub that is also a
  client of another hub cannot be recorded (P8-005 F5).

## Proposed design

### D1. Every node computes the same plan; no node commands another

There is no coordinator and no command message. Each node gathers the same origin-signed inputs
(D2), runs the same deterministic selection (D3), and changes only the links it is an end of (D4).
This extends P8-005 D1 ("link-state, never routes") to "inputs, never commands". A member cannot
order another to host, disconnect or move, and there is no coordinator to elect or lose. Views
that differ for a while are handled by D5 and the rebuild gate.

*Alternative considered:* the network creator computes the plan and sends role directives. That
is simpler to reason about, but losing the creator freezes the topology until an election
exists, and a directive is a new remote authority that P14 would have to bound. See open
question 1.

### D2. Inputs travel in the signed link-state record

The P8-005 `LinkState` record gains three bounded fields, signed with the rest:

```
capabilities: { adapter_usable, nap, panu, routing, ceiling, power_state }  // strict subset
candidates:   Vec<{ peer: NodeId, path_cost: u32, quality: Option<u8>, stable: bool }>  // ≤ 32
attachment:   { hosted_segment: Option<SegmentId>, uplink: Option<NodeId> }
```

`candidates` lists members this node can reach by radio, with the metrics it measured locally.
`attachment` lists the links it currently has. As in P8-005 D4 and in `select_nap_hubs` today, a
candidate edge counts only when both ends list each other. Each node then builds the same
`TopologyPolicyInputs` from the set of current, verified records. A candidate's identity is still
only a hint: a planned link becomes real only after PAN and the pinned TLS handshake succeed
(D6). A wrong hint therefore fails closed, as a failed join does today.

### D3. The selection connects the stars

Selection gains a second stage after `select_nap_hubs`. The hubs are joined into a tree through
**uplinks**: a hub attaches as a PANU client to one other hub. The tree is a minimum-cost
spanning tree over bilateral hub-to-hub candidate edges, with ties broken by NodeId. Every node
therefore computes the same tree, and each uplink uses one slot of the parent hub's ceiling.

Hubs with no candidate edge between them stay in separate **partitions**. Partitions are
reported and never bridged by guesswork. `NapSelection` gains an `uplinks` field, and
`diff_nap_topology` and `execute_nap_plan` accept a node that is both a hub and the client of one
uplink. A client still attaches to exactly one hub (the single-attachment policy stays).
Redundant links (a mesh rather than a tree) are out of scope for v1. The stage first removes
the incidental hub-as-client links of G2, so only deliberate, router-approved uplinks join stars.

### D4. Each node executes only its own part

A per-node operator projects the plan onto the local node:

- **as a hub:** admit exactly the clients and child hubs the plan assigns to it, through the
  existing admission ledger. Disconnect an assigned-away client only after the client's new link
  is up, or after the rebuild gate gives up waiting.
- **as a client or child hub:** connect PANU to the assigned hub and run the control session on
  that hub's `.1` address, as the join path does today. Leaving the old hub comes before the new
  link (break-before-make, because a client has one attachment). This is reported as an
  interruption, as `diff_nap_topology` already does.

`observe_links` returns only the local attachments. Every change is re-observed, as in
`execute_nap_plan`.

### D5. Both ends must agree before a link changes

A link is connected only while the hub's plan and the client's plan both contain it. It is
dropped by either end when that end's plan no longer contains it and the rebuild gate allows the
change. Until two views agree, nothing changes. The gate's proposal persistence is set to at least
two record refresh intervals (with P8-005's 20 s refresh, at least 45 s), so a view still
converging does not act. Each node also reports a digest of the inputs it used, so diagnostics
can show when two nodes disagree.

### D6. Admission at a hub the client was not approved by

This is the largest change to the security model. Today authorization binds to NetworkId, NodeId,
an independently confirmed SPKI SHA-256, a TLS 1.3 key proof, an exporter-bound Hello and current
durable approval *on this node*. For multi-hub, the proposal follows answer 1 of P8-005, "trust
chains through hosts":

- a host that approved a member locally issues an origin-signed `MemberVouch` record with the
  network, member, SPKI SHA-256, voucher, sequence and a bounded expiry, refreshed like
  `LinkState`;
- a hub admits a client it did not approve itself only with an unexpired vouch from a voucher
  whose own key the hub pinned directly or through an unexpired vouch chain. The chain is bounded
  in length and must end at a member the hub approved locally;
- a local `ForgetPeer` always overrides a vouch. A voucher's revocation stops the refresh and
  sends a signed withdrawal, so the vouch lapses within one expiry at the latest.

All other checks (the TLS key proof, the exporter-bound Hello, NetworkId) stay exactly as they
are. See open question 2.

### D7. Roles per network

As in P8-005 D7: membership schema v4 records, per network, at most one hosted segment and at most
one uplink, migrated from v3. Restart reconciliation (P6-009) and leave (P6-008, C-02) then act
per attachment. Leave tears down the uplink after the hosted segment. The maintainer's answer
gates this on the single-star role model passing hardware acceptance. See open question 3.

### D8. Addresses, control sessions and distribution

Each hub hosts its own segment, with a prefix from `SegmentIpv4Allocator` keyed by a SegmentId
derived from the network and the hub's NodeId. Every attachment, uplinks included, is an ordinary
client attachment with a control session to the hub's `.1:46071`. `LinkState` and `MemberVouch`
records are sent and relayed over those sessions as P8-005 D2 and D3 describe. Relays forward
records unchanged, with a per-origin rate limit.

### D9. Routing

Once links are up they appear in each node's `LinkState`. The P8-005 graph builder (S2), the
existing planner and the Linux route executor then compute and apply routes locally, and no route
ever crosses the wire. Every hub with an uplink is a transit node, and P8-005 answer 2 requires an
explicit, PolicyKit-gated router approval before a node is used as one. So D3 only builds uplinks
through hubs that carry a router approval. How that approval reaches every node is open question
4.

The approved T7b boundary is a new Linux network namespace per local BlueRoute network. The
route worker is the sole administrator of routes and attachments in that namespace. The
namespace starts without host routes or policy rules. Ownership is recorded in a runtime ledger
and confirmed against the kernel before deletion. An application must opt into the namespace
without networking administration privileges to use its routes. T7c will connect the verified PAN
attachments and forwarding lease to this boundary and provide explicit application access.

### D10. Loss, flapping and partial failure

- Each node keeps one `TopologyRebuildGate` for its local part of the plan.
- A hub is lost when its record expires, or when the local link to it drops and stays down for
  `HubLossTracker`'s confirmation interval. Recomputation then leaves it out, and a broken plan is
  replaced at once within the failure backoff (P9-006).
- An operation that fails stops the attempt, and the next one re-observes and replans
  (`execute_nap_plan`, `HubRecoveryRetryState`).
- Only the v4 attachments are durable. Everything else is rebuilt from observation after a
  restart.

## Required SPEC and threat-model changes (before code)

- **SPEC 14.4 and 14.5:** role selection is computed independently on every node from signed
  inputs, there are no topology commands, links change only when both ends agree, and the stars
  are joined by a spanning tree of uplinks.
- **SPEC status list:** replace "Topology distribution is designed, not built" once stage T5
  lands.
- **SPEC authorization invariant (if D6 is accepted):** "current durable approval" becomes
  "current durable approval on this node, or an unexpired, bounded vouch chain ending at one; a
  local revocation overrides any vouch".
- **P14-001:** add insider plan poisoning (false capabilities or candidates; bilateral
  confirmation limits it to colluding members, as P8-005 D4 accepts), forced churn by flipping
  claims (rebuild gate plus per-origin rate limit), a hub that refuses its assigned clients (the
  plan routes around it after the backoff), vouch forgery, replay and expiry, and chain length.
  Add each of these to the negative test list.

## Staged plan (each stage its own commit with CI)

1. **T0** Accept this document and the P8-005 S0 SPEC and threat-model edits.
2. **T1** Core, pure: connected selection with uplinks and partitions; diff and executor support
   for a hub with one uplink; the per-node projection of a plan. Table tests, including
   convergence when every node computes from the same inputs.
3. **T2** Protocol: P8-005 S1 plus the D2 fields and `MemberVouch`, with hostile and generated
   tests (as for P14-004). Still rejected on the wire.
4. **T3** Core, pure: verified records to `TopologyPolicyInputs` and `TopologyGraph`, with the
   bilateral rule, expiry and vouch-chain checks.
5. **T4** Membership schema v4 (gated by question 3) and vouched admission (gated by question 2).
6. **T5** Daemon, read-only: send and relay records, build the inputs, compute the plan and show
   it in diagnostics (proposed plan, partitions, input digest). No link changes.
7. **T6** Daemon, acting: the per-node operator, the rebuild gate and the executor, behind
   `experimental-join` and a default-off setting. Fake backends and private-bus stand-ins for
   BlueZ and NetworkManager.
8. **T7** Routes and forwarding (P8-005 S4 and S5), then hardware. A two-hub, three-node test
   (A hosts, B is a hub with an uplink to A, C is B's client) needs a third Linux machine with a
   NAP-capable adapter. The current rig has two machines.

## Open questions for the maintainer

1. **Decisions (D1):** every node computes the plan from the same signed inputs and acts only on
   its own links (recommended), or the network creator computes it and sends role directives?
2. **Admission across hubs (D6):** accept a client through an unexpired, bounded vouch chain from
   its approving host, with local revocation overriding (recommended)? Or require a local,
   PolicyKit-gated approval on every hub a client may attach to (strictest; every hub must be
   approved by hand for every client)?
3. **Schema v4 timing (D7):** your answer gated host-plus-uplink roles on the single-star role
   model passing hardware acceptance. One rig pair passed on 2026-12-11; multiple clients,
   reboots and NetworkManager restarts are unproven. Is that enough to start T4, or should T4
   wait for multi-client evidence? T1 to T3 do not depend on it.
4. **Router approval for uplinks (D9):** a hub with an uplink is a transit node. Should its router
   approval be (a) given on every node individually (strict, likely to leave partitions), or
   (b) given once by an approving host and carried network-wide like a vouch (recommended)?
5. **Order:** build the pure stages T1 to T3 now, alongside P8-005 S1 to S3, or wait?

## Maintainer answers (2026-12-14)

"We'll go with your recommendations. Build the pure stages."

1. **Decisions:** every node computes the plan from the same signed inputs and acts only on its
   own links. No coordinator and no role directives.
2. **Admission across hubs:** an unexpired, bounded vouch chain from the approving host admits a
   client; a local revocation overrides any vouch.
3. **Schema v4 timing:** answered later the same day ("We'll go with your recommendations"):
   build T4 in software now, but keep it switched off. It runs only in `experimental-join`
   builds, and real uplinks are not enabled until multi-client hardware evidence exists. One rig
   pair passing on 2026-12-11 is not treated as enough proof. T5 comes before T4.
4. **Router approval for uplinks:** given once by an approving host and carried network-wide
   like a vouch.
5. **Order:** build the pure stages T1 to T3 now. Under P8-005, S1 (the signed record) and S2
   (the graph builder) are built as part of T2 and T3. The wire keeps rejecting the new records
   until T5.

## Two hubs against real namespaces (2026-12-23, software)

`two_hub_namespace_tests` runs a host H, a member hub M (a client of H's segment and the hub of its
own) and a client C of M, each with its own real route worker and namespace and the others' signed
records. The real worker tick plans and applies the routes and M's forwarding; C connects to a
listener in H's namespace across M, and when H withdraws M's router approval the routes and M's
forwarding go within a few ticks. Carriers are bridges and veth pairs: no Bluetooth, no
NetworkManager, no daemon process.

**Finding, decided 2026-12-23:** the test only passes when C also approves H directly. With C
approving only its hub M, C never treats M as a router: the router flag reaches C as H's vouch for
M, but a voucher admitted only through the member itself never counts (the rule that stops a
member making itself a router with a second key), and H is admitted at C only through M. So C has
no route to H's segment, although H and M both route correctly. A joined client enrols only the
host it joined, which for C is M.

**Decision (maintainer, 2026-12-23):** a client of a member hub that should route beyond its hub
enrols the approving host's key itself, the same independent confirmation it gave its own host
(`peer enroll`). Nothing is added to the join, no key becomes trusted without that confirmation, and
the vouch rules do not change. The code has no notion of a network creator, and a join that carried
one would trust a key the client did not confirm, so that was rejected. Until a client has enrolled
the approving host, it relies on its hub and reaches only that hub's segment.

## Out of scope

Internet gateway and default routes (P18), IPv6 (P19), Babel or other routing daemons (P8-009),
a client attached to two hubs, and redundant (mesh) links between hubs.
