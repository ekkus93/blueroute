# Consolidated review remediation specification

**Status** · Planned remediation, 2026-12-12  
**Reviewed source** · `af56171fa73b4c510abb056b7ef2658ea56b7a9b`  
**Companion backlog** · [Remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md)

This specification defines the corrections and evidence required by findings C-01, C-02 and C-03
from the review of the consolidated backlog. The reviewed working tree also contained untracked
[SPEC_CONSOLIDATED.md](SPEC_CONSOLIDATED.md) and [TODO_CONSOLIDATED.md](TODO_CONSOLIDATED.md), both
dated against `050cb4a`. Their current-state claims require reconciliation against later code,
accepted maintainer decisions and scoped evidence. Implementation and acceptance are pending.

## Finding register

| Finding | Severity | Trigger and impact | Affected work |
| --- | --- | --- | --- |
| C-01 | Medium | NAP repair succeeds, advertisement registration fails, and a later repair removes an already absent local D-Bus interface. Recovery exits before registering the advertisement again, leaving the host degraded and undiscoverable. | BR-03, P6-002, P6-009, P13-001/002/004 |
| C-02 | Medium | The host sends terminal `NetworkClosed` before leave completes. A later teardown or persistence failure can retain or restore hosting while clients have stopped reconnecting and report closure. | P6-008, P7-006, CR-INTEGRATION, lifecycle qualification |
| C-03 | Low | Consolidated current-state claims lag implementation, omit P6-011 and P7-006, and conflict with the accepted same-peer Bluetooth disconnect scope. | BR-05, P17-003, original/consolidated status and qualification records |

### Baseline evidence and source paths

C-01 was reproduced in a temporary software harness using the actual repair function and the
existing regression, with repeated cleanup modeled to return the error the real backend returns.
The checked-in fake always succeeds at that cleanup. The real backend removes its exported object
both when stopping the old advertisement and when a new registration fails. A subsequent removal
of the missing local interface returns `InterfaceNotFound` through zbus. Repository regressions
must preserve this evidence independently of the temporary harness.
[Host repair](../apps/daemon/src/single_star.rs) ·
[Advertisement lifecycle](../crates/blueroute-linux/src/network_discovery.rs)

C-02 follows the production service dispatch, host teardown and membership-save rollback, terminal
worker send, and client reconnect state. The existing delivery test calls the announcement
directly. It does not inject a failure in the later service leave. The successful physical run
establishes its observed success case.
[Service dispatch](../apps/daemon/src/lib.rs) ·
[Host transition](../apps/daemon/src/single_star.rs) ·
[Worker](../apps/daemon/src/control_worker.rs) ·
[Client state](../apps/daemon/src/client_link.rs) ·
[December 12 rig record](BR-RIG-EVIDENCE-2026-12-12.md)

C-03 is established by comparing the consolidated documents with later source, P6-011/P7-006 in
the original backlog, and the dated maintainer decisions. The existing original task IDs and
evidence remain the detailed record for their respective scopes.
[Original backlog](TODO.md) · [Original specification](SPEC.md) ·
[Accepted cleanup scope](CR-F5-REMOVAL-CLEANUP.md) · [Architecture index](ADR-INDEX.md)

## Shared constraints

**SAFE-01.** The daemon owns networking, lifecycle decisions and durable state. CLI, TUI and desktop
use the shared client and typed API. Changes preserve daemon-side authorization, enrolled peer
pins, network/channel binding, revocation, and ownership checks before privileged mutation.

**SAFE-02.** Reconcile with the latest candidate before implementation. Existing BR-01 trailing
reads, BR-04 complete-token redaction, BR-02 bridge reobservation, and BR-06 strict client leave
remain required regression coverage. Use the later accepted exceptions for a missing host device
or absent adapter when evaluating client leave.

**SAFE-03.** The December 12 maintainer decision accepts whole-device disconnect between a leaving
host and each client proven attached to its owned bridge. Other devices and links to third
devices remain protected. Carry that scope consistently into requirements and tests.
[Decision and rationale](CR-F5-REMOVAL-CLEANUP.md)

**SAFE-04.** Keep production join default-off until its own documented acceptance and maintainer
decision. Routed topology, Internet sharing, broad support declarations and unrelated product
features retain their original gates. These fixes provide evidence for the paths they exercise.

**SAFE-05.** Automated reproductions use temporary stores, private brokers, fake services and
loopback as applicable. Physical and installed-system experiments use a designated isolated
environment. Record exact source, commands, versions and outcomes. Preserve original dated
observations and explicitly track remaining equipment-dependent work.

## C-01 requirements for recoverable advertisement lifecycle

**ADV-01.** A repair must be able to resume after any completed advertisement cleanup step.
Distinguish BlueZ registration from the exported local D-Bus object sufficiently to handle either
being absent. Stopping a proven absent advertisement must either succeed idempotently or be
skipped using valid lifecycle state. A failed registration must leave a state that permits another
registration on a later repair pass.

