# Handoff to Codex, 2026-12-15 (updated 2026-12-18)

State of BlueRoute at the point work moved from Claude Code to Codex, and what remains. This is a
snapshot. [TODO.md](TODO.md) stays the authoritative backlog and [SPEC.md](SPEC.md) the
architecture; prefer the code and later dated evidence where they disagree with this file.

## Read first

1. [CLAUDE.md](../CLAUDE.md): build, required checks, architecture and security rules. It applies
   to any agent.
2. [P9-004 multi-hub design](P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md) and
   [P8-005 topology distribution](P8-005-TOPOLOGY-DISTRIBUTION.md): the accepted design for the
   work in progress, including the maintainer's answers.
3. The P9-004 section of [TODO.md](TODO.md): dated, stage-by-stage notes on what is built.
4. The RIG register in [CODE_REVIEW_REMEDIATION_TODO.md](CODE_REVIEW_REMEDIATION_TODO.md): defects
   found on hardware and how each was closed.
5. On the maintainer's machine only: `tmp/rig/HANDOFF-LOCAL.md` (git-ignored) has rig access and
   the safety rules for the two physical machines. **Read it before touching hardware.**

## Current state

### Works, with evidence on one adapter pair

- Single-star networking behind the `experimental-join` feature: create, authenticated join with a
  NodeId-derived client address, IP traffic (about 1.6 Mbit/s TCP, about 32 ms ping), leave and
  rejoin, reconnect after a client daemon restart, a `bluetoothd` restart and a 20 s link block,
  and recovery after a host daemon restart.
- Latest hardware evidence:
  [rig re-test 2026-12-15](P9-004-RIG-RETEST-EVIDENCE-2026-12-15.md).
- One pair of Intel-based Linux machines is not general support. Production JoinNetwork remains
  closed until the maintainer opens it.

### Built in software, switched off by default

Multi-hub topology (P9-004 T1 to T6). It needs `experimental-join`, `BLUEROUTE_TOPOLOGY_RECORDS=1`
and, for any acting, `BLUEROUTE_TOPOLOGY_ACT=1`. It includes signed topology records and vouches,
router approval, plan computation, per-hub addressing, a second-hub runtime, client re-targeting,
plan-based session admission (SPEC invariant 19), and private-bus BlueZ stand-in tests.

On hardware, only the two-machine subset has run with acting on (records, proposal, admission,
restarts, leave). **No member hub and no client move between hubs has ever run on radios**: that
needs a third Linux machine with a NAP-capable adapter.

### Landed since the first version of this file (updated 2026-12-18)

All of these are on `master` with CI green on the head, `d7c2e8e` (run 50267428110):

- `bb75002`: RIG-32/RIG-33. Durable authorization waits up to 1 s for the peer approval lock.
- `f438348`: T7a, the pure route planner.
- `ecab54d`: planned routes bound to local attachments; the shared route executor refuses an upsert
  that overlaps a foreign IPv4 prefix.
- `b016a70`: the isolated IPv4 route writer and MACVLAN attachments in a private network
  namespace, plus the `nix` crate (`sched` feature) for `unshare` and `setns`. The maintainer
  approved this dependency on 2026-12-18. Do not add another without asking.
- `3ea6dd9`: NetworkManager can hold an owned PANU profile as a layer 2 carrier with no IPv4 lease.
- `d7c2e8e`: the daemon's route owner and route tick, the forwarding policy, and a fix so a member
  hub signs its uplink on the upstream segment (before, the graph could never confirm it).

CI now runs four tests inside a private user and network namespace, after a step that relaxes
Ubuntu's restriction on unprivileged user namespaces. They passed on GitHub's runner.

One untracked file, `docs/BLUEMAN-PAIRING-POPUP-2026-12-15.md`, is unrelated to T7 (a note on a
repeating Bluetooth pairing popup). Commit it separately or leave it.

## What still needs to be done

### 1. T7, routing between hubs (the active task)

