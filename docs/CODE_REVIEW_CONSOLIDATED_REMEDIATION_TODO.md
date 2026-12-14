# Consolidated review remediation TODO

**Status** · SOFTWARE COMPLETE, 2026-12-12: C-01, C-02 and C-03 closed in software and qualified
on the rig and an installed client within their recorded scope; remaining hardware gates are
listed under CCR-CLOSEOUT. (At creation: planned, all corrective acceptance open.) Historical
record since 2026-12-13: later findings and their current status are in the
[follow-up TODO](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md) (see the authority note in the register)  
**Reviewed source** · `af56171fa73b4c510abb056b7ef2658ea56b7a9b`  
**Companion specification** · [Remediation requirements](CODE_REVIEW_CONSOLIDATED_REMEDIATION_SPEC.md)  
**Evidence record** · `CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md`, created by CCR-BASE-01  
**Reviewed summaries** · [SPEC_CONSOLIDATED.md](SPEC_CONSOLIDATED.md) ·
[TODO_CONSOLIDATED.md](TODO_CONSOLIDATED.md) (baseline `050cb4a`)  
**Original acceptance gates** · [TODO.md](TODO.md) ·
[HARDWARE_ACCEPTANCE_BACKLOG.md](HARDWARE_ACCEPTANCE_BACKLOG.md)

This backlog addresses C-01, C-02 and C-03 from the consolidated review. Existing P0–P19, BR and
earlier review IDs retain their original meanings. The new CCR IDs organize baseline capture,
integration, validation, qualification and closeout. Each checkbox requires its stated behavior
and evidence before acceptance. Source code and earlier successful tests are starting evidence.

Record exact source and commands when a candidate is qualified. Distinguish implementation,
software validation, installed-system results and physical results. A parent remains open while
required children or its own acceptance criteria are unsatisfied. If physical qualification is
deferred, record software completion and continue independent software work.

## Tracking and execution rules

- Use the stable `CCR-*` and `C-0n-*` IDs in commits, tests and evidence, alongside the original
  task ID they advance (for example `fix(C-01, BR-03): ...`). Earlier `CR-*`, `FU-*`, `LC-*`,
  `BR-*` and `P*` IDs keep their meanings and records; this backlog supplements them.
- `[ ]` pending, `[-]` in progress, `[x]` accepted, `[!]` blocked with a stated reason. The
  register below is the task authority for this work. Keep it consistent with its subtasks.
- A checkbox requires implementation plus its acceptance evidence. Parent acceptance applies in
  addition to its leaves. Creating this document, or an existing suite passing, establishes no
  fix.
- Record evidence in the versioned evidence record named above, linked from the register at the
  end: exact SHA, tests and fixtures, requirement and finding IDs, commands and results, the
  restored-defect negative control, and limitations. Do not depend on temporary review artifacts.
- Software work does not wait for equipment. Keep installed-system and physical gates open until
  evidenced, and record software completion separately. Unit and private-broker tests never touch
  the host's own services, package state or Bluetooth hardware.
- Keep production join closed by default, Internet sharing off, front ends free of networking
  logic, and the authorization, pinning, ownership and schema invariants intact. Use the pinned
  toolchains and the repository's commit and CI workflow.

## Maintainer decisions (2026-12-12)

These decisions are inputs to this work. They are recorded with rationale in their own documents.

- **Same-peer disconnect (BR-02).** A leaving host may disconnect the whole Bluetooth device of
  each client proven attached to its owned bridge, which also drops that peer's other profiles.
  Other devices and links to third devices stay protected.
  [CR-F5 decision](CR-F5-REMOVAL-CLEANUP.md)
- **Client leave proof (BR-06).** A joined client's leave counts a missing host device object
  (unpaired) or no Bluetooth adapter at all as proof that the link is gone. Package removal keeps
  the separate, stricter unresolved-proof rule. [Join orchestration](P6-004-JOIN-ORCHESTRATION.md)
- **CI evidence.** Exact-revision CI is inspected with the GitHub CLI (`gh run`), recording run
  IDs.
- **C-02 transaction design (decided 2026-12-12).** Option A of
  [the C-02 design](C-02-HOST-CLOSURE-DESIGN.md): read-only preparation of every check that can
  fail, then a durable closing intent, then the `NetworkClosed` announcement, teardown, the
  `NotMember` save and clearing the intent. No wire change. The answers to its questions:
  1. Once the intent is durable the leave is irreversible: it can be finished, not cancelled, and
     nothing restores hosting for that network.
  2. The intent lives in a sidecar file like `pending-join-v1`, so the v3 membership schema is
     unchanged; the membership role is also set to unknown, which every existing restore path
     already refuses (safe on downgrade). *Amended 2026-12-13 (CCR-R1): that role write was best
     effort and came after the commit. It now comes before the commit, after a preparation
     record, and both are checked; see the [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md).*
  3. Unfinished cleanup is retried by the 15 s maintenance tick with backoff and at once by a
     repeated leave; status shows "closing, cleanup pending" with the last error.
  4. A partial leave is reported as a new error kind (leave committed, cleanup pending) with its
     own CLI exit status, so older front ends still get a readable error and the API version
     does not change.
  5. The notification budget scales with the session count: 500 ms per session, capped at 5 s.
  6. Create and join are refused while a closure is pending.
  7. New client admissions are refused once closing starts.
  8. Slow client probing after `NetworkClosed` (option B) is not added now.
  9. Package removal finishes a pending closure: a `Member` with no role that the closing record
     names gets host-only cleanup; every other unresolved role still fails cleanup
     ([CR-F5](CR-F5-REMOVAL-CLEANUP.md)).

## Register and dependencies

