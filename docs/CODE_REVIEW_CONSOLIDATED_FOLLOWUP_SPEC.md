# Consolidated remediation follow-up specification

**Status** · Planned corrections; acceptance open, 2026-12-13. *Later (2026-12-13, CCF-CLOSEOUT-02): CCR-R1 closed in software (installed downgrade owned by CCF-CLOSEOUT-03), CCR-R2 and CCR-R3 closed; see the [closeout journal](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccf-closeout-02-leaves-parents-findings-and-authority-2026-12-13). Follow-up software complete 2026-12-13 (CCF-CLOSEOUT-03); original gates stay open with their owners.*  
**Reviewed source** · `b5d7b4101d54f78d333fb6d905caa8ebedddd42a`  
**Companion backlog** · [Follow-up TODO](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md)  
**Earlier work** · [Remediation specification](CODE_REVIEW_CONSOLIDATED_REMEDIATION_SPEC.md) ·
[Remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md) ·
[Remediation evidence](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md)

This specification defines the corrections for CCR-R1, CCR-R2 and CCR-R3 found while reviewing
the earlier remediation. It preserves those finding IDs and the meanings of C-01, C-02, C-03,
CCR, BR and P0–P19 tasks. Creating these documents does not implement a correction or accept a
previously incomplete criterion. The companion backlog owns execution and acceptance for this
follow-up; [SPEC.md](SPEC.md), [TODO.md](TODO.md) and later accepted decisions retain their
respective architecture and original-task authority.

## Findings and baseline evidence

| Finding | Severity | Established condition | Required correction |
| --- | --- | --- | --- |
| CCR-R1 | Medium | A closing intent is saved, the downgrade-blocking membership write fails, clients receive terminal closure, and teardown fails. The current daemon honors the intent, but an earlier daemon reads `Member/Host` and restores hosting. A crash between the two writes also leaves an unsafe committed state. | Make cross-version restore prevention a durable property of the transaction, including write failure and interruption. |
| CCR-R2 | Low | CLI, TUI, desktop and troubleshooting text say clients were told whenever cleanup is pending, although announcement may fail, time out or find no worker. | Describe committed closure, notification attempts and completed cleanup as separate facts. |
| CCR-R3 | Low | The authoritative register has malformed C-01/C-02 rows without state cells; the evidence register retains obsolete open gaps; full original-subtask and Part A/B comparisons are not evidenced despite blanket completion. | Reconcile current registers and complete or explicitly retain each comparison/acceptance gap. |

CCR-R1 follows [host leave](../apps/daemon/src/single_star.rs),
[closing persistence](../apps/daemon/src/closing.rs) and
[membership persistence](../crates/blueroute-linux/src/membership_store.rs). At the reviewed
source, `leave_network` saves the sidecar, attempts `role = None`, logs an error from that save,
then announces and calls `finish_closing`. The existing final-save failure tests inject their
fault after teardown; they do not exercise failure of the earlier role write.

The review extended the [closure harness](../apps/daemon/src/closure_tests.rs) in a temporary
checkout. It pre-created the writable closing-store directory, made the membership directory
non-writable and injected a teardown failure. A real pinned client received terminal closure
while persisted membership remained `Member/Host`. Transplanting the actual `af56171` startup
method into that checkout then called `start_host` while the client remained terminal. This was
a deterministic software test of the older restore path, not an installed downgrade or a radio
experiment. CCF-BASE and CCR-R1 must preserve it in repository-maintained tests and evidence;
future reproduction must not depend on those temporary review files.

CCR-R2 is visible in [CLI help](../apps/cli/src/error_guidance.rs),
[TUI action results](../apps/tui/src/actions.rs),
[desktop text](../apps/desktop/ui/src/text.ts) and [troubleshooting](TROUBLESHOOTING.md).
The real announcement outcome is recorded by the [control worker](../apps/daemon/src/control_worker.rs).
Existing timeout and failed-write fixtures establish that notification is best effort.

CCR-R3 is established by the earlier TODO's top and bottom registers and the evidence record's
C-03-02, C-03-06 and C-03-07 sections. The latter describes an ID/coarse-status comparison and
expressly limits subtask inspection and the full Part A/B comparison. Those evidence limits
must remain visible until the corresponding work is completed or its scope is explicitly resolved.

### What the review already established