Routes are never sent between nodes: each node computes its own from the verified records
(design D9). The accepted boundary is a **private network namespace per local BlueRoute network**
(SPEC, "Experimental cross-star IPv4 route writes"; design doc, T7b boundary): one worker owns it,
the host namespace gets no topology routes or rules, and an application must opt into the
namespace without network-administration privileges. The TODO says the maintainer chose this; if
in doubt, confirm it before building more on it.

Why a namespace: NetworkManager offers no atomic, foreign-inclusive route ownership check, and
Linux 6.12 keeps Bluetooth sockets in the initial namespace. So the BlueZ and NetworkManager links
stay in the host namespace as layer 2 carriers, each carrier gets one MACVLAN in the routing
namespace, and the planned IPv4 address lives on that MACVLAN. The worker creates bound control
sockets there and hands the descriptors to the existing TLS workers. IPvlan L2 did not carry
transit traffic; MACVLAN did.

| Stage | Work | State |
|---|---|---|
| T7a | Pure planner: `plan_segment_routes`, `segment_forwarding`, `forwarding_segments` | Done |
| T7b | Linux side: projection onto attachments, the isolated route writer, MACVLAN attachments | Done in software; four kernel tests in CI |
| T7c | Daemon wiring | Partly done: the worker and tick exist (`apps/daemon/src/topology_route_worker.rs`, `topology_routes.rs`) but **nothing constructs the worker**. See below |
| T7d | Hardware | Not started; needs a third NAP-capable machine |

What T7c still needs:

1. **Own the worker.** Done in part (2026-12-18): `topology_route_owner.rs` starts one worker per
   current network and stops it when the network changes or goes, behind `experimental-join`,
   `BLUEROUTE_TOPOLOGY_RECORDS=1`, `BLUEROUTE_TOPOLOGY_ACT=1` and a new
   `BLUEROUTE_TOPOLOGY_ROUTES=1`. What is left: leave must wait for the worker's teardown result
   (`TopologyRouteWorker::stop`) instead of the supervisor noticing within 5 s, and anything that
   fails must still withdraw routes and forwarding. `RouteOwner::current` is the handle the
   attachment code will use.