**Authority (CCR-R3-01, 2026-12-13).** This register owns the task state of this backlog; the
evidence register at the end holds evidence only, and rows labelled archived there are
historical. The states here are those accepted at this backlog's closeout on 2026-12-12 and
stay as recorded. Defects found afterwards, and the re-evaluation of the C-02-02, -03, -06,
C-03-02, -05, -06, -07 and CCR-CLOSEOUT acceptance against them, are tracked in the
[follow-up TODO](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#register-and-dependencies), which owns
their current status (CCR-R1, CCR-R2 and CCR-R3). Until CCR-R3-07 records a verdict, a `[x]`
here is not current acceptance of those criteria.
*Later (2026-12-13, CCF-CLOSEOUT-02): the three follow-up findings are closed (CCR-R1 in software); see the
[closeout journal](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccf-closeout-02-leaves-parents-findings-and-authority-2026-12-13).*

| Task | Outcome | Dependencies | State |
| --- | --- | --- | --- |
| CCR-BASE | Reproducible current baseline and sensitive failure fixtures | Current working tree and applicable guidance | [x] |
| C-01 | Advertisement recovery progresses after failed registration | CCR-BASE | [x] |
| C-02 | Host closure and client recovery agree through failures | CCR-BASE and documented transaction design | [x] |
| C-03 | Current documents and task inventories agree with code and decisions | CCR-BASE, then C-01/C-02 for final comparison | [x] |
| CCR-INTEGRATION | Actual backend and service/client boundaries are exercised | Relevant C-01/C-02 implementation | [x] |
| CCR-VALIDATE | Exact candidate software and package validation | C-01/C-02, CCR-INTEGRATION and current documentation | [x] |
| CCR-QUALIFY | Scoped physical and installed-system evidence | Software candidate and designated isolated equipment | [x] |
| CCR-CLOSEOUT | Findings, requirements and original gates reconciled | Applicable tasks and recorded qualification outcomes | [x] |

**Order of work.** Start with CCR-BASE. C-01 and C-02 are independent after it and can proceed in
parallel. C-01 needs no maintainer decision. C-02 starts with its transaction design (C-02-01),
which needs the maintainer decision above before C-02-02 onward change wire or persistence
behavior. C-03-01..04, C-03-06 and the inventory part of C-03-07 can start immediately; C-03-05
and the final comparison wait for C-02. CCR-INTEGRATION follows each implementation, then
CCR-VALIDATE on one candidate containing both fixes. CCR-QUALIFY needs that candidate and the
designated rig (and an isolated system for injected persistence failures). CCR-CLOSEOUT can record
a software milestone before CCR-QUALIFY completes.

## CCR-BASE — Preserve the baseline and reproduce the failures

**Requirements** · SAFE-01 through SAFE-05, VERIFY-01.

- [x] **CCR-BASE-01** Record HEAD, dirty state, versions and applicable repository guidance. Read
  current SPEC/TODO, the consolidated documents, this specification and later dated decisions.
  Reconcile changes since the reviewed SHA before implementation.
  Evidence: reviewed SHA `050cb4a`; work began at `af56171` (13 commits later, none touching the
  C-01/C-02 paths: P6-011 fix and docs, P7-006, rig records). Clean tracked tree apart from the
  untracked review docs and agent folders. Toolchain Rust 1.95.0, zbus 5.19.0; rig on BlueZ 5.82
  and NetworkManager 1.52.1. Guidance read: `CLAUDE.md`, `SPEC.md`, `TODO.md`, the consolidated
  pair, this spec and the 2026-12-11/12 decisions (above).
- [x] **CCR-BASE-02** Preserve C-01's sequence in repository evidence with source paths and a
  failing expectation. Capture old-object removal, rejected new registration and local object
  removal, then a later recovery on the same owner/adapter.
  Evidence: `crates/blueroute-linux/tests/advertisement_lifecycle.rs`,
  `scenario_rejected_registration_then_repair_registers_again`: old object stopped, new
  registration rejected (local object removed), then a repair on the same owner/adapter. It fails
  on the reviewed code ("Interface not found"), shown again by CCR-INTEGRATION-01. Source:
  `crates/blueroute-linux/src/network_discovery.rs` (`remove_advertisement_object`).
- [x] **CCR-BASE-03** Preserve C-02's service-to-client sequence with injected teardown and
  membership-write failures. Assert the failed host operation and the client's resulting
  recovery state, including a host restored after persistence failure.
  Evidence: `apps/daemon/src/closure_tests.rs`, the three `announced_then_*` regressions (ownership
  refusal, save failure with restored hosting, save and restore failure) failed 3 of 3 on the
  announce-first code: [output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-02-before-the-fix-announce-first-order-at-d1544f6). They assert the failed host operation
  and the client's state (terminal closure while the host kept or restored hosting).
- [x] **CCR-BASE-04** Inventory C-03 discrepancies and their authority. Include BR fix status,
  same-peer disconnect acceptance, missing-device/no-adapter leave, P6-011/P7-006, current
  control messages, Part A/B summaries, permissions advice and the BNEP policy discrepancy.
  Evidence: [inventory](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-reconciliation-evidence):
  BR fix commits, same-peer disconnect and missing-device decisions, P6-011/P7-006, the BNEP
  unsafe-policy wording, TUI read-only statements, permissions advice and Part A/B rows. Control
  messages (C-03-05) are listed as open there.
- [x] **CCR-BASE-05** Confirm fixtures use private brokers, temporary stores, isolated package
  roots and loopback. Record which later experiments require designated physical or installed
  systems. Retain default join, authorization and ownership protections.
  Evidence: the C-01 fixture owns `org.bluez` on a `dbus-run-session` bus and re-runs itself with
  `DBUS_SYSTEM_BUS_ADDRESS` set to it (a guard stops the scenarios outside the child). The C-02
  tests use `tempfile` stores and mutual TLS on loopback, and the bus test uses a stand-in
  PolicyKit on the session bus. No fixture uses Bluetooth, NetworkManager or a package root.
  Physical or installed work: CCR-QUALIFY-02 (done on the rig), -03 and -04, BR-02's third device.
  Join gate, PolicyKit and ownership checks are unchanged.

**Acceptance.** Each finding has a durable reproduction or concrete document/source comparison.
The failed assertions establish the actual reported condition, with source SHA and fixture scope.

## C-01 — Restore advertisement recovery through the real lifecycle

**Requirements** · ADV-01 through ADV-04.  
**Original work** · BR-03, P6-002, P6-009, P13-001/002/004.

- [x] **C-01-01** Trace BlueZ registration and local object export/removal through start, stop,
  failure cleanup and running repair. Define which missing-object cases are completed work and
  which errors require a retained retry state.
  Evidence: commit `3e578b9` message and `local_object_absent` doc. Completed work: zbus
  `InterfaceNotFound` and fdo `UnknownObject`/`UnknownInterface` on local removal, and BlueZ
  `DoesNotExist` on unregister. Retained retry state: transport failures, other removal errors and
  BlueZ errors. Repair state (`advertised`, owner, adapter) is kept on failure (`single_star.rs`
  `reassert_host`).
- [x] **C-01-02** Implement idempotent removal or explicit exported-object lifecycle handling.
  Resume after a rejected registration when its object is already gone. Preserve the current
  BlueZ owner/adapter and valid NAP progress, avoiding duplicates or foreign mutation.
  Evidence: `3e578b9`. Both removal sites go through `remove_advertisement_object`. No duplicate
  (`scenario_unchanged_sample_after_repair_adds_no_second_registration`), NAP progress kept
  (`a_failed_advertisement_after_nap_repair_is_retried_and_never_reads_as_healthy`, one NAP
  start), and only BlueRoute's own object is touched. CI run 48984583103.
- [x] **C-01-03** Exercise repeated cleanup and repeated failed registration before eventual
  success. Include already absent local objects, BlueZ-side absence, an actual backend error,
  owner replacement and a settled successful host.
  Evidence: backend, on a private bus (`advertisement_lifecycle.rs`): already absent local object,
  BlueZ-side absence, several rejections, real backend error, owner replacement, settled host.
  Daemon repair (`single_star` `host_bluetooth`):
  `a_real_cleanup_failure_keeps_the_repair_pending_until_it_succeeds` and
  `a_cleanup_failure_after_an_owner_change_keeps_the_change_pending`. Both fail when a stop
  failure is ignored ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-01-03-and-c-01-05-stop-failure-ignored-in-reassert_bluetooth-host-check-always-ok)).
