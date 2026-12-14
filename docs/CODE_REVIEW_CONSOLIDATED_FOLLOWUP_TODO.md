# Consolidated remediation follow-up TODO

**Status** · CCF-BASE accepted; CCR-R1 accepted 2026-12-13 (software; installed-package qualification is CCF-VALIDATE); CCR-R2 accepted 2026-12-13 (software); CCR-R3 accepted 2026-12-13 (documentation); CCF-INTEGRATION accepted 2026-12-13 (software); CCF-VALIDATE accepted 2026-12-13 (candidate `50b5161`; installed downgrade open under CCF-CLOSEOUT-03); CCF-CLOSEOUT accepted 2026-12-13. Follow-up SOFTWARE COMPLETE: findings CCR-R1 (in software), CCR-R2 and CCR-R3 closed; the installed downgrade and live removal helper are deferred to P17-006 and P15-005, and every original physical, join, routing, support and release gate stays open with its owner  
**Reviewed source** · `b5d7b4101d54f78d333fb6d905caa8ebedddd42a`  
**Companion specification** · [Follow-up requirements](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_SPEC.md)  
**Earlier register** · [Consolidated remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md)  
**Original authority** · [TODO.md](TODO.md) · [SPEC.md](SPEC.md) ·
[Hardware acceptance](HARDWARE_ACCEPTANCE_BACKLOG.md)

This backlog addresses CCR-R1 (downgrade safety), CCR-R2 (notification claims) and CCR-R3
(documentation reconciliation). Existing original and remediation task IDs retain their meanings.
`CCF-*` IDs organize this follow-up; `CCR-Rn-*` IDs are the corrective subtasks of the reviewed
findings. Creating these documents and retaining earlier passing tests close no implementation
or acceptance item.

## Execution and evidence rules

- `[ ]` pending, `[-]` in progress, `[x]` accepted, `[!]` blocked with a reason. The register below
  is the current task-state authority for this follow-up; keep it consistent with its leaves.
- A parent remains open until every required child and its own acceptance are satisfied.
  Record software completion separately from equipment-dependent acceptance. Continue independent
  software/document work when qualification is deferred.
- Use the finding and task IDs in commits, tests and evidence alongside the earlier task being
  advanced. Keep the baseline, current candidate, historical observation and new correction distinct.
- Record durable evidence in the journal at the end of this file, linking repository tests,
  commands, requirement IDs, negative controls and limits. Do not rely on temporary review artifacts.
- Preserve the accepted compatibility and cleanup contracts in the companion specification.
  Select and document an implementation protocol before changing persistence. Routine design
  choices that preserve those contracts can proceed; a policy/schema change must be explicit
  in the governing specification and its compatibility evidence.
- Unit, private-broker and package-harness checks use isolated resources. This backlog does not
  authorize operations on live host services, installed packages or Bluetooth controllers.
- Keep production join default-off and sharing off. Preserve the original physical, product,
  security, routing, support and release gates; a correction does not provide their acceptance.

## Register and dependencies

| Task | Required outcome | Dependencies | State |
| --- | --- | --- | --- |
| CCF-BASE | Reproducible baseline, inventories and sensitive reproductions | Current source and accepted guidance | [x] |
| CCR-R1 | Durable closure prevents older-reader Host restoration | CCF-BASE; documented transaction protocol | [x] |
| CCR-R2 | Public outcomes accurately distinguish closure and notification | CCF-BASE; final transaction outcome vocabulary | [x] |
| CCR-R3 | Current registers and complete comparison evidence agree | CCF-BASE; final CCR-R1/R2 behavior for closeout | [x] |
| CCF-INTEGRATION | Actual service/store/client/older-reader boundaries verified | Relevant CCR-R1/R2 implementation | [x] |
| CCF-VALIDATE | Exact candidate software and isolated package qualification | CCR-R1/R2, CCF-INTEGRATION and current docs | [x] |
| CCF-CLOSEOUT | Findings, requirements and original gates reconciled | All applicable work and scoped evidence | [x] |

Start with CCF-BASE. CCR-R1 begins with its transaction/state table; do not treat a reordered
best-effort write as a proved solution. CCR-R2 wording/tests and CCR-R3 inventories can proceed
independently after baseline capture. Final lifecycle wording and status reconciliation wait
for the selected CCR-R1 contract. Integration follows each correction, then validation on one
candidate containing all fixes, then closeout. Existing physical gates keep their original owners.

## CCF-BASE — Preserve source and the reported failures

- [x] **CCF-BASE-01** Record HEAD, dirty state, pinned versions, applicable instructions and
  changes since `b5d7b41`. Read both new files, SPEC/TODO, the earlier remediation pair/evidence,
  the C-02 design and later decisions. Identify affected callers, storage and maintenance paths.
- [x] **CCF-BASE-02** Preserve the CCR-R1 reproduction in repository tests/evidence: successful
  sidecar save, failed early role-none save, failed teardown, a real terminal client and persisted
  `Member/Host`. Record the actual `af56171` older startup path and the review fixture's adaptations.
  Add a failing expectation for no Host restoration; distinguish this early fault from final-save faults.
- [x] **CCF-BASE-03** Inventory CCR-R2 text across CLI human/JSON help, TUI, desktop, core/API
  comments and guides. Capture timeout/failed-write plus failed-cleanup outcomes and the
  unconditional notification claim they must no longer produce.
- [x] **CCF-BASE-04** Preserve CCR-R3 discrepancies and build the complete comparison inventory:
  malformed register rows, stale remaining acceptance, missing leaf/acceptance comparison and
  unfinished Part A/B comparison. Record 154 historical versus 155 current original IDs and
  later additions without treating an explicitly dated old snapshot as a current claim.

**Acceptance.** Each finding has a repository-maintained reproduction or exact source/document
comparison, source SHA and fixture scope. Every subsequent task has an identified acceptance owner.

## CCR-R1 — Make downgrade safety durable

- [x] **CCR-R1-01** Specify the transaction and durable-state table under CF-DOWN-02. Cover
  preparation, older-reader guard, commit, notification, teardown, final save, record retirement,
  cancellation and every restart/write boundary. Reconcile SPEC invariant 14 and the C-02 design.
  Prove how the chosen protocol preserves v3 compatibility, or explicitly resolve any proposed change.
- [x] **CCR-R1-02** Implement validated preparation/recovery if the chosen protocol needs it.
  Preserve host provenance before suppressing the role; recover interrupted preparation and
  rollback failure without fabricating host ownership, announcing closure or hiding unresolved state.
  Bound/validate new records and define their exact version/retirement behavior.
- [x] **CCR-R1-03** Implement the durable commit/older-reader guard ordering. Check every store
  result and handle ambiguous atomic-replacement outcomes. No committed state may leave an older
  restore path authorized to host; guard persistence failure must not be followed by terminal send.
  Retain the existing transition and network/generation ownership boundaries.
- [x] **CCR-R1-04** Integrate current startup, maintenance, repeated leave, create/join gates,
  status/diagnostics and cancellation with the selected protocol. Cover preparation and committed
  states separately; keep cleanup pending observable and postcommit cleanup irreversible.
- [x] **CCR-R1-05** Handle legacy `closing-host-v1` plus `Member/Host`, valid role-none states,
  completed membership, malformed/truncated/oversized/future records and network mismatch.
  Repair protection or finish legacy cleanup before claiming safe downgrade; never erase proof
  merely because a record is unfamiliar or another network is current.
- [x] **CCR-R1-06** Integrate removal, abort-remove, reinstall and purge with all new states.
  Classify preparation only with validated provenance, retain strict unresolved-role/client proof,
  protect unrelated state and define safe behavior for older maintenance readers.
- [x] **CCR-R1-07** Add deterministic production-store regressions for early guard write failure,
  commit failure, final save failure, record-clear failure, rename/sync ambiguity and crash/cancel
  boundaries. Assert files, client outcome, runtime starts/stops, ownership and public snapshots.
  Demonstrate failure of the key regression under the reviewed ordering.
- [x] **CCR-R1-08** Exercise the actual earlier restore logic against all relevant durable
  combinations, including legacy unsafe state and interruption between writes. Record source
  SHA and fixture limitations; assert zero older/current Host starts after safe commit. Test
  uncommitted recovery and wrong-network/client records as well as the terminal-client case.

**Acceptance.** No durable state the new protocol calls committed can restore that host through
the supported older reader. Precommit failure has defined recoverable state and no terminal
announcement. Current restart/tick/retry and package maintenance preserve proof and safety.
The real-client/older-restore regression fails for CCR-R1 on the reviewed ordering and passes
after correction. Simulated compatibility is labelled separately from installed downgrade testing.

## CCR-R2 — Report committed closure without promising delivery

- [x] **CCR-R2-01** Define the guarantee of successful closure, refused preparation and
  `LeaveCleanupPending`. Distinguish commit, attempted/completed notification writes, peer receipt
  and cleanup. Preserve typed error names, CLI exit 6 and older-reader API compatibility as applicable.
- [x] **CCR-R2-02** Correct CLI human/JSON guidance, TUI, desktop, comments and user/admin/
  troubleshooting text. Use committed/pending-cleanup wording and best-effort notification.
  Do not claim clients were told from the pending-cleanup error or infer receipt from a write count.
- [x] **CCR-R2-03** Test timeout and failed write followed by failed cleanup through the service
  and shared client error mapping. Verify public help/rendered text in the relevant formatter,
  action and component fixtures; restoring the unconditional claim must fail the regression.
- [x] **CCR-R2-04** Retain successful pinned-host closure, no-peer/no-worker behavior, vanished
  peer, ordinary-loss reconnect, explicit retry and local leave. Check bounded scheduling and
  that no new acknowledgment, wire change or client probing is introduced by the wording fix.

**Acceptance.** Every affected interface tells the truth when no client receives notification.
The pending-cleanup outcome remains actionable and typed. Successful delivery and ordinary-loss
behavior retain their existing distinct effects without widening protocol or frontend authority.

## CCR-R3 — Finish reconciliation and make the register reliable

- [x] **CCR-R3-01** Restore the declared four columns and explicit state cells for C-01/C-02
  in the earlier task register. Keep its evidence register structurally consistent with its own
  header. Name current versus historical authority and resolve contradictory parent/child status.
- [x] **CCR-R3-02** Reconcile each current evidence/remaining-acceptance row with later fixes,
  sensitive regressions, scoped rig/package results and accepted residuals. Retire obsolete open
  test/qualification claims as current directions; keep new CCR-R1 work and external gates explicit.
- [x] **CCR-R3-03** Compare every relevant original task, nested subtask, unboxed requirement
  and acceptance clause with the consolidated cross-reference. Preserve hierarchy, IDs, source
  states/locations, separate verdicts, evidence and gaps in a repository-maintained comparison.
  Include P6-011/P7-006 and current P6-012; count reconciliation is supplemental to leaf inspection.
- [x] **CCR-R3-04** Complete the full relevant Part A/B row and acceptance comparison, including
  package wording and local/remote/no-agent guidance. Distinguish document agreement from actual
  installed/physical observation. Retain every unevidenced original condition with an owner;
  explicitly resolve any prior deferral instead of silently calling it completed.
- [x] **CCR-R3-05** Align SPEC invariant 14, C-02 design, protocol/threat model, summaries,
  original/remediation TODO notes and frontend guides with the final durable-closure and
  notification contract. Date amendments, preserve historical runs and identify proposals as proposals.
- [x] **CCR-R3-06** Store the complete comparison evidence and reviewed baseline/candidate
  mappings in versioned documentation. Check file/fragment links, Markdown table column counts,
  unique task IDs, requirement/scenario coverage and completion consistency with repeatable checks.
- [x] **CCR-R3-07** Re-evaluate earlier C-02-02/03/06, C-03-02/05/06/07 and CCR-CLOSEOUT
  acceptance against the corrections. Update their current verdicts or keep the specific criteria
  open with links here; do not overwrite earlier successful observations or close original release gates.

**Acceptance.** Current register rows have unambiguous states and agree with final evidence.
Original leaf/acceptance and Part A/B comparison inventories reconcile without omissions. Each
remaining criterion has explicit ownership and scope; historical summaries are not mistaken
for current acceptance. Local links and table structures pass the final document checks.

## CCF-INTEGRATION — Prove the boundaries and retained guarantees

- [x] **CCF-INTEGRATION-01** Drive authorized leave on a private broker through the actual
  service, transaction, stores and control worker into a real pinned client. Inject early marker
  and later cleanup failures; inspect durable state, public error/status/diagnostics and client recovery.
- [x] **CCF-INTEGRATION-02** Run the earlier-reader compatibility matrix using production file
  formats and the identified old restore path. Include interrupted new preparation/commit,
  legacy pending closures, ordinary v3 host/client records and completed leaves. Verify old
  maintenance refusal/behavior where affected. Record what the fixture does and does not execute.
- [x] **CCF-INTEGRATION-03** Run restored-defect checks for CCR-R1 and CCR-R2 and retain the
  original C-01/C-02 sensitivity tests. Recheck BR trailing reads/redaction, strict cleanup,
  watcher/owner binding, pins/channel binding, revocation and later-network session isolation.
- [x] **CCF-INTEGRATION-04** Add explicit CI/private-broker invocations for every new ignored
  fixture. Document isolation, supported older revision(s), commands and failure injection;
  ensure ordinary suites cannot silently skip the new acceptance boundary.

**Acceptance.** Regressions fail for the reviewed defect and pass with the correction through
the actual component boundaries. Earlier reader tests attempt restoration, rather than only
checking a marker. Current lifecycle/security regressions remain green.

## CCF-VALIDATE — Qualify the combined implementation candidate

- [x] **CCF-VALIDATE-01** Run pinned Rust formatting, locked workspace check, strict all-target
  Clippy, workspace tests and experimental-join Clippy/tests. Confirm default builds and package
  commands do not enable experimental join or sharing.
- [x] **CCF-VALIDATE-02** Run every current/new private-broker suite, socket tooling and pinned
  frontend install/format/lint/type/test/build checks. Record actual counts, ignored tests and
  any environment correction rather than converting an unexecuted check into a pass.
- [x] **CCF-VALIDATE-03** Build/inspect both Debian packages, embedded frontend and extracted
  maintainer scripts. Run isolated migration/upgrade/remove/abort/reinstall/purge and compatibility
  cases affected by the selected storage design. Preserve locks, identity, ownership and retry proof.
- [x] **CCF-VALIDATE-04** Record exact SHA, dirty state, commands/results, binary/package hashes,
  exact-source `gh run` CI evidence, document checks and qualification limits. Compare final source
  with both follow-up documents and the earlier current registers before accepting the candidate.

**Command reference** (repository root unless stated; extend for new fixtures):

```bash
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p blueroute-daemon --all-targets --features experimental-join --locked -- -D warnings
cargo test --workspace --locked
cargo test -p blueroute-daemon --features experimental-join --locked
python3 -m unittest discover -s scripts -p 'test_p6_006_*.py' -v
bash packaging/debian/test-maintainer-lifecycle.sh
bash packaging/debian/test-systemd-enablement.sh
bash packaging/debian/build-package.sh
cargo build --release --locked -p blueroute-linux --example state_check
bash packaging/debian/test-package-upgrade.sh <fresh-core-package.deb> \
  target/release/examples/state_check
```

Run the ignored/private-broker commands from [ci.yml](../.github/workflows/ci.yml) and
[CLAUDE.md](../CLAUDE.md), plus new fixtures, under separate `dbus-run-session` invocations.
At the reviewed baseline there are 27 CI private-broker commands; enumerate the candidate rather
than assuming that count remains fixed. In `apps/desktop`, use Node 26.13.0/npm 11.20.0 and run
`npm ci`, `npm run format:check`, `npm run lint`, `npm run typecheck`, `npm test` and
`npm run build`. Ensure the isolated dpkg harness can find its required system administration
tools, including `/usr/sbin` and `/sbin`; installing on the host is not a substitute for the harness.

**Acceptance.** Applicable candidate checks pass with exact source attribution. Every missing
execution condition has a named affected requirement and owner. Any required installed experiment
is separately recorded; simulated older-reader tests do not claim that experiment occurred.

## CCF-CLOSEOUT — Reconcile findings and remaining gates

- [x] **CCF-CLOSEOUT-01** Review every CF requirement and scenario below against the final
  implementation, sensitive tests and evidence. Assess the older-reader crash/write matrix,
  truthful public outcomes and complete documentation comparisons; propagate gaps to parents.
- [x] **CCF-CLOSEOUT-02** Fill the evidence register/journal, reconcile all 34 leaves and seven
  parent acceptance clauses, verify current-versus-historical authority and update affected earlier
  task references. Close each finding only when its own behavioral and documentation criteria hold.
- [x] **CCF-CLOSEOUT-03** Preserve original production-join, third-device, range-loss,
  replacement-adapter/capability-refresh, routing, support and release gates. Record the software
  milestone and any required installed/physical acceptance separately, with an explicit owner.

**Acceptance.** Each finding has a repository-maintained reproduction/comparison, verified
correction, candidate evidence and consistent status. Every required criterion is satisfied or
remains explicitly open; a parent with an outstanding required criterion is not marked accepted.

## Requirement ownership

| Specification requirement | Tasks |
| --- | --- |
| CF-SAFE-01 | CCF-BASE-01, CCF-INTEGRATION-01, CCF-INTEGRATION-03 |
| CF-SAFE-02 | CCR-R1-04, CCR-R1-06, CCF-INTEGRATION-03 |
| CF-SAFE-03 | CCR-R1-06, CCR-R3-04, CCF-INTEGRATION-03 |
| CF-SAFE-04 | CCR-R2-04, CCF-VALIDATE-01, CCF-CLOSEOUT-03 |
| CF-SAFE-05 | CCF-BASE-01, CCF-INTEGRATION-04, CCF-VALIDATE-03 |
| CF-DOWN-01 | CCR-R1-01, CCR-R1-03, CCR-R1-08 |
| CF-DOWN-02 | CCR-R1-01, CCR-R1-07 |
| CF-DOWN-03 | CCR-R1-02, CCR-R1-04, CCR-R1-07 |
| CF-DOWN-04 | CCR-R1-03, CCR-R1-04, CCF-INTEGRATION-01 |
| CF-DOWN-05 | CCR-R1-01, CCR-R1-08, CCF-INTEGRATION-02 |
| CF-DOWN-06 | CCR-R1-05, CCF-INTEGRATION-02 |
| CF-DOWN-07 | CCR-R1-06, CCF-VALIDATE-03 |
| CF-DOWN-08 | CCR-R1-07, CCF-INTEGRATION-01 |
| CF-DOWN-09 | CCF-BASE-02, CCR-R1-08, CCF-INTEGRATION-02 |
| CF-NOTIFY-01 | CCF-BASE-03, CCR-R2-01, CCR-R2-02 |
| CF-NOTIFY-02 | CCR-R2-04, CCF-INTEGRATION-01 |
| CF-NOTIFY-03 | CCR-R2-01, CCR-R2-02 |
| CF-NOTIFY-04 | CCR-R2-03, CCF-INTEGRATION-03 |
| CF-DOC-01 | CCR-R3-01, CCR-R3-06 |
| CF-DOC-02 | CCR-R3-02, CCR-R3-07 |
| CF-DOC-03 | CCF-BASE-04, CCR-R3-03 |
| CF-DOC-04 | CCR-R3-04 |
| CF-DOC-05 | CCR-R3-05 |
| CF-DOC-06 | CCR-R3-06, CCF-VALIDATE-04, CCF-CLOSEOUT-02 |
| CF-VERIFY-01 | CCF-BASE-02, CCR-R1-07, CCR-R2-03, CCF-INTEGRATION-03 |
| CF-VERIFY-02 | CCF-INTEGRATION-04, CCF-VALIDATE-01, CCF-VALIDATE-02 |
| CF-VERIFY-03 | CCF-VALIDATE-03, CCF-VALIDATE-04 |
| CF-VERIFY-04 | CCF-CLOSEOUT-01, CCF-CLOSEOUT-02, CCF-CLOSEOUT-03 |

## Scenario coverage required before closeout