2. **Live attachments.** Today the TLS listener and the reconnector bind addresses that
   NetworkManager puts on the host-namespace profile or bridge. For a routed network they must
   instead use `connect_owned_panu_carrier` (client) and `PanCarrier::observe_bridge` (host), give
   the planned address to the worker's MACVLAN, and take listeners and dials from
   `bind_guarded_control_listener` and `dial_control`. This changes address and session ownership
   on join, restore, reconnect and leave, so each needs its own failure and restart tests.
   Slices 1 (the host seam, `host_addressing.rs`), 2 (the dial split) and 3a (the client
   transport, `isolated_control.rs`), 3b-1 (the uplink logic, `client_isolated.rs`, and the
   reconciler hooks) and 3b-2 (the system client runtime and the join runtime branch on routes
   mode: a carrier connect with IP off, `IsolatedClient::attach` on the hub's segment, the
   worker's transport, and detach before the carrier goes on leave, release and cleanup) are
   written, and so is 4a (`RouteOwner::ensure` and `stop_network` behind the `RouteWorkers`
   trait, `topology_route_owner.rs`) and 4b (the host and client runtimes call `ensure` before they
   mutate and `release` after everything else is gone, and `main.rs` builds the mode through
   `RoutesMode`, `routes_mode.rs`), and 4c (a start-up report and refusal for a host address left on
   its bridge from the default mode), and slice 5 (`routes_namespace_tests.rs`: both ends, a killed
   daemon and a replaced carrier against the real kernel in a private namespace). T7c is
   software complete; T7d, the hardware test, is next.
   None of 3b-2 or 4b has run against a real NetworkManager, BlueZ or kernel; only fakes.
   The design, rules, failure cases and five slices are in
   [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md); read it first, and note that
   it asks the maintainer to accept that normal programs cannot reach a routed network.
3. **Application entry point** into the namespace, unprivileged. Not designed yet.
4. **Not yet examined:** `rp_filter` in the namespace, return paths, and what a router does with
   traffic for a segment that has just lost its hub.
5. **Small cleanup:** the route worker logs with `eprintln!`; the rest of the daemon logs JSON.

Do not wire in the older `desired_node_routes` or `desired_ipv4_forwarding`. They work from
capability claims and do not check router approval; T7a's functions do. `desired_host_routes` in
`single_star.rs` stays empty on purpose, because cross-star routes never go on host profiles.

Hardware: MACVLAN over Bluetooth BNEP has never been run. Linux's BNEP code handles full Ethernet
headers, but that is a reading of the source, not evidence. The first radio test of this design
should be small: one carrier, one MACVLAN, ping across it, before any router.

### 2. Smaller open items

- **RIG-32 / RIG-33 hardware re-test.** Fixed in software; each was seen once and is
  timing-dependent. Fold into the next rig session.
- **RIG-33 remainder.** A client cannot tell a transient refusal by its host from a key mismatch,
  so another transient refusal would still stop the client at `needs_attention` without a retry.
- **Start-up log noise.** With acting on, the member actuator logs a failed tick every 5 s for
  about 20 s after start, until the hub's radio hint arrives. Harmless.
- **NAP admission ledger.** Read the T6d3a to T6d3d notes in TODO.md for exactly what
  `NetworkNapAdmission` does and does not enforce before relying on it.

### 3. Hardware and qualification

See [HARDWARE_ACCEPTANCE_BACKLOG.md](HARDWARE_ACCEPTANCE_BACKLOG.md). The large items: multiple
simultaneous clients (P1-006, P16-002), real range loss and suspend/resume (P1-007, P13-005),
NetworkManager restart with live roles (P13-003), routed two-hop and cross-star traffic (P8-006,
P8-007, P16-003), a second hardware class (P1-009), and clean packaged two-node acceptance
(P16-001). CR-QUALIFY-06 and CR-QUALIFY-08 are also open.

### 4. Toward v1

Nearby-network join workflow in the desktop app (P12-006), the decision to open production join
(P6-004, maintainer's call), support matrix (P17-005), user docs (P17-001 to P17-004) and the
release gate (P17-006). [TODO_CONSOLIDATED.md](TODO_CONSOLIDATED.md) has the per-task list.
Internet sharing (P18) stays off for v1; P19 is deferred.

## How work has been done here

- One backlog item at a time. Report, propose the next item, and wait for the maintainer's go.
- Commit directly to `master` with Conventional Commits and a task scope. **The commit-msg hook
  rejects `Co-Authored-By` lines.** Never commit `.serena/`, `.agents/`, `.codex/` or `AGENTS.md`;
  use `git add -u` plus explicit paths for new files.
- Before each commit: `cargo fmt --all` and all required checks. On the maintainer's machine
  `bash tmp/fullcheck.sh > tmp/fullcheck.out` runs them all, including every private-bus test
  (34 `OK` lines and no `FAIL` is a pass). `queue_saturation` has flaked once and passed alone.
- After pushing, verify CI on the exact head: `gh run list --commit <full 40-character SHA>`. A new
  push cancels an in-progress run, so let the previous run finish first.
- For safety-relevant changes, the practice has been to break the code deliberately ("sabotage")
  and confirm the new test fails, and to say so in the TODO note.
- The repository's docs and code carry no real MAC addresses, hostnames, LAN addresses, serials,
  node IDs or key fingerprints. Check each diff for them before committing.
- Use the repo's git-ignored `tmp/` for temporary files (`/tmp` is a small partition). **Never
  delete `tmp/`**: it holds the rig key and evidence. The disk is tight; a full suite grows
  `target/` by about 25 GB, and `cargo clean` is approved when space is low.