- [x] **C-01-04** Add a private-broker BlueZ fixture using the production advertisement lifecycle
  and existing repair entry point. Assert the next registration attempt reaches BlueZ after
  the rejected object's removal and recovers with one valid advertisement.
  Evidence: `single_star::repair_bus_tests` (`fc324c3`): the daemon's `reassert_bluetooth` with the
  real `BluezBackend` against a stand-in BlueZ (adapter UUIDs with NAP, LEAdvertisingManager1)
  on a private bus. After a rejected registration removed the local object, the next running
  check registers again (`Ok(true)`), keeps adapter and owner, leaves one registration, and an
  unchanged sample does nothing. With the reviewed removal behaviour restored it fails at the
  entry point with "Interface not found" ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-01-04-local_object_absent-forced-to-false-at-fc324c3)). The NAP re-registration
  step needs a real bridge and is driven only against the fake (`host_bluetooth`); the first
  rejection uses the backend calls that step makes.
- [x] **C-01-05** Verify incomplete hosting stays visibly degraded and successful repair restores
  serving readiness without daemon restart. Keep current addresses, ownership and unchanged
  samples correct. Link the required physical discovery run to CCR-QUALIFY.
  Evidence: `runtime_health::an_incomplete_host_reads_degraded_until_a_running_check_repairs_it`
  (Status and diagnostics read Degraded on each rejected check, Healthy after the repairing check
  and after an unchanged sample, same daemon). It fails if the host check ignores the repair
  result. Physical run: CCR-QUALIFY-02 (rig, 2026-12-12).

**Acceptance.** The same runtime recovers after failed advertisement registration. The backend
regression fails on the reviewed repeated-removal behavior and passes after correction. Actual
cleanup errors remain visible and retryable.

## C-02 — Coordinate terminal closure with the host transaction

**Requirements** · CLOSE-01 through CLOSE-07.  
**Original work** · P6-008, P7-006, CR-INTEGRATION and lifecycle qualification.

- [x] **C-02-01** Document the selected transaction sequence and committed-closure point. Cover
  durable intent, notification while transport exists, teardown, persistence failure, rollback,
  cancellation and restart. Identify affected API, worker and control-session contracts.
  Evidence: `docs/SPEC.md` invariant 14 (order, commit point, restart, backoff, generation
  scoping) and the summary at line 249. Decisions and alternatives:
  `docs/C-02-HOST-CLOSURE-DESIGN.md` (untracked). Affected contracts:
  `org.blueroute.Error.LeaveCleanupPending`, CLI exit 6, `DiagnosticSnapshot.closing_network`,
  `P5-PROTOCOL.md`, threat model T16.
- [x] **C-02-02** Implement the host transition so a failed leave that retains or restores
  hosting also preserves automatic client recovery. Coordinate terminal notification with the
  committed outcome, or provide a bounded reversible closing phase. Define typed public
  outcomes for successful closure, aborted leave and incomplete cleanup.
  Evidence: `8512c66` (`single_star.rs` `leave_network`, `closing.rs`). Outcomes: success; aborted
  before the commit (plain error, nothing announced, client keeps reconnecting:
  `announced_then_ownership_refusal_must_not_strand_the_client`); committed with cleanup pending
  (`LeaveCleanupPending`, no restoration: `announced_then_teardown_failure_*`,
  `announced_then_save_*`). Over D-Bus:
  `failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them`.
  *Current verdict (2026-12-13): [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13). The evidence above is kept as recorded.*
- [x] **C-02-03** Make restart follow the durable intent. If closure can commit before cleanup,
  persist enough information to finish cleanup and prevent host restoration. If state formats
  change, test existing v3 host/client records and interrupted migration using the repository's
  migration framework.
  Evidence: `a_restart_at_every_phase_boundary_finishes_the_closure_or_restores_the_host` (five
  boundaries) and `announced_then_save_and_restore_failure_must_not_strand_the_client` (restart
  finishes cleanup, 0 starts). No state-format change: the intent is a separate
  `closing-host/closing-host-v1` file, and v3 membership is unchanged (SPEC invariant 14), so no
  migration test is needed.
  *Current verdict (2026-12-13): [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13). The evidence above is kept as recorded.*
- [x] **C-02-04** Scope pending worker/notification work to the network transition and generation.
  Cover a delayed handshake, timeout, failed send, cancelled wait, repeated leave, subsequent
  create and a concurrent reconciliation request. Preserve bounded scheduling and no replay.
  Evidence: timeout (`a_timed_out_announcement_does_not_change_the_committed_closure`), cancelled
  wait (`a_cancelled_leave_after_the_commit_*`), repeated leave, create refused while pending, and
  network/generation scoping (`control_worker`
  `a_request_is_scoped_to_its_network_and_dropping_the_waiter_withdraws_it`). Added in `857235f`:
  failed send (`a_failed_network_closed_write_*`); a handshake in progress at the commit is cut
  off (`a_handshake_in_progress_at_the_commit_is_cut_off_and_admission_resumes_after`); create
  after a finished closure (`a_network_created_after_a_finished_closure_starts_clean`); a running
  check during a leave (`a_running_check_during_a_leave_leaves_the_host_alone`). The cut-off and
  mid-leave tests fail with their code removed ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-02-04-handshake-cut-off-removed-transition-guard-removed-from-reconcile_running)). Accepted residual: a
  session admitted in the same worker iteration as the commit, before the worker publishes it,
  can miss `NetworkClosed`. It then sees an ordinary loss, never a wrong terminal state.