| Scenario | Covering tasks | Required evidence |
| --- | --- | --- |
| Early role/guard write fails | CCF-BASE-02, CCR-R1-03, CCR-R1-07 | No terminal send; validated preparation recovery; old reader does not restore a committed network. |
| Crash between guard and commit, and between commit and announcement | CCR-R1-01, CCR-R1-07, CCR-R1-08 | Durable-state matrix and actual older/current restore attempts. |
| Rename succeeds but sync/result fails | CCR-R1-03, CCR-R1-07 | Outcome/restart follows durable state; no guessed rollback or notification. |
| Preparation rollback fails or its waiter is cancelled | CCR-R1-02, CCR-R1-04, CCR-R1-07 | Proof retained; unresolved state visible; retry/restart resolves it. |
| Terminal notification succeeds, teardown fails | CCR-R1-07, CCF-INTEGRATION-01 | Real pinned client agrees with irreversible closure; no current/older Host start. |
| Final membership save or proof retirement fails | CCR-R1-04, CCR-R1-07 | Idempotent retry, correct status and retained protection. |
| Legacy closing intent plus Member/Host | CCR-R1-05, CCR-R1-08 | New daemon repairs/finishes; unsafe downgrade is not labelled safe. |
| Ordinary v3 host/client or completed leave | CCR-R1-08, CCF-INTEGRATION-02 | Compatible ordinary behavior; client never becomes host. |
| Wrong-network/corrupt/unknown-version record | CCR-R1-05, CCR-R1-06 | No fabricated host authority, foreign mutation or discarded necessary proof. |
| Pending transition during package remove/reinstall | CCR-R1-06, CCF-VALIDATE-03 | Scoped cleanup, safe abort, retained state and restart recovery. |
| Notification times out or fails, then cleanup fails | CCR-R2-03, CCF-INTEGRATION-01 | Typed pending outcome and truthful CLI/TUI/desktop help. |
| No peers/worker, vanished peer or successful notification | CCR-R2-04 | Best effort stays bounded; receipt is not inferred from the error or write count. |
| Cancellation/delayed work followed by a later network | CCR-R1-04, CCF-INTEGRATION-03 | No replay or closure of another listener generation. |
| Original C-01/C-02 defects restored | CCF-INTEGRATION-03 | Existing boundary regressions still fail for their original causes. |
| Malformed/stale current registers | CCR-R3-01, CCR-R3-02, CCR-R3-06 | Correct columns/state and reconciled later evidence without altered historical results. |
| Every original leaf/acceptance and Part A/B row | CCR-R3-03, CCR-R3-04 | Complete inventory, separate source state/verdict and an owner for each remaining gate. |

## Evidence register and journal

This is the current follow-up evidence register. All rows are pending at document creation.
When work is accepted, replace its pending cells with dated evidence and keep its task state
consistent with the register above. Put detailed comparison inventories and regression output
in this journal or link versioned repository records; do not rely on an untracked temporary report.

