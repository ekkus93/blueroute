# Code Review Remediation TODO

**Status:** SOFTWARE MILESTONE (2026-11-13, `42ae7ab`) **superseded**: a follow-up review reproduced four defects in it; current status is tracked in [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md), for two later lifecycle findings (2026-11-14) in [CODE_REVIEW_LIFECYCLE_TODO.md](CODE_REVIEW_LIFECYCLE_TODO.md), and for the queue and recovery findings RLC-01/02 in [CODE_REVIEW_QUEUE_RECOVERY_TODO.md](CODE_REVIEW_QUEUE_RECOVERY_TODO.md). CR-QUALIFY and CR-CLOSEOUT-04 open. **Baseline:** `4ca5042ee28743dd30782379fbcf8fa1ed15df77`.  
**Companion specification:** [CODE_REVIEW_REMEDIATION_SPEC.md](CODE_REVIEW_REMEDIATION_SPEC.md).  
**Original implementation backlog:** [TODO.md](TODO.md). **Evidence:** [CODE_REVIEW_REMEDIATION_EVIDENCE.md](CODE_REVIEW_REMEDIATION_EVIDENCE.md).

## Tracking rules

- `CR-*` IDs are stable remediation IDs; preserve original P0–P19 IDs and cross-reference them.
- Every checkbox below starts unchecked. Creating these documents does not complete a fix.
- `[ ]` means pending, `[-]` in progress, `[x]` accepted, and `[!]` blocked with an explanation.
- Check a task only after its implementation and acceptance evidence pass. Record exact source
  SHA, commands/results, related findings, and remaining limitations in its evidence entry.
- Software-only completion cannot close a task with required installed-system or physical
  acceptance. Use **SOFTWARE COMPLETE / HARDWARE DEFERRED** and retain its open gate.