**ADV-02.** Preserve meaningful errors and ownership boundaries. An absent interface that this
lifecycle has already removed is a completed cleanup case. A transport failure, inaccessible
service, ambiguous ownership, or failed cleanup of a still-present object requires its own
failure outcome. Preserve enough state to retry those failures. Handle the supported zbus error
representations explicitly where relevant.

**ADV-03.** Health reflects serving readiness. A registered NAP with an absent advertisement remains
an incomplete host. Once the backend accepts registration again, an ordinary running check must
restore discovery without restarting the daemon, duplicating resources, or disturbing unrelated
profiles and addresses. Preserve completed NAP work where valid under the current BlueZ owner and
adapter observation.

**ADV-04.** Validate the actual backend contract. Test through the production advertisement
lifecycle on a private broker with a stand-in BlueZ, including local object export/removal. The
test must exercise a rejected registration followed by a successful repair with the same daemon
runtime and inspect the resulting public health or repair outcome. Pure helper tests supplement
this boundary test.

| Scenario | Required observation |
| --- | --- |
| Same owner and adapter, NAP restored, first advertisement rejected | Host stays incomplete and pending repair survives. |
| Next repair sees NAP present and local advertisement object absent | Cleanup permits progress and registration is attempted again. |
| Several registration failures before success | Each attempt remains retryable, with no duplicate exported object or registration. |
| BlueZ owner changes during recovery | Obsolete owner state is retired and only the current supported lifecycle is acted on. |
| Stop repeated after cleanup, including failed registration cleanup | Already absent local interface causes no permanent repair failure. |
| Backend unavailable or actual cleanup fails | Useful failure, retained retry state and no fabricated Healthy status. |
| Successful repair followed by an unchanged sample | Exactly one valid advertisement remains and redundant work is bounded. |

Software acceptance requires the private-broker regression to fail on the reviewed code for C-01
and pass on the correction. Physical discovery after recovery remains a separately recorded part
of BR-03 and P13 qualification.

## C-02 requirements for transactional host closure

**CLOSE-01.** Define the point at which a host is committed to closing its network. A terminal
`NetworkClosed` accepted by a client must agree with that host outcome. A leave that fails while
the network remains hosted or is restored must leave clients able to recover automatically under
their normal bounded policy, with an accurate visible reason. Repair must not depend on every
client manually retrying or forgetting membership after a failed host leave.

**CLOSE-02.** Select and document a concrete transaction design before changing the wire or
persistence. Show how it covers preparation, durable outcome, notification, teardown, partial
failure, rollback or continued cleanup, and daemon restart. The design may coordinate terminal
notification with a durable closure decision while transport is available, or introduce a
reversible closing phase with a bounded recovery rule. Its failure cases must satisfy CLOSE-01.
Simply moving the current terminal send later than all link teardown loses the successful P7-006
notification path and does not meet its delivery criterion.

**CLOSE-03.** Preserve the durable-state contract. A failure before a committed closure retains
recoverable membership, ownership proof and the correct host intent. If the chosen design commits
closure before every resource is removed, record that intent durably and make startup/maintenance
continue cleanup safely. Define the returned operation outcome and visible state for partial
cleanup. Prevent a restart from restoring a host whose closure has already been committed.
Qualify any state-format migration and retain compatibility with existing v3 host/client records.

**CLOSE-04.** Coordinate worker, listener, sessions and API state through one network transition.
An announcement request, delayed handshake, timed-out send or aborted wait cannot close a later
network's sessions. Handle concurrent leave/create/reconcile activity with existing transition
ownership or an equally bounded mechanism. Scope any pending closure state to the relevant
network and generation. Cancellation or failure must settle outstanding work consistently.

**CLOSE-05.** Keep notification best effort within defined bounds. A slow or unreachable peer
cannot hold leave indefinitely or force replay of a possibly delivered mutation. Preserve the
successful compatible-peer P7-006 result when delivery succeeds. A peer that misses the message
follows the documented bounded loss policy. Maintain clear distinctions between notification
completion, transport delivery and the host's durable closure outcome.

**CLOSE-06.** Preserve authentication and client membership rules. Only the pinned host's verified
session can induce the client closure state. The peer message leaves membership under local user
control. Ordinary loss still reconnects, revocation still refuses access, explicit retry and
leave remain usable, and a client-originated terminal message affects only its own host session.
If a new message, state, or compatibility rule is needed, update the relevant protocol and threat
model before enabling it. Record mixed-version behavior for current and older peers.

**CLOSE-07.** Exercise the real service transaction and client consumer together. Invoke the
authorized daemon request path with a private authority and broker, use deterministic runtime and
persistence failures, and observe a real pinned loopback session or existing equivalent transport
fixture. Assert durable host state, retained resources, session/client reconnect state, and the
typed snapshot shown to frontends. Retain lower-level protocol and worker coverage.