- [x] **C-02-05** Preserve authenticated host-only client closure, local membership control,
  ordinary-loss reconnect, revocation, explicit retry and leave. Specify current/older peer
  behavior and review any wire or threat-model change before enabling it.
  Evidence: client-sent `NetworkClosed` ends only its own session
  (`a_client_originated_network_closed_ends_only_its_own_session`). Ordinary loss reconnects
  (`ordinary_session_loss_still_reconnects`). Revocation (`approved_transport`
  `revoked_registered_peer_closes_socket_*`), explicit retry (`client_link`
  `it_gives_up_after_the_budget_and_the_user_can_retry`) and client leave (`client_leave`) are
  unchanged. Older peers: no wire change in C-02 (`NetworkClosed` is P7-006's message;
  `P5-PROTOCOL.md`, threat model T16 updated).
- [x] **C-02-06** Drive the authorized service leave through a private broker into a real client
  session fixture. Inject ownership/teardown refusal, then membership-save failure with a
  restored host, and membership-save failure with failed restoration. Verify durable state,
  owned resources, client reconnect decisions and the snapshot rendered by frontends.
  Evidence: `closure_tests::failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them`
  (private bus, stand-in PolicyKit, real service and control worker, real pinned client session
  and reconnector) covers the ownership refusal and the committed leave whose teardown fails,
  checking the D-Bus error name, `Status`, `closing_network` and the client's state. The
  save-failure cases, with the host restored and with restoration failing, run through the same
  service dispatch in `closure_tests` (`announced_then_save_*`), without the bus hop.
  *Current verdict (2026-12-13): [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13). The evidence above is kept as recorded.*
- [x] **C-02-07** Retain the successful P7-006 path. Test no-client and repeated leave, a peer
  lost during notification, a timed-out request, a write failure and an ordinary disconnect.
  Assert that work from a previous leave cannot terminate sessions of a later network.
  Evidence: success (`a_successful_host_leave_still_tells_clients_*`, rig pass on `8512c66` and
  again on 2026-12-12 with C hosting), no clients and repeated leave, a peer lost first, a timed-out
  request, ordinary disconnect, and stale-request scoping (`control_worker`). Write failure, added
  in `857235f` (`a_failed_network_closed_write_neither_holds_up_nor_changes_the_committed_closure`):
  real deadline path, outcome `notified 0, failed 1`, the leave finishes at once, and the client
  sees an ordinary loss and keeps redialing.

**Acceptance.** A client receiving the final closure outcome agrees with the host's committed
state. A failed leave with recoverable hosting does not strand clients in a terminal closure
state. Sensitive service/client tests cover both teardown and persistence failures, and existing
successful notification and authentication cases remain green.

## C-03 — Reconcile documents, task coverage and evidence

**Requirements** · DOC-01 through DOC-06.  
**Original work** · BR-05, P17-003 and cross-file closeout.

- [x] **C-03-01** Establish the role and current baseline of SPEC_CONSOLIDATED and
  TODO_CONSOLIDATED. Point readers to the authoritative detailed task register and dated
  evidence. Label historical summaries and preserve original IDs and recorded outcomes.
  Evidence: [CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-01-role-and-baseline](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-01-role-and-baseline); role and baselines
  stated at the top of both consolidated files (rechecked in the C-03-07 pass).
- [x] **C-03-02** Reconcile every current original task and its acceptance with the consolidated
  cross-reference. Include P6-011 and P7-006. Preserve P6-011's open automated composition test,
  successful scoped rig run, and C-02's additional P7-006 failure criteria.
  Evidence: [CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-02-original-task-inventory](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-02-original-task-inventory); 154/154 rechecked
  in the C-03-07 pass.
  *Current verdict (2026-12-13): [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13). The evidence above is kept as recorded.*
- [x] **C-03-03** Record accepted BR-01, BR-04, bridge ownership and strict client-leave software
  outcomes at their qualified revisions. Carry C-01's remaining repair defect, BR-02's
  third-device check and unrun physical conditions as distinct open requirements.
  Evidence: [CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-03-and-c-03-04-fix-records](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-03-and-c-03-04-fix-records) (commit table).
- [x] **C-03-04** Align current same-peer Bluetooth disconnect and missing-device/no-adapter
  behavior with the December 12 decisions. Keep foreign-device protection and maintenance's
  separate unresolved-proof rule explicit.
  Evidence: [CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-03-and-c-03-04-fix-records](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-03-and-c-03-04-fix-records) (same-peer and
  missing-device/no-adapter decisions).
- [x] **C-03-05** Reconcile current control vocabulary, closure semantics, mixed-version behavior,
  typed client state and local membership rule across SPEC, protocol/threat-model records,
  guides and frontend text after C-02 is implemented.
  Evidence: [C-03-05 record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-05-closure-vocabulary-after-c-02)
  (term table across SPEC, protocol, threat model, guides and CLI/TUI/desktop). Tracked fixes in
  the C-03 docs commit after `fc324c3` (USER_GUIDE leave, TROUBLESHOOTING host-closed, P5-PROTOCOL
  older peer and missed message). Consolidated pair updated to the C-01/C-02 fix revisions.
  *Current verdict (2026-12-13): [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13). The evidence above is kept as recorded.*
- [x] **C-03-06** Check package TUI wording, local/remote/no-agent permissions guidance, Part A/B
  status, ADR summaries and evidence links. Record the unresolved unsafe-Rust/BNEP policy
  discrepancy accurately, or link its actual resolution at the governing source.
  Evidence: [C-03-06 record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-06-discrepancies-in-tracked-documents):
  unsafe/BNEP exception stated in `CONTRIBUTING.md` and the remediation spec; TUI read-only lines
  point to the 2026-12-11 decision (maintainer approval 2026-12-12). Installed permissions and
  full Part A/B row checks stay with CCR-QUALIFY (BR-05).
  *Current verdict (2026-12-13): [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13). The evidence above is kept as recorded.*
