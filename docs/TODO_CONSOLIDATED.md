# BlueRoute consolidated implementation and acceptance backlog

**Review baseline** · 2026-12-12 · `050cb4a2469eb6af8154ad4fc06c8d8975f58b48`  
**Reconciled against** · 2026-12-12 · `af56171` (C-03 reconciliation; see [the evidence
record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-reconciliation-evidence))  
**Updated** · 2026-12-13 (CCR-R3-05): the 11 task statuses that the
[original-task comparison](CCR-R3-03-ORIGINAL-TASK-COMPARISON.md) found different, the BR-04
boxes, the P7-006 closure contract and the installed-checks note. Each change is marked
"*(2026-12-13, CCR-R3-05)*" and keeps the earlier text before "Later:"

**Role.** This file is a review summary: the findings from the December review (BR-01..BR-06), the
qualification gates, and a one-row-per-task cross-reference to the original register. It is not the
authoritative status register. [TODO.md](TODO.md) holds the detailed task status, subtasks,
acceptance clauses and dated results, and wins wherever the two differ. Dated evidence (for
example [BR-RIG-EVIDENCE-2026-12-12.md](BR-RIG-EVIDENCE-2026-12-12.md)) holds what a run actually
exercised. Findings and tasks keep their original IDs and recorded outcomes. The text under "Status
at af56171" lines, the 2026-12-12 rows and the text marked CCR-R3-05 reflects later commits. Everything else still describes
the `050cb4a` baseline and is historical until a later line says otherwise.

Companion to the [consolidated specification](SPEC_CONSOLIDATED.md). The [original backlog](TODO.md)
keeps its P0–P19 IDs, full acceptance clauses and dated results. The [original remediation
register](CODE_REVIEW_REMEDIATION_TODO.md) and follow-ups remain the records for earlier work. New
entries reuse the six finding IDs from the December review. No original completion claims are
changed by this consolidation.

**Verified** means the stated scope has implementation and adequate evidence. **Partial** means the
scope has supporting work with specific criteria still open. **Recheck** means reviewed behavior
contradicts a required condition or current claim. **Open** means the necessary implementation or
acceptance is still outstanding. **Deferred** means planned work beyond the current local-network
scope. A software check, isolated system test, and physical test each establish their own result.
Qualify the exact release candidate and preserve the scope of earlier evidence.

## Order of work

*Historical plan written at `050cb4a`. Current state of each finding is in its "Status at
af56171" line below.*

1. Fix the six reviewed issues and rerun affected software and lifecycle tests. BR-01, BR-03, BR-04
   and BR-06 have independent software paths. Resolve BR-02's cleanup boundary before qualifying
   foreign-state preservation.
2. Complete the remaining single-star and installed-system checks as equipment becomes available.
   Keep default join off pending P6-004's documented acceptance and maintainer decision. Prototype
   distinct client address allocation and test multi-client handling in software while physical
   qualification is pending.
3. Finish production-facing join in the shared daemon, CLI and graphical workflow. Qualify the
   packaged two-node workflow, recovery and usability. Keep the join decision, UI readiness and
   broader v1 release gate explicit.
4. Reconcile the accepted P8-005 design timing against the scoped experimental two-node evidence.
   Review trust/wire requirements for routed networking before enabling accepted link-state
   messages. Then integrate graph observation, owned routes, forwarding and automatic topology
   recovery in that order, with simulated and physical acceptance.
5. Complete the hardware support, security, diagnostics, documentation and package gates for v1.
   Keep Internet sharing and other optional enhancements separate.

## Findings to resolve

### BR-01 — Preserve the TUI's trailing refresh

**Status at af56171** · Software fix landed in `a803616` (`apps/tui/src/app.rs`,
`apps/tui/src/main.rs`): one trailing TUI read is kept when a signal lands during a read. The boxes
below keep their original wording; the TUI unit coverage is part of that commit, and the review's
broker/private-bus rerun on the exact candidate is still to be recorded.

**Affected** · CR-F1-07, CR-F2-04, CR-INTEGRATION-02/03, P11-001 and P11-002.

- [ ] Preserve one pending refresh when an owner or change signal arrives during a TUI snapshot
      read. Start one trailing read when that read completes, including an initial load and an owner
      replacement. Retire obsolete results or visibly mark them stale when appropriate.
- [ ] Reproduce the event and read-completion order through the TUI application/loader boundary.
      Show that a final signal refreshes the rendered snapshot and that bursts coalesce without
      parallel loads. Cover a retained disconnected view and the return of a compatible owner. Keep
      private-broker watcher tests green.

The December review reproduced the dropped reread in the TUI application state. The private-broker
watcher passes at the signal boundary. [Application request and signal
handling](../apps/tui/src/app.rs) · [TUI loop](../apps/tui/src/main.rs) · [Desktop
coalescing](../apps/desktop/ui/src/useDaemon.ts)

### BR-02 — Verify host teardown scope and preserve foreign Bluetooth state

**Status at af56171** · Bridge ownership recheck landed in `1363700`
(`apps/daemon/src/client_leave.rs`, `apps/daemon/src/single_star.rs`): the exact bridge is
re-observed as this network's own before any client is disconnected. Maintainer decision
(2026-12-12, accepted in `b1ee6a5`): a leaving host (and package removal) may disconnect the whole
Bluetooth device of each client proven attached to its owned bridge, which also drops that peer's
other profiles; BlueZ has no per-session NAP disconnect. Other devices and every link to a third
device stay protected. [Decision](CR-F5-REMOVAL-CLEANUP.md). **Still open:** the physical
comparison with an unrelated PANU link to a third device, the other unrun physical conditions in
the last box, and verification of both live leave and package cleanup in their roles. The second
box is answered by the decision for the same-peer profile effect only; it does not widen what may
be disconnected.

**Affected** · CR-F5-04/09/12, CR-QUALIFY-06, RIG-02, P6-008, P15-005 and P17-006.

- [ ] Re-observe current ownership of the exact host bridge before disconnecting its clients. Refuse
      ambiguous replacements. Test an old runtime handle after an identically named foreign bridge
      is substituted, with no disconnect dispatched against that bridge.
- [ ] Resolve the BlueZ whole-device fallback against the ownership requirement. The existing system
      design records that kernel-only teardown left a channel open and that `Device1.Disconnect`
      drops every profile for that device. Verify an approach that preserves unrelated profiles, or
      bring any necessary product tradeoff to the maintainer before treating it as accepted
      behavior.
- [ ] Keep the bridge and client evidence until disappearance is verified after a successful
      disconnect. Cover an unsuccessful disconnect, a detach during cleanup, retry after
      interruption, and continued independent safe cleanup.
- [ ] Run isolated package regressions and a designated rig comparison for an unrelated PANU link to
      a third device and a foreign Bluetooth profile on the same peer. Record before/after kernel,
      BlueZ and NetworkManager observations. Verify both live leave and package cleanup in their
      applicable roles.

[Removal ownership design](CR-F5-REMOVAL-CLEANUP.md) · [Active host
teardown](../apps/daemon/src/single_star.rs) · [Part B
evidence](CR-QUALIFY-B-EVIDENCE-2026-12-11.md)

### BR-03 — Recover a failed advertisement after NAP repair

**Status at af56171** · Advertisement retry landed in `13d185b`
(`apps/daemon/src/single_star.rs`). The consolidated remediation finding C-01 shows a remaining
defect at its recovery boundary: a repeated removal of an already absent local D-Bus interface
returns `InterfaceNotFound` and ends repair before the advertisement is registered again.