| Scenario | Required observation |
| --- | --- |
| Host ownership or runtime teardown refuses leave | Host outcome and client recovery agree, and retry remains possible. |
| Membership save fails and hosting is restored | Client automatically returns to the host or keeps a bounded recovery path. |
| Membership save fails and restoration also fails | Durable intent and public partial-failure state remain accurate and recoverable. |
| Notification succeeds but a later phase fails | No terminal closed-network state contradicts a retained/restored host. |
| Notification times out, write fails, or peer vanishes | Leave stays bounded and state/proof follow the chosen transaction outcome. |
| Leave is cancelled or daemon restarts at a phase boundary | No delayed closure reaches a replacement network and recovery follows durable intent. |
| Successful host leave with compatible joined clients | Reachable clients receive the committed closure outcome and stop redialing, keeping membership for local leave. |
| No clients, repeat leave, and ordinary session loss | Idempotent bounded leave and existing normal reconnect behavior. |

Software acceptance requires a sensitive regression for notification followed by failed leave,
covering both teardown refusal and persistence failure. Existing successful delivery and adverse
authentication tests must pass. Rerun affected physical/installed-system cases on the corrected
candidate, with software and hardware outcomes recorded separately.

## C-03 requirements for current and historical documentation

**DOC-01.** Give the consolidated documents an explicit role and an unambiguous current source
baseline. Identify which existing register owns detailed completion status. A current summary must
link to dated decisions and evidence. An archived snapshot must identify the place to read current
status. Preserve stable original task and finding IDs.

**DOC-02.** Reconcile implemented corrections and remaining evidence. BR-01 and BR-04 have current
software fixes. BR-02 includes bridge ownership checks and the accepted same-peer disconnect
decision. BR-06 includes strict leave and the later missing-device/no-adapter decision. C-01
remains a defect in the BR-03 recovery boundary. Document remaining test-composition or physical
requirements explicitly instead of presenting every earlier checkbox as unfinished code.

**DOC-03.** Include all current original task IDs in the consolidated cross-reference, including
P6-011 and P7-006, and reconcile all referenced subtasks and parent acceptance. P6-011 has rig
evidence and an open automated end-to-end composition test. P7-006 has a successful delivery and
rig result, with C-02 adding adverse transaction requirements. Keep that distinction traceable.

**DOC-04.** Describe the actual current control vocabulary and its accepted compatibility
behavior, authorization, closure state and local membership rule. After C-02 changes, reconcile
SPEC, protocol, threat model, CLI/TUI/desktop guidance and relevant lifecycle design records.
Describe the accepted same-peer profile effects consistently and retain third-device protection.

**DOC-05.** Reconcile package wording, permissions advice, Part A/B summaries and evidence links.
Carry scoped December 12 observations forward. Keep the repository unsafe-Rust/BNEP exception
discrepancy visible until resolved at its source. Documentation reconciliation can record an open
policy issue with its owner and scope. It cannot silently establish an exception or reclassify
physical tests as passed.

**DOC-06.** Use repository-maintained evidence for the new fixes. Record source SHA, relevant
commands and counts, CI result, package hashes where packages are qualified, and remaining limits.
Remove dependence on temporary review artifacts for future reproduction. Verify local links,
anchors, requirement-to-task mappings, and original-task inventory after final implementation.

## Validation, qualification and closeout

**VERIFY-01.** Reproductions must demonstrate the reported failure before correction. Use a
reviewed baseline checkout or a deliberate restoration of the defect. Record the failing assertion
and cause. A fixture that makes cleanup unconditionally succeed or bypasses the service leave
does not establish the affected boundary.

**VERIFY-02.** Validate the candidate with pinned Rust 1.95.0 and Node 26.13.0/npm 11.20.0. Run
formatting, locked workspace check, strict all-target Clippy, workspace tests, experimental-join
tests, affected private-broker and frontend checks, package builds and isolated lifecycle/migration
checks appropriate to the changed behavior. Inspect CI for the exact candidate and explain any
unexecuted required check. The [development guide](DEVELOPMENT.md) and
[workflow](../.github/workflows/ci.yml) supply existing commands and isolated fixtures.

**VERIFY-03.** Physical qualification records include build/source hashes, machines/controllers,
firmware/driver, distribution/kernel, BlueZ/backend/systemd versions, topology, path isolation,
commands, expected and observed results, failures, recovery and foreign-state comparisons. A
designated rig must verify discovery after repaired hosting and successful notification/leave.
Use an isolated test system for injected persistent failure where practical. Carry unrun physical
variants into the [hardware tracker](HARDWARE_ACCEPTANCE_BACKLOG.md).

**VERIFY-04.** Close a software finding only after its behavioral criteria and sensitive
regressions pass. Close documentation work after current-source comparison and local-link/task
inventory validation. Required physical and installed acceptance keep their original parent gates
open until evidenced. Record software completion separately when equipment-dependent work remains.

## Requirement and task mapping

| Requirements | Implementation and acceptance owner |
| --- | --- |
| SAFE-01 through SAFE-05 | CCR-BASE and every affected implementation task |
| ADV-01 through ADV-04 | C-01 and CCR-INTEGRATION |
| CLOSE-01 through CLOSE-07 | C-02 and CCR-INTEGRATION |
| DOC-01 through DOC-06 | C-03 |
| VERIFY-01 | CCR-BASE and CCR-INTEGRATION |
| VERIFY-02 | CCR-VALIDATE |
| VERIFY-03 | CCR-QUALIFY |
| VERIFY-04 | CCR-CLOSEOUT |