- Original incomplete features remain outside this work unless necessary to fix one of F1–F8.
  Do not open production join, enable Internet sharing, or turn the read-only TUI into a mutator (superseded for create, leave, retry and rename by the 2026-12-11 maintainer decision in [P11-003](TODO.md#p11-003--implement-networks-screen); admitting or removing a peer key stays a shell command).

## Task register and dependencies

| Task | Finding / outcome | Priority | Dependencies | State |
| --- | --- | --- | --- | --- |
| CR-BASE | Durable baseline and reproductions | Foundation | None | `[x]` |
| CR-F8 | Owner-bound compatibility and command delivery | P2 | CR-BASE | `[x]` |
| CR-F2 | Idle owner-loss detection and watcher recovery | P2 | CR-BASE; owner contract from CR-F8 | `[x]` |
| CR-F1 | Committed state publication and observer refresh | P2 | CR-BASE; CR-F2 for integrated acceptance | `[x]` |
| CR-F3 | Consistent graph insertion/update semantics | P2 | CR-BASE | `[x]` |
| CR-F4 | Fresh operational capabilities after recovery | P2 | CR-BASE; CR-F1 for observer acceptance | `[x]` |
| CR-F5 | Ownership-safe remove/purge cleanup | P2 | CR-BASE; lifecycle design | `[-]` |
| CR-F6 | Effect-generation resource ownership | P3 | CR-BASE; watcher contract from CR-F2 | `[x]` |
| CR-F7 | Current documentation and acceptance reconciliation | P3 | Baseline fixes can start immediately; final pass follows implementation | `[x]` |
| CR-INTEGRATION | Real producer-to-consumer regression coverage | Acceptance | CR-F1/F2/F3/F4/F5/F6/F8 software work | `[x]` |
| CR-VALIDATE | Full toolchain, package, and exact-revision CI checks | Acceptance | Implemented software; CR-INTEGRATION | `[x]` |
| CR-QUALIFY | Isolated installed-system and physical cleanup evidence | Acceptance | CR-F5 software; candidate packages | `[!]` |
| CR-CLOSEOUT | Reviewed finding closure and original-gate reconciliation | Release gate | All applicable work and evidence above | `[-]` |

## CR-BASE — Preserve the baseline and establish failing regressions

- [x] **CR-BASE-01:** Recheck HEAD, dirty state, applicable repository instructions, and current
  code before implementation. Record any differences from the reviewed baseline.
- [x] **CR-BASE-02:** Preserve F1–F8 descriptions, affected paths, reproduction conditions, and
  original task relationships in durable evidence linked to this backlog.
- [x] **CR-BASE-03:** Convert the isolated demonstrations for F1/F2/F3/F4/F6/F8 into meaningful
  repository regression tests whose corrected expectations fail against the baseline.
- [x] **CR-BASE-04:** Establish cleanup fixtures for F5: owned and foreign profiles/addresses,
  routes, forwarding baseline/lease, interrupted cleanup, and a stopped daemon.
- [x] **CR-BASE-05:** Record F7's concrete source/document discrepancies, preserving dated
  hardware evidence and distinguishing stale summaries from still-open acceptance.
- [x] **CR-BASE-06:** Confirm all automated fixtures are isolated from the host package database,
  system services, real Bluetooth controllers, and ordinary user networking.

**Acceptance:** Each finding has a durable reproduction or explicit static-evidence basis;
baseline failures demonstrate the reported condition, rather than merely asserting wording.

**Progress (2026-11-13):** acceptance met. F1/F2/F3/F4/F6/F8 have repository regressions that fail
on the baseline for the reported reason (committed disabled; each fix re-enables its own), F5 has
its static basis, and F7 its discrepancy list; see the evidence record. CR-BASE-04 completed with
CR-F5 (`0b0beab`): fake-backend owned/foreign profiles and addresses, interrupted cleanup and
retry, and running/stopped daemon fixtures in `apps/daemon/src/removal.rs`; routes and forwarding
have no fixture because the daemon creates neither (design record).

## CR-F8 — Bind commands and versions to one owner

**Requirements:** OWN-1–OWN-4. **Original tasks:** P5-001/005.

- [x] **CR-F8-01:** Resolve the unique owner and use the same destination for compatibility
  negotiation, normal command delivery, and response handling.
- [x] **CR-F8-02:** Scope cached compatibility/subscription metadata to that owner. Preserve
  exact typed error classification and established major/minor compatibility rules.
- [x] **CR-F8-03:** Handle owner loss before dispatch safely; prevent automatic replay after a
  mutation might have been delivered or its reply lost.
- [x] **CR-F8-04:** Add a barrier-controlled A-to-API-99.0 owner-swap test during Version and
  assert the replacement receives zero Request calls.
- [x] **CR-F8-05:** Cover compatible replacement, relinquished-but-connected A, disappearance,
  queued old-owner events, and lost reply without mutation replay.
- [x] **CR-F8-06:** Review frontend/client call sites for assumptions that the version or stream
  remains valid across a well-known-name ownership change.

**Acceptance:** Incompatible replacement cannot receive a normal command under any tested
handover. Existing CLI/bridge compatibility and authorization tests remain green.

**Accepted (2026-11-13, `b3ba0bd`):** met; see [evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f8--owner-bound-operations-2026-11-13).

**Correction (2026-11-13, follow-up review):** command-owner binding stands, but CR-F8-05's event coverage missed that the owner was not watched during an event's own Version check (REV-02). Fixed and requalified by FU-02 (`d2b94c1`); see [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md).

## CR-F2 — Detect owner loss and reconnect observers

**Requirements:** WATCH-1–WATCH-4; OWN-4. **Original tasks:** P5-005; P11-001; P12-002.

- [x] **CR-F2-01:** Observe owner changes and bus closure independently of the Event stream,
  including reconciliation of an owner change during subscription setup.
- [x] **CR-F2-02:** Invalidate/terminate old-owner subscriptions and reject stale queued events;
  ignore unrelated bus-name changes.
- [x] **CR-F2-03:** Connect desktop and TUI watch loops to the new lifecycle result and expose
  disconnected/unavailable state without requiring an application Event.
- [x] **CR-F2-04:** Restore a fresh compatible owner-bound subscription and reread snapshots on
  return; retain bounded backoff and reject incompatible replacement.
- [x] **CR-F2-05:** Label retained UI data stale or unavailable while disconnected. Ensure
  consumer shutdown releases callbacks and watch resources.
- [x] **CR-F2-06:** Test idle stop/restart, direct replacement, incompatible return, bus loss,
  setup races, cancellation, and reconnect without duplicate listeners.
- [x] **CR-F2-07:** Measure the controlled two-second owner-loss bound and verify production
  backoff limits using injected timing rather than long or fragile sleeps.

**Acceptance:** Idle daemon loss reaches both actual watcher implementations; compatible return
refreshes state on the bounded retry schedule without a synthetic Event or manual refresh.

**Accepted (2026-11-13, `e283b4e`):** met. Both front ends now run the one shared
`blueroute_client::watch`, which is tested end to end on a private bus; see
[evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f2--owner-loss-detection-and-watcher-recovery-2026-11-13).

**Correction (2026-11-13, follow-up review):** owner loss during an event's Version check could be missed or delayed past 2 s (REV-02). Requalified by FU-02 (`d2b94c1`); see [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md).

## CR-F1 — Publish actual daemon changes

**Requirements:** EVENT-1–EVENT-6. **Original tasks:** P11-001/002; P12-002/007/010; P13-008.

- [x] **CR-F1-01:** Inventory snapshot fields/producers and choose a central publication path,
  bounded queue/coalescing policy, ordering semantics, and failure reporting.
- [x] **CR-F1-02:** Specify event/signal compatibility before adding wire variants. Reuse correct
  existing semantics where possible; do not fabricate unrelated state-change events.
- [x] **CR-F1-03:** Publish committed create/join-where-enabled/leave and rename changes after
  required persistence and public state updates.
- [x] **CR-F1-04:** Publish runtime capability/system/health changes and authenticated peer
  arrival, departure, and revocation from actual worker observation updates.
- [x] **CR-F1-05:** Publish client-link detail transitions even when aggregate health stays the
  same; cover observable discovery/list and diagnostics changes as applicable.
- [x] **CR-F1-06:** Emit outside state locks; preserve successful mutation results if signaling
  fails; keep the latest dirty state pending for bounded retry/reconciliation.
- [x] **CR-F1-07:** Close the initial snapshot/subscription race and refresh on every newly
  established compatible owner.
- [x] **CR-F1-08:** Add private-broker tests driven by real service mutations/worker updates,
  without manually calling `emit_event` to create the expected notification.
- [x] **CR-F1-09:** Cover rollback/no false success, unchanged samples, burst coalescing,
  saturation, emitter failure, independent observers, and the post-publication latency bound.

**Acceptance:** An already connected observer rereads current committed state after another
client or worker changes it. No producer can silently leave the final snapshot uninformed.

**Accepted (2026-11-13, `4de29b1`):** met with the user-chosen `StateChanged` signal (API 1.7);
see [evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f1--publish-actual-daemon-changes-2026-11-13).

**Correction (2026-11-13, follow-up review):** a pending network read blocked every announcement and shutdown (REV-01), and a change before the startup baseline could be absorbed (GAP-01). Requalified by FU-01 (`19a58a0`) and FU-05 (`c104bea`); see [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md).

## CR-F3 — Preserve graph consistency

**Requirements:** GRAPH-1–GRAPH-4. **Original task:** P2-005; downstream P8/P9 prerequisites.

- [x] **CR-F3-01:** Audit graph callers; document identical insertion, property update,
  incompatible rebinding, explicit membership, and boolean return semantics.
- [x] **CR-F3-02:** Preserve attached membership on identical SegmentId reinsertion. Reject a
  changed NAP by default or implement a fully validated atomic replacement contract.
- [x] **CR-F3-03:** Prevent stale membership on LinkId rebinding; preserve legitimate members
  still required by other links and any explicitly supported non-link membership.
- [x] **CR-F3-04:** Validate endpoints, segment references, and NAP agreement before mutating
  any index. Failed operations must preserve a complete before/after graph snapshot.
- [x] **CR-F3-05:** Test same-ID duplicate insertion, changed endpoints/segment/NAP, property-only
  updates, invalid changes, multiple links to a member, and removal after updates.
- [x] **CR-F3-06:** Add downstream deterministic route/forwarding checks over the resulting
  graph; retain existing single-star, routed, redundant-path, and partition tests.

**Acceptance:** All graph representations agree after every supported mutation; invalid
replacement is atomic and deterministic; the original two replacement probes no longer fail.

**Accepted (2026-11-13, `4583c6e`):** met; see [evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f3--graph-consistency-2026-11-13).

**Correction (2026-11-13, follow-up review):** a new segment cloned from another graph kept that graph's link-derived members (REV-03). Requalified by FU-03 (`1f2d48d`); see [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md).

## CR-F4 — Refresh operational hosting capabilities

**Requirements:** CAP-1–CAP-4. **Original tasks:** P6-001; P12-004/005; P13-004.

- [x] **CR-F4-01:** Replace the immutable startup precondition with a fresh observation or a
  coherently refreshed, synchronized capability generation shared with operational decisions.
- [x] **CR-F4-02:** Define freshness/failure behavior and review other latched copies, including
  control admission; distinguish stable configured policy from live runtime capability.
- [x] **CR-F4-03:** Preserve fail-closed unknown/unsupported/error behavior and operation-time
  backend checks; do not mutate networking merely by refreshing capabilities.
- [x] **CR-F4-04:** Test false/unknown-to-true recovery on the same daemon/operations instance;
  verify creation reaches the fake runtime without restarting the daemon.
- [x] **CR-F4-05:** Test true-to-false, probe failure, and concurrent observation changes;
  unsafe creation must not reach the runtime and failure must preserve rollback guarantees.
- [x] **CR-F4-06:** Verify readiness and observer notifications use compatible observations;
  preserve membership, key pins, ceilings, authorization, and production join restrictions.

**Acceptance:** Observed recovery unblocks eligible creation without restart; stale or failed
observations cannot grant unsafe capability. Hardware adapter-reset acceptance remains separate.

**Accepted (2026-11-13, `6025bbf`):** software acceptance met; see
[evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f4--fresh-hosting-capability-2026-11-13).
Hardware adapter-reset acceptance stays with CR-QUALIFY.

## CR-F5 — Clean up installation-owned runtime networking

**Requirements:** CLEAN-1–CLEAN-7. **Original tasks:** P15-005; P17-006.

- [x] **CR-F5-01:** Record the maintenance entry point, removal ownership scope, writer
  quiescence/locking, resource order, timeout, and Debian failure/recovery behavior.
- [x] **CR-F5-02:** Provide stopped-service cleanup through typed adapters without invoking
  networking shell tools or adding generic frontend privileges.
- [x] **CR-F5-03:** Prevent daemon/startup/reconnect/control writers from restoring resources
  during removal. Retain ownership metadata and runtime forwarding lease until no longer needed.
- [x] **CR-F5-04:** Enumerate and remove supported owned PAN, profile/interface/address/route
  resources; reject ambiguous/cross-installation ownership and preserve foreign/default state.
- [x] **CR-F5-05:** Release forwarding according to its recorded baseline, preserving externally
  enabled forwarding. Do not add absent gateway/NAT/firewall behavior.
- [x] **CR-F5-06:** Support NetworkManager-only cleanup while Bluetooth is unavailable; attempt
  independent safe work and retain unresolved ownership/retry evidence on partial failure.
- [x] **CR-F5-07:** Wire remove/deconfigure/purge separately from upgrade/restart/abort paths;
  retain durable state on remove and delete it on purge only after cleanup succeeds.
- [x] **CR-F5-08:** Stop swallowing cleanup failure. Return a useful non-secret failure and test
  Debian recovery/retry paths without deleting the executable or evidence prematurely.
- [x] **CR-F5-09:** Add fake-backend cases for active/absent/replaced/foreign resources,
  concurrent writers, service absence, timeout, partial failure, and repeated cleanup.
- [x] **CR-F5-10:** Extend isolated dpkg tests to assert cleanup invocation, ordering,
  failure propagation, remove-then-purge, direct purge, upgrade, and abort behavior.
- [x] **CR-F5-11:** Verify scripts and cleanup executable embedded in the actual packages;
  preserve the v2-to-v3 migration/stable-identity upgrade test.
- [ ] **CR-F5-12:** Complete the installed-system/physical qualification in CR-QUALIFY before
  claiming no active networking remains after uninstall.

**Acceptance:** Package removal succeeds only after verified owned runtime state is absent;
foreign networking and retained user state remain intact. Full closure requires CR-QUALIFY.

**Progress (2026-11-13, `0b0beab`):** SOFTWARE COMPLETE / QUALIFICATION DEFERRED. CR-F5-01..11
are met in software and isolated dpkg tests; CR-F5-12 (installed-system and physical
qualification) remains with CR-QUALIFY. See
[evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f5--removal-cleanup-software-2026-11-13).

**Correction (2026-11-13, follow-up review):** the skip-and-succeed rule for an unobservable client PANU link removed the retry proof and reported success (REV-04). Withdrawn; requalified in software by FU-04 (`718983c`). Still SOFTWARE COMPLETE / QUALIFICATION DEFERRED; see [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md).

## CR-F6 — Own asynchronous UI resources by effect generation

**Requirements:** UI-1–UI-3. **Original tasks:** P12-002/012.

- [x] **CR-F6-01:** Replace shared-liveness ownership decisions with effect-local disposal or
  generation tracking for subscriptions, callbacks, loaders, and the refresh handler.
- [x] **CR-F6-02:** Immediately unsubscribe late results for disposed setups exactly once;
  ignore old callbacks and fetch completions after replay or dependency replacement.
- [x] **CR-F6-03:** Keep coalescing bounded per active generation so an obsolete request cannot
  block, replay, or overwrite the replacement API's current load.
- [x] **CR-F6-04:** Test StrictMode replay with deferred subscription results in both orders,
  pending reads during unmount, rapid remount, and changed `api`/`subscribe` dependencies.
- [x] **CR-F6-05:** Assert one listener while mounted and zero after unmount; late old events
  cause neither state changes nor new daemon reads. Test rejected setup and signal bursts.
- [x] **CR-F6-06:** Keep StrictMode and all lint rules enabled; verify visible current data as
  well as unsubscribe counts.

**Acceptance:** The baseline `[0, 1]` unsubscribe leak becomes complete cleanup; old generations
cannot interfere with current view/link/loading behavior.

**Accepted (2026-11-13, `25e6984`):** met; see [evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f6--effect-generation-resource-ownership-2026-11-13).

## CR-F7 — Reconcile documentation with validated behavior

**Requirements:** DOC-1–DOC-4. **Original task:** P17-003; acceptance references across P0–P19.

- [x] **CR-F7-01:** Correct current API/schema/package summaries against source and built
  artifacts: reviewed baseline API 1.6, schema v3, core package with TUI, separate desktop package.
- [x] **CR-F7-02:** Index P8-009 and audit other accepted decisions; distinguish accepted ADRs,
  design proposals, implemented software, and qualified product behavior.
- [x] **CR-F7-03:** Reconcile stale TLS/enrollment/daemon/frontend summaries in SPEC, the
  original TODO, threat model, hardware/support tracker, and relevant operational guides.
- [x] **CR-F7-04:** Describe owner/version/event guarantees, capability freshness, graph update
  semantics, and remove/upgrade/purge behavior after their implementations are accepted.
- [x] **CR-F7-05:** Preserve historical evidence, stable original task IDs, the read-only TUI (superseded for create, leave, retry and rename by the 2026-12-11 maintainer decision in [P11-003](TODO.md#p11-003--implement-networks-screen); admitting or removing a peer key stays a shell command)
  decision, closed Join, absent live routing, and disabled sharing boundaries.
- [x] **CR-F7-06:** Link original affected tasks to remediation evidence without closing their
  unrelated product/hardware criteria; mark superseded summaries clearly.
- [x] **CR-F7-07:** Complete a final source/document comparison at the candidate revision;
  remove dependence on temporary review artifacts and validate internal links.

**Acceptance:** No known current-state contradiction remains for these findings. Documentation
states which software, installed-system, physical, and product gates have actually passed.

**Accepted (2026-11-13):** met; see [evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-f7--documentation-reconciliation-2026-11-13).
CR-CLOSEOUT repeats the source/document comparison at the final revision.

## CR-INTEGRATION — Exercise corrected component boundaries

- [x] **CR-INTEGRATION-01:** Run actual client and desktop/TUI watchers against a private broker
  with idle loss, compatible/incompatible replacement, queued events, and controlled owner races.
- [x] **CR-INTEGRATION-02:** Drive real DaemonService requests/worker publications from one
  connection and verify a second observer refreshes without manually emitting the expected event.
- [x] **CR-INTEGRATION-03:** Test publication/subscription startup races, burst coalescing,
  notification failure after commit, and client-link changes with unchanged aggregate health.
- [x] **CR-INTEGRATION-04:** Combine fresh capabilities, a fake network runtime, service status,
  and published readiness in one unavailable-at-startup recovery scenario.
- [x] **CR-INTEGRATION-05:** Check graph updates against routing/forwarding consumers and failed
  operations against complete before/after snapshots.
- [x] **CR-INTEGRATION-06:** Exercise maintenance cleanup ordering with active owned/foreign
  resources and package lifecycle calls, including failure followed by retry.
- [x] **CR-INTEGRATION-07:** Add the regressions to CI explicitly. Document any ignored broker
  tests' exact invocation, and verify no test requires an ordinary host network mutation.

**Acceptance:** Tests fail when the original boundary defects are deliberately restored and
pass with corrected behavior. Passing helper tests or mock notifications alone are insufficient.

**Accepted (2026-11-13, `d1d86a5`):** met; every restored defect fails its tests. See
[evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-integration--corrected-boundaries-end-to-end-2026-11-13).

**Correction (2026-11-13, follow-up review):** the integration suite passed while REV-01..04 were present, so it did not cover those boundaries. FU-INTEGRATION (`41417a9`) adds them with negative controls; see [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md).

## CR-VALIDATE — Qualify the exact software candidate

- [x] **CR-VALIDATE-01:** Run Rust formatting, locked workspace check, strict all-target Clippy,
  and the full locked workspace test suite at the candidate SHA.
- [x] **CR-VALIDATE-02:** Run daemon `experimental-join` software tests while verifying ordinary
  package/default builds retain the closed production join gate.
- [x] **CR-VALIDATE-03:** Run all five existing isolated broker checks plus new owner/watch/
  publication regressions and the Python socket-tooling tests.
- [x] **CR-VALIDATE-04:** Run pinned frontend install, format/lint/type checks, component/StrictMode
  tests, and production build; validate any changed theme token contrast.
- [x] **CR-VALIDATE-05:** Build both Debian packages, inspect manifests/dependencies/embedded
  frontend, and execute the packaged lifecycle and isolated upgrade/migration/removal/purge tests.
- [x] **CR-VALIDATE-06:** Record actual commands, test results, revision, package hashes, and
  limitations; inspect exact-head CI through Ralph Bridge per repository procedure.
- [x] **CR-VALIDATE-07:** Recheck authorization, pin/exporter/revocation, rollback, foreign-state
  preservation, stable identity, schema migration, no replay, and disabled sharing regressions.

**Acceptance:** Required software checks and exact-revision CI pass. Any hardware deferral is
explicitly recorded; software success alone does not complete CR-F5 or CR-CLOSEOUT.

**Accepted (2026-11-13, `42ae7ab`):** met; see [evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-validate--software-candidate-2026-11-13).

## CR-QUALIFY — Validate active-network cleanup in an isolated system

- [x] **CR-QUALIFY-01:** Prepare a disposable VM/test machine with actual NetworkManager,
  systemd, and candidate packages; capture versions, source SHA, and package hashes.
- [x] **CR-QUALIFY-02:** Create a supported owned bridge/address/profile and foreign comparison
  fixtures. Remove while active; inspect actual backend and kernel state independently.
- [x] **CR-QUALIFY-03:** Repeat with daemon already stopped, Bluetooth unavailable, partial
  backend failure/recovery, repeated cleanup, remove-then-purge, and direct purge.
- [x] **CR-QUALIFY-04:** Prove identity/membership survive ordinary remove, purge occurs only
  after cleanup, and upgrade/restart do not accidentally execute removal policy.
- [x] **CR-QUALIFY-05:** Verify no owned active profiles/addresses/routes/interfaces remain,
  foreign/default state is preserved, and the forwarding baseline is respected with its lease.
- [ ] **CR-QUALIFY-06:** On an explicitly designated Bluetooth test rig, qualify owned PAN
  attachment/registration teardown and compare foreign Bluetooth/network state before/after.
- [x] **CR-QUALIFY-07:** Record real adapter recovery and connected-UI observation where those
  hardware claims are made; distinguish them from fake-runtime capability tests.
- [ ] **CR-QUALIFY-08:** Store reproducible evidence and unresolved cases in a versioned record
  linked here and in the hardware tracker. If equipment is deferred, keep this task open.

**Acceptance:** Observed installed-system state supports the cleanup claims, and physical PAN
claims have identified hardware evidence. Synthetic dpkg roots are not sufficient qualification.

**Blocked (2026-11-13):** needs a disposable VM or test machine with real NetworkManager and
systemd, and a designated Bluetooth test rig; none is available to this work. Kept open. The
procedure and evidence checklist are in [CR-QUALIFY-PROCEDURE.md](CR-QUALIFY-PROCEDURE.md).

**Part A run (2026-11-17, `3cc06a7`): FAILED.** Record:
[CR-QUALIFY-A-EVIDENCE-2026-11-17.md](CR-QUALIFY-A-EVIDENCE-2026-11-17.md). A disposable Debian 13
VM (NetworkManager 1.52.1, no adapter) met CR-QUALIFY-01. Every removal-cleanup expectation held,
but reinstalling after a remove leaves `blueroute.service` disabled and stopped (QA-A-01, a
maintainer-script defect), so 02–05 stay open until a fixed candidate passes a rerun. The record
also lists two minor product findings (QA-A-02, QA-A-03), procedure and runbook defects to fix
before the rerun (QA-A-04..06, 09), an environment limit (QA-A-07) and an open question (QA-A-10). Part B (06–07) is not started; 08 stays open with it.

**Part A rerun (2026-11-17, `fc93e98`, CI 44188257738): PASSED.** Record:
[CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md](CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md). The fixes (`8dcf85a`,
`d31a7b5`, `fc93e98`) held on the installed system, so CR-QUALIFY-02..05 are met. The "with
`bluetoothd` running" variants need an adapter and stay with Part B. CR-QUALIFY stays open for
Part B (06–07) and 08.

**Part B, B1 host teardown (2026-12-11): first run FAILED, rerun PASSED.** Record:
[CR-QUALIFY-B-EVIDENCE-2026-12-11.md](CR-QUALIFY-B-EVIDENCE-2026-12-11.md). On a two-machine
Debian 13 rig, removing the package on the host left a client attached outside BlueRoute connected
(RIG-02: BlueZ 5.82 never disconnects a NAP's clients). Fixed by disconnecting the clients bridged
into the host's own bridge on every host teardown; the rerun passed every check of B1's first
half. CR-QUALIFY-06 stays open for B1's joined-client half; 07 and 08 stay open.

- [x] **RIG-02:** Host teardown (live leave, leave after restart, removal) disconnects the clients
  whose NAP sessions the kernel shows bridged into the owned bridge, and observes them gone.
- [x] **RIG-01:** A host with no clients must not report Degraded or cycle its control listener.
  Host operations wait for the transition guard instead of failing on contact; idle host Healthy
  for 150 s on the rig.
- [x] **RIG-03:** Restarting the daemon while hosting must restore the host (NAP, advertisement,
  listener) without `AddressConflict` from its own bridge address. The owned bridge's own subnet
  route is exempt like its address; restart with and without a client verified on the rig.

**Part B, B1 joined client and B2 (2026-12-11).** Same record. The first real two-machine join
found RIG-04..09, all fixed (`799afef`, `6df2d84`) and verified on the rig: the client joined in
7 s, traffic flowed both ways, and client-side removal failed with Bluetooth stopped and succeeded
with it running. B2 passed: adapter recovery, and the connected desktop and TUI (create and leave
shown within 0.5 s, lost contact within 0.4 s, refresh after restart without user action), so
CR-QUALIFY-07 is met. Still open: a PANU link to a third device being left alone (needs a third
machine), so CR-QUALIFY-06 and 08 stay open.

**Consolidated review qualification (2026-12-12, `6151bd1`).** Installed package checks on the
client machine: upgrade, removal with a committed but unfinished host leave, abort on an
unreadable closing record, reinstall, purge and restore
([CCR-QUALIFY-04](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-qualify-04-installed-package-checks-on-the-client-machine-c-2026-12-12)). The two-machine rig re-check of host close,
ordinary-loss recovery and client leave ([record](BR-RIG-EVIDENCE-2026-12-12.md#ccr-qualify-01-and--03-the-rig-candidate-6151bd1-2026-12-12-evening)). Each compared NetworkManager and
interface state before and after, and found no change outside BlueRoute's own. Still open: a PANU
link to a third device being left alone (BR-02, needs a third machine), so CR-QUALIFY-06 and 08
stay open.

- [x] **RIG-04:** A join before the host is seen must not block later joins: the host lookup runs
  in the read-only preflight.
- [x] **RIG-05:** A joined client's PANU link is made by NetworkManager from an owned Bluetooth
  profile that carries the lease address; leave and removal delete it last.
- [x] **RIG-06:** Owned host bridges have STP off, so a new client forwards at once.
- [x] **RIG-07:** The pre-dial lease check matches NetworkManager's normalized observation by
  segment and names devices by their IP interface.
- [x] **RIG-08:** The join commit waits briefly for the peer-pin lock.
- [x] **RIG-09:** PANU activation is retried when NetworkManager loses the udev rename race.

**Join acceptance on the rig (2026-12-11, `be9ed69`):** proving join under traffic, restarts and
link loss found eight more defects, all fixed and verified on the rig; see
[P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md).

- [x] **RIG-10:** Wait for NetworkManager's Bluetooth device for the host before connecting.
- [x] **RIG-11:** A control failure proven clean does not block the next join.
- [x] **RIG-12:** A host that fails authentication is reported with its own error
  (`org.blueroute.Error.PeerAuthenticationFailed`, API 1.8), not as a PolicyKit denial.
- [x] **RIG-13:** The control session survives bulk transfers: real idle deadline on the host,
  retryable handshake timeouts with a 15 s budget, and the client reads the host's frames.
- [x] **RIG-16:** The address that comes back with a re-established link is adopted, not a
  conflict.
- [x] **RIG-18:** The host check restores an owned address removed from the interface by hand.
- [x] **RIG-19:** A join finds a host discovery has not seen yet, scanning for up to 30 s.
- [x] **RIG-20:** A hosting daemon no longer re-reads NetworkManager twice every 250 ms
  (7.8% → 1.0% CPU on the rig).
- [x] **RIG-21:** A host cached without its network service is reported as "pair again", not as
  "is it paired?".
- [x] **RIG-22:** A failed link attempt that provably left nothing behind does not block the next
  join.
- [x] **RIG-23:** A joined client rereads NetworkManager every 5 s, not every second, on reused
  bus connections (2.5% → 1.3–2.3% CPU on the rig).
- [x] **RIG-27:** A joined client rereads NetworkManager when NetworkManager reports a change, and
  every 30 s otherwise (1.2–1.5% → 0.85–0.98% CPU on the rig).
- [x] **RIG-28:** A joined client rechecks its BlueZ link when BlueZ reports a change to that
  link, and every 10 s otherwise (0.85–0.98% → 0.67% CPU on the rig; link loss still noticed
  within 1.3 s).
- [x] **RIG-29:** A hosting daemon with no session and no handshake in progress runs its
  listener's NetworkManager-backed ownership recheck every 3 s instead of every 1 s, and reads
  only the saved membership (a small local file) on each 250 ms tick, which starts the full
  recheck at once after a leave or network change. Live sessions are still rechecked every
  second, and every connection is still accepted only through fresh ownership observations.
  Rig A/B, hosting idle, 60 s each, two rounds: control thread 67 → 36 and 63 → 35 ticks, daemon
  2.40 → 1.50 % and 2.20 → 1.40 %; the listener closed 0.7 s after a leave (about 1 s before) and a
  connection was still picked up in 67 ms. Readings vary about twofold between runs on the rig host (H), so
  the earlier "1.7 % against 1.0 %" was within that noise, not a regression. (A first version that
  rechecked every 5 s with no membership read was faster still but left the listener up to 5 s
  after a leave; the existing worker tests caught it.)
- [x] **RIG-30 (PASSED ON ONE ADAPTER PAIR, 2026-12-15, `6290d0c`; [rig re-test 2026-12-15](P9-004-RIG-RETEST-EVIDENCE-2026-12-15.md)):** A client leave
  during a reconnect could leave the link behind. On the rig (build `fa588ae`, acting on) the
  leave deleted the client's owned profile, and the reconnect run, already inside a step, added
  and activated it again 0.2 s later: `Left`, but the link and profile stayed and the next join
  was refused with `AddressConflict`. `cancel()` only raised the run's stop flag. Now a leave
  cancels and then waits (without blocking the D-Bus executor) for the run's thread to end,
  at most 20 s, before it removes anything; a run that does not end in time refuses the leave
  with nothing removed. A cancelled run makes no new link or lease, and no move between hubs
  starts a run until the leave finishes or the user retries. Tests: a leave waits for a run
  held inside a step; a run that does not stop in time refuses the leave and any move.
  Sabotage checked: dropping the run handle on cancel (the old behaviour) fails both.
- [x] **RIG-31 (PASSED ON ONE ADAPTER PAIR, 2026-12-15, `6290d0c`: readmitted 1 s after a client restart and 1.7 s after a host restart; [rig re-test 2026-12-15](P9-004-RIG-RETEST-EVIDENCE-2026-12-15.md)):** With acting on,
  the first host refused a joined client's next control session after the client's daemon
  restarted, and the client could not recover until the host restarted. Two causes: a joined
  client signed no radio hint, so the host's actuator could never name the client's link and
  its allow-list stayed empty; and that allow-list gated control sessions, the only way records
  travel, so a hub without a member's current record (after a host restart, or after the record
  expired) refused it for good. Now a joined client signs the address of the adapter its link
  uses (acting on only), and a hub refuses a session only to a client its adopted plan attaches
  to another hub and that is not linked here (decision 2026-12-15; SPEC invariant 19). Tests:
  the client record builder; the T6d3e stand-in now signs its clients' records with that
  builder and checks that a just-started host admits its still-linked clients before any record
  arrives; the operator's `assigned_elsewhere`; the board and the worker over mutual TLS.
  Sabotage checked: a client signing no address, refusing clients still linked during their
  release, not computing the refusals, and refusing everyone once any refusal exists. Not
  tested: the join control's BlueZ read of the link's adapter address (needs a real link).
- [ ] **RIG-32 (SOFTWARE COMPLETE / HARDWARE RE-TEST NEEDED, 2026-12-15; seen once):** A joined client's session ended because its
  periodic check of durable peer approval found the approval store briefly locked by another
  reader in the same daemon (the error says "retry safely"), and supervision treated that as an
  authorization failure. The client reconnected at once and its link stayed up. With acting on
  the store has more readers, so this is likelier. Fixed: durable authorization
  (`DurablePeerTrustOperations::lock_state`) waits up to 1 s for the lock, as the join commit
  already did (RIG-08); every holder keeps it for one read-modify-write or frame decision. A lock
  still held after the wait fails closed. Test: a lock released after 100 ms is waited for;
  sabotage (failing at once again) fails it. The existing test that holds the lock throughout
  still fails closed.
- [ ] **RIG-33 (SOFTWARE COMPLETE / HARDWARE RE-TEST NEEDED, 2026-12-15; seen once, acting off):** A client daemon restarted 27 s
  after its host's restart. The host logged the old session ending at the same moment the new
  one arrived, and the client's first reconnect failed in setup ("outbound PANU control
  TLS/Hello/registry admission failed"). The client took that as needing a person: it stopped
  at `needs_attention`, health Degraded, with its link still up. A plain `network reconnect`
  was established 3 s later. The host's reason is not recorded (its journal was not read).
  Cause (from the host's journal): the host's durable authorization of the new session found
  the peer approval lock briefly held ("another BlueRoute daemon is updating peer approval;
  retry safely") and denied the session, the same cause as RIG-32. Fixed with RIG-32: durable
  authorization now waits up to 1 s for that lock, and a lock still held after that fails
  closed as before. A client still cannot tell a transient host refusal from a key mismatch, so
  a refusal for any other transient reason would still stop at `needs_attention` ([rig re-test 2026-12-15](P9-004-RIG-RETEST-EVIDENCE-2026-12-15.md)).
- [x] **RIG-24:** A client restores an owned address removed from its live link, instead of
  stopping at `needs_attention`.
- [x] **RIG-25:** Leave and cleanup treat a Bluetooth object BlueZ no longer has as absent, in
  either of zbus's error forms.
- [x] **RIG-26:** A host re-registers its NAP and advertisement after its adapter is unplugged and
  replugged.

Code review of the 2026-12-11 commits (`29d94c9~1..447ae4f`), findings checked against the code:

- [x] **RV-01:** A host leave whose client disconnect fails keeps the address and the bridge, so a
  retry can still prove the stuck client is ours (it used to remove the bridge anyway, leaving the
  client attached for good).
- [x] **RV-02:** Host teardown disconnects every client through BlueZ before ending any kernel
  session, tries every client even when one fails, and keeps the kernel session of a client BlueZ
  could not drop, so a retry finds it. Rechecked on the rig: a plain client of the rig host (H) dropped on
  both ends 2.75 s after `network leave`, with nothing left behind.
- [x] **RV-03:** A client that leaves by itself during host teardown no longer aborts it; its
  vanished session counts as gone and the other clients are still disconnected.
- [x] **RV-04:** The support bundle replaces a display name wherever it appears, including error
  text, not only in its own field (names under three characters stay field-only).
- [x] **RV-05:** One stalled incoming control connection no longer freezes the host's control
  worker for the 15 s handshake budget (RIG-13): each TLS and Hello exchange runs on a helper
  thread (at most 4 at once), its result passes the same post-TLS ownership gate on the worker,
  and pending handshakes are cut short when their listener is retired or the worker stops. A
  test shows an enrolled client admitted at once behind a silent connection (the old worker timed
  it out after 15.6 s); not rechecked on the rig, which would need an update on the workstation.
- [x] **RV-06:** The support bundle takes a separated hardware address of six or more pairs whole
  (an EUI-64 kept its last two bytes) and keeps a `git describe` hash in a version.
- [x] **RV-07:** SPEC and the API docs say a revoked peer's live host session ends within about a
  second (the RIG-20 supervision interval), not on every tick.

## CR-CLOSEOUT — Review all findings and reconcile original gates

- [x] **CR-CLOSEOUT-01:** Review each F1–F8 fix against the companion specification, original
  reproduction, adverse cases, security invariants, and integration evidence.
- [x] **CR-CLOSEOUT-02:** Confirm all eight findings have source/commit, regression or
  documentation-comparison results, software outcome, and required qualification evidence linked below.
- [x] **CR-CLOSEOUT-03:** Recheck affected original tasks; retain every unsatisfied physical,
  product, join/routing, support, and release acceptance criterion.
- [-] **CR-CLOSEOUT-04:** Resolve remaining contradictions or blockers before marking the
  remediation COMPLETE. Record a software milestone separately if hardware remains deferred.

**Acceptance:** Every applicable criterion is evidenced, all eight findings are resolved, and
the final status does not imply completion of the rest of the product roadmap.

**Progress (2026-11-13):** software milestone recorded; 01–03 met, 04 waits on CR-QUALIFY. See
[evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-closeout--software-milestone-2026-11-13).

**Correction (2026-11-13, follow-up review):** the review behind this milestone missed REV-01..04 and accepted GAP-01 as a limitation. This milestone is superseded by the follow-up's closeout; see [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md).

## Evidence ledger

Fill entries as work is qualified. Link concrete records; do not replace evidence with a checkmark.

| Task / finding | Fix SHA / source | Regression and software results | Installed-system / physical evidence | Remaining gate | Status |
| --- | --- | --- | --- | --- | --- |
| CR-BASE | `a57539e`; F5 fixtures `0b0beab` | Baseline failures recorded in [evidence](CODE_REVIEW_REMEDIATION_EVIDENCE.md#cr-base--baseline-and-reproductions-2026-11-13) | Preserve recorded baseline scope | None | COMPLETE |
| CR-F8 / F8 | `b3ba0bd` | 5 `owner_race` tests pass (2 fail with the baseline client); all checks and bus suites green | Not required for the owner-race defect | None (CI 43518870135) | COMPLETE |
| CR-F2 / F2 | `e283b4e` | `owner_watch` (3), `watcher` (5), setup race in `owner_race`; UI stale-label tests; all checks green | Private broker sufficient for the reported defect | None (CI 43518870135) | COMPLETE |
| CR-F1 / F1 | `4de29b1`; review fix `42ae7ab` | `state_events` (8), daemon-to-watcher, link-phase and peer-snapshot tests; all checks green | Radio claims remain separate | None (CI 43520783589) | COMPLETE |
| CR-F3 / F3 | `4583c6e` | 11 `cr_f3` tests (4 failed on baseline); workspace green | Not required for pure graph consistency | None (CI 43518870135) | COMPLETE |
| CR-F4 / F4 | `6025bbf` | 5 `cr_f4` tests (1 failed on baseline); workspace green | Adapter behavior if claimed (not claimed) | None (CI 43518870135) | SOFTWARE COMPLETE |
| CR-F5 / F5 | `0b0beab` | 10 removal, 4 binary, lifecycle and real-dpkg tests green locally | Required: CR-QUALIFY (open) | Installed-system/physical qualification | SOFTWARE COMPLETE / QUALIFICATION DEFERRED |
| CR-F6 / F6 | `25e6984` | 8 `useDaemon` tests (4 fail with the baseline hook); desktop checks green | Not required for effect ownership | None (CI 43518870135) | COMPLETE |
| CR-F7 / F7 | `73537c1` (docs) | Facts rechecked against source and packages; 0 broken links | Preserve existing records (preserved) | Final comparison at CR-CLOSEOUT | COMPLETE |
| CR-INTEGRATION | `d1d86a5` | Real watchers, producers and consumers on private buses; every restored defect fails | Isolated-system results where relevant (CR-QUALIFY) | Boundary regressions included in CI (done) | COMPLETE |
| CR-VALIDATE | `42ae7ab` | All checks, bus suites, packages, packaging tests; CI 43520783589 | No physical claim from CI | None | COMPLETE |
| CR-QUALIFY | `fc93e98` (Part A) | Part A failed on `3cc06a7` ([record](CR-QUALIFY-A-EVIDENCE-2026-11-17.md)), fixed in `8dcf85a`/`d31a7b5`/`fc93e98` | Part A rerun 2026-11-17: PASSED ([record](CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md)); Part B not run (no rig) | Part B (06–07), 08 | OPEN (Part A passed; Part B pending) |
| CR-CLOSEOUT | `42ae7ab` | Independent review, one defect fixed; original states unchanged | Pending CR-QUALIFY | CR-CLOSEOUT-04 after CR-QUALIFY | SOFTWARE MILESTONE |