**Status at fc324c3 (2026-12-12)** · C-01 fixed in `3e578b9`. Tests: the real backend on a
private bus (`advertisement_lifecycle.rs`), the daemon repair entry point with the real backend
(`single_star::repair_bus_tests`), real cleanup failures and Degraded-until-repaired health
(`bfd3800`). The C-01 tests fail with the reviewed behaviour restored. Rig: adapter unbound and
rebound on the host, repair in about 2 s without a restart, rediscovered and joined from the
other computer, wired and Wi-Fi links untouched
([record](BR-RIG-EVIDENCE-2026-12-12.md#c-01-advertisement-repair-after-the-adapter-goes-away-br-03-test-4-ccr-qualify-02-passed)).
Remaining: qualification on the release candidate (CCR-VALIDATE).
[C-01](CODE_REVIEW_CONSOLIDATED_REMEDIATION_SPEC.md#finding-register)

**Status at 6151bd1 (2026-12-12)** · CCR-VALIDATE passed on the candidate `6151bd1`, which
includes the C-01 tests above. The physical adapter repair was run at `8512c66` and not repeated
on `6151bd1`; the repair path's later changes are a health-check refactor and tests (`bfd3800`,
`fc324c3`). The candidate's two-machine checks are in the
[rig record](BR-RIG-EVIDENCE-2026-12-12.md#ccr-qualify-01-and--03-the-rig-candidate-6151bd1-2026-12-12-evening).

**2026-12-13** · The physical adapter repair was repeated on `b227d5e`, which also carries the
P13-004 change to the stop calls: it passed three times, with rediscovery, join, traffic and host
close ([record](BR-RIG-EVIDENCE-2026-12-12.md#adapter-repair-on-b227d5e-and-p6-012-with-the-other-controller-scanning-2026-12-13)).

**Affected** · P6-002, P6-009, P13-001/002/004 and RIG-26.

- [x] Give advertisement recovery its own proof or retry state, or unwind the new NAP when
      activation of the advertisement fails. Healthy requires the complete current hosting state.
- [x] Inject an advertisement failure after NAP registration returns successfully on the same BlueZ
      owner and adapter path. Observe a further repair and restoration of discoverability. Cover
      restart/adapter return and confirm ownership and unrelated network settings remain intact.
      Record second-device discovery during the applicable physical recovery run.

[Running host repair](../apps/daemon/src/single_star.rs) · [Advertisement
registration](../crates/blueroute-linux/src/network_discovery.rs) · [Recorded adapter
recovery](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md)

### BR-04 — Redact complete identifiers in support bundles

**Status at af56171** · Software fix landed in `9d499ec`
(`crates/blueroute-protocol/src/support_bundle.rs`): complete typed identifiers are matched before
display names. Boxes keep their original wording; qualification on the exact candidate is still to
be recorded. *Later (2026-12-13, CCR-R3-05): both boxes met in software. The regressions in
`support_bundle.rs` cover every listed case and ran in the CCR-VALIDATE candidate `6151bd1`; the
CLI, TUI and desktop all write through the shared `blueroute_client::support_bundle`, whose test
keeps new files private and never overwrites.*

**Affected** · P13-009, RV-04 and RV-06.

- [x] Match and pseudonymize complete typed identifiers before a name can consume a substring.
      Preserve consistent replacements across structured fields and free text while keeping intended
      diagnostic information.
- [x] Add a regression for a valid display name matching a NodeId prefix. Cover equivalent
      fingerprint and MAC cases, separated long addresses, identifier prefixes, normal named fields,
      and free text. Verify preservation of ordinary versions and the shared output for CLI, TUI and
      desktop. Keep new-file permissions and no-overwrite behavior.

The December review reproduced a visible NodeId suffix using a synthetic bundle. [Protocol
redactor](../crates/blueroute-protocol/src/support_bundle.rs) · [Shared
export](../crates/blueroute-client/src/support_bundle.rs)

### BR-05 — Reconcile current summaries and repository policy

**Status at af56171** · `1d14f2f` corrected the package and spec wording that called the TUI
read-only and recorded Part B status. Remaining items, with the discrepancies found by C-03, are in
[the evidence record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-reconciliation-evidence).
The unsafe-Rust/BNEP policy discrepancy stays open: the workspace denies `unsafe_code`, CI allows
exactly the two BNEP `ioctl` exceptions in `bnep.rs`, and `CLAUDE.md` states the exception, but
no tracked policy document other than `CLAUDE.md` does. Closure vocabulary was reconciled after
C-02 (C-03-05, 2026-12-12; see the evidence record).

**Affected** · CR-F7, CR-QUALIFY-08, CR-CLOSEOUT-02/04, P0-003, P15-001, P17-001/003 and the support
matrix.

- [ ] Reconcile the read-only TUI wording with the later authorized create, leave, retry and rename
      decision. Check the package description, architecture and remediation summaries, guides, and
      per-interface command availability.
- [ ] Align the no-agent administrator fallback across the authorization guide, user guide,
      troubleshooting and frontend guidance. Confirm the exact installed behavior before making a
      new local, remote or SSH authorization claim.
- [ ] Update the current-status references for the Part A rerun, both observed Part B cleanup roles
      and B2 results. Keep third-device preservation and expanded qualification open. Record
      December feature-on join evidence in the ADR and support/qualification summaries, with the
      default gate still closed. Keep historical run records dated.
- [ ] Reconcile the repository prohibition on unsafe Rust with the two BNEP ioctl exceptions
      explicitly checked in CI. Keep the discrepancy visible until the implementation or documented
      policy resolves it.
- [ ] Compare source, package metadata and user-facing docs on the candidate. Verify local links and
      the status authority for original and review tasks.

[TUI decision](TODO.md#p11-003--implement-networks-screen) · [Core package
description](../packaging/debian/control.in) · [Authorization policy](P5-007-AUTHORIZATION.md) · [CI
BNEP check](../.github/workflows/ci.yml)

### BR-06 — Keep uncertain joined-client leave retryable

**Status at af56171** · Strict client leave landed in `7d944a4` (`apps/daemon/src/client_leave.rs`,
`join_network.rs`, `lib.rs`): the ownership proof is deleted and `NotMember` committed only once
the link is observed absent or disconnected and then observed gone. Maintainer decision
(2026-12-12, `d800003`): for a joined client's leave, BlueZ having no object for the host device
(unpaired, or its adapter gone) and BlueZ listing no adapter at all both count as the link being
gone. Package removal and host cleanup keep the separate, stricter unresolved-proof rule (FU-04):
a missing device object stays inconclusive there and cleanup fails and retries.
[Decision](P6-004-JOIN-ORCHESTRATION.md). **Still open:** the restart, corrupt-record and partial
NetworkManager cases in the second box on the candidate.

**Affected** · P6-008, P6-009 and RIG-25, using the unresolved-cleanup rule established by FU-04.

- [ ] Require evidence sufficient to observe an attachment or determine it is absent before deleting
      the ownership proof and committing `NotMember`. A missing or corrupt client record and absent
      in-memory attachment must fail visibly unless equivalent proof is available. Retain membership
      and artifacts required for retry. Keep host leave and a genuinely completed client leave
      working.
- [ ] Cover restart with no retained handle and missing, corrupt or stale host hint. Verify no
      cleanup success on inconclusive Bluetooth observations, including partially missing
      NetworkManager state. Cover the proven-absent and successfully-disconnected cases, repeated
      leave, failure after a partial teardown, and the difference between an unavailable service and
      a conclusively absent attachment.

[Joined-client leave](../apps/daemon/src/join_network.rs) · [Observation-based resource
cleanup](../apps/daemon/src/client_leave.rs) · [Package removal
boundary](../apps/daemon/src/removal.rs)

## Qualification gates

### Default join and the first useful milestone

- [ ] Confirm the production join decision under P6-004. Keep `experimental-join` default-off while
      evidence and the decision remain open. Require fresh pin/approval checks and meaningful
      negative cases on the candidate.
- [ ] Run host and client reboots, NetworkManager restart on both roles, remaining combined
      daemon/backend restart cases, and unattended recovery. Preserve authorization and ownership
      after recovery. Compare scoped support results with the exact current retry policy.
- [ ] Confirm ordinary IP traffic over the intended PAN interfaces with alternate paths isolated.
      Run ping, SSH, bidirectional integrity-checked TCP, UDP with loss/sequence reporting, and name
      resolution as a separate observation. Record sustained bidirectional load, session behavior,
      range and recovery. Check repeat create/join/leave without resource accumulation.
- [ ] Qualify multiple attached clients, unique leases, concurrent traffic, leave/rejoin,
      authenticated control counts versus observed radio counts, and conservative
      controller-specific limits. Include a representative alternate adapter and a client-only
      configuration.
- [ ] Complete the two-node packaged desktop workflow from create/discover/trust/join to leave.
      Verify UI-independent traffic and automatic refresh from an already open desktop or TUI,
      including a change during a pending read. Verify keyboard completion and actionable failure
      states.

[Experimental join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md) · [Hardware acceptance
scenarios](HARDWARE_ACCEPTANCE_BACKLOG.md) · [Traffic procedure](P6-006-APPLICATION-TRAFFIC.md)

### Installed cleanup and recovery

- [ ] Close BR-02 and BR-06 (software fixes and the 2026-12-12 decisions are recorded above; the
      physical third-device and foreign-profile comparisons remain). Keep maintenance fail-closed
      for unresolved roles, an orphaned client record, an ambiguous link, a missing host device
      object, and partial backend availability. The lenient missing-device/no-adapter proof applies
      only to a joined client's own leave.
- [ ] Requalify the affected lifecycle on a named candidate. Part A passed on the November VM rerun.
      Part B covered a plain NAP client, a joined client, and B2 on the December rig. The foreign
      third-device and foreign-profile comparisons remain open. *Later (2026-12-13, CCR-R3-05):
      installed checks on the rig's client machine at `6151bd1` (upgrade, removal with a committed
      but unfinished host leave, abort on an unreadable closing record, reinstall, purge); the
      CCR-R1-06 removal change has no installed run yet. See the
      [Part A/B comparison](CCR-R3-04-PART-AB-COMPARISON.md).*
- [ ] Record identity/membership retention on ordinary remove, verified cleanup before purge, abort
      recovery, reinstall, and no unintended cleanup on upgrade or restart. Check address, bridge,
      profile, route, forwarding baseline, and Bluetooth observations independently where
      applicable. Compare unchanged foreign and default state.

[Qualification procedure](CR-QUALIFY-PROCEDURE.md) · [Part A
rerun](CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md) · [Part B
evidence](CR-QUALIFY-B-EVIDENCE-2026-12-11.md)

### Routed topology and release

- [ ] Review P8-005 specification and threat-model changes before accepting link-state on the wire.
      Prove origin and current approval, bilateral links, bounded expiry/withdrawal, explicit
      transit authorization and durable migration. Exercise negative cases and inspect a read-only
      runtime graph before allowing kernel mutation.
- [ ] Qualify owned route and forwarding reconciliation in deterministic tests and isolated Linux
      where possible. Then route ordinary TCP/UDP across separate physical Bluetooth PAN segments,
      document hop performance and confirm recovery after a hub is lost, including unreachability
      without an alternative.
- [ ] Finish P16 tests for clean install, network persistence, concurrent clients, lost range,
      daemon and backend restart, adapter and suspend/resume, representative
      CPU/memory/scan/transfer cost, heterogeneous roles and client-only participation.
- [ ] Publish P17 documentation and a support matrix identifying tested distributions, version
      ranges, controllers, observed limits and unsupported combinations. Complete security review of
      enabled features, including live PolicyKit flows under intended local and remote sessions.
- [ ] Recheck the exact candidate through the pinned workspace/frontend checks, private-broker
      tests, package builds and isolated upgrade/removal tests. Record source SHA, package hashes,
      CI and physical evidence links. Keep P17-006 open while any required condition remains.
      Confirm Internet sharing stays disabled.

[Routing design](P8-005-TOPOLOGY-DISTRIBUTION.md) · [Threat model](P14-001-THREAT-MODEL.md) ·
[Development checks](DEVELOPMENT.md) · [Support matrix draft](P17-005-SUPPORT-MATRIX-DRAFT.md)

## Previous review work

Earlier software fixes have their own regression and validation records. The two-node reports
advance specific installed and physical cases. BR-01, BR-02, BR-03, and BR-05 reopen or extend
affected acceptance claims without invalidating the software fixes that still pass.

| Work | Current disposition | Detailed record |
| --- | --- | --- |
| CR-BASE | Baseline findings, regression evidence and fixture scope recorded. Keep source SHAs and deliberate negative controls traceable. | [Original remediation evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md) |
| CR-F8 | Owner-bound request/version checks and no replay are verified in broker tests. Later owner-period and queue cases remain part of the contract. | [Owner-bound operations](CODE_REVIEW_REMEDIATION_TODO.md#cr-f8--bind-commands-and-versions-to-one-owner) |
| CR-F2, CR-F1 | Owner loss and daemon publication work at the shared watcher/producer boundaries. TUI snapshot convergence requires BR-01. | [Owner loss and publication](CODE_REVIEW_REMEDIATION_TODO.md#cr-f2--detect-owner-loss-and-reconnect-observers) |
| CR-F3, CR-F4, CR-F6 | Graph mutation and qualified capability/React effect regressions pass. BR-03 concerns the separate running-host repair path. | [Remediation evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md) |
| CR-F5 | Software and isolated dpkg checks pass in documented cases. Bridge recheck, the whole-device same-peer decision and strict client leave are recorded under BR-02 and BR-06. Third-device and foreign-profile qualification remain. | [Cleanup contract](CR-F5-REMOVAL-CLEANUP.md) |
| CR-F7 | Recheck current source, docs and package descriptions. | [BR-05](#br-05--reconcile-current-summaries-and-repository-policy) |
| CR-INTEGRATION, CR-VALIDATE | Exact review baseline CI and local Rust, frontend, broker, Python socket and isolated package checks passed. Add the missing regressions through actual boundaries and rerun the candidate. | [Baseline CI](https://github.com/ekkus93/blueroute/actions/runs/48956250143) |
| CR-QUALIFY, CR-CLOSEOUT | Part A and scoped Part B evidence exist. Keep CR-QUALIFY-06/08 and CR-CLOSEOUT-04 open. | [Qualification detail](CODE_REVIEW_REMEDIATION_TODO.md#cr-qualify--validate-active-network-cleanup-in-an-isolated-system) |
| FU, LC, QR | Preserve fixes for publisher progress, event-time/continuous owner validation, cross-graph membership, lag/backpressure, unresolved removal and complete manual recovery. November Part A covers the recorded VM cases. Carry remaining physical variants into the cleanup gate. | [Follow-up](CODE_REVIEW_FOLLOWUP_TODO.md) · [Lifecycle](CODE_REVIEW_LIFECYCLE_TODO.md) · [Queue and recovery](CODE_REVIEW_QUEUE_RECOVERY_TODO.md) |
| RC, RCD, RCN | Preserve whole-operation reconnect deadlines, pre-dispatch checks, late-result handling, and the corrected count/evidence attribution. | [Reconnect](CODE_REVIEW_RECONNECT_TODO.md) · [Dispatch](CODE_REVIEW_RECONNECT_DISPATCH_TODO.md) · [Evidence closeout](CODE_REVIEW_RECONNECT_COUNTS_CLOSEOUT_TODO.md) |
| MS, TC | Completed software refactoring and test-coverage milestones remain recorded. Continue to use the shared test seams. | [Module split](MODULE_SPLIT_TODO.md) · [Test coverage](TEST_COVERAGE_TODO.md) |

## Original task register

Each row links to the original task and its detailed subtasks. The current disposition applies to
the scope stated in the row. It does not amend the original checkout's checkboxes. Use the detailed
task and acceptance procedures when implementing or closing it.

### P0 — Engineering baseline

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P0-001](TODO.md#p0-001--define-rust-workspace) · Define Rust workspace | Verified | Build the shared Rust workspace and keep domain types shared by all applications. |
| [P0-002](TODO.md#p0-002--pin-development-toolchain-policy) · Pin development toolchain policy | Partial | Pins and Debian documentation are current. Reproduce setup and the documented checks on a clean target. |
| [P0-003](TODO.md#p0-003--establish-formatting-and-linting) · Establish formatting and linting | Verified | Rustfmt, strict Clippy, Prettier and oxlint passed on the baseline. Resolve the separately tracked BNEP policy discrepancy in BR-05. |
| [P0-004](TODO.md#p0-004--establish-ci-baseline) · Establish CI baseline | Verified | Push and PR CI covers Rust, frontend, broker and package checks. Preserve intentional formatting/test failure detection and locked dependency validation. |
| [P0-005](TODO.md#p0-005--add-development-documentation) · Add development documentation | Verified | Contributor and developer guides document task references, test classes and platform terminology. |

### P1 — Platform characterization

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P1-001](TODO.md#p1-001--inventory-initial-test-systems) · Inventory initial test systems | Partial | Two rig machines have versioned reports. Add available fixtures and identify drivers, firmware, services and test commands. Later: drivers, services and commands are recorded for both rig machines (H firmware aside); the open item is the Chromebook fixture *(2026-12-13, CCR-R3-05)*. |
| [P1-002](TODO.md#p1-002--verify-basic-bluetooth-stability) · Verify basic Bluetooth stability | Partial | Discovery, pairing, power changes and reconnect were observed. Repeat after reboot and record controller/firmware quirks. Later: the quirks are recorded in the rig reports; only the reboot repeat remains *(2026-12-13, CCR-R3-05)*. |
| [P1-003](TODO.md#p1-003--prove-manual-panunap-connectivity) · Prove manual PANU/NAP connectivity | Partial | Manual PANU/NAP, BNEP, IPv4, ping, TCP and UDP have scoped evidence. Repeat with alternate network paths isolated. |
| [P1-004](TODO.md#p1-004--determine-networkmanager-vs-direct-bluez-responsibility) · Determine NetworkManager vs direct BlueZ responsibility | Verified | Accepted and tested BlueZ NAP / NetworkManager bridge, PANU and IP boundary on the initial pair. Qualify other stacks separately. |
| [P1-005](TODO.md#p1-005--measure-single-link-baseline) · Measure single-link baseline | Partial | TCP/UDP, latency, loss, resource use and a 30-minute one-way transfer are recorded. Characterize practical range, conditions and sustained bidirectional contention. Later: P1-005 itself leaves only distance and radio conditions open; bidirectional contention is this summary's addition *(2026-12-13, CCR-R3-05)*. |
| [P1-006](TODO.md#p1-006--measure-simultaneous-pan-connection-limits) · Measure simultaneous PAN connection limits | Open | Increment attached clients, exercise simultaneous traffic, record stable/unstable counts and failures, and repeat on another controller class. |
| [P1-007](TODO.md#p1-007--test-suspendresume-and-range-loss) · Test suspend/resume and range loss | Partial | Forced link loss and adapter resets exercised. Observe actual range return, suspend/resume and state left in the kernel/backend. |
| [P1-008](TODO.md#p1-008--create-capability-matrix-format) · Create capability matrix format | Verified | Capability format captures roles, forwarding, backend, limits, provenance, quirks and unknown values without model-specific data types. |
| [P1-009](TODO.md#p1-009--add-second-hardware-class-validation) · Add second hardware-class validation | Open | Repeat discovery, pairing, PAN and traffic on materially different systems or controller classes. Document differing behavior before portability claims. |

### P2 — Core domain

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P2-001](TODO.md#p2-001--define-stable-identifiers) · Define stable identifiers | Verified | Stable typed node/network/link/segment IDs serialize deterministically and survive display-name changes. |
| [P2-002](TODO.md#p2-002--define-node-capability-model) · Define node capability model | Verified | Represent optional sourced adapter, role, capacity, routing, backend, link, power and distinct gateway capability facts. |
| [P2-003](TODO.md#p2-003--define-network-membership-model) · Define network membership model | Verified | Model local and peer membership separately from trust, including legal and illegal join/leave transitions. |
| [P2-004](TODO.md#p2-004--define-link-and-pan-segment-model) · Define link and PAN-segment model | Verified | Represent PANU/NAP, link state/health and separate single-star or routed segments. |
| [P2-005](TODO.md#p2-005--define-topology-graph) · Define topology graph | Verified | Graph tests cover deterministic reachability, partitions, redundant paths and atomic update semantics, including CR-F3 and FU-03. |
| [P2-006](TODO.md#p2-006--define-route-model) · Define route model | Verified | Shared routes capture destinations, next hop, cost and ownership with room for later default routes. |
| [P2-007](TODO.md#p2-007--define-health-model) · Define health model | Verified | Separate required, optional, capability and link health inputs. Client-only readiness and aggregation have software tests. |
| [P2-008](TODO.md#p2-008--define-typed-error-taxonomy) · Define typed error taxonomy | Verified | Typed runtime, capability, pairing, authorization, networking and persistence errors carry safe presentation and detailed diagnostic context. |

### P3 — Configuration and persistence

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P3-001](TODO.md#p3-001--define-configuration-schema) · Define configuration schema | Verified | Versioned configuration validates daemon/backend, display name, IPv4 pool, capability/topology policy and disabled gateway defaults. |
| [P3-002](TODO.md#p3-002--implement-stable-node-identity-persistence) · Implement stable node identity persistence | Verified | Generate and durably persist one installation identity. Reuse it on restart and reboot, with owner-only storage and corruption handling. |
| [P3-003](TODO.md#p3-003--implement-network-membership-persistence) · Implement network membership persistence | Verified | Remembered networks, role, peer memberships and trust survive reload. Test forget/revoke and malformed state. |
| [P3-004](TODO.md#p3-004--add-schema-migration-framework) · Add schema migration framework | Verified | Explicit v1-to-v2-to-v3 migrations preserve state, and unsupported schemas fail closed. Isolated upgrade exercises the v2 fixture. |
| [P3-005](TODO.md#p3-005--secure-persistent-secrets) · Secure persistent secrets | Verified | Private state and secrets use restrictive storage and redacted formatting with permission and symlink tests. |

### P4 — Linux adapters

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P4-001](TODO.md#p4-001--create-adapter-trait-boundaries) · Create adapter trait boundaries | Verified | Typed Bluetooth, network and observation seams keep the core hardware-independent and testable with fakes. |
| [P4-002](TODO.md#p4-002--implement-bluez-serviceadapter-discovery) · Implement BlueZ service/adapter discovery | Verified | Observe BlueZ owner, adapter enumeration and powered state via D-Bus and change subscriptions. |
| [P4-003](TODO.md#p4-003--implement-bluetooth-device-discovery-adapter) · Implement Bluetooth device discovery adapter | Verified | Bounded device discovery maps BlueZ observations and add/change/remove events. A dated hardware run identified the expected peer. |
| [P4-004](TODO.md#p4-004--implement-pairingtrust-adapter) · Implement pairing/trust adapter | Verified | Pairing and selective trust use BlueZ Agent1 and typed outcomes. A dated Rust-controlled pairing run supplies physical evidence. |
| [P4-005](TODO.md#p4-005--implement-panu-connection-adapter) · Implement PANU connection adapter | Verified | PANU observation, interface matching, connect/loss/disconnect have software and earlier adapter evidence. Managed join now uses the NetworkManager-owned profile. |
| [P4-006](TODO.md#p4-006--implement-nap-lifecycle-adapter) · Implement NAP lifecycle adapter | Verified | NAP registration, attach/detach, typed failures and basic teardown have adapter evidence. BR-02 covers the daemon's later host-client cleanup scope. |
| [P4-007](TODO.md#p4-007--implement-networkmanager-backend) · Implement NetworkManager backend | Verified | NetworkManager observes relevant live state and manages tagged bridge/address/profile settings without foreign mutation. Fake and dated live backend runs exist. |
| [P4-008](TODO.md#p4-008--implement-route-adapter) · Implement route adapter | Verified | Owned route inspect/apply/remove and restart reconciliation are tested at the adapter level. Live multi-segment orchestration is P8. |
| [P4-009](TODO.md#p4-009--implement-forwarding-adapter) · Implement forwarding adapter | Verified | Test forwarding lease, restoration of baseline, and preservation of external forwarding. NAT and firewall policy stay separate. |
| [P4-010](TODO.md#p4-010--implement-system-capability-report) · Implement system capability report | Verified | Read-only capability report identifies platform/backends/adapter and role eligibility with explicit unknown values and provenance. |
| [P4-011](TODO.md#p4-011--define-network-backend-abstraction-tests) · Define network-backend abstraction tests | Verified | Shared fake/backend tests exercise ownership, idempotence and failure contracts. Core types stay independent of NetworkManager. |

### P5 — Local daemon and API

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P5-001](TODO.md#p5-001--define-local-api-version) · Define local API version | Verified | Pin service name, object, interface and compatibility rules. Reject incompatible owners before normal commands. |
| [P5-002](TODO.md#p5-002--define-commandresponse-types) · Define command/response types | Verified | Shared deterministic codec covers typed status, networking, discovery, trust, diagnostics and reserved gateway operations. |
| [P5-003](TODO.md#p5-003--define-event-types) · Define event types | Verified | Typed event vocabulary and state invalidation wire contract have deterministic tests. Consumer convergence is tracked under CR-F1/BR-01. |
| [P5-004](TODO.md#p5-004--implement-daemon-d-bus-service-skeleton) · Implement daemon D-Bus service skeleton | Verified | Actual daemon acquires its service name, answers version and state queries, signals changes and rejects malformed input on a private broker. |
| [P5-005](TODO.md#p5-005--implement-blueroute-client) · Implement `blueroute-client` | Verified | Share owner-bound requests and subscriptions and bounded non-replaying reconnect across frontends. Preserve adverse broker and deadline cases. |
| [P5-006](TODO.md#p5-006--add-systemd-service) · Add systemd service | Verified | Systemd unit, restart policy, startup order and journal work on the recorded Debian target. Booted service can outlive a GUI session. |
| [P5-007](TODO.md#p5-007--define-d-buspolkit-authorization-policy) · Define D-Bus/Polkit authorization policy | Partial | Broker-side least privilege is verified and the earlier Debian path was qualified. Record live local/remote/no-agent behavior for the revised PolicyKit prompting and typed refusals. |

### P6 — Single-star networking

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P6-001](TODO.md#p6-001--implement-create-network-operation) · Implement create-network operation | Verified | Create commits a logical network with an owned NAP, bridge and segment only when current capability allows. Host creation has rig evidence. |
| [P6-002](TODO.md#p6-002--implement-discoverable-blueroute-network-identity) · Implement discoverable BlueRoute network identity | Verified | LE discovery exposes the full logical network ID without authenticating it. Discoverability after a partial host repair (BR-03): retry `13d185b`, C-01 fix `3e578b9`, rediscovery passed on the rig 2026-12-12. Candidate qualification open. Later: CCR-VALIDATE passed on `6151bd1` and repair plus rediscovery were repeated on `b227d5e`, 2026-12-13, on the recorded adapters *(2026-12-13, CCR-R3-05)*. |
| [P6-003](TODO.md#p6-003--implement-join-approvaltrust-workflow) · Implement join approval/trust workflow | Partial | Durable peer authorization and independent pins are in use on the rig. Finish required pairing/trust handoff for the normal join workflow. |
| [P6-004](TODO.md#p6-004--implement-join-network-operation) · Implement join-network operation | Partial | Feature-on transaction commits only after PANU, lease, authenticated control and approval. Finish adverse/reboot/multi-client evidence and obtain the production gate decision. |
| [P6-005](TODO.md#p6-005--implement-ipv4-allocation-for-one-star) · Implement IPv4 allocation for one star | Verified | Select deterministic private IPv4 and conflict-check live addresses/routes. Preserve transient-state separation and repeat owned apply/remove. Multiple unique client leases are P6-007. |
| [P6-006](TODO.md#p6-006--prove-ordinary-application-traffic) · Prove ordinary application traffic | Verified | Standalone traffic tooling, ping/SSH, TCP integrity and UDP passed in scoped experiments. Finish verified alternate-path isolation, contention and full physical cleanup. Later: every P6-006 item and its acceptance was met on one adapter pair on 2026-12-11 with PAN-bound traffic; the isolation, contention and cleanup conditions above are this summary's, not P6-006 criteria, and stay with P1-005, P15-005 and CR-QUALIFY *(2026-12-13, CCR-R3-05)*. |
| [P6-007](TODO.md#p6-007--add-third-and-subsequent-clients) · Add third and subsequent clients | Partial | Authenticated control admission and sourced diagnostics exist. Qualify distinct leases, live attached-client counts, concurrent traffic, and the tested controller ceiling. |
| [P6-008](TODO.md#p6-008--implement-leave-network-operation) · Implement leave-network operation | Recheck | Normal host/client leave observed. Bridge ownership recheck (`1363700`), strict client leave (`7d944a4`), and the missing-device/no-adapter decision (`d800003`) are recorded; same-peer whole-device disconnect is accepted (`b1ee6a5`). Open: third-device and foreign-profile physical comparisons, restart and retry cases, and package removal's stricter proof. Later: a host leave is the CCR-R1 transaction (preparation record and older-reader guard, each checked, before the commit) with the CCR-R2 outcomes; software only *(2026-12-13, CCR-R3-05)*. |
| [P6-009](TODO.md#p6-009--implement-daemon-restart-reconciliation) · Implement daemon restart reconciliation | Partial | Durable role and host/client restoration are implemented. Finish the restart/reboot matrix, partial host recovery and uncertain client leave. |
| [P6-010](TODO.md#p6-010--implement-link-loss-reconnect) · Implement link-loss reconnect | Partial | Feature-on reconnect detects loss and bounds attempts, with forced loss observed. Verify actual range recovery and the exact candidate's exhaustion behavior. |
| [P6-011](TODO.md#p6-011--a-join-refused-before-any-link-is-made-must-not-block-later-joins) · A join refused before any link is made must not block later joins | Verified | Added 2026-12-12. Software fix `93e48cd` counts BlueZ's missing `Network1` interface as no PAN link. Rig acceptance met (C on `93e48cd`, H on `37f435a`; [evidence](BR-RIG-EVIDENCE-2026-12-12.md#p6-011-rig-check-of-the-fix)). Private-bus end-to-end test `a_refused_join_does_not_block_the_next_over_a_private_bus`: real join coordinator and backends, stand-in BlueZ answering as the rig's did; fails with the rig's guard error when the fix is disabled; in CI. |
| [P6-012](TODO.md#p6-012--a-join-can-miss-a-host-advertisement-that-is-rarely-received) · A join can miss a host advertisement that is rarely received | Verified | Added 2026-12-13 (CCR-R3-03; the task was opened after the C-03-02 154-ID snapshot). Fix `89c5fb8` scans with the controller's duplicate filter, with private-bus tests in CI; rig joins right after create succeeded on one adapter pair (two Intel controllers), 2026-12-13. Other controllers are untested. |

### P7 — Inter-node control

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P7-001](TODO.md#p7-001--choose-control-plane-transport) · Choose control-plane transport | Verified | TCP over PAN with pinned mutual TLS 1.3 is the accepted and implemented control transport. Validate port/backend ownership and identity independent of IP. |
| [P7-002](TODO.md#p7-002--define-control-protocol-envelope) · Define control protocol envelope | Verified | Bound envelope, scope, message types, sequence and replay checks with strict decoding and rejection tests. |
| [P7-003](TODO.md#p7-003--implement-peer-hellocapability-exchange) · Implement peer hello/capability exchange | Partial | Typed CLI enrollment and exporter-bound Hello reached hardware with a feature build. Confirm operator verification, peer claims and approval boundaries for the deployed workflow. |
| [P7-004](TODO.md#p7-004--implement-control-session-lifecycle) · Implement control-session lifecycle | Partial | Session transitions, worker isolation, authenticated transport and reconnect are implemented. Verify repeated physical PAN reconnect, revocation and churn without leaks. |
| [P7-005](TODO.md#p7-005--fuzzproperty-test-parser) · Fuzz/property-test parser | Verified | Deterministic parser and authenticated worker adversarial tests pass; on 2026-12-14 the joiner's outbound session was added (11 hostile frames plus an unsupported message), so both roles are covered. |
| [P7-006](TODO.md#p7-006--tell-joined-clients-when-the-host-closes-the-network) · Tell joined clients when the host closes the network | Verified | Added 2026-12-12 and COMPLETE with rig pass (H and C on `37f435a`; [evidence](BR-RIG-EVIDENCE-2026-12-12.md#p7-006-host-leave-tells-the-client)). C-02's adverse transaction requirements are met in software (`8512c66`; tests `33a99d3`, `857235f`): `NetworkClosed` is sent only after a durable commit that is never undone, so a client reporting closure always agrees with the host. Qualification on the candidate: CCR-QUALIFY-03. Later: the commit write must return success, and the older-reader guard is written and checked before it (CCR-R1); "tells" means the message is attempted, never confirmed receipt (CCR-R2); software only *(2026-12-13, CCR-R3-05)*. |

### P8 — Routed topology

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P8-001](TODO.md#p8-001--build-neighbor-observation-model) · Build neighbor observation model | Verified | Model bounded discovered candidates with provenance, expiry and separate confirmed active edges. |
| [P8-002](TODO.md#p8-002--implement-distinct-subnet-allocation-per-pan-segment) · Implement distinct subnet allocation per PAN segment | Partial | Distinct reservation, collision and reclamation models exist. Wire allocations into the owned Linux runtime and verify multiple physical segments. |
| [P8-003](TODO.md#p8-003--implement-forwarding-on-routing-nodes) · Implement forwarding on routing nodes | Partial | Forwarding intent and baseline leases are implemented as components. Apply/release them through live authorized topology with ownership and loss/retry coverage. |
| [P8-004](TODO.md#p8-004--implement-route-computation-v1) · Implement route computation v1 | Partial | Compute stable weighted routes deterministically over active, connected, explicitly eligible transit nodes. Pure graph/path suites cover alternatives and partitions. Later: no test routes through a healthy tree graph, which the acceptance names; that clause is open *(2026-12-13, CCR-R3-05)*. |
| [P8-005](TODO.md#p8-005--implement-route-distributionapplication) · Implement route distribution/application | Partial | Route reconciliation and projection helpers exist; the signed link-state records and graph builder (S1, S2) are built as pure code (2026-12-14). Complete the signed link-state and authorization design, expose the live graph, and compute and apply routes locally under ownership. |
| [P8-006](TODO.md#p8-006--prove-two-hop-tcpip) · Prove two-hop TCP/IP | Open | Prove two-hop ping, TCP and UDP without a direct A–C PAN link. Record performance relative to a direct link. |
| [P8-007](TODO.md#p8-007--prove-interconnected-stars) · Prove interconnected stars | Open | Demonstrate bidirectional physical traffic across two routed PAN segments with verified hubs and prefixes. |
| [P8-008](TODO.md#p8-008--implement-route-recovery-after-node-loss) · Implement route recovery after node loss | Partial | Route recovery models withdraw stale paths, pick alternatives and report unreachable. Wire live events and qualify router loss/return on a redundant topology. |
| [P8-009](TODO.md#p8-009--evaluate-dynamic-routing-protocol-option) · Evaluate dynamic routing protocol option | Verified | P8-009 documents the accepted decision to retain BlueRoute-owned planning and defer Babel by default. |

### P9 — Topology policy and recovery

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P9-001](TODO.md#p9-001--define-topology-policy-inputs) · Define topology policy inputs | Verified | Define explicit capacity, reachability, quality, cost, stability and reserved power/gateway inputs independently of model name. |
| [P9-002](TODO.md#p9-002--implement-nap-role-selection-v1) · Implement NAP role selection v1 | Verified | Deterministic planner selects capable, capacity-limited hubs and supports client-only nodes. Live orchestration is P9-004. |
| [P9-003](TODO.md#p9-003--implement-topology-plan-diff) · Implement topology plan diff | Verified | Diff desired and active topology into ordered changes with working-path preservation where feasible. |
| [P9-004](TODO.md#p9-004--implement-topology-executor) · Implement topology executor | Partial | Fake executor covers link/route change ordering and partial failure. Wire actual daemon link orchestration with safe retry/rollback; design accepted 2026-12-14 ([P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md](P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md)); pure stages T1 to T3 (connected selection and per-node projection; signed records; reports and vouches to inputs and graph) built; T5a/T5b carry, verify, store and relay signed records (sending opt-in) and T5c shows the proposed plan in diagnostics (API 1.12); nothing acts on it. |
| [P9-005](TODO.md#p9-005--implement-hub-loss-reformation) · Implement hub-loss reformation | Partial | Confirmed-loss state and replanning primitives exist. Qualify actual hub replacement, reconnection and route convergence. |
| [P9-006](TODO.md#p9-006--add-topology-anti-flap-policy) · Add topology anti-flap policy | Partial | Rebuild gate with hysteresis, dwell, proposal persistence and failure backoff; noisy metrics cause no rebuild in tests (2026-12-14). Wire into the daemon with P9-004/P9-005 and qualify under real topology churn. |

### P10 — CLI

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P10-001](TODO.md#p10-001--create-cli-skeleton-with-clap) · Create CLI skeleton with clap | Verified | Clap parser, global flags/help/version, shared-client dispatch and exit taxonomy are exercised. |
| [P10-002](TODO.md#p10-002--implement-status-commands) · Implement status commands | Partial | Typed status, capabilities, network and node output work. Extend status with real routed-node observations once produced. |
| [P10-003](TODO.md#p10-003--implement-network-lifecycle-commands) · Implement network lifecycle commands | Partial | Create, leave and discovery are wired and authorized. The CLI join command requires the P6-004 production gate decision for default builds. |
| [P10-004](TODO.md#p10-004--implement-trust-commands) · Implement trust commands | Partial | Explicit CLI trust, revoke and key enrollment exist. Wrong or absent approval fails closed. Independent confirmation remains part of the join flow. TODO.md keeps "pending requests" (enrollment/approval UX) open and says not to accept the task before the final authorization/UX checks (corrected 2026-12-12, C-03-07). |
| [P10-005](TODO.md#p10-005--implement-diagnostics-command) · Implement diagnostics command | Partial | Human/JSON diagnostics include typed local, backend, peer and interface information. Live topology, routes and client interfaces added 2026-12-14 (P13-008); rig check pending. Bundle pseudonymization is BR-04. |
| [P10-006](TODO.md#p10-006--define-exit-code-contract) · Define exit-code contract | Verified | Scriptable 0–5 exit contract has software and real private-broker coverage. Preserve compatibility with exact typed errors. |

### P11 — TUI

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P11-001](TODO.md#p11-001--create-ratatui-application-shell) · Create Ratatui application shell | Partial | Ratatui shell and owner watcher exist; fix the dropped overlapping refresh in BR-01 and run a real text-only console against the daemon. Later: BR-01 fixed (`a803616`, trailing-read tests); the real text-only console run remains *(2026-12-13, CCR-R3-05)*. |
| [P11-002](TODO.md#p11-002--implement-overviewstatus-screen) · Implement overview/status screen | Partial | Network, health, device count and capability information render in plain words. BR-01 governs freshness, and counts must retain their evidence scope. |
| [P11-003](TODO.md#p11-003--implement-networks-screen) · Implement networks screen | Partial | Remembered networks and authorized create/leave/retry work. Complete nearby discovery and a supported join workflow. |
| [P11-004](TODO.md#p11-004--implement-devices-screen) · Implement devices screen | Partial | Device state, reachability and details work. Document CLI-only trust operations and qualify routed peer presentation when live data is available. |
| [P11-005](TODO.md#p11-005--implement-diagnostics-screen) · Implement diagnostics screen | Partial | Folded diagnostics render known capabilities, errors, interfaces and reconnect state. The daemon now supplies live topology and routes (2026-12-14, P13-008) and link transitions (API 1.11); a rig check is pending. |
| [P11-006](TODO.md#p11-006--tui-usability-review) · TUI usability review | Partial | Keyboard navigation, focus, helpful sizing and main quit paths have renderer tests. Review discoverability, modal keys and a text-only session. |

### P12 — Desktop

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P12-001](TODO.md#p12-001--bootstrap-tauri-desktop-app) · Bootstrap Tauri desktop app | Verified | Tauri 2, React, TypeScript and Vite build with pinned toolchains and frontend checks. |
| [P12-002](TODO.md#p12-002--implement-tauri-to-daemon-bridge) · Implement Tauri-to-daemon bridge | Verified | Fixed Rust bridge commands, typed responses, payload-free watcher and effect lifetime are tested. Preserve the narrow file-export exception. |
| [P12-003](TODO.md#p12-003--design-visualcomponent-system) · Design visual/component system | Verified | Shared typography, layout, controls/dialogs, accessible states and theme tokens support primary workflows. |
| [P12-004](TODO.md#p12-004--implement-first-runplatform-check-screen) · Implement first-run/platform-check screen | Verified | Readiness distinguishes unavailable or unknown facts and gates appropriate actions. Keep join unavailable while production gate is closed. |
| [P12-005](TODO.md#p12-005--implement-create-network-workflow) · Implement create-network workflow | Partial | Validated name, progress, errors and authorized create are covered by component, broker and scoped host observations. Later: those host observations were CLI creates; no create from the desktop app against a live daemon is recorded *(2026-12-13, CCR-R3-05)*. |
| [P12-006](TODO.md#p12-006--implement-nearby-network-join-workflow) · Implement nearby-network join workflow | Open | Implement nearby network selection, verified identity/trust, progress and error guidance when production join is available. |
| [P12-007](TODO.md#p12-007--implement-connected-network-dashboard) · Implement connected-network dashboard | Partial | Single-star dashboard presents health, devices, client state and confirmed leave. Qualify live routed changes and path details later. |
| [P12-008](TODO.md#p12-008--implement-devicedetails-ui) · Implement device/details UI | Verified | Device details present names, observed reachability, attributed peer facts and advanced identity detail. |
| [P12-009](TODO.md#p12-009--implement-settings-ui) · Implement settings UI | Partial | Rename, remembered networks and read-only policy exist. Complete applicable discovery/preferences without changing identity or enabling sharing. |
| [P12-010](TODO.md#p12-010--implement-friendly-diagnostics-ui) · Implement friendly diagnostics UI | Partial | Common typed recovery guidance exists. Add actionable routed-peer and driver/firmware cases as observation providers mature. |
| [P12-011](TODO.md#p12-011--desktop-accessibility-pass) · Desktop accessibility pass | Partial | Keyboard/focus/semantics, contrast and reduced motion have software evidence. Exercise the current window, assistive technology and full keyboard workflow including join. |
| [P12-012](TODO.md#p12-012--desktop-end-to-end-tests) · Desktop end-to-end tests | Partial | Real bridge/private broker and React fixtures cover create, readiness and reconnect. Exercise the full graphical join and lifecycle workflow on the candidate. |

### P13 — Runtime reliability and diagnostics

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P13-001](TODO.md#p13-001--central-desired-vs-observed-reconciliation-loop) · Central desired-vs-observed reconciliation loop | Partial | Observe host and client state at startup and during operation. BR-03 software and rig evidence recorded 2026-12-12 (C-01). Routes joined the running host check 2026-12-14 (software): unwanted owned routes are removed; a rig check and P8 route additions remain. |
| [P13-002](TODO.md#p13-002--handle-bluez-restart) · Handle BlueZ restart | Partial | BlueZ restart repaired on the rig. Verify discovery from a second device, handle partial registration failures, and keep missing required service health accurate. |
| [P13-003](TODO.md#p13-003--handle-networkmanager-restart) · Handle NetworkManager restart | Partial | Owner and address reconciliation is implemented. Restart NetworkManager with an active host and client, and verify unique owned state and preserved foreign state. |
| [P13-004](TODO.md#p13-004--handle-bluetooth-adapter-resetchange) · Handle Bluetooth adapter reset/change | Partial | Power cycle and simulated unplug/replug passed on tested roles. Multi-adapter selection and the per-adapter capability refresh are done in software (2026-12-14); a real move between two adapters is not tested. BR-03: adapter unbind/rebind on the host recovered without restart and was rediscovered on 2026-12-12 (one controller). |
| [P13-005](TODO.md#p13-005--handle-suspendresume) · Handle suspend/resume | Partial | Logind wake integration has fake-broker evidence. Test physical sleep/resume with bounded retries and correct reconciliation. |
| [P13-006](TODO.md#p13-006--add-bounded-retrybackoff) · Add bounded retry/backoff | Verified | Use typed retryability, capped backoff and finite work without duplicate generation attempts. Exercise cancellation and cleanup on exact deadlines. |
| [P13-007](TODO.md#p13-007--add-structured-journald-logging) · Add structured journald logging | Verified | Bounded structured request/journald output carries outcome and error categories without secret or payload disclosure. |
| [P13-008](TODO.md#p13-008--add-diagnostic-snapshot-model) · Add diagnostic snapshot model | Partial | Shared snapshots expose system, capability, errors, authenticated peers and some interfaces. Live topology, routes and client interfaces added 2026-12-14 with unknown kept as `None`; rig check pending. |
| [P13-009](TODO.md#p13-009--add-support-bundle-export) · Add support bundle export | Verified | Support bundles are available across frontends. Fix and qualify structured/free-text pseudonymization for overlap cases in BR-04. Later: fixed in `9d499ec` with regressions for every listed case, run in the CCR-VALIDATE candidate `6151bd1`; software only *(2026-12-13, CCR-R3-05)*. |

### P14 — Security

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P14-001](TODO.md#p14-001--write-formal-threat-model) · Write formal threat model | Verified | Threat model covers nearby/paired/approved peers, hostile metadata, replay, privilege boundaries, route injection and future gateway risks. Update before wire expansion. |
| [P14-002](TODO.md#p14-002--harden-local-d-bus-authorization) · Harden local D-Bus authorization | Partial | Read-only inspection and denial/absence of authorization are covered by policy and broker tests. Qualify intended installed local and remote flows under the revised policy. |
| [P14-003](TODO.md#p14-003--harden-inter-node-authentication) · Harden inter-node authentication | Partial | Pinned role/identity/channel and revocation operate in tested sessions. Confirm deployed outbound scope when opening join and preserve strict route/topology rejection until reviewed expansion. |
| [P14-004](TODO.md#p14-004--validate-peer-controlled-fields) · Validate peer-controlled fields | Verified | Typed input and hostile parser/session tests cover current fields; unsupported messages are rejected in both directions; structure-aware generated messages and a per-field edge sweep cover parser and domain conversion (2026-12-14). |
| [P14-005](TODO.md#p14-005--verify-shell-free-privileged-path) · Verify shell-free privileged path | Verified | Privileged networking uses typed calls. Keep any fixed version probe and test subprocess paths isolated from user/peer shell input. |
| [P14-006](TODO.md#p14-006--security-review-persistence) · Security review persistence | Verified | Document state directory threat boundary, secure modes, directory/file identity, atomic publication and fail-closed state corruption. |

### P15 — Packaging

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P15-001](TODO.md#p15-001--define-debian-package-contents) · Define Debian package contents | Verified | Package paths and split are verified in built artifacts. Reconcile stale TUI metadata under BR-05. Later: the package description and manifest already describe the authorized TUI (C-03 item 2), and `build-package.sh` checks the file list against the manifest *(2026-12-13, CCR-R3-05)*. |
| [P15-002](TODO.md#p15-002--build-debian-package) · Build Debian package | Partial | Locked release packages build and validate. Qualify clean Debian installs on the representative supported baseline. |
| [P15-003](TODO.md#p15-003--first-install-service-behavior) · First-install service behavior | Partial | Fresh installed service starts without creating a network or sharing an uplink, and connected frontends report service/capability state. Evidence is scoped to the VM/rig runs. TODO.md keeps "GUI detects daemon and capability state" open, pending a clean-install check of the packaged GUI (corrected 2026-12-12, C-03-07). |
| [P15-004](TODO.md#p15-004--upgrade-test) · Upgrade test | Verified | Isolated older fixture and VM upgrade retain IDs/state, migrate v2 role state, and restart without cleanup. Repeat on the release candidate. |
| [P15-005](TODO.md#p15-005--uninstall-cleanup-test) · Uninstall cleanup test | Partial | Ordinary removal and purge have VM and scoped physical evidence. Complete BR-02, BR-06 and foreign Bluetooth preservation before declaring cleanup closed. Later: BR-02 decided (`b1ee6a5`) and RIG-02 fixed, so no contradicted claim remains; the NAT/firewall check and the third-device case remain *(2026-12-13, CCR-R3-05)*. |
| [P15-006](TODO.md#p15-006--define-future-distribution-packaging-boundary) · Define future distribution packaging boundary | Verified | Document Debian-specific service, authorization and packaging integration behind the shared runtime and backend boundaries. |

### P16 — Physical acceptance

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P16-001](TODO.md#p16-001--two-node-clean-install-acceptance) · Two-node clean-install acceptance | Partial | Some install, create and feature-on traffic cases demonstrated. Complete clean packaged two-node graphical join and UI-closed persistence. |
| [P16-002](TODO.md#p16-002--multi-client-single-star-acceptance) · Multi-client single-star acceptance | Open | Run multi-client physical capacity, traffic, leave/rejoin and visible count/state checks. |
| [P16-003](TODO.md#p16-003--routed-topology-acceptance) · Routed topology acceptance | Open | Demonstrate physical TCP/UDP across at least two PAN segments, route diagnostics and hop performance. |
| [P16-004](TODO.md#p16-004--failurerecovery-acceptance) · Failure/recovery acceptance | Partial | Several restart/adapter cases observed. Finish range loss, hub failure, NetworkManager restart, physical suspend and recovery without manual cleanup. |
| [P16-005](TODO.md#p16-005--resource-use-acceptance) · Resource-use acceptance | Partial | Record idle/active CPU, memory, scanning and sustained transfer on named platforms. Existing two-node samples are evidence for their configurations. |
| [P16-006](TODO.md#p16-006--heterogeneous-node-acceptance) · Heterogeneous-node acceptance | Partial | Two different Intel adapters completed feature-on networking. Qualify representative heterogeneous roles, capacity exchange and policy selection. |
| [P16-007](TODO.md#p16-007--client-only-capability-acceptance) · Client-only capability acceptance | Partial | Demonstrate a genuine or safely hardware-restricted PANU-only node joins and never receives a prohibited NAP role. Later: the simulated client-only policy is tested (`topology_policy`), which the task allows to be software-qualified; device evidence and a PANU-only join remain *(2026-12-13, CCR-R3-05)*. |

### P17 — Documentation and release

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P17-001](TODO.md#p17-001--user-guide) · User guide | Partial | User guide covers install and local workflows. Align permissions advice and ship a qualified create/join/leave and recovery guide. |
| [P17-002](TODO.md#p17-002--administratorcli-guide) · Administrator/CLI guide | Partial | CLI, logging and local diagnostics are documented. Extend live route/topology guidance as those providers become available. |
| [P17-003](TODO.md#p17-003--architecture-documentation-pass) · Architecture documentation pass | Partial | Architecture and ADRs exist. Resolve current-state drift in the original documentation and status authorities under BR-05. Later: SPEC's current-state section now matches the code (`1d14f2f`, `bfe24f4`); the ADR/SPEC row comparison remains *(2026-12-13, CCR-R3-05)*. |
| [P17-004](TODO.md#p17-004--troubleshooting-guide) · Troubleshooting guide | Partial | Common recovery described. Complete driver/firmware and routed peer paths on the supported baseline and check user-facing wording. |
| [P17-005](TODO.md#p17-005--define-v1-support-matrix) · Define v1 support matrix | Partial | Evidence-gated matrix is a draft. Publish supported and tested distributions, versions, controllers, role limits and known quirks after qualification. |
| [P17-006](TODO.md#p17-006--v1-release-gate) · v1 release gate | Open | Require exact revision CI, release support and physical acceptance, security review, cleanup, docs and disabled sharing. Record build and platform identifiers. |

### P18 — Internet gateway

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P18-001](TODO.md#p18-001--implement-external-connectivity-detector) · Implement external connectivity detector | Deferred | Detect independently verified external reachability and changes across several uplink types. |
| [P18-002](TODO.md#p18-002--implement-gateway-opt-in-policy) · Implement gateway opt-in policy | Deferred | Add persistent explicit opt-in, default off, with clear state and safely reversible behavior. |
| [P18-003](TODO.md#p18-003--extend-control-plane-with-gateway-advertisement) · Extend control plane with gateway advertisement | Deferred | Design bounded authenticated gateway advertisement, preference, freshness and withdrawal. |
| [P18-004](TODO.md#p18-004--implement-gateway-route-selection) · Implement gateway route selection | Deferred | Select authorized default route candidates by path and preference. Handle withdrawal and failure deterministically. |
| [P18-005](TODO.md#p18-005--implement-ipv4-forwardingnat-backend) · Implement IPv4 forwarding/NAT backend | Deferred | Choose the forwarding/NAT and firewall backend after topology evidence. Apply owned changes and verify clean disable. |
| [P18-006](TODO.md#p18-006--implement-dns-behavior) · Implement DNS behavior | Deferred | Define DNS provider behavior, gateway changes and removal of stale DNS state. |
| [P18-007](TODO.md#p18-007--prove-routed-client-internet-access) · Prove routed-client Internet access | Deferred | Qualify Internet access from a routed client with TCP/UDP/DNS and measured path performance. |
| [P18-008](TODO.md#p18-008--implement-gateway-failover) · Implement gateway failover | Deferred | Qualify multiple approved gateways, scoped preference, failure detection, reroute and loop prevention. |
| [P18-009](TODO.md#p18-009--add-desktop-internet-sharing-ui) · Add desktop Internet Sharing UI | Deferred | Provide clear opt-in, visible provider, unavailable/failover status and advanced details in desktop UI. |
| [P18-010](TODO.md#p18-010--internet-gateway-security-review) · Internet gateway security review | Deferred | Review gateway exposure, DNS trust, client/gateway policy, injection rejection and accidental uplink exposure. |

### P19 — Optional work

| Task | Status | Implementation and acceptance |
| --- | --- | --- |
| [P19-001](TODO.md#p19-001--ipv6ula-support) · IPv6/ULA support | Deferred | Design per-network and per-segment IPv6/ULA routing. Evaluate a future IPv6 gateway separately. |
| [P19-002](TODO.md#p19-002--invitation-code--qr-enrollment) · Invitation code / QR enrollment | Deferred | Define secure independently verifiable invitations, expiry/revocation and optional QR enrollment UI. |
| [P19-003](TODO.md#p19-003--topology-visualization) · Topology visualization | Deferred | Visualize verified topology and direct/routed health and paths in the advanced interface. |
| [P19-004](TODO.md#p19-004--battery-aware-topology-policy) · Battery-aware topology policy | Deferred | Add sourced battery/AC policy and stability against disruptive role changes. |
| [P19-005](TODO.md#p19-005--implementevaluate-non-networkmanager-linux-backend) · Implement/evaluate non-NetworkManager Linux backend | Deferred | Evaluate another Linux backend under the shared traits and conformance suite. |
| [P19-006](TODO.md#p19-006--additional-linux-distribution-support) · Additional Linux distribution support | Deferred | Add documented support and package/service integration for another distribution after hardware acceptance. |
| [P19-007](TODO.md#p19-007--remote-management-api) · Remote management API | Deferred | Define a concrete remote management need and separate authorization design. Keep the local privileged API local. |
| [P19-008](TODO.md#p19-008--multiple-bluetooth-adapter-policy) · Multiple Bluetooth adapter policy | Deferred | Select among multiple local adapters by capability and policy. Assess adverse changes and concurrent radio use. |
| [P19-009](TODO.md#p19-009--hardware-capability-databasecache) · Hardware capability database/cache | Deferred | Evaluate a capability cache with provenance and invalidation when kernel, firmware or BlueZ changes. Continue live validation wherever available. |