- [x] **C-03-07** Store repository-maintained reproduction and validation evidence for these
  fixes. Verify local files/anchors and compare consolidated IDs, original subtasks and
  acceptance gates for omissions or contradictory completion claims.
  Evidence: [final pass](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-07-final-pass-2026-12-12-at-fc324c3-plus-the-c-03-05-doc-edits):
  0 broken local links, 154/154 task IDs, two contradictory Verified rows corrected. The
  remediation docs, including the mutation outputs
  ([summary](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#regression-sensitivity-outputs)), are
  committed to the repository (maintainer decision 2026-12-12).
  *Current verdict (2026-12-13): [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13). The evidence above is kept as recorded.*

**Acceptance.** Current documents agree with the candidate, accepted decisions and qualified
evidence. Every original task is accounted for, and physical/support/release criteria retain their
actual state. The next review can reproduce the findings without temporary review files.

## CCR-INTEGRATION — Verify the component boundaries and regression sensitivity

**Requirements** · ADV-04, CLOSE-07 and VERIFY-01.

- [x] **CCR-INTEGRATION-01** Run C-01 through real object export/removal and a stand-in BlueZ on a
  private broker. Restore the original repeated-removal behavior and confirm the recovery test
  fails for that reason.
  Evidence (2026-12-12, on bfd3800): with `local_object_absent` forced to `false` in
  `crates/blueroute-linux/src/network_discovery.rs` (the reviewed behaviour; temporary,
  reverted), `advertisement_lifecycle.rs` failed 3 of 5 scenarios: rejected-then-repair,
  several rejections, repeated stop. Each failed with `Internal` "failed to remove the BlueRoute
  network advertisement object" / "Interface not found", the reviewed defect. The real-error and
  unchanged-sample scenarios passed, as expected. With the fix restored, all 5 pass. Output:
  [output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-integration-01-local_object_absent-forced-to-false-at-bfd3800).
- [x] **CCR-INTEGRATION-02** Run C-02 through service dispatch, runtime/store failure and the
  authenticated client consumer. Restore premature terminal notification and confirm the
  failed-leave test detects the incorrect client outcome.
  Evidence: with the pre-C-02 announce-first order restored in `single_star.rs` (temporary,
  reverted), the private-bus test failed in `assert_client_unaffected`: the client read
  NeedsAttention "the host closed this network" after a refused leave. So did
  `announced_then_ownership_refusal_must_not_strand_the_client` and
  `a_cancelled_leave_after_the_commit_is_finished_by_the_tick_and_never_restored`. Both pass on
  the fix. Outputs: [evidence record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-integration-02-announce-first-order-restored-in-single_starrs-at-33a99d3).
- [x] **CCR-INTEGRATION-03** Recheck retained BR-01/BR-04, bridge ownership, strict client leave,
  owner-bound commands, watcher progress, pin/channel binding and revocation regressions.
  Verify faults in one peer or network do not corrupt another generation.
  Evidence: [mapping](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-integration-03-retained-regressions).
  Each retained guarantee has named regression tests in the ordinary or private-bus suites. All of
  them pass in the CCR-VALIDATE run on the candidate.
- [x] **CCR-INTEGRATION-04** Add explicit private-broker invocations to CI when tests are ignored
  by the ordinary suite. Document commands, isolation and failure-injection scope in evidence.
  Evidence: [inventory](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-integration-04-private-broker-tests-in-ci):
  all 26 source files with `#[ignore]` tests are invoked by a CI step (C-01 and C-02 steps added in
  `33a99d3` and `fc324c3`); commands, isolation and failure injection listed there.

**Acceptance.** The actual producer/consumer and backend boundaries fail under the restored
defects and pass with the corrections. Fixture behavior matches the production failure contract.

## CCR-VALIDATE — Qualify the exact software and package candidate

**Requirements** · VERIFY-02 and applicable SAFE requirements.

- [x] **CCR-VALIDATE-01** Run pinned Rust formatting, locked workspace check, strict all-target
  Clippy, locked workspace tests and daemon experimental-join tests. Confirm default builds
  preserve the closed production join gate.
  Evidence: [`5d89b3b`](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-validate-candidate-5d89b3b): fmt, check, clippy, 1090 workspace tests, experimental-join
  clippy and 472 tests pass; `experimental-join` is off by default (no default features).
- [x] **CCR-VALIDATE-02** Run current and new private-broker service, authorization, owner/watch,
  publisher, adapter and affected lifecycle tests. Run socket tooling and relevant frontend
  component/bridge tests with the pinned frontend install, format, lint, type and build checks.
  Evidence: [`5d89b3b`](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-validate-candidate-5d89b3b): all 25 private-bus steps, the P6-006 socket tooling tests
  (7) and the six frontend steps pass.
- [x] **CCR-VALIDATE-03** Build both Debian packages, inspect contents and embedded frontend,
  run extracted maintainer-script tests and isolated upgrade/migration/remove/purge checks.
  Verify closure changes preserve maintenance locks, retry proof and abort behavior.
  Evidence: [`5d89b3b`](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-validate-candidate-5d89b3b): both packages built and inspected; all 17 frontend assets
  embedded; extracted scripts, isolated upgrade/remove/purge pass. Removal now finishes a
  pending host closure for the network the closing record names (maintainer decision 2026-12-12;
  see the record), so the rig build is the later candidate.
- [x] **CCR-VALIDATE-04** Record exact candidate SHA, commands, test outcomes, package hashes,
  CI status and limitations. Inspect CI for the same SHA and compare final source with docs.
  Evidence: [`5d89b3b`](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-validate-candidate-5d89b3b): SHA, commands, outcomes, hashes; CI run `49071194211`
  green on the same SHA.

**Command reference** (repository root unless stated):

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p blueroute-daemon --all-targets --features experimental-join --locked -- -D warnings
cargo test --workspace --locked
cargo test -p blueroute-daemon --features experimental-join --locked
python3 -m unittest discover -s scripts -p 'test_p6_006_*.py' -v
bash packaging/debian/build-package.sh
bash packaging/debian/test-maintainer-lifecycle.sh
bash packaging/debian/test-systemd-enablement.sh
cargo build --release --locked -p blueroute-linux --example state_check
bash packaging/debian/test-package-upgrade.sh <fresh-core-package.deb> \
  target/release/examples/state_check
```

Run every ignored private-broker suite listed in [CLAUDE.md](../CLAUDE.md) and
[ci.yml](../.github/workflows/ci.yml) as `dbus-run-session -- cargo test -p <pkg> --test <file>
--locked -- --ignored`, including the C-01 BlueZ advertisement fixture and the C-02 service/client
fixture added by this work. In `apps/desktop`, run `npm ci`, `npm run format:check`,
`npm run lint`, `npm run typecheck`, `npm test` and `npm run build`. The package upgrade harness is
isolated; installing the package on the host is not a substitute.

**Acceptance.** Applicable candidate checks pass with exact source attribution. Any outstanding
environmental condition has a named affected requirement and qualification task.

## CCR-QUALIFY — Record the affected installed and physical scenarios

**Requirements** · VERIFY-03.  
**Original gates** · BR-03, CR-QUALIFY-06/08, P6-008, P13 and P7-006 as affected.

- [x] **CCR-QUALIFY-01** Prepare the designated isolated system or rig, recording source/build
  hashes, controller and software versions, topology, traffic-path isolation and the exact
  procedure. Use the [existing hardware tracker](HARDWARE_ACCEPTANCE_BACKLOG.md) and
  [cleanup procedure](CR-QUALIFY-PROCEDURE.md) where applicable.
  Evidence: [rig record](BR-RIG-EVIDENCE-2026-12-12.md#ccr-qualify-01-and--03-the-rig-candidate-6151bd1-2026-12-12-evening): `6151bd1` package hashes on both machines, the client's
  experimental-join daemon hash, CLI hash, environment, topology, PAN-bound traffic and the
  procedure.
- [x] **CCR-QUALIFY-02** After host backend/adapter recovery, discover the repaired advertisement
  from the other computer and verify traffic, health, one owned resource set and preserved
  foreign state. Attribute the injected registration-failure regression to its software test.
  Evidence: rig, 2026-12-12, both on `8512c66`, C hosting: adapter unbind/rebind, repair in
  about 2 s with no daemon restart, H discovered exactly the repaired advertisement, joined, 0 %
  ping loss, iperf3 2.6/1.3 Mbit/s. One `brb-` bridge and `ActiveInstances` 1 while hosting;
  nothing owned left after leave; C's wired and Wi-Fi links untouched. The regression is
  attributed to `advertisement_lifecycle.rs`. See `BR-RIG-EVIDENCE-2026-12-12.md`, section
  "C-01: advertisement repair". Follow-up: the host-side pairing window leaves the joiner
  untrusted, so NAP is refused without an agent.
- [x] **CCR-QUALIFY-03** Repeat successful host-close notification, client bounded recovery after
  ordinary loss, and normal client leave on the corrected candidate. Exercise failed host leave
  and restart recovery on an isolated fixture with controlled failures where feasible.
  Evidence: [rig record](BR-RIG-EVIDENCE-2026-12-12.md#ccr-qualify-01-and--03-the-rig-candidate-6151bd1-2026-12-12-evening) on `6151bd1`: ordinary loss recovered in 10 s; host close seen
  in 0.5 s with 0 reconnect attempts over 4 min; client leave with the host still hosting. Failed
  host leave and restart recovery: `closure_tests` (controlled failures) and the installed
  recheck on C (CCR-QUALIFY-04). A rarely received host advertisement made one join need a retry
  (P6-012).
- [x] **CCR-QUALIFY-04** Verify affected install/upgrade/remove/purge cases against the new
  candidate and retained durable intent. Carry the separate unrelated third-device PANU check
  forward until equipment and acceptance evidence exist.
  Evidence (2026-12-12): installed upgrade, removal with a pending closure, abort on an unreadable
  closing record, reinstall finishing the closure, purge and restore pass on C
  ([record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-qualify-04-installed-package-checks-on-the-client-machine-c-2026-12-12));
  a status defect found there is fixed in `6151bd1` and rechecked. The maintainer designated C as
  the package test machine (2026-12-12); H is not repeated. The unrelated third-device PANU check
  stays with BR-02.
- [x] **CCR-QUALIFY-05** Link results and unrun variants into original acceptance records.
  Preserve earlier successful observations at their original revisions. Record software
  completion separately if a required physical variant is deferred.
  Evidence (2026-12-12): dated `6151bd1` notes added, earlier observations left at their revisions:
  P6-008 and P7-006 (rig re-check), P6-010 (induced disconnect, kept open for range loss), P13-001
  and P13-004 (repair at `8512c66`, not repeated), BR-03 status, CR-QUALIFY-06/08 (third device
  still open) and the hardware tracker (new evidence row; P6-012 queued). Software complete but
  physically deferred: P6-008 joined-client and P6-010 range loss (production join closed), and
  BR-02's third device.

**Acceptance.** Physical and installed claims have reproducible evidence for the tested candidate
and combinations. Remaining original hardware criteria have explicit open ownership and scope.

## CCR-CLOSEOUT — Review findings and reconcile the original gates

**Requirements** · VERIFY-04 and the complete requirement mapping in the companion spec.

- [x] **CCR-CLOSEOUT-01** Review C-01 and C-02 against their original failure conditions, adverse
  cases, actual backend/client paths, retry semantics and security invariants. Review C-03
  against current source and the full original-task inventory.
- [x] **CCR-CLOSEOUT-02** Fill the evidence register below with fix revisions, sensitive
  regressions, current validation and remaining qualification. Reconcile every requirement and
  child task with its parent acceptance.
- [x] **CCR-CLOSEOUT-03** Update original task references without closing unrelated product,
  physical, default-join, routing, support or release criteria. Record the software milestone
  independently from any remaining hardware gate.

Evidence (2026-12-12): an independent review of C-01 and C-02 ([record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-closeout-01-independent-review-2026-12-12-at-0af93b9)) found one
defect, fixed with a test that fails without it: status after a closure the tick finishes. It found
one existing limit, filed under P13-004 (an adapter whose object path disappears), and accepted
nits. The register rows above carry each fix revision, the regression checks with their outputs,
CCR-VALIDATE on `6151bd1` and the rig and package results. The requirement and scenario tables
were checked against them: every row has a named test or a recorded observation. C-03 was closed
by C-03-01 to -07 against the current source and the 154-ID inventory. Original tasks updated
without closing them (CCR-QUALIFY-05). The software milestone is recorded in the status line at
the top.

Remaining gates, not part of this backlog:
- P6-008's joined-client leave and P6-010's range loss (production join closed, SAFE-04).
- BR-02 and CR-QUALIFY-06/08's third-device case.
- The adapter repair on the final candidate (run at `8512c66`; repeated on `b227d5e` 2026-12-13 and
  passed).
- P6-012 (joins that miss a rarely received advertisement; fixed and accepted on one pair
  2026-12-13).
- P13-004's adapter that changes path (fixed in software 2026-12-13; physical check open).

*Later (2026-12-13): the follow-up review found three defects that this closeout did not catch:
downgrade safety (CCR-R1), the pending-cleanup wording (CCR-R2) and the register rows (CCR-R3).
The current verdicts for CCR-CLOSEOUT-01 to -03 are in [CCR-R3-07](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13); the observations above are kept as
recorded. Those three findings were closed on 2026-12-13 (CCF-CLOSEOUT-02; CCR-R1 in software, with
the installed downgrade owned by CCF-CLOSEOUT-03).*

**Acceptance.** Every applicable criterion has evidence or an explicitly open qualification gate.
Each closed finding has a durable reproduction, a verified correction and current status links.

## Requirement and scenario coverage

Each requirement in the companion specification is owned by the tasks below. CCR-CLOSEOUT-02
checks this table against the final evidence.

| Requirement | Tasks |
| --- | --- |
| SAFE-01, SAFE-04 | CCR-BASE-05, C-01-02, C-02-05, CCR-VALIDATE-01, CCR-INTEGRATION-03 |
| SAFE-02 | CCR-BASE-01, CCR-INTEGRATION-03 |
| SAFE-03 | C-03-04, CCR-QUALIFY-04 |
| SAFE-05 | CCR-BASE-05, CCR-QUALIFY-01 |
| ADV-01 | C-01-01, C-01-02 |
| ADV-02 | C-01-01, C-01-03 |
| ADV-03 | C-01-05, CCR-QUALIFY-02 |
| ADV-04 | C-01-04, CCR-INTEGRATION-01 |
| CLOSE-01 | C-02-01, C-02-02 |
| CLOSE-02 | C-02-01 and its maintainer decision |
| CLOSE-03 | C-02-03 |
| CLOSE-04 | C-02-04 |
| CLOSE-05 | C-02-02, C-02-07 |
| CLOSE-06 | C-02-05 |
| CLOSE-07 | C-02-06, CCR-INTEGRATION-02 |
| DOC-01 | C-03-01 |
| DOC-02 | C-03-03 |
| DOC-03 | C-03-02 |
| DOC-04 | C-03-04, C-03-05 |
| DOC-05 | C-03-06 |
| DOC-06 | C-03-07, CCR-CLOSEOUT-02 |
| VERIFY-01 | CCR-BASE-02, CCR-BASE-03, CCR-INTEGRATION-01, CCR-INTEGRATION-02 |
| VERIFY-02 | CCR-VALIDATE-01 through CCR-VALIDATE-04 |
| VERIFY-03 | CCR-QUALIFY-01 through CCR-QUALIFY-05 |
| VERIFY-04 | CCR-CLOSEOUT-01 through CCR-CLOSEOUT-03 |

Each scenario row in the specification's C-01 and C-02 tables needs a named test or recorded
observation before its finding closes.

| Specification scenario | Covering task |
| --- | --- |
| C-01: first advertisement rejected after NAP restored | C-01-03, C-01-04 |
| C-01: NAP present, local advertisement object absent | C-01-02, C-01-04 |
| C-01: several registration failures before success | C-01-03 |
| C-01: BlueZ owner changes during recovery | C-01-03 |
| C-01: stop repeated after cleanup | C-01-02, C-01-03 |
| C-01: backend unavailable or actual cleanup fails | C-01-03, C-01-05 |
| C-01: successful repair, then an unchanged sample | C-01-03, C-01-05 |
| C-02: teardown refuses leave | C-02-06 |
| C-02: membership save fails, hosting restored | C-02-06 |
| C-02: membership save and restoration both fail | C-02-03, C-02-06 |
| C-02: notification succeeds, a later phase fails | C-02-02, C-02-06 |
| C-02: notification times out, write fails, peer vanishes | C-02-07 |
| C-02: leave cancelled or restart at a phase boundary | C-02-03, C-02-04 |
| C-02: successful leave with compatible clients | C-02-07, CCR-QUALIFY-03 |
| C-02: no clients, repeat leave, ordinary session loss | C-02-07 |

## Evidence register

Populate this register as work is completed. Entries are pending at document creation. Detailed
results go in the evidence record named at the top; each row links to its section there.

Columns follow the header: one cell each for the work, the candidate and fix, the software
evidence, the installed or physical evidence and the remaining acceptance (CCR-R3-01). The
C-01 and C-02 current rows were moved here on 2026-12-13 from the task register above, where the
2026-12-12 closeout had written them in place of the task, outcome and state cells. Their older
entries are kept below them as archived rows. The current rows' remaining-acceptance cells were
reconciled with later work on 2026-12-13 (CCR-R3-02); archived rows keep their text as recorded.

| Work | Candidate and fix | Reproduction and software evidence | Installed/physical evidence | Remaining acceptance |
| --- | --- | --- | --- | --- |
| CCR-BASE | Reviewed `050cb4a`, work from `af56171` | C-01 fixture fails on reviewed code; C-02 regressions failed 3 of 3 before the fix ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-02-before-the-fix-announce-first-order-at-d1544f6)) | Existing dated records linked in spec | None (CCR-BASE-01 to -05 done). The follow-up baseline is CCF-BASE at `b5d7b41` ([follow-up](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccf-base-baseline-and-reproductions-2026-12-13)) |
| C-01 | `3e578b9`; tests `bfd3800`, `fc324c3` (2026-12-12) | `advertisement_lifecycle` private-bus test: 3 of 5 scenarios fail with the fix reverted, 6 of 6 pass with it ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-integration-01-local_object_absent-forced-to-false-at-bfd3800)). Real cleanup failures and Degraded-until-repaired health (`bfd3800`), and the repair entry point with the real backend on a private bus (`fc324c3`), each fail with their behaviour removed ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-01-03-and-c-01-05-stop-failure-ignored-in-reassert_bluetooth-host-check-always-ok), [output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-01-04-local_object_absent-forced-to-false-at-fc324c3)). All in CI and in CCR-VALIDATE on `6151bd1` | Adapter unbind/rebind repair, rediscovery, join and traffic on the rig at `8512c66` (CCR-QUALIFY-02); not repeated on `6151bd1`, whose later repair-path changes are a refactor and tests; repeated on `b227d5e` 2026-12-13, passed ([record](BR-RIG-EVIDENCE-2026-12-12.md#adapter-repair-on-b227d5e-and-p6-012-with-the-other-controller-scanning-2026-12-13)) | None in software or on the rig: the adapter repair passed again on `b227d5e` (2026-12-13). Accepted test limit (CCR-CLOSEOUT-01 item 7): the private-bus scenarios drive `reassert_bluetooth` with the real `BluezBackend`, and the daemon repair entry point is covered separately (`fc324c3`). Original hardware gate: an adapter that changes path, fixed in software 2026-12-13, physical check open under P13-004 |
| C-01 (archived entry, superseded by the row above) | `3e578b9` (software, 2026-12-12) | `advertisement_lifecycle` private-bus test: 3 of 5 scenarios failed before the fix and again with it reverted; 6 of 6 pass with it; CI run 48984583103 passed. Daemon repair with real cleanup failures and Degraded-until-repaired health added in `bfd3800`; mutation check repeated (CCR-INTEGRATION-01). Repair entry point with the real backend on a private bus (`fc324c3`, C-01-04) | Adapter replug, repair without restart, discovery, join and traffic on the rig (CCR-QUALIFY-02, [record](BR-RIG-EVIDENCE-2026-12-12.md)); host pairing-window trust fix `f9b6bbc` | Qualification on the candidate |
| C-02 | `d1544f6`, `8512c66`; gaps `857235f`; removal `9750036`; startup status `6151bd1` (2026-12-12) | `closure_tests`: 3 regressions failed on the old ordering ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-02-before-the-fix-announce-first-order-at-d1544f6)); the private-bus service/client test and the unit tests fail with announce-first restored ([output](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-integration-02-announce-first-order-restored-in-single_starrs-at-33a99d3)); write failure, handshake cut-off, create after closure and mid-leave check (`857235f`) fail with their code removed. Removal of a pending closure (4 tests) and startup status (2 tests) each fail without the fix. All in CI and CCR-VALIDATE on `6151bd1` | Rig on `6151bd1`: host close seen at once with no reconnect, client leave, ordinary-loss recovery (CCR-QUALIFY-03). Installed removal, abort, reinstall-finishes and purge on C (CCR-QUALIFY-04) | Accepted residuals: a session admitted in the same worker iteration as the commit sees an ordinary loss; the desktop shows no closing-network diagnostics line (CLI and TUI do); a repeated leave during another transition returns `InvalidState` (CCR-CLOSEOUT-01 item 2). Found later and corrected in software on 2026-12-13, not covered by the evidence in this row: CCR-R1 (an older reader could restore a closed host) and CCR-R2 (front ends claimed clients were told), both in the [follow-up](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#register-and-dependencies). Open there: CCF-INTEGRATION-01/-02, package qualification of the corrected candidate (CCF-VALIDATE-03) and the C-02-02, -03, -06 verdicts (CCR-R3-07) |
| C-02 (archived entry, superseded by the row above) | `d1544f6`, `8512c66` (software, 2026-12-12) | `closure_tests` (13): 3 regressions failed on the old ordering, 7 of 13 fail with it restored, all pass with the fix; CI run 48986977966 passed. Open: no dedicated write-failure or slow-reader fixture; a client admitted in the same worker iteration as `begin_closing` can miss the message (ordinary loss); desktop has no diagnostics line for the closing network; tests stand in for the worker's endpoint check | Successful committed leave passed on the rig, H and C on `8512c66` ([record](BR-RIG-EVIDENCE-2026-12-12.md#c-01-and-c-02-build-on-the-rig)); failed-teardown rerun pending (CCR-QUALIFY-03) | Private-bus test `33a99d3` (CCR-INTEGRATION-02 done). C-02-04/-07 gaps closed in `857235f`. Open: qualification |
| C-03 | `c8ec46b` and the C-03-06 commit (2026-12-12) | C-03-01 to -07 done: closure vocabulary table, 0 broken links, 154/154 IDs, two status rows corrected, policy and TUI wording fixed | Preserve scoped earlier records | None as recorded on 2026-12-12, within limits the follow-up keeps open: C-03-02 and -07 compared IDs and coarse status only; C-03-06 left the full Part A/B row comparison open; P6-012, the 155th task, came after the 154-ID snapshot. Owners: CCR-R3-03 (leaf and acceptance comparison), CCR-R3-04 (Part A/B) and CCR-R3-07 (verdicts) |
| CCR-INTEGRATION | `3e578b9`, `8512c66`, `33a99d3` | -01 to -04 done: restored defects detected for the stated reason; retained regressions mapped; every ignored suite in CI | Applicable scenarios in CCR-QUALIFY | None: -01 to -04 done, each restored defect detected (outputs in the evidence record). Integration of the later CCR-R1/CCR-R2 corrections is CCF-INTEGRATION in the follow-up |
| CCR-VALIDATE | `5d89b3b`, CI `49071194211`; rig candidate `6151bd1` (2026-12-12) | All candidate checks pass; package hashes recorded | Applicable scenarios in CCR-QUALIFY | None: the removal change `9750036` came after `5d89b3b` and is in the rig candidate `6151bd1`, revalidated with the same steps (CI `49075100586`, hashes in the evidence record) and installed on C (CCR-QUALIFY-04). Later source (the CCR-CLOSEOUT status fix, P6-012, P13-004, CCR-R1 and CCR-R2) is validated as one candidate in CCF-VALIDATE |
| CCR-QUALIFY | `6151bd1` on the rig, 2026-12-12 | -01 to -05 done (rig setup, adapter repair, host close, ordinary-loss recovery, client leave, installed package cases on C; results linked into the original records) | Recorded in the original records | P6-012 resolved: COMPLETE on one adapter pair, 2026-12-13 (TODO.md P6-012). Original hardware gate, not this backlog: BR-02 and CR-QUALIFY-06/08 third-device case |
| CCR-CLOSEOUT | Review at `0af93b9`; status fix in the CCR-CLOSEOUT commit (2026-12-12) | Independent review: one defect fixed with a failing-first test, one limit filed under P13-004, nits accepted ([record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-closeout-01-independent-review-2026-12-12-at-0af93b9)) | Linked into the original records (CCR-QUALIFY-05) | The gates listed under CCR-CLOSEOUT, each kept by its original task: P6-008 joined-client leave and P6-010 range loss (production join closed); BR-02 and CR-QUALIFY-06/08 third device; P13-004 physical adapter-path check. Resolved since: the adapter repair on a later candidate (`b227d5e`) and P6-012 (one pair), both 2026-12-13. CCR-CLOSEOUT acceptance against later findings: CCR-R3-07 |