| Work | Candidate / correction | Sensitive regression or comparison | Validation / qualification | Remaining acceptance |
| --- | --- | --- | --- | --- |
| CCF-BASE | Baseline `b5d7b41`, reproductions added in the CCF-BASE commit (2026-12-13) | CCR-R1 reproduction passes and its ignored expectation fails on the reviewed ordering; both flip when the announcement stops after a failed role save; CCR-R2 outcomes captured; register and inventory discrepancies recorded ([journal](#ccf-base-baseline-and-reproductions-2026-12-13)) | Software only; no installed or physical step | None |
| CCR-R1 | Protocol selected: [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md) (CCR-R1-01, 2026-12-13); preparation record and its recovery (CCR-R1-02, [journal](#ccr-r1-02-preparation-record-and-its-recovery-2026-12-13)) the guard-before-commit ordering (CCR-R1-03, [journal](#ccr-r1-03-guard-before-commit-2026-12-13)), status, gates and cancellation (CCR-R1-04, [journal](#ccr-r1-04-status-gates-and-cancellation-2026-12-13)), legacy and mismatched records (CCR-R1-05, [journal](#ccr-r1-05-legacy-and-mismatched-records-2026-12-13)), and package removal (CCR-R1-06, [journal](#ccr-r1-06-package-removal-2026-12-13)) implemented 2026-12-13 | The CCF-BASE expectation now runs and passes; it and 6 other CCR-R1-03 regressions fail on the CCR-R1-02 ordering; 5 CCR-R1-05 regressions fail on the CCR-R1-04 code; the CCR-R1-07 crash and fault matrix ([journal](#ccr-r1-07-crash-and-fault-matrix-2026-12-13)) passes, and 11 tests, including its crash scenarios, fail when the reviewed ordering is put back; the CCR-R1-08 three-reader matrix over 64 durable states ([journal](#ccr-r1-08-older-readers-against-every-durable-state-2026-12-13)) fails on the CCR-R1-04 code | Software only, with simulated older readers (`af56171`, `b5d7b41`); no installed downgrade | None for CCR-R1. Private-broker integration (CCF-INTEGRATION-02) and installed-package qualification (CCF-VALIDATE-03) remain. *Later (2026-12-13, CCF-CLOSEOUT-02): both done; the installed older-package downgrade is CCF-CLOSEOUT-03.* |
| CCR-R2 | Guarantees defined: [CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md) (CCR-R2-01, 2026-12-13, [journal](#ccr-r2-01-leave-outcome-guarantees-2026-12-13)); SPEC invariant 14 and `P5-PROTOCOL.md` corrected; CLI, TUI, desktop, comments, log and guides corrected (CCR-R2-02, [journal](#ccr-r2-02-corrected-text-2026-12-13)) | Regression tests at the service, CLI (through the real client), TUI and desktop fail when the old claim is restored (CCR-R2-03, [journal](#ccr-r2-03-regression-tests-2026-12-13)); success, no-peer, no-worker, vanished-peer, ordinary-loss, explicit-retry, local-leave and budget tests retained, and no protocol, client, transport or bridge code changed (CCR-R2-04, [journal](#ccr-r2-04-retained-behaviour-and-parent-acceptance-2026-12-13)) | Software only | None for CCR-R2. Private-broker integration of the adverse cases is CCF-INTEGRATION-01. *Later (2026-12-13, CCF-CLOSEOUT-02): done.* |
| CCR-R3 | Remediation register C-01/C-02 rows restored to four columns with `[x]`; their evidence moved to the evidence register with the older entries archived; authority named (CCR-R3-01, 2026-12-13, [journal](#ccr-r3-01-register-structure-and-authority-2026-12-13)); every current remaining-acceptance cell reconciled with later evidence, obsolete directions retired, CCR-R1/R2 and hardware gates named (CCR-R3-02, [journal](#ccr-r3-02-remaining-acceptance-reconciled-2026-12-13)); all 925 original-task items verdicted and 155 tasks compared with the consolidated register in [the comparison](CCR-R3-03-ORIGINAL-TASK-COMPARISON.md) (CCR-R3-03, [journal](#ccr-r3-03-original-task-comparison-2026-12-13)); Part A/B checks, tasks, findings, summaries, package wording and authorization guidance compared, document agreement kept apart from observation, deferrals resolved explicitly ([comparison](CCR-R3-04-PART-AB-COMPARISON.md), CCR-R3-04, [journal](#ccr-r3-04-part-ab-comparison-2026-12-13)); closure contract aligned across the C-02 design, SPEC summary, threat model, TODO and remediation notes and the user guide, with dated amendments; the 11 consolidated status differences, the BR-04 boxes and the handed-on stale wording applied (CCR-R3-05, [journal](#ccr-r3-05-closure-contract-and-summaries-aligned-2026-12-13)); comparison evidence and the baseline/candidate map stored, and a kept documentation check (`tools/doc-check`) run by `cargo test --workspace` (CCR-R3-06, [journal](#ccr-r3-06-stored-evidence-and-a-repeatable-documentation-check-2026-12-13)); earlier C-02, C-03 and CCR-CLOSEOUT acceptance re-evaluated, with current verdicts and owners and the earlier records kept (CCR-R3-07, [journal](#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13)) | Document checks; `blueroute-doc-check` (9 unit tests with failing cases, repository test: 164 files, 0 findings) | No new observation; existing installed and rig records compared | None for CCR-R3. Criteria it found open are owned elsewhere: CCF-INTEGRATION-01/02, CCF-CLOSEOUT, BR-05 with P5-007, P17-003 and P11-002 ([journal](#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13)). *Later (2026-12-13, CCF-CLOSEOUT-02): CCF-INTEGRATION-01 and -02 done; BR-05 with P5-007, P17-003 and P11-002 stay open in TODO.md under their original owners.* |
| CCF-INTEGRATION | Authorized leave over a private broker into a real client with early and later faults; defect found and fixed: outcome U was shown as Healthy with nothing pending (CCF-INTEGRATION-01, 2026-12-13, [journal](#ccf-integration-01-leave-faults-over-a-private-broker-2026-12-13)); earlier readers' restore and removal over every durable state, with the file formats fixed byte for byte (CCF-INTEGRATION-02, [journal](#ccf-integration-02-earlier-readers-file-formats-and-removal-2026-12-13)); restored-defect checks for CCR-R1, CCR-R2 and the original C-01/C-02 defects, with the retained guarantees rechecked and two gaps closed by new tests (CCF-INTEGRATION-03, [journal](#ccf-integration-03-restored-defects-and-retained-guarantees-2026-12-13)); every ignored test tied to a CI line by the repository check, with isolation, older revisions and commands documented (CCF-INTEGRATION-04, [journal](#ccf-integration-04-ci-invocations-and-the-ignored-test-check-2026-12-13)) | `ccf_integration_early_and_late_leave_faults_over_dbus_into_a_real_client` and `an_unconfirmed_commit_that_landed_is_shown_as_closing_until_the_tick_finishes_it` both fail without the fix; the removal matrix and golden-byte tests fail on a weakened proof rule and a changed format; 18 restored defects, each failing its regressions for the original cause; the ignored-test check fails on a stale CI name, a missing private bus, a removed step and a suite run without `--ignored` | Software only; private bus in CI; simulated older readers, no installed downgrade; parent accepted on software evidence | None for this parent; candidate qualification and installed downgrade are CCF-VALIDATE. *Later (2026-12-13, CCF-CLOSEOUT-02): qualification done; the installed downgrade moved to CCF-CLOSEOUT-03.* |
| CCF-VALIDATE | Candidate `35ee188` (CCF-VALIDATE-01, 2026-12-13, [journal](#ccf-validate-01-rust-checks-and-the-default-feature-set-2026-12-13)); private-broker suites, socket tooling and frontend on the same code (CCF-VALIDATE-02, [journal](#ccf-validate-02-private-broker-suites-socket-tooling-and-frontend-2026-12-13)); both Debian packages built and qualified in an isolated dpkg root, with the package tests extended to the host-leave records and the instance lock (CCF-VALIDATE-03, [journal](#ccf-validate-03-debian-packages-and-the-isolated-lifecycle-2026-12-13)); candidate `50b5161` recorded with exact-source CI run 49206044124 and compared with both follow-up documents and the earlier register (CCF-VALIDATE-04, [journal](#ccf-validate-04-candidate-record-and-final-comparison-2026-12-13)) | The extended package tests fail on a package whose `postrm remove` deletes the host-leave records and on a `prerm` that drops them (CCF-VALIDATE-03) | Rust checks with and without `experimental-join` passed: 1180 workspace tests and 538 daemon tests with the feature, none failed; no default or package build enables join, and sharing stays rejected (CCF-VALIDATE-01); all 28 CI private-broker commands passed, accounting for all 131 ignored tests, with the 7 socket tests and the pinned frontend sequence (53 tests) (CCF-VALIDATE-02); packages built from `bffe9f6` plus the test change, scripts and binaries verified, isolated upgrade, failed removal, removal and purge passed, installed downgrade not run (owner CCF-CLOSEOUT-03) (CCF-VALIDATE-03); parent accepted on the candidate | None for this parent; the installed older-package downgrade and the real removal helper on live state are CCF-CLOSEOUT-03 |
| CCF-CLOSEOUT | Requirement and scenario review against `84b6356` (CCF-CLOSEOUT-01, 2026-12-13, [journal](#ccf-closeout-01-requirement-and-scenario-review-2026-12-13)); leaves, parents and findings reconciled, earlier references updated (CCF-CLOSEOUT-02, [journal](#ccf-closeout-02-leaves-parents-findings-and-authority-2026-12-13)); original gates preserved and the installed experiments given owners (CCF-CLOSEOUT-03, [journal](#ccf-closeout-03-original-gates-and-the-software-milestone-2026-12-13)) | Cited tests re-checked against the final source; every leave-path write confirmed as a crash-matrix boundary | Exact-source CI for each closeout commit (`ec7955e`: run 49211321665; `d3751a2`: run 49212461839) | None for this parent; the installed downgrade (P17-006) and live removal helper (P15-005) are original-task gates |

For each journal entry record date, full source SHA/dirty state, finding/task/requirement IDs,
test/fixture paths, exact commands and tool versions, results/counts/skips, negative-control
assertion and cause, package/binary hashes when built, exact CI run ID and execution limits.
For original-task comparisons include source file/location, hierarchy/ID, source checkbox,
acceptance text, summary counterpart, verdict, evidence and remaining owner. A simulated old
reader, an installed older package and a physical Bluetooth run must each be labelled accurately.

### CCF-BASE: baseline and reproductions (2026-12-13)

**Source.** HEAD `b5d7b4101d54f78d333fb6d905caa8ebedddd42a`, no commits since the reviewed
source; working tree clean apart from the two follow-up documents (untracked until this commit)
and local agent files that are never committed. Exact-source CI run 49097183290: success. Rust
1.95.0 (`rust-toolchain.toml`), Node 26.13.0 and npm 11.20.0 (`apps/desktop/package.json`
engines). Instructions read: `CLAUDE.md`, both follow-up documents, SPEC invariant 14, the
earlier remediation specification, TODO and evidence, and the
[C-02 design](C-02-HOST-CLOSURE-DESIGN.md) with its accepted decision.

**CCF-BASE-01: affected paths.**

| Path | Role in CCR-R1/R2 |
| --- | --- |
| `apps/daemon/src/single_star.rs` `leave_network` | Saves the closing record (the commit), then the role-unknown membership; that save's failure is only logged, and the announcement and teardown follow |
| `single_star.rs` `finish_closing`, `cleanup_pending`, `reconcile_on_startup`, `reconcile_running`, the create/join gate | Current-daemon recovery and refusal; all read the closing record first |
| `apps/daemon/src/closing.rs` | `closing-host/closing-host-v1` sidecar beside the membership file, header `BLUEROUTE_CLOSING_HOST_V1` |
| `crates/blueroute-linux/src/membership_store.rs` | v3 membership file `memberships-v1`; unchanged since `af56171`, so the older daemon reads it the same way |
| `apps/daemon/src/removal.rs` `ScopeClass` | Package removal: `Member`/no role plus a matching record is `ClosingHost`; `Member`/`Host` is `Host` whatever the record says |
| `apps/daemon/src/lib.rs` `pending_closure` | Service records a closure pending at startup |
| `packaging/debian/prerm`, `postrm` | Maintainer scripts that run the removal path |
| The [C-02 design](C-02-HOST-CLOSURE-DESIGN.md#311-persistence-format-impact) §3.11 | States that an older daemon ignores the sidecar and would restore `Host`, "mitigated by A3" (the role write). CCR-R1 is that mitigation being best effort |

**CCF-BASE-02: CCR-R1 reproduction.** The older reader is
`apps/daemon/src/single_star/af56171_restore.rs` (test-only). It is the `reconcile_on_startup`
and `reconcile_running` bodies of `af56171:apps/daemon/src/single_star.rs` (lines 1157-1202),
turned into free functions over the current `SingleStarNetworkOperations`. The helpers they call
(`current_network`, `require_host_role`, `ensure_nap_capability`, `bridge_name`,
`local_star_address`) are byte-identical to `af56171`, and `current_capabilities` is the current
method. It runs no older binary, D-Bus service, control worker or maintainer script: a
simulated older reader, not an installed downgrade. The tests are in
`apps/daemon/src/closure_tests.rs`. The fault is the review's: the closing directory is created
and writable, the membership directory is made read-only before the leave, and teardown fails.
A real pinned client session over loopback TLS receives the announcement.

| Test | At `b5d7b41` |
| --- | --- |
| `ccr_r1_reproduction_an_early_role_save_failure_leaves_an_older_daemon_able_to_host` | Passes: `LeaveCleanupPending`, client terminal, record on disk, membership `Member/Host`; the older startup starts the host and the older tick reasserts it, `(1, 1)`; the current daemon's startup starts nothing and finishes cleanup |
| `ccr_r1_an_early_role_save_failure_never_lets_an_older_daemon_host_a_closed_network` (`#[ignore]`) | Fails: "the client was told the network closed, yet the older daemon started the host 1 time(s) and reasserted it 1 time(s)" |
| `a_final_save_failure_leaves_nothing_an_older_daemon_would_host` | Passes, `(0, 0)`: the existing final-save fault comes after the role save succeeded, so it is not the CCR-R1 fault |
| `the_older_daemon_restores_an_ordinary_host` | Passes, `(1, 1)`: control showing the simulated reader does restore an ordinary host |

Negative control: with `leave_network` changed to return the role save's error instead of
logging it, the reproduction fails and the ignored expectation passes. That change is not a fix
(it leaves a saved record beside `Member/Host` and still has the inter-file crash window, as the
specification says); it shows only that both tests depend on the announcement following a failed
role save. CCR-R1-03 removes the reproduction and the ignore together.

Commands:

```bash
cargo test -p blueroute-daemon --lib --locked -- closure_tests::ccr_r1 \
  closure_tests::a_final_save_failure_leaves closure_tests::the_older_daemon
cargo test -p blueroute-daemon --lib --locked -- --ignored --exact \
  closure_tests::ccr_r1_an_early_role_save_failure_never_lets_an_older_daemon_host_a_closed_network
```

**CCF-BASE-03: CCR-R2 inventory.** Text that says clients were told whenever cleanup is pending:

| Location | Text at `b5d7b41` |
| --- | --- |
| `apps/cli/src/error_guidance.rs:66` (human and JSON help) | "The leave went through: clients were told, and this computer will not host the network again." |
| `apps/tui/src/actions.rs:198` | "The other computers were told and this computer will not host the network again." |
| `apps/desktop/ui/src/text.ts:63` | "The other computers were told, and this computer will not host the network again." |
| `docs/TROUBLESHOOTING.md:83` | "A host leave went through (the joined computers were told and this computer will not host the network again)" |
| `crates/blueroute-core/src/error.rs:23` (doc comment) | "A host leave was committed (clients were told and hosting will not be restored)" |
| `apps/daemon/src/closing.rs:5` (module comment) | "clients are told the network closed" |
| `docs/USER_GUIDE.md:116` | "Leave first tells every connected computer that the network is closing", and "Once they have been told, the leave counts as done" |

Checked and not affected: the daemon's own `LeaveCleanupPending` messages
(`single_star.rs:985`, `:1391`) and `apps/cli/src/format.rs:97` say only that cleanup is pending.
The daemon log line (`single_star.rs:1332`, "told N client(s)") counts completed writes
(`CloseOutcome::notified`), which CF-NOTIFY-03 does not allow to be called receipt; CCR-R2-02
decides its wording. The adverse outcomes are captured by
`ccr_r2_a_timed_out_announcement_then_failed_cleanup_is_pending_with_nobody_told` (no worker
answers; nobody notified) and
`ccr_r2_a_failed_announcement_write_then_failed_cleanup_is_pending_with_nobody_told` (one write
fails, `(notified, failed) = (0, 1)`, the client is not terminal). Both pass and both return
`LeaveCleanupPending`, so the texts above are reached when nobody was told.

**CCF-BASE-04: CCR-R3 discrepancies.**

- [Remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md) top register (four columns
  Task, Outcome, Dependencies, State): the C-01 and C-02 rows have five cells holding
  evidence-register content and no State cell. C-01 ends "None" and C-02 ends with the accepted
  residuals.
- Its evidence register still gives current-looking remaining acceptance that later work
  covers: C-01 "Qualification on the candidate" (rig repair passed on `6151bd1` and `b227d5e`);
  C-02 "Open: no dedicated write-failure or slow-reader fixture" (a failed `NetworkClosed`
  write test came in `857235f`); CCR-INTEGRATION "Boundary and regression acceptance"; CCR-VALIDATE "Removal of a
  pending closure changed afterwards; the rig build is revalidated".
- [Remediation evidence](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-02-original-task-inventory)
  C-03-02 and C-03-07 compared task IDs and coarse status only, and say "Subtask wording was not
  re-read row by row". C-03-06 item 4 left the full Part A/B row comparison open "with
  CCR-QUALIFY (BR-05)", and CCR-QUALIFY did not record it.
- Original IDs: 155 task headings in `TODO.md` now against 154 in the consolidated register.
  P6-012 is missing from the register: it was added at `ca9d476`, after the C-03 snapshot (154)
  was taken, so that dated snapshot is not wrong; the register is now out of date.
- Leaf inventory: [CCF-ORIGINAL-TASK-INVENTORY.md](CCF-ORIGINAL-TASK-INVENTORY.md) lists every
  task with its source line, status line and consolidated row, and each of its 634 checkboxes
  (202 open), 27 unboxed bullets, 186 acceptance clauses and 78 dated evidence paragraphs, with
  the verdict pending for CCR-R3-03. It was generated by a local helper (`tmp/ccf/inventory.py`,
  not kept); CCR-R3-06 decides on a kept, repeatable check. *(Decided 2026-12-13, CCR-R3-06:
  the kept check is the Rust `tools/doc-check`; the inventory itself stays a dated record, and
  its verdicts are in the CCR-R3-03 comparison.)*
- Part A/B comparison scope for CCR-R3-04: [procedure](CR-QUALIFY-PROCEDURE.md) steps A0 to A5,
  B1 and B2 with checks QA-A-01 to QA-A-09 and CR-QUALIFY-01 to -08; records
  [Part A](CR-QUALIFY-A-EVIDENCE-2026-11-17.md), [Part A rerun](CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md),
  [Part B](CR-QUALIFY-B-EVIDENCE-2026-12-11.md) and the [rig record](BR-RIG-EVIDENCE-2026-12-12.md);
  rows in `TODO_CONSOLIDATED.md` (lines 175, 191, 267-276 and 318).

**Acceptance owners.** Each later task owns its own acceptance as listed in the register above.
The original physical gates keep their owners: production join (P6-004, P6-008), third device
(BR-02), range loss (P6-010) and replacement adapter (P13-004). No installed or physical step
was part of CCF-BASE.

### CCR-R1-01: transaction and durable-state table (2026-12-13)

**Source.** `b1dd4f9`, clean apart from untracked local agent files. Documentation only; no code
or test changed.

**Result.** The [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md) selects the protocol the
specification's design direction describes: a scoped preparation record
(`closing-host/leave-prepared-v1`), then the v3 role `none` as a checked older-reader guard, then
the unchanged `closing-host-v1` commit, with the announcement only after that commit write
returned success. It gives each step's failure handling and outcome (Done, Pending, two kinds of
refusal, and an unconfirmed commit decided later from disk), recovery rules for every
combination of the three records (sections 5.1 to 5.4), the package-removal classes (section 6),
and a state table with the action of this design, of a C-02 daemon and of a pre-C-02 daemon at
each write boundary, including writes that replaced the file and then reported an error
(section 7).

**Reader facts checked against history.** Every revision from `6b2acd9` (v3 and the role) to
`8512c66^` that changes `single_star.rs` (14 of them) restores at startup only a `Member` whose
role is `host`, and those with a maintenance tick (from `db41609`) reassert only role `host`. The
`af56171` leave refuses an unknown role. Removal from `0106e3a` on leaves `Member`/`none` without
a matching record untouched and fails; before `0106e3a` it cleans such a network as host-only.
Removal writes no state outside its tests. The control worker admits by membership state and
current network, not by role, so the guard write does not affect connected clients. Both stores
write a temporary file, `fsync`, rename and `fsync` the directory.

**Compatibility decision (CF-DOWN-05).** No schema or policy change: v3 membership and
`closing-host-v1` stay byte for byte, the guard is a value every v3 reader already refuses, and
the new record is ignored by older readers in the ways section 7 shows to be safe. Two recovery
rows deliberately change `b5d7b41` behaviour (a closing record naming a `client` row, or a network
with no row, now fails closed instead of running teardown or clearing the record). The remaining
older-reader limit is that an interrupted preparation needs this version to roll it back; an
older daemon refuses it without hosting.

**Reconciled.** SPEC invariant 14 carries a dated amendment marked selected and not yet
implemented; the [C-02 design](C-02-HOST-CLOSURE-DESIGN.md) carries a dated amendment and a note
at §3.11. The CCR-R1 parent stays open until CCR-R1-02 to -08 and its acceptance hold.

### CCR-R1-02: preparation record and its recovery (2026-12-13)

**Source.** `e41ea6a` plus this change. Requirement CF-DOWN-03; design sections 3, 4 (step 1,
outcomes R1 and R2), 5.2 and 5.4.

**Implemented.** `apps/daemon/src/closing.rs` adds `PreparedLeave` and its store methods beside
the commit record: file `closing-host/leave-prepared-v1`, header `BLUEROUTE_LEAVE_PREPARED_V1`,
at most one line `<network>\thost\t<prepare ms>`, at most 512 bytes, owner-only through
`SecretFileStore`. The header alone means no preparation and is how the record is retired.
Another version, another role, a zero network, extra fields or lines, bad UTF-8 or an oversized
file is invalid, refused and never rewritten. `make_durable` creates the record directory if
absent and `fsync`s the state directory before the first write. In `single_star.rs`:

- The leave writes the preparation after the read-only checks and before the commit, with no
  `await` between them. If that write or the commit write fails, the preparation is retired
  (checked): the refusal is the step's own error (R1) or, when retiring fails, a
  `PersistenceError` saying the leave did not happen and BlueRoute will retry (R2). Nothing is
  announced either way. After the commit the preparation is retired at once, best effort.
- Startup, the maintenance tick and a repeated leave resolve a preparation without a commit
  record (section 5.2): `Member`/`host` hosts and retires it; `Member`/`none` saves role `host`
  (the preparation proves it), then retires it and hosts; a failed rollback hosts nothing, keeps
  the record and fails, and the tick retries; `Member`/`client` fails closed and keeps the record;
  `NotMember` or no row retires it as stale. An invalid preparation stops restore, reassert and
  leave (section 5.4). A record that cannot be retired after a good rollback keeps hosting and
  makes startup and the tick report a `PersistenceError`, so health stays Degraded.
- The cleanup retires the preparation before the commit record, and keeps both when the
  preparation is invalid. Create is refused while a preparation exists.

**Interim state.** Until CCR-R1-03 the role guard is still the best-effort write after the
commit, so the CCF-BASE reproduction still passes and its ignored expectation still fails (checked).
A commit write that replaced the file and then reported an error is still treated as a refusal
(CCR-R1-03, outcome U). Removal does not read the preparation yet: `Member`/`none` with only a
preparation is UnknownRole and fails untouched, and an invalid preparation does not yet stop
removal (CCR-R1-06). The join gate, status line and diagnostics for a preparation are CCR-R1-04.

**Tests.** `closing::tests` adds a round trip and 11 malformed bodies. `closure_tests.rs` adds
12 regressions over the real stores, with test-only store faults (`closing::SaveFaults`):
completed leave leaves no record; refused preparation write; R1; R2 with the tick retiring the
record while hosting continues; restarts at B1 and B2; B1 with a record that cannot be retired;
a rollback that cannot be saved; client-network, stale and invalid records; and a preparation
left beside a commit. Negative control: removing the startup resolution and the commit-failure
rollback makes 7 of them fail.

**Checks.** `tmp/fullcheck.sh` (fmt, check, both clippy configurations, workspace tests, the
experimental-join tests and every private-bus integration test in CLAUDE.md): all 29 steps passed. The five library and lifecycle private-bus tests the script omits (`advertisement_lifecycle`, `removed_adapter_bus`, `repair_bus_tests`, `refused_join_bus_tests` and the C-02 closure D-Bus test) were run separately and passed.

### CCR-R1-03: guard before commit (2026-12-13)

**Source.** `4dea047` plus this change. Requirement CF-DOWN-01 and CF-DOWN-04 (commit part);
design section 4, steps 2 and 3, outcomes R1, R2 and U.

**Implemented** in `single_star.rs`. After the preparation record, the leave writes the membership
role `none` (the older-reader guard) and checks the result, then writes the commit record. The
old best-effort role write after the commit is gone. There is no `await` from the preparation to
the commit result. Every failure before the commit rolls back in this order, each step checked:
first the role `host` is restored (always rewritten, never assumed unchanged), then the
preparation is retired. So the preparation stays as long as it is the only proof of the role. If
a rollback write fails the outcome is R2. A failed commit write is first cleared, checked: a
successful clear makes it a refusal with rollback; a failed clear is outcome U, a
`PersistenceError` saying the leave could not be confirmed and nobody was told. Startup and the
tick then decide from disk. The announcement still happens only after the commit write returned
`Ok`, so in every state where a client may have been told, the guard is already durable.

**Retired test.** The CCF-BASE reproduction
`ccr_r1_reproduction_an_early_role_save_failure_leaves_an_older_daemon_able_to_host` pinned the
defect and fails on this ordering, as CCF-BASE required. It is removed and its expectation
`ccr_r1_an_early_role_save_failure_never_lets_an_older_daemon_host_a_closed_network` is no longer
ignored.

**Tests.** Test-only faults in `closing::SaveFaults` now also cover a guard write that fails or
lands before its error, a commit write that lands before its error, and a failed commit clear.
New regressions in `closure_tests.rs`:
- the review's fault on the new ordering (R2, preparation kept, nobody told);
- a failed guard write (R1);
- a guard write that landed before its error;
- a commit write that landed and was cleared;
- outcome U with the commit landed (every reader refuses, the restart finishes it);
- outcome U with no commit (the restart rolls back and hosts, the older daemon refuses
  meanwhile);
- the tick finishing outcome U;
- a committed leave with failed teardown and an unretired preparation, where neither daemon hosts.

The R1 test now also asserts that the role is `host` again. Negative control: with
`single_star.rs` at `4dea047` (the CCR-R1-02 ordering), 7 of these fail, including the CCF-BASE
expectation; with this change all 45 non-ignored `closure_tests` pass.

**Remaining.**
- Legacy closing record beside `Member`/`host`: finished without writing the guard first. This
  is CCR-R1-05, and SPEC invariant 14 now names this limit.
- Status, diagnostics and the join gate for the preparation record: CCR-R1-04.
- Package removal: CCR-R1-06.

**Checks.** `tmp/fullcheck.sh` plus the five private-bus tests it omits: 32 of 33 steps passed first time. `blueroute-client --test ownership_period` failed once in `lc_integration_the_shared_watcher_treats_a_returning_owner_as_a_new_period`. That crate is untouched by this change, and the test file passed 3 of 3 reruns, so it is recorded as an intermittent timing failure.

### CCR-R1-04: status, gates and cancellation (2026-12-13)

**Source.** `a09c2fb` plus this change. Requirement CF-DOWN-04 and CF-DOWN-03 (visibility); design
sections 4, 5.2 and 5.4.

**Already in place from CCR-R1-02 and -03, and checked here.**
- Startup, the tick and a repeated leave each resolve a commit record first, then a preparation.
- After the commit, cleanup is only finished, never undone, with the C-02 backoff.
- Create is refused while either record exists or cannot be read.

**Added.**
- **Diagnostics.** `blueroute_protocol::UnresolvedLeave { network, reason }` is an optional,
  additive `DiagnosticSnapshot` field (`unresolved_leave`, no API version change, as with C-02's
  `closing_network`). `SingleStarNetworkOperations::unresolved_leave` reads the records from disk
  each time and reports:
  - an unreadable commit or preparation record, with no network;
  - a preparation without a commit record, while no transition holds the guard, so a leave
    between its preparation and commit is not reported.

  A committed closure is never reported there.
- **Status and gates.** `DaemonService::sync_closure` keeps health Degraded while it is set, and
  leaves the network current, since nothing was closed. `JoinNetwork` is refused with its own
  message. The CLI and TUI diagnostics show an `Unresolved leave:` line, sanitized like the
  closing line.
- **Cancellation.** A leave dropped while it awaits its read-only checks has written nothing. From
  the preparation write to the commit result there is no `await`, so cancellation cannot fall
  between them.
- **Docs.** `P5-PROTOCOL.md`, `TROUBLESHOOTING.md` ("Unresolved leave") and SPEC invariant 14
  describe all of this.

**Tests.** New `closure_tests`:
- an unresolved preparation is Degraded, keeps the network current, appears in
  `unresolved_leave` and not in `closing_network`, and refuses join; the tick clears it and health
  returns to Healthy;
- a committed closure is never shown as unresolved, and its join refusal keeps the closing
  message;
- an unreadable record is shown without a network and kept byte for byte;
- a leave cancelled before its commit writes nothing, and a later leave works.

CLI `format.rs` and TUI `diagnostics.rs` tests cover the new line, its absence, control-character
stripping and the JSON field.

**Checks.** `tmp/fullcheck.sh` plus the five private-bus tests it omits: all 33 steps passed.

### CCR-R1-05: legacy and mismatched records (2026-12-13)

**Source.** `a36df71` plus this change. Requirement CF-DOWN-06; design sections 5.1, 5.4 and row L
of section 7.

**Implemented** in `finish_closing` (`single_star.rs`), which startup, the tick and a repeated
leave all use. What happens depends on the membership row of the network the commit record names:

- `Member`/`host` (row L, written only by an earlier C-02 daemon): the guard (role `none`) is
  written and checked before teardown. If it fails the closure is cleanup pending with that
  error, its attempt recorded and shown in diagnostics, and nothing is torn down or restored, so
  it is never reported as safe.
- `Member`/`none`: finished as before.
- `Member`/`client`, or no row for that network: refused with `InvalidState`. The record is kept
  and not rewritten, nothing is torn down, and another current network is not restored. Status
  shows the reason as the closing line's last error, in memory only. This is the deliberate
  change from `b5d7b41` that the design records.
- `NotMember` or any other state: the preparation and the record are cleared, as before.

Startup now continues to its normal restore after a closure it finished, instead of returning.
Once the closure is finished its network is no longer current, so this can only start a network
the membership still names, for example one created after that leave. Before, such a network
waited for the first tick.

Unreadable commit records already failed closed (section 5.4). This task adds daemon-level
coverage for truncated, missing-field, future-version, zero-network, oversized and non-UTF-8
bodies.

**Tests.** New `closure_tests`:
- row L is guarded at startup while teardown still fails: the older daemon goes from (1, 1) to
  (0, 0), and a later start finishes it;
- row L with the guard write failing: pending, no teardown, the role untouched, then a leave
  finishes it;
- a client row: refused everywhere, no teardown, the record kept byte for byte, and the reason
  shown;
- no row: kept, and the current host not restored;
- a completed leave with a later network current: the record cleared and the later network
  restored at startup;
- unreadable records: 6 bodies, every path refuses, files unchanged, `unresolved_leave` set.

Negative control: with `single_star.rs` at `a36df71`, the first five fail. The unreadable-record
test passes there too, because it pins existing behaviour.

**Checks.** `tmp/fullcheck.sh` plus the five private-bus tests it omits: all 33 steps passed.

### CCR-R1-06: package removal (2026-12-13)

**Source.** `26a595c` plus this change. Requirement CF-DOWN-07; design section 6.

**Implemented** in `removal.rs`.
- `removal_scope` also reads the leave preparation record. If it cannot be read, the whole scope
  fails and nothing is removed, as for the closing record.
- A `Member` with no role that is named by a valid preparation and by no closing intent gets the
  new class `PreparedHost`. It is a host leave interrupted after its guard and before its commit,
  and is cleaned like `Host`, NetworkManager only, with no client hint taken.
- A closing intent for the same network still makes it `ClosingHost`. A preparation never
  overrides a known role, and resolves only the network it names. Every other `Member`/none
  stays `UnknownRole`.
- Removal still never writes the membership, the closing record or the preparation.

**Maintainer scripts.** `packaging/debian` is unchanged. Its behaviour does not depend on record
contents: a failed cleanup fails `prerm remove`, so dpkg aborts and `postinst abort-remove`
starts the daemon again. That daemon resumes from the records, as the CCR-R1-02 to -05 tests
show. Purge still runs only after a successful cleanup and then deletes the state directory,
records included (`test-maintainer-lifecycle.sh`). Older removal programs (C-02, and pre-C-02
from `0106e3a`) read `Member`/none with only a preparation as `UnknownRole` and fail untouched.
One from before `0106e3a` cleans it as host-only. None reads the preparation (design section 6).
That is analysis of those revisions' classifiers, not a run of them.

`CR-F5-REMOVAL-CLEANUP.md` has the new row, the unreadable-record row, and a correction: it said
the daemon never writes `member`/`none`, which stopped being true at CCR-R1-03.

**Tests.** New `removal` tests:
- a `PreparedHost` network is cleaned as a host, its records stay byte for byte, and a repeat
  succeeds;
- a preparation resolves only its own network, never a client or completed-leave row, and loses
  to a closing intent; a removal that fails on another unknown role leaves every record
  unchanged;
- an unreadable preparation fails the scope and nothing is removed, even for networks a host role
  or closing intent would resolve.

**Checks.** Negative control: without the preparation read, all 3 new tests fail. `tmp/fullcheck.sh`, the five private-bus tests it omits and `packaging/debian/test-maintainer-lifecycle.sh`: all 34 steps passed.

### CCR-R1-07: crash and fault matrix (2026-12-13)

**Source.** `301b045` plus this change; tests and test-only hooks only. Requirement CF-DOWN-02 and
CF-DOWN-08; design sections 3, 4 and 7.

**Crash boundaries.** The closing store has a test-only write observer. It is called after every
durable write of a leave: preparation, guard, closing record, the record's clear, retiring the
preparation, the host role restored by a rollback, and the `NotMember` save. It is also called
at the point just before the announcement, after which clients may have been told. Each
scenario runs a real leave with a real pinned client, copies the state directory after every
write, and then, from each copy:
- runs the `af56171` restore logic (startup, then tick) on a second copy;
- runs the current daemon's startup on the copy itself.

The invariant checked at every boundary:
- If clients may have been told, or a closing record is on disk, neither daemon starts or
  reasserts the host and the membership ends `NotMember`.
- Otherwise the current daemon hosts again with role `host`.
- Either way no record is left, and `closing_status` and `unresolved_leave` are empty.

The five scenarios, with the writes each one makes:

| Scenario | Writes, in order | Client told |
| --- | --- | --- |
| Completed leave | preparation, guard, closing record, preparation retired, left, closing record cleared | Yes |
| Teardown fails | preparation, guard, closing record, preparation retired, closing record (attempt) | Yes |
| Final save lands, then errors | preparation, guard, closing record, preparation retired, left, closing record (attempt) | Yes |
| Commit write fails | preparation, guard, closing record cleared, host role restored, preparation retired | No |
| Guard lands, then errors | preparation, guard, host role restored, preparation retired | No |

A rename that lands and then fails is the same on disk as a crash just after that write, so the
snapshots cover both sides of every write. Earlier tasks cover cancellation: before the commit
(CCR-R1-04) and after it (C-02).

**Faults that land before their error.** Two new test-only faults:
- The final `NotMember` save lands, then errors: pending, the record kept, health Degraded; the
  tick then finishes, health is Healthy, the network is not current, and the host never starts.
- Clearing the closing record lands, then errors: recording the attempt writes the record again,
  so the disk agrees with the pending report (`NotMember` beside a record, which nothing hosts);
  the tick finishes it. I had expected this case to leave status showing a closure whose record
  was gone. It does not, because of that rewrite.

Earlier tasks already cover early guard failure, commit failure, record-clear failure and the
commit and guard writes that land first.

**The key regression under the reviewed ordering.** With the checked guard removed from before
the commit and the reviewed best-effort role write after it put back into the current code, 11
tests fail. They include three crash-matrix scenarios, each failing with "after "closing record"
(told: false): the older daemon hosted a closed network", and the CCF-BASE expectation. On
`b1dd4f9` itself (the `b5d7b41` ordering) that expectation was recorded failing in the
[CCF-BASE journal](#ccf-base-baseline-and-reproductions-2026-12-13). It was not rebuilt from a
separate worktree here, because the disk is 98% full.

**Checks.** `tmp/fullcheck.sh` plus the five private-bus tests it omits: all 33 steps passed.

### CCR-R1-08: older readers against every durable state (2026-12-13)

**Source.** `b61759b` plus this change; tests and a test-only fixture only. Requirement
CF-DOWN-05 and CF-DOWN-09; design sections 2, 7 and 8.

**Readers.**
- **Pre-C-02** (`af56171`): `single_star/af56171_restore.rs`, from CCF-BASE.
- **C-02** (`b5d7b41`, new): `single_star/b5d7b41_restore.rs`. It lifts `finish_closing` (lines
  998-1046), `reconcile_on_startup` (1346-1372) and `reconcile_running` (1374-1415) from
  `git show b5d7b41:apps/daemon/src/single_star.rs` as free functions. Every helper they call
  (`cleanup_pending`, `show_closing`, `announcer`, `current_capabilities`, `current_network`,
  `require_host_role`, `ensure_nap_capability`, `bridge_name`, `local_star_address`,
  `lock_error`) was compared and is byte-identical at `b5d7b41` and here. The `closing-host-v1`
  format and the membership store are unchanged since `b5d7b41`; the preparation record is never
  read by that code, as at `b5d7b41`.
- **Current daemon.**

**Limits.** Neither fixture runs the older binary, its D-Bus service, its control worker, its
leave or its maintainer scripts. These are simulated older readers, not an installed downgrade.
Older removal programs are covered by analysis only (CCR-R1-06).

**Matrix** (`every_durable_combination_is_safe_for_every_reader`). It covers every combination
of:
- closing record: absent, this network, another network, unreadable;
- preparation record: the same four;
- this network's row: `Member`/`host`, `Member`/none, `Member`/`client`, `NotMember`.

That is 64 states, built with the production stores. Each reader starts and then ticks, as fresh
daemons in turn, on its own copy, and the test checks host starts, reasserts, teardowns, the
records and the row. Safety rules over all 64 states:
- A closing record for this network beside role none or `NotMember`, which is every committed
  state this design writes, is hosted by no reader.
- The current daemon never hosts beside a closing record for this network or an unreadable
  record, and never hosts a client network.
- It never tears down a client row or a network without a row.
- It keeps unreadable records, closing records for another network and client-network records
  byte for byte. The one exception: beside an unreadable preparation, a committed closure is
  finished up to clearing the records, then the closing record is kept (with the attempt
  recorded) and still names the network.
- A preparation for this network without a closing record is rolled back to `Member`/`host`,
  hosted and retired when the row is host or none.
- A preparation for another network is retired and grants nothing.

**Exact state-table rows** (section 7). Whether each reader hosts, in the order pre-C-02, C-02,
current, all as the design says:

| Row | Pre-C-02 | C-02 | Current |
| --- | --- | --- | --- |
| B0 | yes | yes | yes |
| B1/R | yes | yes | yes |
| B2 | no | no | yes |
| B3 | no | no | no |
| B3c | no | no | no |
| B5 | no | no | no |
| B6 | no | no | no |
| B7 | no | no | no |
| L | yes | no | no |

Row L is the documented limit, a state only the earlier C-02 code writes.
`after_the_current_daemon_repairs_the_legacy_state_no_reader_hosts_it` shows one current startup
with teardown still failing makes all three readers refuse it. Interruption between writes with
a real terminal client is the CCR-R1-07 crash matrix (pre-C-02 reader and current daemon).

**Negative control.** With `single_star.rs` at `a36df71` (CCR-R1-04), the matrix fails at
`C=ThisNetwork P=Absent M=Client`: the current daemon tore down a client network (one
`stop_host`).

**Parent.** CCR-R1 is accepted on software evidence:
- Every committed state is refused by both simulated older readers and the current daemon
  (CCR-R1-03, -07, -08).
- A failure before the commit is recoverable and announces nothing (CCR-R1-02, -03, -07).
- Restart, tick, retry and removal keep proof and safety (CCR-R1-04 to -06).
- The real-client regression failed on the reviewed ordering (CCF-BASE) and passes now, and the
  crash matrix fails again when that ordering is put back (CCR-R1-07).

Installed-package and downgrade qualification (CCF-VALIDATE-03) and private-broker integration
(CCF-INTEGRATION-02) are not claimed here.

**Checks.** `tmp/fullcheck.sh` plus the five private-bus tests it omits: all 33 steps passed.

### CCR-R2-01: leave outcome guarantees (2026-12-13)

**Source.** `8dc44d1` plus this change; documentation only. Requirement CF-NOTIFY-01 and
CF-NOTIFY-03.

**Result.** [CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md) separates six facts: committed,
notification attempted, write completed, write failed or unknown, peer receipt and cleanup
finished. It takes them from the code: `CloseOutcome` in `control_worker.rs`, the 500 ms per
session and 5 s budget, and the CCR-R1 transaction. Peer receipt has no evidence on the host,
because `NetworkClosed` has no acknowledgement.

It then gives what each host-leave outcome guarantees and does not, with its D-Bus result and CLI
exit status:
- Done: `Ack`, exit 0.
- Refused (R1): the standard error, its usual exit category.
- Refused, preparation unresolved (R2): `Failed`, exit 1, kind `operational`.
- Unconfirmed (U): `Failed`, exit 1, kind `operational`.
- Committed, cleanup pending: `org.blueroute.Error.LeaveCleanupPending`, exit 6, kind
  `leave_cleanup_pending`.

Only the last proves a commit with cleanup unfinished, and none proves receipt. The document also
states the client side and the wording each interface must use, with CF-NOTIFY-01's default text
for the pending case. No error name, exit status, JSON kind, API, diagnostics field or wire
message changes.

**Reconciled now.**
- SPEC invariant 14 says `LeaveCleanupPending` never proves receipt, and that no interface may
  say clients were told on the strength of a leave outcome.
- `P5-PROTOCOL.md` drops "clients were told" from the C-02 paragraph.

The remaining wrong text, the CCF-BASE-03 inventory plus the daemon's "told N client(s)" log
line, is listed in section 6 of the document for CCR-R2-02.

**Checks.** Documentation only: the local link and anchor check, table widths and the privacy
grep passed.

### CCR-R2-02: corrected text (2026-12-13)

**Source.** `7c6a61e` plus this change; text and comments only, with no behaviour change.
Requirement CF-NOTIFY-01 and CF-NOTIFY-03; wording rules in
[CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md) section 4.

**Changed.**
- **Pending-cleanup help.** Help for `leave_cleanup_pending` in the CLI (human and JSON,
  `error_guidance.rs`), the TUI (`actions.rs`) and the desktop (`text.ts`) now leads with "The leave
  is committed", keeps each interface's action vocabulary and "BlueRoute also retries
  automatically", and says that computers which did not get the closing message see an ordinary
  connection loss. The CLI text adds that the error does not show whether they got it. Titles,
  kinds, exit status 6 and error names are unchanged.
- **Comments.** The `ErrorKind::LeaveCleanupPending` doc comment and the `closing.rs` module
  comment no longer say clients were told.
- **Log line.** The daemon's leave log line now reads "sent the closing message: N write(s)
  completed, M failed or unknown; receipt is not confirmed", instead of "told N client(s)".
- **Guides.** `TROUBLESHOOTING.md` ("Leave cleanup pending") and `USER_GUIDE.md` (leaving a hosted
  network) describe commit first, then a single best-effort closing message. They say what a
  computer that got it and one that did not each do: the second reconnects up to 25 times, about
  20 minutes of waits by the default policy, then stops. They also say exit status 6 means
  committed, not delivered.

A search of the CLI, TUI, desktop UI, core, client and daemon sources and the user, admin and
troubleshooting guides finds no remaining claim that clients were told, outside the tests' own
names and "nobody was told" for outcome U.

**Checks.** `tmp/fullcheck.sh` (28 steps) and the desktop format, lint, typecheck, test and build: all passed. The five omitted private-bus tests were not rerun because nothing they exercise changed beyond log text. The link check and privacy grep passed.

### CCR-R2-03: regression tests (2026-12-13)

**Source.** `07fafdd` plus this change; tests only, plus one test-only TUI helper
(`Action::failure_for_tests`). Requirement CF-NOTIFY-04 and CF-VERIFY-01.

**Service** (`apps/daemon/src/closure_tests.rs`, driving `Service::execute`):
- `ccr_r2_a_timed_out_announcement_then_failed_cleanup_is_pending_with_nobody_told`: a listed
  client, no worker answering (the leave waits out the 500 ms budget), then the teardown fails.
- `ccr_r2_a_failed_announcement_write_then_failed_cleanup_is_pending_with_nobody_told`: a real
  client session, the write fails (`notified 0, failed 1`), then the teardown fails. The client
  does not report a closure.
- `ccr_r2_a_leave_with_no_client_then_failed_cleanup_is_pending_with_nobody_told`: nobody
  connected, then the teardown fails. It also checks the repeated leave.
- `ccr_r2_a_delivered_announcement_then_failed_cleanup_is_the_same_pending_outcome`: the client
  is told (`notified 1`) and reports a closure, but the outcome and text are the same. That is
  why the error can claim neither delivery nor its absence.

Each asserts the D-Bus error name `org.blueroute.Error.LeaveCleanupPending`. Each also checks the
daemon's message says "committed" and "cleanup is not finished" and contains none of "told",
"received", "delivered" or "notified".

**Error mapping and front ends.**
- **D-Bus.** The name reaches the bus unchanged (the C-02 private-bus test
  `failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them`).
- **Shared client.** It maps the name to `ClientErrorKind::LeaveCleanupPending`
  (`remote_error_kind` unit test).
- **CLI.**
  - `cli_exit_contract` (private bus, CLI binary, real client) now also checks the human advice
    says "The leave is committed" and makes no delivery claim, and that the JSON `help` link
    names `#leave-cleanup-pending`.
  - `error_guidance::tests::pending_cleanup_advice_claims_the_commit_and_never_delivery` checks
    the human text and that the troubleshooting section the JSON link opens says "was committed"
    and "nothing confirms receipt", without "were told".
- **TUI.**
  - `actions::tests::a_pending_leave_claims_the_commit_and_never_delivery` checks the action text.
  - `app::tests::a_pending_leave_window_says_committed_and_never_that_computers_were_told`
    checks the rendered window after a leave.
- **Desktop.** `App.test.tsx`, "a leave with cleanup pending says it is committed and never that
  computers were told", checks the rendered alert after a leave the bridge reports as
  `leave_cleanup_pending`.

The cause of the failure does not reach the mapping, which keys on the error name alone, so no
new private-bus fixture was added for the timeout and write-failure variants. Driving them over
the bus is CCF-INTEGRATION-01.

**Negative controls.**
- With the `b5d7b41` help text restored in the CLI, TUI, desktop and troubleshooting guide, all
  five front-end tests fail: CLI unit, `cli_exit_contract`, TUI action, TUI window and desktop.
- With "clients were told" added to the daemon's pending message, all four service tests fail.

**Checks.** `tmp/fullcheck.sh` (28 steps, including `cli_exit_contract` on a private bus) passed. In the first desktop run the existing test "the appearance choice applies at once and is remembered" failed once; it failed once more in 3 full reruns, then passed 16 of 16 full runs with and without the new test. It asserts synchronously on a theme the app applies in an effect, and both failures were straight after a workspace build. It is unrelated to this change and recorded as intermittent. The complete desktop check (format, lint, typecheck, 53 tests, build) then passed. The link check and privacy grep passed.

### CCR-R2-04: retained behaviour and parent acceptance (2026-12-13)

**Source.** `7794a30` plus this change; one new test. Requirement CF-NOTIFY-02, CF-NOTIFY-03 and
CF-SAFE-04.

**Retained behaviour.** Each is checked by a test that passes unchanged, apart from the one new
test.

| Behaviour | Test |
| --- | --- |
| Successful pinned-host closure: the client receives it, stops redialing and keeps its membership | `closure_tests::a_successful_host_leave_still_tells_clients_who_then_stop_redialing`; `outbound_control::network_closed_from_the_host_ends_the_session_as_closed_not_lost`; `client_link::a_host_that_closed_the_network_is_not_reconnected`; `control_worker::a_host_leave_sends_network_closed_to_every_client_before_teardown` |
| No peer | `closure_tests::leaving_with_no_clients_is_immediate_and_repeating_it_is_harmless`; `control_worker::announcing_with_no_clients_returns_at_once_and_a_stalled_request_is_withdrawn` |
| No worker (timeout) | `closure_tests::a_timed_out_announcement_does_not_change_the_committed_closure` (bounded: at least 500 ms, under 3 s) |
| Failed write | `closure_tests::a_failed_network_closed_write_neither_holds_up_nor_changes_the_committed_closure`: the client sees an ordinary loss and redials |
| Vanished peer | `closure_tests::a_peer_lost_before_the_announcement_does_not_hold_up_the_leave` |
| Ordinary-loss reconnect | `closure_tests::ordinary_session_loss_still_reconnects`; `client_link::it_gives_up_after_the_budget_and_the_user_can_retry` |
| Explicit retry | New: `closure_tests::an_explicit_retry_after_a_received_closure_is_the_ordinary_bounded_reconnect`. After a received closure the user's retry runs the ordinary bounded reconnect (three attempts in this fixture, then `GaveUp`). The host neither hosts again nor gains a closing record, and the client keeps its membership. Also `client_link::a_second_retry_while_one_is_running_succeeds_and_starts_nothing` |
| Local leave | The client leave is unchanged; `client_leave` unit tests, for example `an_unpaired_host_or_a_missing_adapter_counts_as_the_link_being_gone` and `a_failure_midway_is_retryable_and_the_second_attempt_finishes_the_job` |
| Bounded scheduling | `control_worker::the_announcement_budget_is_500ms_per_session_capped_at_five_seconds`; `a_request_is_scoped_to_its_network_and_dropping_the_waiter_withdraws_it`; the leave-cancellation test `a_cancelled_leave_after_the_commit_is_finished_by_the_tick_and_never_restored` |

**No widening.** `git diff 8dc44d1 7794a30` over the whole CCR-R2 range touches no file in
`crates/blueroute-protocol`, `crates/blueroute-client` or `apps/desktop/src` (the bridge). It
also leaves unchanged `control_worker.rs`, `registered_transport.rs`, `outbound_control.rs`,
`control_supervisor.rs`, `client_link.rs` and `client_reconnect.rs`. Outside tests, the CCR-R2
changes are help strings, two comments, one doc comment and the leave log line. There is no new
acknowledgement, wire message, D-Bus method, error name, exit status, JSON kind, diagnostics
field, client probe or front-end mutation.

**Parent.** CCR-R2 is accepted on software evidence:
- The CLI, TUI, desktop app, guides, comments and log tell the truth when no client receives the
  closing message (CCR-R2-02), and restoring the old claim fails their regressions (CCR-R2-03).
- The pending outcome keeps its error name, exit status 6 and kind, and still says to repeat the
  leave.
- Delivery and ordinary loss keep their distinct effects (this entry).

Driving the adverse cases over a private broker into a real client is CCF-INTEGRATION-01.

**Checks.** `tmp/fullcheck.sh` (28 steps) passed. The desktop sources are unchanged since the CCR-R2-03 run. The link check and privacy grep passed.

### CCR-R3-01: register structure and authority (2026-12-13)

**Source.** `520d129` plus this change; documentation only. Requirement CF-DOC-01. Target:
[remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md).

**Cause.** At `da28682` (2026-12-12, the C-02/CCR-CLOSEOUT status fix), the top register's C-01
and C-02 rows were overwritten with five evidence-register cells. Their task outcome,
dependencies and State cells were lost. Before that the rows read "Advertisement recovery
progresses after failed registration | CCR-BASE | [-]" and "Host closure and client recovery
agree through failures | CCR-BASE and documented transaction design | [-]".

**Changes.**
- **Task register.** Both rows are restored with their original outcome and dependencies and an
  explicit `[x]`. That agrees with all their leaf checkboxes (C-01-01 to -05 and C-02-01 to -07,
  all `[x]`) and with the document's 2026-12-12 status.
- **Evidence register.** The displaced cells, the later and fuller evidence (`bfd3800`,
  `fc324c3`, `857235f`, `9750036`, `6151bd1`, and the `b227d5e` rig repair of 2026-12-13), are
  now its current C-01 and C-02 rows. The earlier entries stay beneath them, labelled "archived
  entry, superseded by the row above", with their content unchanged: exact SHAs, CI runs
  48984583103 and 48986977966, and the observations. They no longer compete with current status.
  Every row of both registers now has its header's cell count: 4 and 5.
- **Authority.** A note in the register says it owns this backlog's task state and the evidence
  register holds only evidence. Its states are those accepted at the 2026-12-12 closeout, and
  defects found afterwards are owned by this follow-up (CCR-R1 to CCR-R3). Until CCR-R3-07 records
  a verdict, `[x]` there is not current acceptance of C-02-02, -03, -06, C-03-02, -05, -06, -07 or
  CCR-CLOSEOUT. The status line points here as well.

**Parent and child status.** Every parent in the remediation register (CCR-BASE, C-01, C-02,
C-03, CCR-INTEGRATION, CCR-VALIDATE, CCR-QUALIFY, CCR-CLOSEOUT) is `[x]` with all its leaves `[x]`,
so no parent and child disagree inside the document. The remaining contradiction is between
those 2026-12-12 acceptances and the later CCR-R1 to CCR-R3 findings. It is resolved by authority
(this follow-up owns current status), not by changing the earlier states. The verdicts are
CCR-R3-07's.

Out of scope here:
- The obsolete current-looking remaining-acceptance cells (C-01 "Qualification on the
  candidate", the archived C-02 "write-failure fixture", CCR-INTEGRATION and CCR-VALIDATE) are
  reconciled in CCR-R3-02.

**Checks.** Cell counts of every row in both registers (a local script), the local link and
anchor check, and the privacy grep passed. No inbound links to the remediation TODO pointed at the
changed rows.

### CCR-R3-02: remaining acceptance reconciled (2026-12-13)

**Source.** `5b975db` plus this change; documentation only. Requirement CF-DOC-02. Target: the
evidence register of the [remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md).

Each current row's remaining-acceptance cell now states one of four things:
- the work is complete, with its later evidence;
- an accepted limitation;
- an original hardware gate, with its owner;
- later work owned by this follow-up.

Archived rows keep their text. Other cells are unchanged.

| Row | Was | Now, and the evidence |
| --- | --- | --- |
| CCR-BASE | None | None, and points to this follow-up's CCF-BASE at `b5d7b41` |
| C-01 | None (the archived row: "Qualification on the candidate") | None in software or on the rig: the repair passed again on `b227d5e` ([rig record](BR-RIG-EVIDENCE-2026-12-12.md#adapter-repair-on-b227d5e-and-p6-012-with-the-other-controller-scanning-2026-12-13)). The ADV-04 test limit from CCR-CLOSEOUT-01 item 7 is named as accepted. The adapter-path physical check stays a P13-004 gate |
| C-02 | Two accepted residuals (the archived row: "no dedicated write-failure fixture", "Open: qualification") | A third accepted residual from CCR-CLOSEOUT-01 item 2: a repeated leave during another transition returns `InvalidState`. The desktop residual was rechecked: the desktop sources still show no `closing_network`. CCR-R1 and CCR-R2 are named as later defects corrected here and not covered by that row's evidence. CCF-INTEGRATION-01/-02, CCF-VALIDATE-03 and the CCR-R3-07 verdicts stay open. The write-failure fixture (`857235f`) and qualification (CCR-QUALIFY-03/-04 on `6151bd1`) are covered by the current row's own evidence |
| C-03 | None | None as recorded, with the limits CCF-BASE-04 found (coarse ID comparison, Part A/B comparison open, P6-012 after the 154-ID snapshot), owned by CCR-R3-03, -04 and -07 |
| CCR-INTEGRATION | "Boundary and regression acceptance" | None: -01 to -04 are done with outputs in the evidence record. The later corrections are CCF-INTEGRATION |
| CCR-VALIDATE | "Removal of a pending closure changed afterwards; the rig build is revalidated" | None: `9750036` follows `5d89b3b` and is in `6151bd1`, which was revalidated (CI `49075100586`, [record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-validate-on-6151bd1-the-rig-candidate)) and installed on C. Later source (`da28682` and on) is validated in CCF-VALIDATE |
| CCR-QUALIFY | "One join needed a retry (P6-012); BR-02 third device" | P6-012 is COMPLETE on one adapter pair (2026-12-13). BR-02 and CR-QUALIFY-06/08's third device are an original hardware gate |
| CCR-CLOSEOUT | "The remaining gates listed under CCR-CLOSEOUT" | Each gate is named with its original owner: P6-008/P6-010 (production join closed), BR-02 and CR-QUALIFY-06/08, and the P13-004 physical check. The resolved ones are listed: the repair on `b227d5e`, and P6-012. Its acceptance against later findings is CCR-R3-07 |

The commit order was checked with `git merge-base --is-ancestor`:
- `9750036` is after `5d89b3b` and before `6151bd1`.
- `6151bd1` is before `da28682` and `0af93b9`.
- `da28682` is before `b5d7b41`.

No CCR-R1 or CCR-R2 work is closed with the 2026-12-12 evidence. Dated passages elsewhere in the
remediation TODO and its evidence record (for example "P6-012 queued" in CCR-QUALIFY-05, and
P6-011's open end-to-end box in C-03-02) are earlier observations at their dates and are kept;
P6-011 is compared in CCR-R3-03.

**Checks.** Cell counts of every row, the local link and anchor check, and the privacy grep
passed.

### CCR-R3-03: original-task comparison (2026-12-13)

**Source.** `0539429` plus this change; documentation only. Requirement CF-DOC-03. Result:
[CCR-R3-03-ORIGINAL-TASK-COMPARISON.md](CCR-R3-03-ORIGINAL-TASK-COMPARISON.md).

**Scope.** The comparison covers every item of the CCF-BASE-04 inventory: 634 checkboxes
(nested ones included), 27 unboxed bullets, 186 acceptance clauses and 78 dated evidence notes.
That is 925 items under all 155 `TODO.md` tasks, P6-011, P7-006 and P6-012 included. Each keeps
its line, depth and source checkbox state and gets a separate evidence-based verdict, and each
task gets a derived status compared with its consolidated row.

Item verdicts:

| Verdict | Items |
| --- | --- |
| Met | 484 |
| Met (scoped) | 122 |
| Open | 175 |
| Contradicted | 1 |
| Out of scope | 52 |
| Context | 91 |

The consolidated status agrees for 144 tasks and differs for 11.

**Method and limits.**
- Six reviewers, one group of phases each, worked from one written brief. A local merge step
  refused any result that missed or repeated an inventory line or a task.
- The coordinating author checked every contradiction and every difference against the source
  (commits, tests and records). Two verdicts were changed (recorded in the document's header):
  - P7-004 `TODO.md:2000` became Met (scoped), the rule for boxes unticked while production
    join is closed.
  - P8-004 `TODO.md:2228`, tree graphs, became Open.
- A sample of ten other verdicts was read against its lines.
- Machine names and addresses in the evidence text were replaced with roles.
- This is a document and source comparison only: no test was rerun, and no installed or physical
  observation was made or extended.

**The contradiction.** P11-002 `TODO.md:2591`, ticked, says the TUI shows "Connected devices: N"
from authenticated control sessions, and "not reported", never a guessed zero, otherwise. The
rebuilt TUI shows "N devices" from `NetworkSummary.member_count`, which counts durable member
records (`single_star.rs` `list_networks`). When the network record cannot be read, it shows 0
(`apps/tui/src/pages.rs`, the fallback summary). The box stays as it is; the gap is owned by
P11-002. Restoring "not reported" is a front-end change outside this backlog. *Later (2026-12-13): the guessed zero is fixed: an unreadable record now shows "devices not reported" (`apps/tui/src/pages.rs`, with a regression test). The count is the network's member count, as on the desktop.*

**Status differences** (applied to the consolidated summary in CCR-R3-05):

| Task | Consolidated | Derived |
| --- | --- | --- |
| P6-002 | Recheck | Verified: C-01/BR-03 fixed, repair repeated on `b227d5e` |
| P6-006 | Partial | Verified on one adapter pair: the summary adds conditions that are not P6-006 criteria |
| P6-012 | No row | Verified on one adapter pair (`89c5fb8`) |
| P8-004 | Verified | Partial: no test routes through a healthy tree graph |
| P11-001 | Recheck | Partial: BR-01 fixed (`a803616`); a real text console run remains |
| P12-005 | Verified | Partial: no recorded create from the desktop app against a live daemon |
| P13-009 | Recheck | Verified: BR-04 fixed (`9d499ec`), software-only by its record |
| P15-001 | Partial | Verified: the stale package wording was already corrected |
| P15-005 | Recheck | Partial: BR-02 decided and RIG-02 fixed; NAT/firewall check and third device remain |
| P16-007 | Open | Partial: the simulated client-only policy is tested; device evidence remains |
| P17-003 | Recheck | Partial: SPEC and CONTRIBUTING now agree with code; the ADR/SPEC row comparison remains |

**Register gap closed now.** P6-012 has a row in `TODO_CONSOLIDATED.md` (Verified, scoped to one
adapter pair, dated 2026-12-13). The register now has 155 task rows, matching `TODO.md`.

**Stale wording found, for CCR-R3-05.** None of it changes a verdict:
- P0-004: the overview row and the 2026-10-23 note still say "in progress". The desktop frontend
  CI job closed that.
- The P1-001, P1-002 and P1-005 consolidated summaries list done work, or a condition that is not
  in the task.
- P12-001 and P12-002 count "no" and "four" commands; there are now ten, each granted separately.
- P12-011 says "no custom widgets"; the 2026-12-11 redesign uses Material components. *Later (2026-12-13): reworded at the maintainer's request to describe the Material 3 components and the one BlueRoute list row.*
- P13-002's status line says no real `bluetoothd` restart was run; the 2026-12-11 note records
  one.
- The BR-04 boxes in `TODO_CONSOLIDATED.md` are still unticked after the fix.

**Checks.** The merge coverage check (925 of 925 items, 155 of 155 tasks), the local link and
anchor check, Markdown table cell counts and the privacy grep passed.

### CCR-R3-04: Part A/B comparison (2026-12-13)

**Source.** `9adccc4` plus this change; documentation only. Requirement CF-DOC-04. Result:
[CCR-R3-04-PART-AB-COMPARISON.md](CCR-R3-04-PART-AB-COMPARISON.md).

**Compared.**
- Every check of procedure steps A0 to A5, B1 and B2 (29 rows), against the Part A records
  (`3cc06a7` failed and superseded; `fc93e98` passed), the Part B record, the rig record and the
  CCR-QUALIFY-04 installed checks at `6151bd1`. Each row gives its layer and candidate.
- CR-QUALIFY-01 to -08.
- Part A findings QA-A-01 to -10.
- Six summaries: the procedure status line, the remediation TODO, the hardware tracker and three
  in `TODO_CONSOLIDATED.md`.
- Both packages' descriptions and the manifest.
- The local, remote and no-agent authorization guidance in P5-007, the user and troubleshooting
  guides and the three front ends.

Document agreement and installed or physical observation are separate columns or tables
throughout. No new observation was made.

**Findings.**
- **Never observed.** Two conditions handed on earlier were never observed anywhere, and are now
  open with owners instead of implied done:
  - the "unknown active role" removal with `bluetoothd` running (QA-A-07), owned by CR-QUALIFY;
  - the no-agent refusal, a dismissed prompt and "asked every time" in a remote session on an
    installed system, owned by BR-05 and P5-007. Root over SSH and one prompted change in an
    xrdp session were observed, at `d800003`.
- **Not rerun on Part A.** Removal changes after Part A's candidate are listed with the later
  evidence for each. CCR-R1-06 (`301b045`) has no installed run. The installed rerun on the
  combined candidate belongs to CCF-VALIDATE-03 and the consolidated "requalify" item.
- **Scoped.** The B2 desktop observation used a release build, not the installed package, and is
  scoped as such.
- **Still open.** The third-device check stays open (BR-02, CR-QUALIFY-06/08).

**Corrected in this change.**
- `USER_GUIDE.md`'s troubleshooting table told users "do not substitute `sudo blueroute`",
  contradicting P5-007, the troubleshooting guide and every front end. It now points at the
  refusal's own advice.
- The procedure's status line predated B1's joined half and B2; a dated note is added and the old
  text kept.
- Three committed documents (the Part B record, the remediation TODO and `TODO.md`) still named
  the rig machines; they now use roles. The privacy grep is now extended to scan all of `docs/`,
  not only each change's diff.

**Deferrals resolved.**
- C-03-06 item 4 (the Part A/B row comparison): completed as a document comparison.
- C-03-06 item 3 (the installed authorization recheck): completed in part; the rest is open as
  above.
- QA-A-07: the joined-client case is covered by Part B; the unknown-role case is open.
- QA-A-10: kept under P6-009.

**Checks.** The local link and anchor check, Markdown table cell counts, and the privacy grep
over the diff and over all of `docs/` passed.

### CCR-R3-05: closure contract and summaries aligned (2026-12-13)

**Source.** `f5ec5b6` plus this change; documentation only. Requirement CF-DOC-05.

**Contract.** The final closure and notification contract is SPEC invariant 14, as amended by
CCR-R1 (preparation record, then the older-reader guard, each checked, before the commit) and
CCR-R2 (the announcement is best effort; `LeaveCleanupPending` proves the commit and never
receipt).

**Already in agreement, unchanged:** `SPEC.md` invariant 14, `P5-PROTOCOL.md`,
`CR-F5-REMOVAL-CLEANUP.md` (`PreparedHost`), the CCR-R1 and CCR-R2 documents, `ADMINISTRATOR.md`
(exit 6), `TROUBLESHOOTING.md` (closing network, unresolved leave), and the CLI, TUI and desktop
text (CCR-R2-02/03).

**Amended, with dated notes; earlier text kept:**

| Document | Was | Now |
| --- | --- | --- |
| `C-02-HOST-CLOSURE-DESIGN.md` header | "It is selected; implementation is pending" | Later status: CCR-R1 implemented and verified; SPEC invariant 14 governs. A CCR-R2 amendment marks the design's "notified count" and "everything told is true" as proposal text |
| `SPEC_CONSOLIDATED.md` host-closure row | Order without the preparation record or guard; "tells authenticated clients" | The CCR-R1 order and `unresolved_leave`; "attempts to tell", with no receipt; CCR-R1/R2 evidence, software only |
| `P14-001-THREAT-MODEL.md` T09, T16 | Downgrade not tied to closure; send condition was "intent written" | T09: a downgrade cannot restore a closed host (guard before commit), with the matrix and older-reader tests. T16: the commit write must return success; sending proves no receipt |
| `TODO.md` C-02 note (P7-006) | C-02 order; "what clients are told" | Dated CCR-R1/R2 amendment after it |
| `CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md` decision 2 | Role set to unknown, safe on downgrade (best effort, after the commit) | Amended: before the commit, after a preparation record, both checked |
| `USER_GUIDE.md` host leave | No mention of an unresolved refused leave | One sentence and a link to *Unresolved leave* |
| `TODO_CONSOLIDATED.md` P7-006, P6-008 | C-02 only | The CCR-R1/R2 contract, software only |

**Summaries.**
- `TODO_CONSOLIDATED.md` now carries the CCR-R3-03 status differences:
  - to Verified: P6-002, P6-006, P13-009 and P15-001;
  - to Partial: P8-004, P11-001, P12-005, P15-005, P16-007 and P17-003;
  - P6-012 already had its row.
- Each row keeps its earlier text, and the reason follows "Later:" with the marker
  *(2026-12-13, CCR-R3-05)*.
- The register header is dated.
- Both BR-04 boxes are ticked in software. The `9d499ec` regressions cover every listed case and
  ran in the CCR-VALIDATE candidate `6151bd1`, and all three front ends write through the shared
  export, whose test keeps files private and never overwrites.
- The installed-cleanup item names the C checks at `6151bd1`, and says the CCR-R1-06 removal
  change has no installed run.

**Stale wording handed on by CCR-R3-03, fixed with dated notes:**
- P0-004: the overview row is now `[x]`. Every box and acceptance line is met, and the frontend
  CI job has run since 2026-11-12.
- P1-001, P1-002 and P1-005: each consolidated summary says what is actually still open.
- P12-001 and P12-002: "no" and "four" commands; there are now ten, each granted individually.
- P12-011: "no custom widgets"; the redesign uses Material web components. *Later (2026-12-13): reworded at the maintainer's request to describe the Material 3 components and the one BlueRoute list row.*
- P13-002: a real `bluetooth.service` restart on the rig host was repaired on 2026-12-11;
  second-device rediscovery is still unrecorded.

**Not changed, and why:**
- The BR-05 boxes. The ADR and support summaries of December join evidence, and the installed
  authorization cases, are still open (CCR-R3-04 section 6).
- The P11-002 contradiction. It is a front-end change outside this backlog, and its owner is
  P11-002. *Later (2026-12-13): fixed at the maintainer's request.*

**Checks.** The local link and anchor check, Markdown table cell counts, and the privacy grep over
the diff and over all of `docs/` passed.

### CCR-R3-06: stored evidence and a repeatable documentation check (2026-12-13)

**Source.** `bf7b213` plus this change. Requirements CF-DOC-01 and CF-DOC-06.

**Comparison evidence in the repository.**
- Original tasks:
  - the [inventory](CCF-ORIGINAL-TASK-INVENTORY.md) (CCF-BASE-04);
  - the [comparison](CCR-R3-03-ORIGINAL-TASK-COMPARISON.md), with all 925 items verdicted and
    155 tasks.
- Part A/B: the [comparison](CCR-R3-04-PART-AB-COMPARISON.md).
- Closure contract: the CCR-R3-05 journal above.

The temporary audit inputs (reviewer tables and merge helpers under the git-ignored `tmp/`) are
fully represented in those documents and are not needed to read them.

**Baseline and candidate map.**

| Role | Revision | CI run |
| --- | --- | --- |
| Earlier consolidated review baseline | `050cb4a` | Recorded in the earlier register |
| Earlier reconciliation and work start | `af56171` | Recorded in the earlier register |
| Earlier CCR-VALIDATE candidate, also on the rig's client machine | `6151bd1` | Recorded in the earlier evidence |
| Rig repair and rediscovery repeat | `b227d5e` | Recorded in the earlier evidence |
| This follow-up's reviewed source | `b5d7b41` | Status line above |
| CCF-BASE baseline with reproductions | `b1dd4f9` | 49101591881 passed |
| CCR-R1-01 to -08 | `e41ea6a`, `4dea047`, `a09c2fb`, `a36df71`, `26a595c`, `301b045`, `b61759b`, `8dc44d1` | 49110828434, 49145470960, 49146709169, 49148283871, 49149372132, 49150328341, 49152227812, 49153989441, all passed |
| CCR-R2-01 to -04 | `7c6a61e`, `07fafdd`, `7794a30`, `520d129` | 49155103255, 49156631718, 49158688729, 49159741825, all passed |
| CCR-R3-01 to -05 | `5b975db`, `0539429`, `9adccc4`, `f5ec5b6`, `bf7b213` | 49161706747, 49162822822, 49164475468, 49165720132, 49166793470, all passed |

No combined candidate has been qualified yet. That is CCF-VALIDATE, and it must name one revision
containing every fix above.

**Repeatable check.** `tools/doc-check` (`blueroute-doc-check`) uses the standard library only and
is not shipped. Its test `repository_documentation_is_consistent` runs in
`cargo test --workspace --locked`, so CI runs it on every push. It checks:
- every local link and `#fragment` in the tracked Markdown (root guides, `docs/`, crate READMEs;
  164 files), using GitHub's heading slugs and `<a id>`;
- every Markdown table row has its header's cell count, with escaped `\|` allowed;
- `TODO.md` task headings are unique, overview rows name known tasks once, and
  `TODO_CONSOLIDATED.md` has exactly one row for each of the 155 tasks;
- in both the consolidated remediation register and this one:
  - task IDs are unique, and every register row has a state cell;
  - every task has a parent row, and every parent has tasks;
  - a parent that is `[x]` has every task `[x]`, and a parent that is `[ ]` has none started;
  - each parent has exactly one current evidence row, which is "Pending" exactly when the
    parent is `[ ]`;
  - every SPEC requirement is owned by exactly one row, and every owner or scenario row names
    only known tasks, with "A through B" expanded.

Why Rust: it runs in the required checks with no new toolchain, and leaves the Python policy
unchanged. The earlier local helpers (`links2.py`, the table snippet) are superseded and not
kept. The unsafe-code CI guard now also scans `tools/`.

**Found and fixed by the first run.**
- `P6-009-CLIENT-RECONCILIATION.md`: a link to a tracker heading that has since been renamed.
- `CODE_REVIEW_FOLLOWUP_EVIDENCE.md` and `CODE_REVIEW_REMEDIATION_EVIDENCE.md`: two tables had
  `|` inside code, which split their cells. It is now escaped; the text is unchanged.

**Negative controls.** Each rule has a unit test with a failing document:
- a broken file and a broken anchor;
- an uneven table;
- a duplicate and a missing summary row, and a repeated heading;
- a parent `[x]` with an open task, and a parent `[ ]` with a done task;
- a filled-in or a pending evidence row against its parent's state;
- a requirement with no owner, and one owned twice;
- an unknown task, a repeated task, and a missing state cell.

Before the fixes above, the repository test failed with exactly those 3 findings.

**Checks.** The local suite of 28 steps (formatting, locked check, strict clippy, workspace tests
and every private-bus suite in `CLAUDE.md`) passed 27. Clippy failed on two collapsible `if`s in
the new crate, which were fixed, and clippy then passed. The new crate's 9 unit tests and its
repository test passed, with 164 files and 0 findings.

### CCR-R3-07: earlier acceptance re-evaluated (2026-12-13)

**Source.** `2e013d4` plus this change; documentation only. Requirement CF-DOC-02. The earlier
items are in
[the consolidated remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md#c-02--coordinate-terminal-closure-with-the-host-transaction).
That register is the historical record as of 2026-12-12 (CCR-R3-01 authority note). So its boxes
and evidence stay as recorded, each item now carries a dated pointer here, and this table holds
the current verdict. The tests that the earlier evidence cites still exist in
`apps/daemon/src/closure_tests.rs` and pass.

| Item | Earlier claim (kept) | What the corrections found | Current verdict | Open criteria and owner |
| --- | --- | --- | --- | --- |
| C-02-02 typed outcomes | Success, aborted before commit, committed with cleanup pending (`8512c66`) | The three outcomes hold. The refusal with an unresolved preparation (R2) and the unconfirmed commit (U) were added by CCR-R1-02/03. The pending outcome's help text promised receipt, corrected by CCR-R2-02. The guarantee of each outcome is defined in [CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md) | Met, as amended by CCR-R1-02/03 and CCR-R2-01 to -03 | None in software. Over the bus with the new states: CCF-INTEGRATION-01 |
| C-02-03 restart follows the durable intent | Five phase boundaries; "no state-format change … no migration test is needed" | Restart by the current daemon holds. The format claim missed downgrade: an older daemon could restore a closed host, because the role guard was best effort and came after the commit (CCR-R1). CCR-R1 added a preparation record (a new file; v3 and `closing-host-v1` are unchanged) and ran both earlier readers against every durable state (CCR-R1-08) | Met after CCR-R1-02 to -08. The "no migration test is needed" sentence is superseded for downgrade | The earlier-reader matrix through production file formats and the old restore path: CCF-INTEGRATION-02 |
| C-02-06 service leave through a private broker into a real client | Ownership refusal and committed teardown failure over D-Bus; save failures through dispatch | Still accurate for those cases. CCR-R2-03 added timeout and failed-write cases followed by failed cleanup, through the service, checking the outcome text | Met for its listed scenarios | Early guard/preparation failure over the broker into a real pinned client: CCF-INTEGRATION-01 |
| C-03-02 original tasks against the consolidated register | 154/154 rechecked | P6-012 was added after that snapshot (155 tasks). The leaf-level comparison found 11 status differences and one contradicted ticked item (CCR-R3-03); the differences were applied in CCR-R3-05 | Superseded by CCR-R3-03 and CCR-R3-05; the 2026-12-12 snapshot stays correct for its date | P11-002 contradiction (TUI device count): P11-002, a front-end change outside this backlog |
| C-03-05 closure vocabulary after C-02 | Term table across SPEC, protocol, threat model, guides and front ends | The table was right, but the CLI, TUI and desktop help, and two code comments, still said clients were told whenever cleanup was pending (CCF-BASE-03). Corrected by CCR-R2-02; CCR-R3-05 aligned the rest with CCR-R1 | Met after CCR-R2-02 and CCR-R3-05 | None |
| C-03-06 package wording, permissions, Part A/B, ADR summaries, unsafe policy | Unsafe/BNEP and TUI wording resolved; installed permissions and Part A/B rows left to CCR-QUALIFY | CCR-QUALIFY never recorded the Part A/B rows; CCR-R3-04 completed them. The installed authorization recheck is done in part: root over SSH and one prompted xrdp change were observed. `USER_GUIDE.md` contradicted the `sudo` advice, fixed in CCR-R3-04 | Partial | No-agent refusal, dismissed prompt and remote "asked every time" on an installed system: BR-05 and P5-007. The ADR/SPEC row comparison: P17-003 (BR-05) |
| C-03-07 stored evidence; links, IDs and completion claims | 0 broken links, 154/154 IDs, two Verified rows corrected | Its link pass covered a list of files. Across all tracked Markdown, CCR-R3-06's check found a broken anchor and two tables split by a pipe in code. The ID count is now 155 | Superseded by CCR-R3-06: a kept check in `cargo test --workspace` | None |
| CCR-CLOSEOUT-01 independent review of C-01, C-02 and C-03 | One defect found and fixed; one limit filed under P13-004 | The review missed the downgrade defect (CCR-R1) and the receipt wording (CCR-R2) | Not met as a final review; the gaps it missed are fixed by CCR-R1 and CCR-R2 | Final review of every CF requirement and scenario: CCF-CLOSEOUT-01 |
| CCR-CLOSEOUT-02 evidence register filled and reconciled | Each row carried its fix revision and checks | The fill overwrote the C-01/C-02 task rows (restored by CCR-R3-01), and remaining-acceptance cells kept obsolete directions (reconciled by CCR-R3-02) | Corrected by CCR-R3-01 and -02 | Final reconciliation: CCF-CLOSEOUT-02 |
| CCR-CLOSEOUT-03 original references updated without closing gates | Software milestone recorded; gates listed | No gate was closed. But consolidated summaries overstated two tasks (P8-004 and P12-005 Verified, derived Partial) and understated four (CCR-R3-03); corrected in CCR-R3-05 | Met for "no gate closed"; summaries corrected | Production join, third device, range loss, adapter path change and release gates stay with their owners: CCF-CLOSEOUT-03 |

**Earlier successful observations kept unchanged:**
- the rig's committed-leave pass at `8512c66`, and the re-check at `6151bd1`;
- the installed checks on the rig's client machine;
- the adapter repair on `b227d5e`;
- every mutation output.

No original release gate is closed by this table.

**CCR-R3 parent acceptance.**
- Register rows have unambiguous states and agree with the evidence: CCR-R3-01 and -02, checked
  by `blueroute-doc-check`.
- The original-leaf and Part A/B inventories reconcile: CCR-R3-03 and -04.
- Every remaining criterion has an owner and a scope: the table above and the CCR-R3-04
  comparison.
- Historical summaries are marked as such: the authority note, the dated pointers and the
  CCR-R3-05 amendments.
- Links and tables pass: the CCR-R3-06 check.

CCR-R3 is therefore `[x]` as documentation work. Its open behavioral criteria belong to
CCF-INTEGRATION and CCF-CLOSEOUT.

**Checks.** `blueroute-doc-check` reported 0 findings. The privacy grep over the diff passed.

### CCF-INTEGRATION-01: leave faults over a private broker (2026-12-13)

**Source.** `651d091` plus this change. Requirements CF-SAFE-01, CF-DOWN-04 and CF-DOWN-08.

**Test.** `closure_tests::ccf_integration_early_and_late_leave_faults_over_dbus_into_a_real_client`
(private bus, `#[ignore]`; CI step added, listed in `CLAUDE.md`). What it drives:
- authorized `Request`s from a bus caller, through a stand-in PolicyKit that approves;
- the real `DaemonService` and host-leave transaction;
- the production file stores, with their injected faults;
- the real control worker and a real pinned client session with its reconnector.

Every phase checks:
- the D-Bus error name and message;
- `Status` and diagnostics over the bus;
- the records on disk and the membership role;
- the simulated older daemon (`af56171`), on starts and reasserts;
- the client's reconnect state.

Pending work is finished by the production tick (`runtime_health::check_host`, now
`pub(crate)`): the host check, then the status sync. A repeated leave is not used.

| Phase | Fault | Seen over the bus | Durable state and client |
| --- | --- | --- | --- |
| Early | Preparation write refused | Plain refusal; Healthy; network current; no closing or unresolved leave | Role host, no records; client connected, 0 redials |
| Early | Guard write fails | Same | Role host; the older daemon restores the ordinary host; client unaffected |
| Early (R2) | Commit write fails, preparation cannot be retired | "did not happen"; Degraded; `unresolved_leave` names the network ("nobody was told"); create and join refused ("not resolved") | Preparation kept; client unaffected. After the tick: Healthy, nothing unresolved, role host |
| Early (U) | Commit landed with an error, record cannot be cleared | "could not be confirmed"; Degraded with `closing_network` (after the fix); create and join refused | Commit on disk, role none, the older daemon does not host; client unaffected. After the tick: no current network, Healthy, `NotMember`, no reassert; the client, never told, sees an ordinary loss and redials |
| Later | Teardown fails after the commit | `LeaveCleanupPending`; the message claims no delivery; Degraded; `closing_network` with the stop error; create and join refused | Client told and terminal; commit on disk; the older daemon does not host. After the tick: no current network, Healthy, `NotMember`, one start ever, no reassert |
| Later | Final membership save fails after teardown | Same pending outcome; Degraded; create and join refused | Commit kept until the save works; the older daemon does not host. After the tick: finished, Healthy |

**Defect found and fixed.** In outcome U the commit record is on disk, so the daemon will
finish the closure, every reader treats the network as closed, and the create and join gates
(which read the disk) refuse. But `Status` said Healthy, and diagnostics showed neither
`closing_network` nor `unresolved_leave`, until the next tick:
- `closing_status` returned only what a leave had recorded in memory, and an unconfirmed commit
  records nothing;
- `unresolved_leave` correctly yields to a commit on disk.

So front ends saw a healthy network with nothing pending, contradicting SPEC invariant 14 and
CF-DOWN-04 ("accurate degraded/pending status"). It also meant status would not drop the
network once the tick finished it.

The fix: `closing_status` falls back to the commit record on disk when nothing was shown
(`single_star.rs`). SPEC invariant 14 and the U row in [CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md)
now say how U is shown. A join in U is now refused with "the previous network is still being
closed; run the leave again", which is accurate: a repeated leave finishes a commit found on
disk.

**Regression.** `an_unconfirmed_commit_that_landed_is_shown_as_closing_until_the_tick_finishes_it`
(no bus).
- With `single_star.rs` stashed, it fails with `left: Healthy, right: Degraded`, and so does the
  bus test (`closure_tests.rs` at the U phase).
- With the fix, both pass.

**Not covered here.** The public error mapping in `blueroute-client` (`LeaveCleanupPending` to
CLI exit 6) cannot be called from the daemon's tests, because the client already dev-depends on
the daemon. It is covered by the client's tests and the CLI's private-bus `cli_exit_contract`.
The Bluetooth runtime is the fake one; physical teardown stays with the hardware gates.

**Checks.** The local suite of 33 steps passed: formatting, locked check, strict clippy, workspace
tests (including `blueroute-doc-check`), and every private-bus suite in `CLAUDE.md`, including all
five `--lib` bus tests.

### CCF-INTEGRATION-02: earlier readers, file formats and removal (2026-12-13)

**Source.** `18adad2` plus this change; tests and a test-only module only. Requirements
CF-DOWN-05, CF-DOWN-06 and CF-DOWN-09.

**Already in place (CCR-R1-08), rerun unchanged.**
- `every_durable_combination_is_safe_for_every_reader` runs both earlier restore paths, startup
  then the maintenance tick, against 64 durable states written by the production stores:
  - `af56171` (pre-C-02): `single_star/af56171_restore.rs`;
  - `b5d7b41` (C-02): `single_star/b5d7b41_restore.rs`.
- The 64 states cover: interrupted preparation and commit, legacy closing records beside
  `Member`/`host`, ordinary v3 host and client rows, completed leaves, and unreadable records.
- It checks host starts, reasserts, teardowns and the records. Old maintenance behaviour is the
  readers' `reconcile_running`.

**Added here.**

1. **The production file formats, byte for byte.** CCR-R1-08 relied on two claims, both
   checked against git history at this change:
   - The membership store is byte-identical since `af56171`; `git diff af56171 HEAD` on the
     store's source is empty.
   - `closing-host-v1` is read and written exactly as at `b5d7b41`. The codec differs only in
     an error message's wording, a helper with the same accepted inputs, and test-only hooks.

   Three golden-byte tests now hold those formats in CI:
   - `membership_store::tests::the_v3_format_is_byte_for_byte_what_earlier_daemons_read_and_write`:
     host with a peer, client, unknown role and not-member rows, written and read back;
   - `closing::tests::the_closing_record_keeps_the_bytes_the_c02_daemon_reads_and_writes`;
   - `closing::tests::the_preparation_record_format_is_fixed`.

   A format change an older reader could not parse now fails CI instead of being caught by
   review.
2. **Old removal (maintenance) behaviour.** CCR-R1-06 covered older removal programs by analysis
   only. `removal/older_scope.rs` (test-only) lifts `removal_scope` from `af56171` and `b5d7b41`
   unchanged, except that it returns classes only. The test
   `ccf_integration_older_removal_against_every_durable_state` runs them and today's over the
   same 64 states. Safety, for every reader and state:
   - a `client` row is cleaned only as a client;
   - a `not-member` row only as a completed leave;
   - `member`/`host` only as a host;
   - `member`/`none` is cleaned as a host only with a closing or preparation record for this
     network, and never with `PreparedHost` by an older program;
   - an unreadable record fails exactly the removals that read it;
   - classifying never writes.

   The counts are pinned:

   | Reader | Refuses (fails, touches nothing) | Of which the current removal cleans |
   | --- | --- | --- |
   | `af56171` | 16 (every `member`/`none`) | 5: three committed closures, two interrupted preparations |
   | `b5d7b41` | 24 (16 unreadable closing record, 8 `member`/`none` without one for this network) | 2: the interrupted preparations |
   | Current | 32 (28 with an unreadable record, 4 with no record for this network) | — |

   This is now stated in [CR-F5](CR-F5-REMOVAL-CLEANUP.md#after-a-downgrade-ccf-integration-02-2026-12-13):
   a refusal blocks the older package's removal, and reinstalling the current package (or the
   manual unknown-role recovery) resolves it.

**What the fixtures execute.**
- The lifted restore and removal-classification code of both earlier daemons, over today's
  production stores, against real files.
- The current daemon's startup, tick and removal classification.

**What they do not execute.**
- The older binaries.
- Their D-Bus service, control worker or leave.
- Their removal's instance lock, marker and NetworkManager calls.
- Their maintainer scripts.

They are simulated older readers, not an installed downgrade; that remains CCF-VALIDATE-03. The
client record dimension of removal (an orphan or a client's host hint) is not in the 64 states;
its rules are unchanged since `af56171` and covered by the existing removal tests.

**Negative controls.**
- With the closing record's last field followed by a space, the closing golden test fails.
- With today's removal accepting a preparation for any network, the matrix fails at
  `C=Absent P=OtherNetwork M=RoleNone` (`Ok(PreparedHost)`).
- Both files were restored afterwards.

**Checks.** The local suite of 33 steps passed: formatting, locked check, strict clippy, workspace
tests and every private-bus suite in `CLAUDE.md`.

### CCF-INTEGRATION-03: restored defects and retained guarantees (2026-12-13)

**Source.** `b1c21d3` plus this change: two new tests, no production change. Requirements
CF-SAFE-01 to -03, CF-NOTIFY-04 and CF-VERIFY-01.

**Method.** Each defect below was restored alone in the working tree. Then the named suites ran:
the daemon's library tests, and where listed, the private-bus tests, the CLI, TUI, protocol or
desktop tests. The failing tests were recorded and the touched files restored with
`git checkout`. A local script (`tmp/ccf-int03/`, not kept) applied each change only if it
matched exactly once, and the tree was confirmed clean after each run. Every restored defect
compiled.

**CCR-R1 and CCR-R2.**

| Restored defect | Failing tests |
| --- | --- |
| The reviewed CCR-R1 defect: the guard's failure only logged, and the leave goes on | 6: `ccr_r1_an_early_role_save_failure_never_lets_an_older_daemon_host_a_closed_network`, the four guard tests (`a_guard_that_cannot_be_written_*`, `a_failed_guard_write_*`, `a_guard_write_that_landed_*`, `a_crash_after_any_write_of_a_refused_guard_*`) and the CCF-INTEGRATION-01 private-bus test |
| The `b5d7b41` order: commit first, then the role save, logged | 12: the above plus the crash matrix for completed, teardown-failed, final-save-failed and refused-commit leaves, and both unconfirmed-commit tests |
| No preparation record | 12: the crash matrix, `a_refused_preparation_write_*`, `a_preparation_left_beside_the_commit_*`, `a_preparation_that_cannot_be_retired_*`, `an_unresolved_preparation_is_degraded_*`, `an_unconfirmed_commit_that_never_landed_*` and the private-bus test |
| Status from memory only (outcome U shown as Healthy) | 2: `an_unconfirmed_commit_that_landed_is_shown_as_closing_*` and the private-bus test |
| Package removal without the preparation read | 3: the CCF-INTEGRATION-02 removal matrix and both `removal::tests` preparation tests |
| The daemon's pending message says "clients were told" | 5: the four `ccr_r2_*` service tests and the private-bus test |
| The `b5d7b41` help text in the CLI, TUI, desktop app and troubleshooting guide | 4 suites: TUI `a_pending_leave_claims_the_commit_and_never_delivery` and `a_pending_leave_window_says_committed_*`, the private-bus `cli_exit_statuses_propagate_typed_broker_failures`, and the desktop test "a leave with cleanup pending says it is committed and never that computers were told" |

**Original C-01/C-02 sensitivity tests, retained.** These repeat the checks under
[regression-sensitivity outputs](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#regression-sensitivity-outputs)
on today's code.

| Restored defect | Failing tests |
| --- | --- |
| C-02 announce-first: the announcement before any check or commit | 19, among them `announced_then_ownership_refusal_must_not_strand_the_client`, `a_cancelled_leave_after_the_commit_is_finished_by_the_tick_and_never_restored`, `a_running_check_during_a_leave_leaves_the_host_alone`, the C-02 private-bus test `failed_and_committed_host_leaves_reach_front_ends_over_dbus_*` (as at CCR-INTEGRATION-02), the CCF-INTEGRATION-01 private-bus test and every CCR-R1 refusal test |
| C-02: hosting started again when the final save fails | 2: `announced_then_save_failure_with_restored_hosting_*` and `announced_then_save_and_restore_failure_*` |
| C-01-03: a failed stop of the old advertisement ignored in the running repair | 2: `a_real_cleanup_failure_keeps_the_repair_pending_until_it_succeeds` and `a_cleanup_failure_after_an_owner_change_keeps_the_change_pending` |
| C-01-05: the host check always reads ok | `an_incomplete_host_reads_degraded_until_a_running_check_repairs_it` |
| C-01-04 and CCR-INTEGRATION-01: `local_object_absent` forced to `false` | 7: three `advertisement_lifecycle` scenarios plus the suite over a private bus, both `single_star::repair_bus_tests` and the unit test `only_an_absent_local_object_counts_as_already_removed` |
| C-02-04: the worker no longer cuts off pending handshakes | `a_handshake_in_progress_at_the_commit_is_cut_off_and_admission_resumes_after` |
| C-02-04: no transition guard in the running check | `a_running_check_during_a_leave_leaves_the_host_alone` and `running_reconciliation_reasserts_only_a_persisted_host` |
| The leave no longer closes admission at its commit | New `a_committed_leave_closes_admission_until_its_cleanup_finishes` (see gaps) |
| Later network: a finished closure never cleared in the worker | `a_network_created_after_a_finished_closure_starts_clean` and the new admission test |

Two of the original checks needed a different form today:
- With announce-first restored, the two save-failure regressions pass. Their fault now comes
  after the commit, so announcing earlier changes nothing for them. What they guard is that
  hosting is never restored after the commit, so that defect was restored directly (row 2).
- Removing the leave's call that closes admission failed nothing. The cut-off test drives the
  worker directly, so no test held the leave's own call. That gap is closed below.

**Gaps closed by new tests.**
- `closure_tests::a_committed_leave_closes_admission_until_its_cleanup_finishes`: a leave closes
  admission at its commit, keeps it closed while the cleanup is pending, and reopens it once the
  repeated leave finishes.
- `diagnostics_redaction_contract::closure_fields_in_a_support_bundle_are_redacted`: the
  diagnostics fields added by C-02 and CCR-R1 (`closing_network`, `unresolved_leave`) carry a
  network identity, both in their own field and in their text. A redacted support bundle shows
  neither the identity nor its 8-digit prefix, and both references to one network share a
  placeholder. Redaction is by value, not by field name, so these fields were already covered by
  design; this test holds that. With 32-digit identities left unredacted, it fails, along with
  four `support_bundle` unit tests.

**Retained guarantees rechecked.** Every test listed under
[CCR-INTEGRATION-03 retained regressions](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-integration-03-retained-regressions)
still exists by name. That covers BR-01 trailing reads, BR-04 redaction, BR-02 and BR-06 strict
cleanup, owner binding, watcher progress, pin and channel binding, revocation, and generation
and network isolation. All of them passed on this change (checks below).

Since `b5d7b41`, the follow-up changed none of their source files except to add tests and the
optional `unresolved_leave` diagnostics field. `git diff b5d7b41 HEAD` over the TUI watcher,
protocol, client crate, desktop bridge, `client_leave.rs`, control TLS, transports, ingress,
revocation, generation and worker sources shows only:
- the CCR-R2-03 TUI test;
- the `UnresolvedLeave` type and field;
- one constructor line in the redaction contract test.

**Intermittent failure.** With the transition guard removed, the existing
`control_worker::tests::running_worker_refuses_a_peer_over_the_policy_ceiling_until_a_slot_frees`
failed once, at a goodbye write's `unwrap`. It does not use the running check. It then passed 20
of 20 runs on the unchanged tree, and in two more full runs with the same change only the two
expected tests failed. It is recorded as a timing-dependent test, unrelated to this task.

**Limits.** These are software checks. The private-bus tests use stand-in BlueZ, NetworkManager
and PolicyKit, and real client sessions on loopback. No installed package, rig or physical
adapter was involved.

**Checks.** The local suite of 33 steps passed: formatting, locked check, strict clippy, workspace
tests with the two new tests, and every private-bus suite in `CLAUDE.md`. The documentation check
found nothing.

### CCF-INTEGRATION-04: CI invocations and the ignored-test check (2026-12-13)

**Source.** `857cfb6` plus this change: a new rule in `tools/doc-check` and documentation, no
production change. Requirements CF-SAFE-05 and CF-VERIFY-02.

**Fixtures of the follow-up and how CI runs them.**

| Fixture | How it runs | Isolation | Failure injection |
| --- | --- | --- | --- |
| `closure_tests::ccf_integration_early_and_late_leave_faults_over_dbus_into_a_real_client` (new, ignored) | CI step "Early and late host-leave faults over a private bus into a real client (CCF-INTEGRATION-01)", `dbus-run-session`, `--ignored --exact` | Private session bus, stand-in PolicyKit, the real service and control worker, file stores in temporary directories, a real client session over loopback TLS | Injected closing-store faults (preparation, guard, commit, clear, a commit that lands before its error), a failing teardown, a failing final save |
| `closure_tests::failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them` (C-02, ignored) | Its own CI step, unchanged | As above | Refusal, teardown failure |
| `cli_exit_contract` (CCR-R2-03 assertions added, ignored) | Its own CI step, unchanged | Private bus, the CLI binary, a real client | Typed broker failures |
| CCR-R1 crash and fault matrix (`a_crash_after_any_write_*` and the refusal tests) | Ordinary `cargo test --workspace` | Temporary stores, a real pinned client on loopback | A test-only observer copies the state after every durable write, plus store faults and read-only directories |
| `every_durable_combination_is_safe_for_every_reader` (64 states × 3 readers) | Ordinary | Temporary stores written by the production stores | Every combination of records, including unreadable ones |
| `ccf_integration_older_removal_against_every_durable_state` and the golden-byte tests | Ordinary | Temporary stores | As above |

**Older revisions.** `af56171` (before C-02) and `b5d7b41` (C-02, the reviewed source), as
lifted restore and removal-classification code over today's stores. No older binary, D-Bus
service, worker or maintainer script runs. An installed downgrade is CCF-VALIDATE-03.

**Commands.** The private-bus commands are the CI lines and the list in `CLAUDE.md`, for
example:

```bash
dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- --ignored --exact \
  closure_tests::ccf_integration_early_and_late_leave_faults_over_dbus_into_a_real_client
```

The ordinary fixtures run in `cargo test --workspace --locked`.

**Silent skips.** An ignored test runs only if some CI line selects it, and a CI line whose
filter matches nothing still passes with "0 passed". Before this change, nothing tied the two
together; it was kept by review. The repository check (`tools/doc-check/src/ignored.rs`) now
runs in `cargo test --workspace` and fails when:
- an `#[ignore]` test is selected by no `cargo test ... --ignored` line of
  `.github/workflows/ci.yml`, matched by package, target (`--test <file>`, or `--lib` or no
  target for tests under `src/`) and name filter (`--exact`, or a substring);
- a test whose ignore reason mentions a bus is run without `dbus-run-session`;
- a test ignored as `run by <parent>` names a parent that is not an ignored test in its file
  (the parent runs it in a child process and asserts the child's pass count);
- a CI `--ignored` line selects no ignored test.

The repository test also asserts that the check found more than 100 ignored tests, so a broken
scan cannot pass by finding none. On this change it finds 131, matching
`git grep '^\s*#\[ignore'`, with no finding. Every ignored suite, including the new one, already
had its CI line, so no step was added.

**Negative controls.**
- On the real workflow, each of the following was made in turn and restored:
  - the CCF-INTEGRATION-01 step's test name made stale: 2 findings, the test and the line;
  - its `dbus-run-session` removed: 1 finding;
  - the step deleted: 1 finding;
  - `--ignored` dropped from the `advertisement_lifecycle` suite: 1 finding.
- Seven unit tests cover each rule with a passing and a failing case. They also check that an
  attribute inside a string literal is not taken for a test, and that a redirected probe line is
  parsed.

**Documentation.**
- `DEVELOPMENT.md`, Linux integration tests: the isolation, the `run by` convention and the
  supported older revisions.
- `DEVELOPMENT.md`, Required checks, and `CLAUDE.md`: the new rule.

**Parent.** CCF-INTEGRATION is accepted on software evidence:
- the actual boundaries driven with early and late faults (01);
- earlier readers attempting restoration and removal over every durable state, in fixed formats
  (02);
- restored defects failing their regressions, with the retained guarantees green (03);
- every ignored suite held to a CI line (04).

Candidate validation and the installed and physical gates remain with CCF-VALIDATE.

**Checks.** The local suite of 33 steps passed: formatting, locked check, strict clippy, workspace
tests with the new rule and its unit tests, and every private-bus suite in `CLAUDE.md`.

### CCF-VALIDATE-01: Rust checks and the default feature set (2026-12-13)

**Candidate.** `35ee188ab0505dc838332fb3accd90ac5c3a8fee`, a clean tree before and after (only the
local agent files that are never committed are untracked). Rust 1.95.0
(`rustc 1.95.0 (59807616e 2026-04-14)`, `cargo 1.95.0 (f2d3ce0bd 2026-03-21)`) from
`rust-toolchain.toml`. Requirement CF-VERIFY-02.

**Results.**

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --workspace --locked` | Passed; rerun after `cargo clean` of all 10 workspace packages, all 10 checked again, no warning |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed; rerun the same way from clean, all 10 packages, no warning |
| `cargo clippy -p blueroute-daemon --all-targets --features experimental-join --locked -- -D warnings` | Passed; rerun from clean, no warning |
| `cargo test --workspace --locked` | Passed: 75 test binaries and doc-test runs, 1180 passed, 0 failed, 131 ignored (the private-broker tests, which are CCF-VALIDATE-02) |
| `cargo test -p blueroute-daemon --features experimental-join --locked` | Passed: 21 runs, 538 passed, 0 failed, 22 ignored |

The first check and clippy runs reused Cargo's results for the same source and took about a
second each. That is why they were repeated from a clean build of the workspace packages; the
reruns took 13, 25 and 23 seconds and recompiled every workspace package.

**Experimental join is never on by default.**
- It is one Cargo feature, `experimental-join` in `apps/daemon/Cargo.toml`. That table declares
  no `default`, which `join_network::tests::default_builds_cannot_open_the_join_gate` asserts
  and which passed in the default run. Under the feature that test is compiled out, as expected.
- Cargo's per-unit feature report (`cargo check --message-format=json`) shows no workspace unit
  built with `experimental-join` for any of:
  - the default workspace (14 units);
  - the core package build command, `-p blueroute-daemon -p blueroute -p blueroute-tui`;
  - the desktop package build command, `-p blueroute-desktop-app --features custom-protocol`,
    whose only feature is `custom-protocol`, the embedded frontend.
- Positive control: with `--features experimental-join`, both the daemon library and its binary
  report the feature.
- `build-package.sh` passes no other feature. `.github/workflows/ci.yml` never names
  `experimental-join`.
- Feature resolution does not depend on the profile, so this holds for the package's
  `--release` builds.
- An experimental build also says so in its diagnostics version (`+experimental-join`) and logs
  `experimental_join_enabled` at start.

**Internet sharing stays off.** It has no Cargo feature. It is rejected at three layers, each
held by a test:
- Configuration refuses `sharing_enabled`:
  `config::tests::internet_sharing_cannot_be_enabled_before_gateway_phase`.
- The daemon answers the reserved `SetInternetSharing` command with `NotSupported`, after its
  PolicyKit check: the `authorization` private-bus test, run in CCF-VALIDATE-02.
- The desktop bridge never offers it: `frontend_wire_shapes_are_stable_and_expose_no_internet_sharing`.
  The platform check reports it disabled.

**Gap.** CI does not run the `experimental-join` clippy or tests, so the feature build is
checked only when someone runs these commands, as here. CF-VERIFY-02 requires them for candidate
validation, which this entry records; adding them to CI is left to the maintainer. *Later (2026-12-13): at the maintainer's request CI now runs both, as the last two steps of the Rust job.*

**Limits.** These are software checks on this machine. Package builds and the installed
lifecycle are CCF-VALIDATE-03; CI evidence for the exact source is CCF-VALIDATE-04.

### CCF-VALIDATE-02: private-broker suites, socket tooling and frontend (2026-12-13)

**Candidate.** `b5d206f5d75b174613bfd548e9a6fb60ccd8bf54`, a clean tree before and after.
Since `35ee188` (CCF-VALIDATE-01) only this document changed, so the code is the same. Node
26.13.0, npm 11.20.0, Python 3.13.5. Requirement CF-VERIFY-02.

**Private-broker suites.** CI now has 28 private-broker commands, one more than the 27 at the
reviewed baseline (CCF-INTEGRATION-01's step). They were taken from
`.github/workflows/ci.yml` as written, and each ran under its own `dbus-run-session`. All 28
exited 0. Counts are cargo's top-level results; each command below is shown without its
`dbus-run-session -- cargo test` prefix and `--locked`.

| # | Command | Passed | Failed | Time |
| --- | --- | --- | --- | --- |
| 1 | `-p blueroute-daemon --test dbus_service dbus_service_round_trip_and_event -- --ignored --exact` | 1 | 0 | 20 s |
| 2 | `-p blueroute-daemon --test authorization authorization_is_read_only_by_default_and_polkit_gates_mutations -- --ignored --exact` | 1 | 0 | 2 s |
| 3 | `-p blueroute-client --test dbus_client client_queries_events_reconnects_and_fails_closed_on_incompatibility -- --ignored --exact` | 1 | 0 | 3 s |
| 4 | `-p blueroute-client --test owner_race -- --ignored` | 6 | 0 | 3 s |
| 5 | `-p blueroute-client --test event_owner_race -- --ignored` | 6 | 0 | 3 s |
| 6 | `-p blueroute-client --test ownership_period -- --ignored` | 12 | 0 | 3 s |
| 7 | `-p blueroute-client --test queue_saturation -- --ignored` | 18 | 0 | 4 s |
| 8 | `-p blueroute-client --test reconnect_deadline -- --ignored` | 12 | 0 | 5 s |
| 9 | `-p blueroute-daemon --test state_events -- --ignored` | 8 | 0 | 12 s |
| 10 | `-p blueroute-daemon --test publisher_progress -- --ignored` | 6 | 0 | 12 s |
| 11 | `-p blueroute-client --test owner_watch -- --ignored` | 3 | 0 | 2 s |
| 12 | `-p blueroute-client --test watcher -- --ignored` | 9 | 0 | 6 s |
| 13 | `-p blueroute-desktop --test watch_integration -- --ignored` | 2 | 0 | 5 s |
| 14 | `-p blueroute-desktop --test watch_handover -- --ignored` | 6 | 0 | 6 s |
| 15 | `-p blueroute-tui -- --ignored tui_watcher` | 4 | 0 | 10 s |
| 16 | `-p blueroute-linux --test networkmanager_backend -- --ignored` | 13 | 0 | 15 s |
| 17 | `-p blueroute-linux --test sleep_watch -- --ignored` | 1 | 0 | 2 s |
| 18 | `-p blueroute-linux --test nm_changes -- --ignored` | 1 | 0 | 6 s |
| 19 | `-p blueroute-linux --test bluez_link_changes -- --ignored` | 1 | 0 | 1 s |
| 20 | `-p blueroute-linux --test host_changes -- --ignored` | 1 | 0 | 5 s |
| 21 | `-p blueroute-linux --test advertisement_lifecycle -- --ignored` | 9 | 0 | 2 s |
| 22 | `-p blueroute-linux --lib -- --ignored --exact pan::tests::removed_adapter_bus::a_nap_on_a_removed_adapter_is_forgotten_without_asking_bluez` | 1 | 0 | 9 s |
| 23 | `-p blueroute-daemon --lib -- --ignored --exact single_star::repair_bus_tests::repair_entry_point_recovers_the_advertisement_over_a_private_bus` | 1 | 0 | 19 s |
| 24 | `-p blueroute-daemon --lib -- --ignored --exact join_network::refused_join_bus_tests::a_refused_join_does_not_block_the_next_over_a_private_bus` | 1 | 0 | 0 s |
| 25 | `-p blueroute-daemon --lib -- --ignored --exact closure_tests::failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them` | 1 | 0 | 3 s |
| 26 | `-p blueroute-daemon --lib -- --ignored --exact closure_tests::ccf_integration_early_and_late_leave_faults_over_dbus_into_a_real_client` | 1 | 0 | 13 s |
| 27 | `-p blueroute --test cli_exit_contract cli_exit_statuses_propagate_typed_broker_failures -- --ignored --exact` | 1 | 0 | 2 s |
| 28 | `-p blueroute-desktop --test bridge_end_to_end desktop_bridge_end_to_end_over_a_private_bus -- --ignored --exact` | 1 | 0 | 2 s |

The top-level passes add up to 128. Accounting for all 131 ignored tests:
- **104** ran directly as tests.
- **26 scenarios ran in child processes.** Each parent re-runs its own binary with the private
  bus as the system bus and asserts the child's pass count:
  - `networkmanager_backend` 12, `advertisement_lifecycle` 8, `watch_handover` 3;
  - `watch_integration`, `repair_bus_tests` and `refused_join_bus_tests` 1 each.

  In whole-file runs, 24 of them also appear as top-level passes that return at once outside a
  child. Those 24 are not counted twice as executions.
- **1** is CI's deliberate-failure probe: `deliberate_ci_failure_probe` failed as expected (exit
  101, `1 failed`), the check CI uses to show a failing test is detected.

**Socket tooling.** `python3 -m unittest discover -s scripts -p 'test_p6_006_*.py' -v`: 7
tests, OK.

**Frontend** (in `apps/desktop`). Every step exited 0:
- `npm ci` (107 packages added, 0 vulnerabilities);
- `npm run format:check`;
- `npm run lint`;
- `npm run typecheck`;
- `npm test`: 4 files, 53 tests passed;
- `npm run build`.

**Concurrency.** The socket and frontend checks ran at the same time as the private-broker
suites. They use no Cargo and no D-Bus, so they share no state with them, and the build output
(`ui/dist`) is git-ignored. No suite needed a retry or an environment correction.

**Limits.** Every service is a stand-in on a private bus: BlueZ, NetworkManager, logind and
PolicyKit. No installed package, rig or adapter was involved. Packages are CCF-VALIDATE-03, and
CI evidence for the exact source is CCF-VALIDATE-04.

### CCF-VALIDATE-03: Debian packages and the isolated lifecycle (2026-12-13)

**Candidate.** Code from `bffe9f68f6172cd59d22242d0f0892bee28284a8`. The tree carried this task's
changes to two package test scripts, which no package contains. Requirements CF-VERIFY-03,
CF-DOWN-07 and CF-SAFE-05.

**Environment.** Rust 1.95.0, Node 26.13.0, npm 11.20.0, and dpkg from the host. `PATH` included
`/usr/sbin` and `/sbin`, as the command reference requires; every tool the harnesses call was
found. `TMPDIR` was the repository's ignored `tmp/`. No command used root, the host's dpkg
database or the running systemd.

**Storage design in the package tests.** CCR-R1 added the preparation record
`closing-host/leave-prepared-v1` beside the closing record `closing-host/closing-host-v1`, under
`/var/lib/blueroute`. Neither package test had either record or the instance lock
`daemon.lock`. Both now do:
- `test-package-upgrade.sh` seeds both records, in their real formats, for the hosted network
  (a committed closure whose preparation was not yet retired), and the lock, before a real dpkg
  upgrade. It then checks the records byte for byte, and the lock and identity:
  - after the upgrade (the whole state directory is compared);
  - after the removal that a failed cleanup aborts;
  - after the successful removal.

  Purge then deletes the whole state directory.
- `test-maintainer-lifecycle.sh` checks that a failed cleanup and the following `abort-remove`
  keep both records and the lock.

What the real removal helper does with these records (`PreparedHost`, `ClosingHost`, failing
on an unreadable record) needs root and system buses. Here it is mocked, as before; its
classification is covered by the `removal::tests` and CCF-INTEGRATION-02 tests.

**Build.** `packaging/debian/build-package.sh` passed in 103 s: release builds, `npm ci` and
`npm run build`, and the script's own checks (file manifests, dependencies, embedded assets,
root directory mode).

| Package | Size | SHA-256 |
| --- | --- | --- |
| `blueroute_0.1.0_amd64.deb` | 4739424 | `4fbcab09a828e0a75997e86680ce7459fc88b99635ecdb4b46949e1e8023eae4` |
| `blueroute-desktop_0.1.0_amd64.deb` | 3563204 | `8d6f40eb32b54b5dd9619b131b0c8e48c64a33ff4f67179fe0b006c74cc9b162` |

**Inspection.**
- **Maintainer scripts.** The packaged `postinst`, `prerm` and `postrm` are byte-identical to
  `packaging/debian/`, mode 755.
- **Binaries.** The packaged binaries are the release builds:

  | Binary | SHA-256 |
  | --- | --- |
  | `blueroute-daemon` | `a0ef52483aac5ab1941761af6d47850760ff02ab502f446bae676dcc45bd6970` |
  | `blueroute` | `a215e74aaed7f3167ada90188297ce6873fe7e9a2a40680e0503e25153fae130` |
  | `blueroute-tui` | `c0630bdaede92b5cf7493a2d6755e8aa3d3444d8e37201038fa8d3b8f1d875d8` |
  | `blueroute-desktop` | `e43a755fc7957456e960d8b76afc7a9b747fc372bf8145b59dbe4e798ae12386` |

- **Embedded frontend.** The desktop binary embeds all 17 assets of the frontend just built.
- **Dependencies.** The core package depends on `dbus, bluez, network-manager, polkitd,
  systemd`. The desktop package depends on `blueroute (= 0.1.0)` and its shared libraries,
  including `libwebkit2gtk-4.1-0`.
- **No experimental join.** The packaged daemon does not contain the experimental-join start
  message. Positive control: a release build with `--features experimental-join` contains it
  once. The default daemon rebuilt afterwards has the packaged daemon's exact hash, so the
  release build is reproducible here.

**Lifecycle.**

| Check | Result |
| --- | --- |
| `test-maintainer-lifecycle.sh` on the repository scripts, and on the scripts extracted from the built package (`BLUEROUTE_MAINTAINER_SCRIPT_DIR`) | Passed both: install, upgrade, remove, purge, abort, failed cleanup with the records and lock kept, unresolved role, manual recovery |
| `test-systemd-enablement.sh`, the same two ways, with the real `deb-systemd-helper` and `systemctl --root` | Passed both: install, remove, reinstall, upgrade, administrator disable, purge |
| `test-package-upgrade.sh` with the built core package and `state_check` from the same source | Passed. A real dpkg in an isolated root and database upgraded a synthetic 0.0.1 to 0.1.0, keeping the identity, migrating the v2 membership to v3 roles and restarting the service. A failed cleanup aborted the removal and restarted the service, then the retried removal ran cleanup. The state was kept throughout, including the host-leave records and the lock, and purge deleted it |

**Negative controls.**
- The built package repacked with `postrm remove` also deleting `closing-host` fails
  `test-package-upgrade.sh` after the removal: exit 2, the records directory gone.
- A `prerm` that deletes `closing-host` before its cleanup fails `test-maintainer-lifecycle.sh`
  with "a failed cleanup must keep the host-leave records and the instance lock".

**Not run, and who owns it.**
- **An installed older-package downgrade.** That means installing the `b5d7b41` or `af56171`
  package over today's state and letting its daemon start. It needs a running daemon with BlueZ,
  NetworkManager and the system bus, which this isolated root cannot provide. The older-reader
  evidence remains the simulated readers of CCR-R1-08 and CCF-INTEGRATION-02, labelled as
  simulated. Affected requirements: CF-DOWN-05, CF-DOWN-07 and CF-VERIFY-03. Owner:
  CCF-CLOSEOUT-03, with the other installed and physical gates.
- **The real removal helper on the leave records.** It needs root and system buses, so it was
  not executed in the package tests. Affected requirement: CF-DOWN-07; covered in software by
  the removal unit and matrix tests. Owner: CCF-CLOSEOUT-03.
- **The upgrade's starting point.** It is a synthetic previous version with the same layout,
  because no older BlueRoute package has been released.

**Checks.** `cargo fmt`, the documentation check and the privacy grep passed.

### CCF-VALIDATE-04: candidate record and final comparison (2026-12-13)

**Candidate.** `50b516169af285e41a93cc80ab9aedc0928faf45`, a clean tree (only the local agent
files that are never committed are untracked). Requirements CF-VERIFY-02, CF-VERIFY-03, CF-DOC-06
and CF-VERIFY-04.

**Source attribution.** The validations ran on three commits. Between each and the candidate,
`git diff --stat` shows only this document and the two package test scripts that
CCF-VALIDATE-03 extended. So no Rust, frontend, packaging payload or CI file changed, and
every result applies to the candidate:

| Task | Ran on | Result |
| --- | --- | --- |
| [CCF-VALIDATE-01](#ccf-validate-01-rust-checks-and-the-default-feature-set-2026-12-13) | `35ee188`, then `b5d206f` (code identical) | Formatting, locked check and strict clippy, repeated from a clean build. Workspace tests: 1180 passed, 0 failed, 131 ignored. `experimental-join` clippy, and its tests: 538 passed. No default, CI or package build enables join; sharing stays rejected |
| [CCF-VALIDATE-02](#ccf-validate-02-private-broker-suites-socket-tooling-and-frontend-2026-12-13) | `bffe9f6` | All 28 private-broker commands, covering the 131 ignored tests; 7 socket tests; the pinned frontend sequence with 53 tests |
| [CCF-VALIDATE-03](#ccf-validate-03-debian-packages-and-the-isolated-lifecycle-2026-12-13) | `bffe9f6` plus the test change, which is `50b5161` | Both packages built and inspected, with hashes; extracted scripts through both harnesses; the isolated dpkg upgrade, failed removal, removal and purge |

**Exact-source CI.** `gh run view 49206044124`: workflow CI, a push event at
`50b516169af285e41a93cc80ab9aedc0928faf45`, conclusion success, 2026-12-14 03:32–03:41 UTC.
- The `Rust` job ran 44 steps; the `Desktop frontend` job ran 13. No step failed or was
  skipped.
- The Rust job's steps include:
  - formatting, the unsafe-code confinement grep, check, clippy and the workspace tests;
  - the deliberate-failure probe and the socket tests;
  - each private-broker suite under its own step, including CCF-INTEGRATION-01's;
  - the systemd unit check, both maintainer-script harnesses, the package build and inspection
    with the isolated upgrade test, and the D-Bus and PolicyKit packaging check.
- CI does not run the `experimental-join` variants. CCF-VALIDATE-01 ran them locally, and the
  gap is recorded there. *Later (2026-12-13): CI now runs them.*

**Document checks.** `cargo run -p blueroute-doc-check --locked` checked 164 Markdown files and
131 ignored tests, with no finding. That covers links and anchors, table widths, both registers'
IDs, ownership, parent and evidence consistency, and CI coverage of every ignored test.

The privacy grep found no host name, rig address or adapter address added by the follow-up.
The `10.201.` matches are BlueRoute's own address pool. It did find a pre-existing issue, listed
under the limits below.

**Comparison with the follow-up specification.** Each requirement against the final source and
its evidence:

| Requirement | Final state | Evidence |
| --- | --- | --- |
| CF-SAFE-01 | Met | Daemon-owned decisions unchanged; the retained authorization, pin, binding, revocation and ownership tests pass (CCF-INTEGRATION-03, CCF-VALIDATE-02) |
| CF-SAFE-02 | Met | C-01, C-02 and removal behaviour retained and restored-defect checked (CCF-INTEGRATION-03). A preparation authorizes only its own network's unknown role (CCR-R1-02, CCR-R1-06, the CCF-INTEGRATION-02 matrix) |
| CF-SAFE-03 | Met | Accepted client-leave and removal scope unchanged; strict-cleanup tests pass. The unsafe code is confined, and the CI grep now covers `tools` (CCR-R3-06) |
| CF-SAFE-04 | Met in software | Join off by default and sharing rejected (CCF-VALIDATE-01, -03). The accepted residuals stand. The release and support gates are kept by CCF-CLOSEOUT-03 |
| CF-SAFE-05 | Met | Private brokers, temporary stores, loopback TLS and an isolated dpkg root throughout. Simulated older readers are labelled apart from the installed experiment that was not run (CCF-VALIDATE-03) |
| CF-DOWN-01 | Met in software | Guard before commit (CCR-R1-03); every committed state is safe for both older readers (CCR-R1-08) |
| CF-DOWN-02 | Met | [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md) state table (CCR-R1-01) |
| CF-DOWN-03 | Met | Preparation and recovery, including failed rollback (CCR-R1-02, -04, -07) |
| CF-DOWN-04 | Met | Irreversibility, pending status and the gates (CCR-R1-04). Outcome U shown as closing (CCF-INTEGRATION-01 fix) |
| CF-DOWN-05 | Met in software | v3 unchanged byte for byte, with golden-byte tests (CCF-INTEGRATION-02). Installed downgrade not run (CCF-CLOSEOUT-03) |
| CF-DOWN-06 | Met | Legacy and mismatched records (CCR-R1-05) |
| CF-DOWN-07 | Met in software | Removal classification for current and older programs (CCR-R1-06, CCF-INTEGRATION-02); package lifecycle keeps records and the lock until purge (CCF-VALIDATE-03). The real helper on live state is CCF-CLOSEOUT-03 |
| CF-DOWN-08 | Met | Crash and fault matrix (CCR-R1-07); faults over a private broker (CCF-INTEGRATION-01) |
| CF-DOWN-09 | Met | Lifted `af56171` and `b5d7b41` restore with sources recorded, attempting restoration in every state (CCF-BASE-02, CCR-R1-08) |
| CF-NOTIFY-01 | Met | Wording in every front end and guide (CCR-R2-01, -02) |
| CF-NOTIFY-02 | Met | Retained best-effort behaviour (CCR-R2-04, CCF-INTEGRATION-01) |
| CF-NOTIFY-03 | Met | Writes are not called receipt in the log or text (CCR-R2-02) |
| CF-NOTIFY-04 | Met | Adverse-path regressions, restored-text controls (CCR-R2-03, CCF-INTEGRATION-03) |
| CF-DOC-01 | Met | Register columns and authority (CCR-R3-01) |
| CF-DOC-02 | Met | Remaining acceptance reconciled (CCR-R3-02, -07) |
| CF-DOC-03 | Met | Leaf comparison (CCR-R3-03) |
| CF-DOC-04 | Met | Part A/B comparison (CCR-R3-04) |
| CF-DOC-05 | Met | Contract and summaries aligned (CCR-R3-05) |
| CF-DOC-06 | Met | Repository evidence and the repeatable check (CCR-R3-06, this entry) |
| CF-VERIFY-01 | Met | Sensitivity on the reviewed code and on restored defects (CCF-BASE-02, CCR-R1-07, CCR-R2-03, CCF-INTEGRATION-03) |
| CF-VERIFY-02 | Met | CCF-VALIDATE-01 and -02; every ignored suite held to CI (CCF-INTEGRATION-04) |
| CF-VERIFY-03 | Met, with the installed experiment open | CCF-VALIDATE-03 and this entry; installed downgrade owned by CCF-CLOSEOUT-03 |
| CF-VERIFY-04 | Open | The acceptance review is CCF-CLOSEOUT-01 to -03 |

**Scenario coverage.** Every row of the scenario table now has its covering tasks done, except
those owned by CCF-CLOSEOUT. "Pending transition during package remove/reinstall" is met by
CCR-R1-06 and CCF-VALIDATE-03 for the isolated package. The live removal helper is
CCF-CLOSEOUT-03.

**The earlier register.** `CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md` names this document as
the owner of current status. Its C-01, C-02, C-03 and CCR-CLOSEOUT entries carry the dated
CCR-R3-07 verdicts. Nothing changed since then contradicts them:
- the `closing_status` fix affects only an outcome C-02 did not have;
- the test and documentation changes add evidence without changing a recorded result.

**Limits.**
- **Installed downgrade and live removal.** Simulated older readers only. No installed
  older-package downgrade and no real removal helper on live state; both are owned by
  CCF-CLOSEOUT-03. No rig or physical adapter was used in CCF-VALIDATE.
- **Pre-existing privacy issue, not introduced by the follow-up.** The privacy grep found real
  adapter addresses and two test-host names in older public documents: P4 to P6 hardware
  evidence and design notes from 2026-08 and 2026-09, and `TODO.md`. They are also in the
  history. Whether to redact them is a maintainer decision, recorded here for CCF-CLOSEOUT.
  *Later (2026-12-13): at the maintainer's request they are redacted in the current files (24
  documents, 156 replacements, each with a dated note), as is one test host's uplink gateway and
  address in two of them; the git history is unchanged.*

**Parent.** CCF-VALIDATE is accepted for candidate `50b5161`. Every applicable check passed with
exact source attribution. Each missing execution condition names its affected requirements and
its owner, and the installed experiment that was not run is recorded separately from the
simulated evidence.

### CCF-CLOSEOUT-01: requirement and scenario review (2026-12-13)

**Source.** `84b6356b78759aa21b549f474a5ad223b6eea5b5`. The code is the validated candidate
`50b5161`: only documents changed since then. Its CI runs passed (`75a4b74`: 49208960532;
`84b6356`: 49210090694). Requirement CF-VERIFY-04.

**Requirements.** The 28 requirements were compared with the final source and their evidence
in [CCF-VALIDATE-04](#ccf-validate-04-candidate-record-and-final-comparison-2026-12-13). This
review repeated the checks that comparison relies on, against the final source:
- **The cited tests exist.** Of the 62 test names the journal cites, 61 are in the source. The
  other is the CCF-BASE-02 reproduction
  `ccr_r1_reproduction_an_early_role_save_failure_leaves_an_older_daemon_able_to_host`, which
  CCR-R1-03 removed on purpose when it fixed the defect, as its journal says. Every cited test
  ran in the validated suites.
- **Nothing changed since validation.** The changes after the candidate are documents only, so
  no requirement's evidence moved.

**The older-reader crash and write matrix.**
- **Every write is a boundary.** Every durable write on a leave path reports to the test-only
  observer that the crash matrix stops at:
  - the closing and preparation records (`ClosingStore::save` and `save_prepared` report
    themselves);
  - the role guard, the rollback's restored role and the final `NotMember` save (each reports
    right after its write);
  - the point just before the announcement.

  The one membership save that does not report is in `create_network`, which is not a leave
  path. So the matrix's boundaries are every write the leave makes, not a chosen subset.
- **Older readers.** `af56171` and `b5d7b41` restore and removal run over every combination of
  records and roles (64 states). The formats they read are fixed byte for byte.

  Verdict: adequate for the simulated readers. An installed older package was not run; that is
  CCF-CLOSEOUT-03.

**Truthful public outcomes.** A search of the CLI, TUI, desktop text, daemon messages and the
user, administrator and troubleshooting guides found no claim that clients were told, notified
or received a closure. Two daemon messages say "nobody was told":
- a refused leave;
- outcome U, the unconfirmed commit.

Both return before the announcement is attempted, so they are accurate. The restored-text
controls of CCR-R2-03 and CCF-INTEGRATION-03 hold this.

**Documentation comparisons.** The CCR-R3-03 leaf comparison and the CCR-R3-04 Part A/B
comparison have no pending verdict. Two gaps were found and fixed in this change:
- **The inventory read as unfinished.** [CCF-ORIGINAL-TASK-INVENTORY.md](CCF-ORIGINAL-TASK-INVENTORY.md)
  still has "Pending" in 925 verdict cells, by design, but said nothing about where the
  verdicts went. A dated note now points to the comparison.
- **Line numbers no longer matched.** Both documents cite `TODO.md` by line number, and
  `TODO.md` has changed since `b5d7b41`: the CCR-R3-05 notes and the redaction. Dated notes in
  both now say their line numbers are those of `b5d7b41` and how to read that version.

**Scenarios.**

| Scenario | Verdict | Evidence |
| --- | --- | --- |
| Early role/guard write fails | Met | The guard tests (`a_guard_that_cannot_be_written_*`, `a_failed_guard_write_*`, `a_guard_write_that_landed_*`); older readers never host a committed network (CCR-R1-08) |
| Crash between guard and commit, and between commit and announcement | Met | `a_crash_after_any_write_*` at every write boundary, with older and current restore from each copy |
| Rename succeeds but sync/result fails | Met | Writes that land before their error: `a_commit_that_landed_before_its_error_*`, `a_final_save_that_landed_before_its_error_*`, both unconfirmed-commit tests |
| Preparation rollback fails or its waiter is cancelled | Met | `a_rollback_that_cannot_be_saved_keeps_the_proof_and_the_tick_retries_it`, `a_leave_cancelled_before_its_commit_writes_nothing`, `a_preparation_that_cannot_be_retired_*` |
| Terminal notification succeeds, teardown fails | Met | `announced_then_teardown_failure_*`; the CCF-INTEGRATION-01 private-bus test with a real client |
| Final membership save or proof retirement fails | Met | `a_final_save_failure_leaves_nothing_an_older_daemon_would_host`, `a_preparation_left_beside_the_commit_is_retired_by_the_cleanup` |
| Legacy closing intent plus Member/Host | Met | `a_legacy_closing_record_beside_a_host_role_is_guarded_before_anything_else`, `after_the_current_daemon_repairs_the_legacy_state_no_reader_hosts_it` |
| Ordinary v3 host/client or completed leave | Met | The 64-state matrix and its removal counterpart; `the_older_daemon_restores_an_ordinary_host` |
| Wrong-network/corrupt/unknown-version record | Met | `unreadable_closing_records_fail_closed_and_are_kept`, `an_unreadable_leave_record_is_shown_without_a_network_and_kept`, `a_stale_preparation_is_retired_and_grants_nothing`, the removal preparation tests |
| Pending transition during package remove/reinstall | Met in software; live helper open | Removal classification (CCR-R1-06, CCF-INTEGRATION-02); the isolated package lifecycle keeps the records and lock (CCF-VALIDATE-03). The real helper on live state is CCF-CLOSEOUT-03 |
| Notification times out or fails, then cleanup fails | Met | The four `ccr_r2_*` service tests; the private-bus test |
| No peers/worker, vanished peer or successful notification | Met | The CCR-R2-04 retained-behaviour table |
| Cancellation/delayed work followed by a later network | Met | `a_cancelled_leave_after_the_commit_*`, `a_network_created_after_a_finished_closure_starts_clean`, `a_request_is_scoped_to_its_network_*`, with the later-network restored defect (CCF-INTEGRATION-03) |
| Original C-01/C-02 defects restored | Met | 18 restored defects (CCF-INTEGRATION-03) |
| Malformed/stale current registers | Met | CCR-R3-01, -02; the repository check (CCR-R3-06) |
| Every original leaf/acceptance and Part A/B row | Met | CCR-R3-03 and CCR-R3-04, with the notes added here |

**Gaps passed to parents and owners.** No parent state changes: each gap is either fixed here or
already owned.

| Gap | Where it goes |
| --- | --- |
| Inventory and comparison line numbers, and the inventory's pointer | Fixed in this change |
| CI does not run the `experimental-join` variants | Recorded in CCF-VALIDATE-01; a maintainer decision. *Later (2026-12-13): added to CI at the maintainer's request* |
| Installed older-package downgrade; the real removal helper on live state | CCF-CLOSEOUT-03 |
| CF-VERIFY-04, the acceptance of each finding | CCF-CLOSEOUT-02 and -03 |

**Checks.** The documentation check found nothing; the privacy grep passed.

### CCF-CLOSEOUT-02: leaves, parents, findings and authority (2026-12-13)

**Source.** `ec7955e`. Its code is the validated candidate `50b5161`; only documents changed
since then. Requirements CF-DOC-06 and CF-VERIFY-04.

**Leaves.** All 34 are accounted for. Each finished leaf has a journal section, and CCF-BASE-01 to
-04 share one. The only open leaf is CCF-CLOSEOUT-03.

| Parent | Leaves | Done | Evidence |
| --- | --- | --- | --- |
| CCF-BASE | 4 | 4 | [01](#ccf-base-baseline-and-reproductions-2026-12-13), [02](#ccf-base-baseline-and-reproductions-2026-12-13), [03](#ccf-base-baseline-and-reproductions-2026-12-13), [04](#ccf-base-baseline-and-reproductions-2026-12-13) |
| CCR-R1 | 8 | 8 | [01](#ccr-r1-01-transaction-and-durable-state-table-2026-12-13), [02](#ccr-r1-02-preparation-record-and-its-recovery-2026-12-13), [03](#ccr-r1-03-guard-before-commit-2026-12-13), [04](#ccr-r1-04-status-gates-and-cancellation-2026-12-13), [05](#ccr-r1-05-legacy-and-mismatched-records-2026-12-13), [06](#ccr-r1-06-package-removal-2026-12-13), [07](#ccr-r1-07-crash-and-fault-matrix-2026-12-13), [08](#ccr-r1-08-older-readers-against-every-durable-state-2026-12-13) |
| CCR-R2 | 4 | 4 | [01](#ccr-r2-01-leave-outcome-guarantees-2026-12-13), [02](#ccr-r2-02-corrected-text-2026-12-13), [03](#ccr-r2-03-regression-tests-2026-12-13), [04](#ccr-r2-04-retained-behaviour-and-parent-acceptance-2026-12-13) |
| CCR-R3 | 7 | 7 | [01](#ccr-r3-01-register-structure-and-authority-2026-12-13), [02](#ccr-r3-02-remaining-acceptance-reconciled-2026-12-13), [03](#ccr-r3-03-original-task-comparison-2026-12-13), [04](#ccr-r3-04-part-ab-comparison-2026-12-13), [05](#ccr-r3-05-closure-contract-and-summaries-aligned-2026-12-13), [06](#ccr-r3-06-stored-evidence-and-a-repeatable-documentation-check-2026-12-13), [07](#ccr-r3-07-earlier-acceptance-re-evaluated-2026-12-13) |
| CCF-INTEGRATION | 4 | 4 | [01](#ccf-integration-01-leave-faults-over-a-private-broker-2026-12-13), [02](#ccf-integration-02-earlier-readers-file-formats-and-removal-2026-12-13), [03](#ccf-integration-03-restored-defects-and-retained-guarantees-2026-12-13), [04](#ccf-integration-04-ci-invocations-and-the-ignored-test-check-2026-12-13) |
| CCF-VALIDATE | 4 | 4 | [01](#ccf-validate-01-rust-checks-and-the-default-feature-set-2026-12-13), [02](#ccf-validate-02-private-broker-suites-socket-tooling-and-frontend-2026-12-13), [03](#ccf-validate-03-debian-packages-and-the-isolated-lifecycle-2026-12-13), [04](#ccf-validate-04-candidate-record-and-final-comparison-2026-12-13) |
| CCF-CLOSEOUT | 3 | 2 | [01](#ccf-closeout-01-requirement-and-scenario-review-2026-12-13), 02 (this entry), 03 open |

**Parent acceptance.** Each clause was compared with the evidence its leaves recorded:

| Parent | Acceptance clause | State | Holds because |
| --- | --- | --- | --- |
| CCF-BASE | A reproduction or exact comparison for each finding, with source SHA and fixture scope; an owner for every later task | [x] | CCR-R1 reproduction at `b1dd4f9`; CCR-R2 inventory and CCR-R3 discrepancies against `b5d7b41`; the register names every owner |
| CCR-R1 | Committed state never restores the host through the older reader; precommit failure recoverable and silent; maintenance keeps proof; the regression fails on the reviewed ordering; simulated and installed labelled apart | [x] | CCR-R1-01 to -08, the 64-state matrix, CCF-INTEGRATION-02 and CCF-VALIDATE-03; the installed downgrade is named as not run and owned by CCF-CLOSEOUT-03 |
| CCR-R2 | Truthful text when no client is notified; the pending outcome stays typed and actionable; delivery and ordinary loss keep their effects | [x] | CCR-R2-01 to -04, with the private-bus adverse cases in CCF-INTEGRATION-01 and the restored-text controls in CCF-INTEGRATION-03 |
| CCR-R3 | Unambiguous current rows; comparisons reconcile; every remaining criterion owned; history not read as current; documentation checks pass | [x] | CCR-R3-01 to -07, the CCF-CLOSEOUT-01 notes on line numbers and verdict location, and the repository check with no finding |
| CCF-INTEGRATION | Regressions fail for the defect and pass with the fix through real boundaries; older readers attempt restoration; lifecycle and security regressions stay green | [x] | CCF-INTEGRATION-01 to -04, including 18 restored defects |
| CCF-VALIDATE | Exact-source checks pass; missing conditions named with owner; installed experiment recorded separately | [x] | CCF-VALIDATE-01 to -04 and run 49206044124 |
| CCF-CLOSEOUT | Each finding reproduced, corrected and evidenced with consistent status; nothing required left unowned | [-] | Findings below; CCF-CLOSEOUT-03 still has to record the retained original gates |

**Findings.** Each is closed only on its own criteria, as CF-VERIFY-04 requires:

| Finding | Closes on (spec) | Verdict | Remaining, with owner |
| --- | --- | --- | --- |
| CCR-R1 | Durable compatibility proof and its negative controls | Closed in software | The installed older-package downgrade and the real removal helper on live state were not run: CCF-CLOSEOUT-03 |
| CCR-R2 | Truthful public outcomes and adverse presentation tests | Closed | None |
| CCR-R3 | Reconciled current registers and complete comparison evidence | Closed | None. The original criteria CCR-R3-07 found open (BR-05 with P5-007, P17-003, P11-002) stay with their `TODO.md` owners |

All three meet CF-VERIFY-04:
- **Reproduced:** CCF-BASE.
- **Corrected:** CCR-R1, CCR-R2 and CCR-R3 respectively.
- **Validated:** on the candidate (CCF-VALIDATE).

The C-01 and C-02 mutation regressions and the security and ownership boundaries stayed green
throughout (CCF-INTEGRATION-03, CCF-VALIDATE-02). Closing a finding accepts no original
physical, production-join or release gate. Those are retained in CCF-CLOSEOUT-03.

**Current and historical authority.**
- **This register owns the follow-up's current status.** The [follow-up spec](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_SPEC.md)
  defers to SPEC.md for architecture and to TODO.md for original tasks, and both still hold.
- **The earlier remediation register stays historical.** It names this register as the owner of
  current status, and its re-evaluated entries carry the dated CCR-R3-07 verdicts. The
  remediation evidence document keeps its archived rows as recorded.
- **The superseded C-02 proposal text is amended.** Each amendment in
  [C-02-HOST-CLOSURE-DESIGN.md](C-02-HOST-CLOSURE-DESIGN.md) is dated.

**Earlier references updated.** Dated notes, with the earlier text kept as recorded:
- the follow-up spec's status line: the findings' closure;
- the authority note and the closeout note of the
  [remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md): the findings are closed;
- the status lines of the [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md) and the
  [CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md): qualification and closure;
- the Remaining cells of the CCR-R1, CCR-R2, CCR-R3 and CCF-INTEGRATION rows in the evidence
  register above: what later work finished and what moved to CCF-CLOSEOUT-03.

**Checks.** The documentation check found nothing; the privacy grep passed.

### CCF-CLOSEOUT-03: original gates and the software milestone (2026-12-13)

**Source.** `d3751a2`. Its code is the validated candidate `50b5161`. Requirements CF-SAFE-04 and
CF-VERIFY-04.

**Original gates.** The follow-up changed no original task's state. Since `b5d7b41`, the
checkbox changes in `TODO.md` and `TODO_CONSOLIDATED.md` are of three kinds:
- dated notes on items that were already ticked;
- the host-name redaction;
- two identifier-pseudonymization items that CCR-R3-05 ticked for work done before the
  follow-up.

No gate below was ticked. Dispositions are from the [consolidated register](TODO_CONSOLIDATED.md):

| Gate | Owners | Disposition | Follow-up effect |
| --- | --- | --- | --- |
| Production join | P6-004 (Partial), P6-008 (Recheck), P7-003 and P7-004 (Partial) | Join stays behind `experimental-join`, off in every default, CI and package build | Verified off (CCF-VALIDATE-01, -03); no change |
| Third device | BR-02, CR-QUALIFY-06/08, P15-005 | The physical third-device PANU check is still to run | None |
| Range loss | P6-010 (Partial) | Actual range recovery and exhaustion on the candidate open | None |
| Replacement adapter and capability refresh | P13-004 (Partial), P4-010 (Verified, read-only report) | Multi-adapter transition and readiness refresh open | None |
| Routing | P8-006, P8-007 (Open), P8-008, P9-005 (Partial) | No physical multi-hop evidence; internet sharing (P18) deferred and off | Sharing verified rejected (CCF-VALIDATE-01); no change |
| Support | P16-006, P17-005 (Partial) | Support matrix is a draft; one adapter's results not generalised | None |
| Release | P17-006 (Open), P15-002 (Partial) | No release readiness claimed | The installed downgrade is added as a dated note under its package item |

**The follow-up's installed and physical acceptance**, recorded apart from the software milestone:

| Experiment | Not run because | Owner |
| --- | --- | --- |
| Installed older-package downgrade with each durable host-leave state on disk | No older release package exists, and the follow-up did not authorize installed operations | P17-006 "package clean-install/upgrade/uninstall green"; queued in the [hardware backlog](HARDWARE_ACCEPTANCE_BACKLOG.md#deferred-physical-test-queue) |
| The real removal helper on a live system with a host leave pending | Live systems are out of scope | P15-005, with BR-02; same queue row |

Each owner has a dated note in `TODO.md` that names the experiment, so it cannot be read as
done.

**Software milestone.** The follow-up is SOFTWARE COMPLETE: CCR-R1 is closed in software, and
CCR-R2 and CCR-R3 are closed. Installed acceptance is deferred to the owners above. This is not
full completion of CCR-R1's installed scope, and it accepts no original gate.

**Parent acceptance.**
- **Findings.** Each of the three findings has, in the repository:
  - a reproduction or comparison (CCF-BASE);
  - a verified correction (CCR-R1 to -R3, CCF-INTEGRATION);
  - candidate evidence (CCF-VALIDATE);
  - consistent status (CCF-CLOSEOUT-02).
- **Open criteria.** Every criterion not met is explicitly open with an owner in the tables
  above. None is a required criterion of this follow-up: CF-VERIFY-03 and CF-VERIFY-04 require
  that the installed experiment be labelled and owned, not run.

CCF-CLOSEOUT is accepted, and with it all seven parents.

**Checks.** The documentation check found nothing; the privacy grep passed.