At `b5d7b41`, Rust formatting, workspace check and strict Clippy passed; workspace tests had
1100 passes, experimental-join tests 481, all 27 private-broker commands passed, frontend tests
52 and socket-tooling tests 7. Both Debian packages built; extracted maintainer scripts and
isolated dpkg upgrade/migration/remove/abort/purge checks passed. Exact-source CI run
[49097183290](https://github.com/ekkus93/blueroute/actions/runs/49097183290) succeeded.
These are baseline observations, not evidence that this follow-up is implemented.

The original C-01 real-backend recovery regression and the original C-02 service/client
regression pass and fail for their original causes when those defects are restored. Preserve
both corrections. Historical rig and installed results retain their original revisions and
equipment scope; no new physical qualification was performed during this review.

## Shared requirements

**CF-SAFE-01.** Lifecycle decisions and persistence remain daemon-owned. Frontends use the shared
client and typed API. Preserve authorization, enrolled pins, channel/network binding, revocation
and ownership checks before privileged mutation.

**CF-SAFE-02.** Preserve C-01 idempotent advertisement recovery, current-daemon irreversible
closure, generation-scoped notification, bounded reconnect, startup/tick status correction and
pending-closure package removal. A new preparation record must not become authority to mutate
another network, a known client membership or foreign resources.

**CF-SAFE-03.** Preserve accepted scope: same-peer whole-device disconnect for proven owned-bridge
clients, third-device protection, client-leave missing-device/no-adapter exceptions and the
separate stricter package-removal proof. The two BNEP ioctl exceptions remain confined to their
existing module under [CONTRIBUTING.md](../CONTRIBUTING.md) and CI.

**CF-SAFE-04.** Keep production join default-off, Internet sharing off and unrelated routed
networking, support and release gates unchanged. Respect accepted residuals: same-worker-iteration
admission may miss notification and see ordinary loss; the desktop has no closing diagnostics
line; a conflicting repeated leave may return `InvalidState`. Do not silently widen these limits.

**CF-SAFE-05.** Automated work uses private brokers, temporary stores, loopback TLS and isolated
package roots. Keep software, simulated compatibility, installed-system and physical observations
separate. Independent software/document work continues while equipment-dependent gates remain open.

## CCR-R1: durable protection against restoration after downgrade

**CF-DOWN-01.** Before terminal closure can be announced, every durable state that counts as a
committed closure must prevent the supported older restore path from starting or reasserting
that network. An in-memory marker, a second write attempted without checking its result, or a
sidecar ignored by that older daemon is insufficient. Successful final teardown does not prove
safety for interruptions before it.

**CF-DOWN-02.** Document a concrete transaction before implementing it: preparation, the commit
point, durable writes and directory synchronization, notification, teardown, final membership,
record retirement, cancellation, restart and downgrade. Give a state table at every write
boundary, including ambiguous results after rename or synchronization failure. State what a
current daemon, the earlier reader and package maintenance do with each durable combination.

**CF-DOWN-03.** Preserve recovery before commit. A refused leave must not send terminal closure.
If preparation temporarily changes persisted host intent, persist enough validated provenance
to recover that exact host intent or safely resume the transaction. Cover failure or interruption
of preparation rollback itself. Do not treat an arbitrary unknown-role membership as proof that
this node previously hosted the network, or claim an unchanged precommit outcome while leaving
unresolved preparation hidden on disk.

**CF-DOWN-04.** Preserve irreversibility after commit. Current startup, repeated leave and the
maintenance tick finish cleanup and never restore the committed network. Cleanup failure retains
the durable proof, typed `LeaveCleanupPending`, CLI exit 6 and accurate degraded/pending status.
Create and join remain refused until the unresolved transition is safely settled. Cancellation
cannot delete proof or allow notification from an earlier listener to affect a later network.

**CF-DOWN-05.** Maintain the accepted v3 membership compatibility contract. Prefer a protocol
that establishes an older-reader-recognized restore guard before committing closure and can
recover any preceding preparation. Describe all new record versions and their readers. If a
solution instead requires a schema or compatibility-policy change, explicitly revise the
governing design/invariants and qualify migration and older-reader refusal; do not quietly
replace the accepted downgrade guarantee with a warning. A package-script check alone does not
protect against an older daemon started directly against the same state.

**CF-DOWN-06.** Handle existing `closing-host-v1` states, including the unsafe legacy combination
of a valid committed intent with `Member/Host`. The new daemon must never restore that network;
it must repair protection or finish cleanup before claiming safe downgrade. Define handling of
missing, malformed, oversized, truncated, wrong-network and unsupported records. Unknown state
must not fabricate ownership or silently erase the only recovery proof.

**CF-DOWN-07.** Preserve maintenance behavior across every introduced state. Removal must resolve
only the network whose host provenance is proven, retain unresolved proof on failure, preserve
abort/reinstall recovery and gate purge on successful cleanup. Preparation is not automatically
equivalent to committed closure. If old maintenance programs see a new state, define and test
their safe refusal or behavior as well as the daemon reader's behavior.

**CF-DOWN-08.** Exercise the production transaction and file stores with deterministic faults
at the early marker write, commit write, final membership save, proof retirement and their
interruption boundaries. Include a real pinned client and the authorized service path. Assert
notification/reconnect state, durable files, runtime starts/stops, owned resources, typed error,
status and diagnostics. Retain lower-level state-machine tests for exhaustive combinations.

**CF-DOWN-09.** Preserve a regression using the actual older restore logic, with its source SHA
and fixture adaptations recorded. It must attempt the older read/restore for each relevant
durable state and assert no host start after committed closure. A helper that merely asserts
`role == None` is not sufficient. Demonstrate failure under the reviewed ordering and success
under the fix, without requiring Bluetooth hardware or a host package downgrade.

### Design direction and proof obligations

One candidate compatible with the existing v3 reader is a reversible, scoped preparation record,
then durable suppression of the v3 Host role, then the irreversible closing-intent commit. Only
after that commit would terminal notification be eligible. Preparation provenance allows the
current daemon to recover a crash before commit; an older daemon sees either an ordinary
uncommitted Host or a role it already refuses. This is a design direction to prove under
CF-DOWN-02, not a claim that reordering two existing writes alone is a complete fix.

In particular, simply moving `role = None` before the existing intent write can strand an
unknown-role member when the intent write fails. Simply returning early when the second write
fails leaves the current inter-file crash window. The implementation must account for both
conditions and for a failure whose atomic replacement occurred before an error was reported.
Existing permanent-closure semantics remain the target; client slow probing is not introduced.

| Durable boundary or fault | Required observation |
| --- | --- |
| Before any preparation write | Refusal/cancellation leaves recoverable hosting; no terminal message. |
| Preparation persisted, Host role still present | No committed closure or terminal announcement; restart has an unambiguous preparation policy. |
| Older-reader guard written, commit absent | Current restart can resolve preparation using validated proof; older restore does not invent hosting from an unknown role. |
| Guard write fails | No terminal announcement; preparation is recoverable and the outcome describes any unresolved state. |
| Commit write fails or has ambiguous durability | Recovery inspects durable state; no announcement or rollback based on an assumed unsuccessful replacement. |
| Commit durable, notification not attempted | Older/current restore cannot host; current daemon finishes cleanup; missed clients use ordinary loss. |
| Notification succeeds, teardown fails | Terminal client agrees with durable closure; proof remains; no restore on either reader. |
| Final save or record retirement fails | Retried cleanup is idempotent; no Host resurrection or loss of necessary proof. |
| Legacy intent plus Member/Host | Current daemon repairs/finishes it; unsafe downgrade is not advertised as safe. |
| Mismatched/corrupt record or unrelated client | Fail closed without acquiring host authority or mutating another network. |

## CCR-R2: accurate notification and cleanup language

**CF-NOTIFY-01.** `LeaveCleanupPending` proves committed closure and unfinished cleanup. It does
not prove that any peer received a message. CLI human/JSON help, TUI, desktop, core/API comments
and guides must describe that guarantee consistently. Suitable default wording is: “The leave
is committed, but cleanup is not finished. Run Leave again to finish it; BlueRoute also retries
automatically.” Preserve each interface's existing command vocabulary.

**CF-NOTIFY-02.** Keep notification best effort and bounded under the accepted session-count
budget. No worker, no listener, zero peers, vanished peer, timeout and failed write do not undo
the closure. A peer missing the frame follows ordinary bounded loss recovery; a compatible
client receiving it from its pinned host stops redialing and keeps local membership.

**CF-NOTIFY-03.** If counts or outcomes are displayed, distinguish sessions selected, writes
completed, failed/unknown delivery and confirmed receipt. The current protocol has no receipt
acknowledgment for this purpose. Do not relabel a successful socket/TLS write as confirmed peer
receipt or add a new wire/API feature merely to correct static help text.

**CF-NOTIFY-04.** Add coverage for timed-out and failed notification followed by failed cleanup,
including public error mapping and rendered frontend/help text. The tests must reject the
reviewed unconditional “clients were told” claim while preserving success, no-peer and ordinary
loss behavior. Use existing component/formatter fixtures where appropriate.

## CCR-R3: registers, comparisons and completion evidence

**CF-DOC-01.** Give every earlier top-register row the declared columns and a real source state
cell. Keep detailed evidence in its declared evidence columns. Identify which register owns
current status and make its parent/child/acceptance states agree. Label archived intermediate
rows explicitly rather than allowing them to compete with current status.

**CF-DOC-02.** Reconcile C-01/C-02 remaining-acceptance cells with later tests, qualification and
accepted residuals. Preserve exact earlier SHAs and observations. Distinguish a completed
scenario, a missing test, an accepted limitation and an original external hardware gate. Do not
retain obsolete “write-failure test open” or “qualification open” directions as current when the
specific work has later evidence; do not close new CCR-R1 work with that older evidence.

**CF-DOC-03.** Complete the promised original-task comparison at leaf and acceptance level.
Inventory every relevant parent, nested checkbox, unboxed requirement and acceptance clause,
preserving IDs, hierarchy, source state and location. Record a separate evidence-based verdict
and the corresponding summary entry or explicit historical/external scope. An ID count or a
search for COMPLETE markers is insufficient. Include P6-011, P7-006 and current P6-012; the
older consolidated 154-ID snapshot predates the 155th task and is not retrospectively false.

**CF-DOC-04.** Compare all relevant Part A/B status and acceptance rows with their dated evidence,
package/permission guidance and original task authority. Record missing evidence as open with
an owner and scope. A documentation comparison can be completed while an installed or physical
acceptance remains open; it cannot establish those observations. Preserve the accepted BNEP
exception and TUI action scope instead of reopening resolved policy questions.

**CF-DOC-05.** Reconcile closure, compatibility and notification wording across SPEC invariant
14, the C-02 design, protocol/threat-model records, original and consolidated summaries,
administrator/user/troubleshooting guides and frontend text. Clearly date design amendments and
identify accepted decisions versus proposals. Preserve current baseline authority and original
task meanings when updating summaries.

**CF-DOC-06.** Maintain evidence in the repository: exact source, command/result, sensitive
regression, requirement/finding/task mappings, package hashes when built and remaining limits.
The companion TODO's evidence journal is the initial destination. Verify local files/fragments,
Markdown table widths, unique task IDs, complete requirement/scenario ownership and parent
acceptance after the final edits. Temporary audit files are optional supporting material.

## Validation and closure

**CF-VERIFY-01.** Demonstrate each behavioral regression's sensitivity on the reviewed code or a
deliberately restored defect. Preserve assertion and cause. For documentation, record the
before/after discrepant rows and complete inventories. Passing existing suites alone does not
close these findings.

**CF-VERIFY-02.** Validate the exact implementation candidate with pinned Rust 1.95.0 and Node
26.13.0/npm 11.20.0: formatting, locked workspace check, strict all-target Clippy, workspace
and experimental-join tests, relevant private-broker tests, socket tooling and frontend
install/format/lint/type/build/tests. Include every new ignored suite explicitly in CI.

**CF-VERIFY-03.** Build/inspect both Debian packages and embedded frontend, exercise extracted
scripts and isolated upgrade/migration/remove/abort/reinstall/purge as affected by the storage
design, and inspect exact-candidate CI with `gh run` under the later accepted CI decision.
Record actual counts, hashes, skips and environment limits. New simulated downgrade evidence
must be labelled separately from an installed older-package experiment.

**CF-VERIFY-04.** Accept a finding only after its own criteria, required children and parent
acceptance have evidence. Record software completion separately from any required installed or
physical experiment; such an experiment must have a named original or follow-up owner. Retain
production-join, third-device, range-loss, replacement-adapter, routing and release/support gates.
The original C-01/C-02 mutation regressions and security/ownership boundaries must stay green.

## Acceptance ownership

The [companion TODO](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md) maps every requirement to stable
tasks and lists the scenario regressions. CCR-R1 closes on durable compatibility proof and its
negative controls; CCR-R2 closes on truthful public outcomes and adverse presentation tests;
CCR-R3 closes on reconciled current registers and complete comparison evidence. Qualification
of the combined candidate follows those corrections. All corrective acceptance is open at
document creation.
