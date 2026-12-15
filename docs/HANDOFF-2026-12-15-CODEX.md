# Handoff to Codex, 2026-12-15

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

### Work in flight at handoff

- `bb75002` (RIG-32/RIG-33: durable authorization waits up to 1 s for the peer approval lock, plus
  a diagnostics heading fix) was pushed, with CI run 49671181674 in progress. Check that it passed.
- **T7a**, the pure route planner (`crates/blueroute-core/src/segment_routes.rs`, its exports in
  `lib.rs`, a `pub(crate)` on `hub_addressing::overlap`, and the T7 notes in TODO.md), was written
  and unit-tested, with the full local suite running when this file was written. It is meant to
  land in the same push as this file.
  - If `git log` shows a T7a commit: verify CI on that head.
  - If `git status` still shows `segment_routes.rs` untracked: the suite did not finish or did not
    pass. Run the required checks, fix anything, then commit and push it.

## What still needs to be done

### 1. T7, routing between hubs (the active task)

The maintainer approved starting this. Routes are never sent between nodes: each node computes its
own from the verified records (design D9).

| Stage | Work | State |
|---|---|---|
| T7a | Pure planner: `plan_segment_routes`, `segment_forwarding` | Written; see "in flight". Nothing calls it yet |
| T7b | Linux side: bind each `SegmentRoute` to a prefix, next-hop IPv4 and interface; apply and withdraw on BlueRoute-owned profiles only | Not started |
| T7c | Daemon wiring behind the acting switch: reconcile routes and the forwarding lease each tick; remove both on leave, on loss of router approval and when acting is off | Not started |
| T7d | Real kernel routing test (network namespaces where CI allows), then hardware | Not started; hardware needs a third machine |

Pointers for T7b and T7c:

- Reuse what exists: `crates/blueroute-linux/src/route_projection.rs`, `route_reconciliation.rs`,
  `route_executor.rs`, `forwarding.rs` (the lease) and `forwarding_reconciliation.rs`.
- `LinuxOwnedRouteOperator` has only a fake implementation. The NetworkManager backend has
  `routes` / `ensure_route` / `remove_route` over owned profiles. Check that the executor's
  requirement for a complete, foreign-inclusive observation is really met before joining the two:
  `routes()` returns owned routes only.
- `desired_host_routes` in `apps/daemon/src/single_star.rs` returns nothing today, and the running
  host check removes owned routes it does not want. It has to learn about T7 routes or it will
  delete them.
- Reports come from `TopologyExchange::current_reports`; build the graph with
  `build_reported_topology`. Router approvals are computed by the private
  `TopologyExchange::routers`.
- Next-hop addresses are deterministic: `hub_address` and `client_address` in
  `crates/blueroute-core/src/hub_addressing.rs`. The bootstrap star's host address comes from
  `Ipv4StarAddressPlan` (see `star_addresses`).
- The older `desired_node_routes` and `desired_ipv4_forwarding` work from node capabilities and do
  not check router approval. T7a's functions do; do not wire the older ones in instead.
- Not yet examined: return paths, `rp_filter`, and host firewall `FORWARD` policy on a router.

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
