# BlueRoute TODO

*Redacted 2026-12-13: test-host names are replaced by `test-node-1` and `test-node-2`, and hardware addresses by `MAC-1` to `MAC-4` (one label per address, the same in every document). The evidence is otherwise as recorded.*

**Project:** BlueRoute  
**Repository:** `ekkus93/blueroute`  
**Companion specification:** `docs/SPEC.md`  

This file is the implementation backlog for BlueRoute. Task IDs are intended to remain stable so individual units of work can be referenced in issues, commits, pull requests, and development sessions.

## Conventions

- `[ ]` not started
- `[-]` in progress
- `[x]` complete
- `[!]` blocked
- The **Current task status** table is authoritative for task-level state.
- Subtask checkboxes record implementation progress. A task can remain `[-]` after all implementation subtasks are `[x]` when acceptance criteria are still outstanding.
- A task is complete only when its acceptance criteria are satisfied. Software tests do not prove physical Bluetooth behavior.
- Status notes use **NOT STARTED**, **IN PROGRESS**, **SOFTWARE COMPLETE**, **HARDWARE DEFERRED**, **COMPLETE**, or **BLOCKED** in addition to the existing checkbox syntax. Tasks with required physical acceptance cannot be `[x]` based only on CI.
- Hardware-dependent tasks must record the computer/adapter, Linux distribution, kernel, BlueZ, network-backend versions, and evidence collected.
- Do not claim physical Bluetooth behavior from CI-only tests.
- Do not generalize one adapter's limitations into a global BlueRoute limit.
- Keep architectural invariants in `docs/SPEC.md` intact unless the specification is deliberately revised first.

## Software-first development policy (2026-10-13)

**User decision:** Defer all *new* physical/multi-computer Bluetooth qualification. Continue software implementation, static checks, tests and simulated networking without waiting for equipment. Preserve existing hardware evidence exactly as recorded; don't reclassify prior results or extrapolate them to later features. Physical acceptance remains required before the first useful end-to-end milestone, hardware support claims, or v1 release.

**Execution authority:** Follow [Current dependency-first execution order](#current-dependency-first-execution-order) below rather than strictly increasing task numbers. Preserve task IDs, acceptance conditions and security invariants in `docs/SPEC.md`. **P7-001..P7-004 must precede production P6-004 completion**; never bypass authenticated NodeId/NetworkId verification to make simulated join succeed.

**Ralph Loop procedure — at startup and after every successful merge:**

1. Read the current `master` TODO, `docs/HARDWARE_ACCEPTANCE_BACKLOG.md`, exact head, relevant active branches/PRs and CI through Ralph Bridge exclusively; never use the default GitHub tool. Reconcile already-written work before implementing more.
2. Prioritize reviewing and qualifying existing [PR #41](https://github.com/ekkus93/blueroute/pull/41). Avoid per-task branches/PRs; use small, cohesive direct-to-`master` commits when repository permissions allow. Never bypass branch protection.
3. Validate against the exact commit: format, Clippy, unit/protocol tests, fake BlueZ/NetworkManager, real-broker daemon tests, negative-authentication tests and simulated Linux network namespaces/veth when runner privileges permit. Offer unprivileged deterministic substitutes in CI. Use fault injection for restart/loss/rollback; virtual Ethernet cannot prove Bluetooth radio operation.
4. Diagnose ordinary CI failures and continue useful tasks during bounded CI waits; a timeout, lint failure or transient error does not itself require user help.
5. When code and software tests pass but the task's actual physical criteria remain, record **SOFTWARE COMPLETE / HARDWARE DEFERRED** with commit, CI, test plan and evidence needs in the backlog. Leave the original hardware-dependent acceptance checklist unchecked and continue to the next software task. Do not call the task fully COMPLETE or claim that physical PAN/throughput/multi-hop worked.
6. Stop only for a real decision, authorization, credential, hardware-dependent *final acceptance*, or exhaustion of implementable software tasks. The deliberate physical deferral alone must never block independent development.

**Separate acceptance tracker:** [HARDWARE_ACCEPTANCE_BACKLOG.md](HARDWARE_ACCEPTANCE_BACKLOG.md).

## Current task status

**Status date:** 2026-10-16 (P7-004 pending TCP teardown and regressed-clock failure cleanup qualified at `98d2c8f743bbad26bf99c253270868ac49330037`, [exact-head CI 38758360123](https://github.com/ekkus93/blueroute/actions/runs/38758360123) passed; mutual-TLS identity and active-session helpers were committed at `84f05a6` and pass the locked workspace checks, while independent enrollment UX, PAN/runtime lifecycle integration and P6-004 JoinNetwork remain OPEN; physical acceptance DEFERRED.)

**Superseded summaries and code-review remediation (2026-11-13):** the status date above and some
row summaries below predate later work and are kept as history. Where they disagree, the dated
notes later in this file, [SPEC.md](SPEC.md) ("Current implementation status and boundaries") and
the evidence linked here are current. In particular the P6-004, P7-003 and P7-004 rows predate the
implemented join path (behind the closed gate), the host's pinned listener and typed enrollment on
both sides, and the P15-003 row predates the real desktop application (`blueroute-desktop`). The
code-review findings F1–F8 are tracked in [CODE_REVIEW_REMEDIATION_TODO.md](CODE_REVIEW_REMEDIATION_TODO.md)
with evidence in [CODE_REVIEW_REMEDIATION_EVIDENCE.md](CODE_REVIEW_REMEDIATION_EVIDENCE.md). That
backlog is not a second P0–P19 status table: a remediation fix does not close an original task
whose physical or product acceptance remains open. Affected tasks carry a "Code review" note.
A follow-up review (2026-11-13) reproduced four further defects in that remediation (publication
blocked by slow sampling, owner loss during event validation, phantom segment members, and
removal cleanup reporting success with a client link unresolved); they are tracked and evidenced
in [CODE_REVIEW_FOLLOWUP_TODO.md](CODE_REVIEW_FOLLOWUP_TODO.md), which is the current status
authority for that work. No original checkbox changes because of it. A lifecycle review
(2026-11-14) then found two more defects in the follow-up: a daemon that gave its name away and
took it back could deliver an obsolete event, and removal cleanup treated an active membership
with an unknown role as host-only. They are tracked in
[CODE_REVIEW_LIFECYCLE_TODO.md](CODE_REVIEW_LIFECYCLE_TODO.md), again without changing original
checkboxes. A further review (2026-11-14) found that subscriptions could stall behind their own
full queues and that the documented manual recovery of an unknown role left a client record
behind; [CODE_REVIEW_QUEUE_RECOVERY_TODO.md](CODE_REVIEW_QUEUE_RECOVERY_TODO.md) is the current
authority for those (RLC-01/02).

| Task | Status | Current state |
| --- | --- | --- |
| P0-001 | `[x]` | Workspace structure is complete and `cargo check --workspace --locked` is green on `master`. |
| P0-002 | `[-]` | Toolchain/development policy documented; clean supported Debian validation pending. |
| P0-003 | `[x]` | Rust formatting/lint policy is configured; `cargo fmt --all -- --check` and locked Clippy with `-D warnings` are green on `master`. |
| P0-004 | `[x]` | CI runs on pull requests and `master`; formatting failure was previously demonstrated, and a deliberately failing *ignored* Rust integration test is now verified as a failure signal by the live CI workflow ([exact-head CI 39920496143](https://github.com/ekkus93/blueroute/actions/runs/39920496143) passed at `0706756c`). Frontend-specific checks remain pending frontend introduction. *(2026-12-13, CCR-R3-05: superseded. The `desktop-frontend` CI job has run the frontend checks since 2026-11-12, and every box and acceptance line is met.)* |
| P0-005 | `[x]` | Development documentation complete. |
| P1-001..P1-007 | `[-]` | **PARTIAL (2026-12-11, one two-machine rig):** the inventory, basic stability, manual PAN connectivity, the NetworkManager/BlueZ boundary ([P1-004 ADR](P1-004-PAN-BOUNDARY-ADR.md)) and the single-link baseline are recorded with linked results ([rig reports](platforms/RIG-2026-12-11.md)). Still open: a Dell Chromebook 3100 fixture, a reboot test, traffic with Wi-Fi off, distance, and every multi-client limit. One pair of adapters is not a general claim. |
| P1-008 | `[x]` | Capability-matrix format complete. |
| P1-009 | `[ ]` | **HARDWARE DEFERRED** pending a materially different Bluetooth controller/system class. |
| P2-001..P2-008 | `[x]` | Domain implementation and tests are complete; the full locked workspace test suite is green on `master`. **Code review (2026-11-13):** CR-F3 (P2-005): graph reinsertion/rebinding consistency fixed at `4583c6e`. |
| P3-001 | `[x]` | Versioned hardware-agnostic configuration schema and validation are implemented and green in CI. |
| P3-002 | `[x]` | Stable node identity generation/persistence is wired into daemon startup; owner-only storage and restart recovery tests are green in CI. |
| P3-003 | `[x]` | Durable known-network and peer membership/trust state persists through restart; forget/cleanup and corruption handling are tested and green in CI. All-zero network and peer identities now fail closed on both persistence and load ([exact-head CI 39447633725](https://github.com/ekkus93/blueroute/actions/runs/39447633725) at `f3c76cf`). |
| P3-004 | `[x]` | Membership persistence uses an explicit v2 schema with tested in-place v1 migration; unsupported old/future schemas fail closed without rewriting state. |
| P3-005 | `[x]` | Persistent-secret policy, redacting secret wrapper, and restrictive Linux secret storage are implemented with permission/redaction tests. |
| P4-001 | `[x]` | Backend-neutral adapter boundaries and fake-backend tests are implemented and green in CI. |
| P4-002 | `[x]` | Direct system-D-Bus BlueZ service/adapter discovery, Powered-state mapping, and adapter-change subscriptions are implemented and green in locked CI; physical-controller validation remains in P1. |
| P4-003 | `[x]` | BlueZ discovery lifecycle, Device1 mapping, peer events, and real nearby-Linux-node hardware acceptance are complete; `test-node-1` was observed through the Rust adapter. |
| P4-004 | `[x]` | BlueZ pairing/trust, Rust-controlled Agent1 callbacks, typed rejection/timeout handling, and real two-node Rust-controlled hardware acceptance are complete. |
| P4-005 | `[x]` | BlueZ Network1 PANU connect/interface mapping (including udev rename reconciliation), bounded connect timeout/cancellation, loss observation, idempotent disconnect, and real two-node PANU data-plane hardware acceptance are complete. |
| P4-006 | `[x]` | BlueZ NetworkServer1 NAP registration, client attach/detach observation, ownership-aware idempotent cleanup, typed capability failures, and real two-node Rust NAP/PANU data-plane hardware acceptance are complete. |
| P4-007 | `[x]` | Direct NetworkManager system-D-Bus backend, bounded state observation, explicit ownership, BlueRoute-owned bridge/address lifecycle, fail-closed cross-owner handling, and real Debian 13 hardware acceptance are complete. |
| P4-008 | `[x]` | NetworkManager route inspection/add-update-remove, ownership enforcement, fresh-backend reconciliation, idempotent cleanup, foreign/default-route preservation, and live Debian 13 kernel-route hardware acceptance are complete. |
| P4-009 | `[x]` | Node-global IPv4 forwarding control, boot-local ownership lease, fresh-backend reconciliation, idempotent release, foreign forwarding preservation, NAT/firewall separation, and live kernel hardware acceptance are complete. |
| P4-010 | `[x]` | Read-only system capability reporting, support classification, runtime diagnostics, and live Debian hardware acceptance are complete. |
| P4-011 | `[x]` | Reusable fake-backend contract tests, NetworkManager trait conformance, and core/topology architecture guards are implemented and green in CI. |
| P5-001 | `[x]` | Versioned local API contract and real-broker client enforcement are complete; incompatible daemon replacement is rejected before normal commands. |
| P5-002 | `[x]` | Shared command/response types now have deterministic validated JSON serialization, comprehensive round-trip tests, and fail-closed malformed-payload coverage. |
| P5-003 | `[x]` | Event model and deterministic structural tests are implemented and green in CI. |
| P5-004 | `[x]` | Versioned daemon D-Bus service ownership, status/capability queries, fail-closed request decoding, typed event signaling, and real broker-level CI acceptance are complete. |
| P5-005 | `[x]` | Shared system-D-Bus client, mandatory version gating, typed requests/events, bounded reconnect, and real-broker restart/incompatibility acceptance are complete. **Code review (2026-11-13):** CR-F8: owner-bound version check and command delivery (`b3ba0bd`); CR-F2: idle owner loss ends subscriptions (`e283b4e`). **Correction (2026-11-16, RQR-01):** the bounded-reconnect claim did not hold for a held or late owner-lookup/Version reply; `reconnect(timeout)` now bounds the whole operation. **Correction (2026-11-16, RRC-01):** an expired reconnect could still send one read-only Version call after resuming; it now checks the deadline before advancing and before each dispatch. Current authority: [CODE_REVIEW_RECONNECT_DISPATCH_TODO.md](CODE_REVIEW_RECONNECT_DISPATCH_TODO.md) (earlier: [CODE_REVIEW_RECONNECT_TODO.md](CODE_REVIEW_RECONNECT_TODO.md)). |
| P5-006 | `[x]` | System-level systemd service packaging, D-Bus name ownership, bounded restart policy, journald integration, boot activation, and GUI-logout independence are proven on Debian 13 hardware. |
| P5-007 | `[x]` | Least-privilege D-Bus/PolicyKit authorization is implemented and live Debian acceptance proves unprivileged read-only inspection plus fail-closed unauthorized mutation denial. |
| P6-001 | `[x]` | CreateNetwork establishes durable member state, a deterministic BlueRoute-owned NetworkManager bridge/address, a live BlueZ NAP, and real PANU attachment on physical hardware. **Code review (2026-11-13):** CR-F4: hosting checks the latest capability observation (`6025bbf`); adapter-reset hardware acceptance stays open. |
| P6-002 | `[x]` | Hosted networks advertise the full logical `NetworkId` through BlueZ LE manufacturer data; `test-node-2` discovered the exact `test-node-1` network without manual MAC entry, with discovery metadata explicitly non-authoritative for security. |
| P6-003 | `[x]` | Explicit BlueRoute peer approval/revocation is PolicyKit-gated and durable; live acceptance persisted `test-node-2` as trusted but non-member, proved idempotent reapproval, and removed the approval without disturbing network state. |
| P6-004 | `[-]` | **IN PROGRESS**: transaction coordinator, rollback and PolicyKit authorization are merged. Production join preflight intentionally fails closed pending P7 authenticated control sessions, PANU/control wiring, and physical end-to-end acceptance. **Code review (2026-11-13):** Superseded summary: production wiring is implemented in software behind the closed `experimental-join` gate; no hardware join yet. |
| P6-005 | `[x]` | **COMPLETE** in `master` at `c2db781`. Deterministic RFC1918 subnet, live conflict detection, NAP/PANU addresses, cleanup and two real NetworkManager apply/remove cycles; see `docs/P6-005-HARDWARE-EVIDENCE-2026-09-02.md`. |
| P6-006 | `[-]` | **SOFTWARE COMPLETE / HARDWARE DEFERRED:** Existing PR #41 acceptance tooling (host/client probes, kernel-address helper, standard socket transfer tests and runbook) was reconciled directly onto `master` at `eca4a3bed8d29d484f8ac35b46601580fbe3cea6` ([CI 38688388357](https://github.com/ekkus93/blueroute/actions/runs/38688388357) passed). Mock TCP/UDP tests passed [CI 38689429987](https://github.com/ekkus93/blueroute/actions/runs/38689429987), localhost socket tests [CI 38689620724](https://github.com/ekkus93/blueroute/actions/runs/38689620724), and adversarial UDP source-isolation checks [CI 38690957388](https://github.com/ekkus93/blueroute/actions/runs/38690957388). [PR #41](https://github.com/ekkus93/blueroute/pull/41) remains open but stale and conflicting; its software changes are on master, with later fixes not present on the PR branch. Physical ping/SSH/TCP/UDP/DNS/cleanup and Wi-Fi isolation remain deferred; production JoinNetwork stays fail-closed. |
| P6-007 | `[-]` | **SOFTWARE PARTIAL:** Conservative, sourced NAP client capacity/admission planning rejects unknown/zero limits, unavailable adapters/NAP roles, duplicate/invalid observed identities and over-capacity; it permits idempotent re-admission of a current peer at the ceiling. Five deterministic tests passed [CI 39064441580](https://github.com/ekkus93/blueroute/actions/runs/39064441580) at `42cede7`. Human-readable policy-ceiling/provenance diagnostics (not live client counts) passed [CI 39064822988](https://github.com/ekkus93/blueroute/actions/runs/39064822988) at `c29f097`; channel-bound NAP control-owner retention across TLS loss passed [CI 39088779662](https://github.com/ekkus93/blueroute/actions/runs/39088779662) at `2251855`; network/peer/TLS-generation-scoped observed detach callbacks and cross-peer regression passed [CI 39090592243](https://github.com/ekkus93/blueroute/actions/runs/39090592243) at `7324f11` (software-only); active authenticated PAN client observations, production daemon attachment ownership, concurrent real traffic and physical adapter count acceptance remain OPEN. |
| P6-008 | `[-]` | **SOFTWARE COMPLETE / HARDWARE DEFERRED:** `blueroute network leave` tears down the actively owned local-host NAP/advertisement/bridge/address, clears local/peer member flags only after cleanup, and retains trust. After a restart with no retained host runtime it removes only this network's owned NetworkManager state. Observation-based joined-client leave exists behind the closed join gate. Physical leave acceptance remains open. |
| P6-009 | `[-]` | **SOFTWARE PARTIAL:** daemon startup reloads durable local-host membership, re-observes owned NetworkManager addresses and interface-scoped active prefixes, and reasserts the host runtime idempotently. Unknown/foreign prefix conflicts still block restore. Joined-client role, leave and background reconnect with retry are implemented in software behind the closed join gate (design S1–S5c), and the S6 hardware checklist is written but not run. Live service-restart handling while the daemon keeps running remains open (P6-010/P13). |
| P6-010 | `[-]` | **SOFTWARE COMPLETE / HARDWARE DEFERRED (joined-client side):** an established client watches its supervised control session and runs a fresh bounded reconnect when it ends by itself; health shows `Reconnecting`, returns on success, or `gave_up` waits for the user. Behind the closed join gate; range-loss acceptance on hardware remains open. |
| P7-001 | `[x]` | **SOFTWARE COMPLETE:** transport/authentication ADR selects control TCP-over-PAN and explicitly pinned mutual TLS 1.3; commit `84f05a6` implements foundational TLS helpers. Live runtime integration and enrollment UX remain P7-003/004 prerequisites before production join. |
| P7-002 | `[x]` | **SOFTWARE COMPLETE**: strict bounded frame codec/replay tracker; [CI 38397384422](https://github.com/ekkus93/blueroute/actions/runs/38397384422) passed at `63e8cf7`. It does not perform peer authentication. |
| P7-003 | `[-]` | **SOFTWARE COMPLETE / HARDWARE DEFERRED (2026-12-13):** typed key enrollment on both sides, pinned mutual TLS 1.3 and the exporter-bound Hello run in the live daemon; join, wrong-key refusal and revocation passed on one rig pair with hardware-test builds; other adapters, multiple clients and production join remain open. **Earlier summary:** typed validated claims, fail-closed key pins, owner-only enrollment records and durable approval checks are implemented. Commit `84f05a6` adds actual TLS certificate/key verification, TLS 1.3 mutual authentication, exporter-bound Hello/HelloAck and pin-gated stream helpers. Commit `f88e1f3` adds an unauthenticated candidate-certificate display/exchange primitive that requires a separately confirmed matching fingerprint before it can become a TLS trust input. The user enrollment UX/ceremony and integration with the live daemon transport remain open; no production join is enabled. **Code review (2026-11-13):** Superseded summary: typed enrollment exists on both sides (`EnrollPeerKey`, `RecordJoinHost`); hardware acceptance open. |
| P7-004 | `[-]` | **SOFTWARE COMPLETE / HARDWARE DEFERRED (2026-12-14):** authenticated sessions run on both sides of the live daemon, and restart reconnection and link-loss recovery passed on one rig pair; a deterministic test shows 53 repeated reconnects leak no sessions, threads or files (`reconnect_leaks.rs`); repeated reconnects over a real Bluetooth link are not yet measured. **Earlier summary:** bounded peer registry/stale-event isolation and bounded exponential reconnect policy passed exact-head [CI 38444858686](https://github.com/ekkus93/blueroute/actions/runs/38444858686) at `c688f799`. Duplicate loss notifications and repeated reconnect-state wakeups are now idempotent ([CI 38481440066](https://github.com/ekkus93/blueroute/actions/runs/38481440066) at `dd5c71cf`). Raw TCP frame I/O now has absolute whole-frame read/write deadlines, timeout restoration, and slow-peer/expired-deadline tests ([CI 38495495929](https://github.com/ekkus93/blueroute/actions/runs/38495495929) at `fa6d9590`). Commit `84f05a6` adds pinned TLS 1.3, channel-bound Hello and pin-gated active-session helpers, but these are not wired to PAN socket discovery or daemon lifecycle. A bounded per-peer reconnect attempt scheduler now deduplicates loss/wakeups, enforces retry exhaustion and stale-generation isolation ([CI 38496100665](https://github.com/ekkus93/blueroute/actions/runs/38496100665) at `52b873e7`). Absolute-deadline framed I/O now rejects even a final read/write completion delivered after the budget expires; deterministic late-adapter tests passed [CI 38552983944](https://github.com/ekkus93/blueroute/actions/runs/38552983944) at `6ef8ab84`. A bounded symmetric Hello/HelloAck exchange now uses deadline-aware transport I/O and rejects mismatched peer/network/session, challenge reflection, invalid acknowledgements, truncated streams and expired deadlines; [exact-head CI 38552212141](https://github.com/ekkus93/blueroute/actions/runs/38552212141) passed at `eaf5c0a2`. This historical paragraph records a **claims-only** exchange; commit `84f05a6` additionally tests Hello on an authenticated stream. [CI 38552630252](https://github.com/ekkus93/blueroute/actions/runs/38552630252) passed at `0ee2accb` for the original simulation. **Code review (2026-11-13):** Superseded summary: the host listener and the joiner supervised session are wired in software; hardware acceptance open. |

**P7-004 pending-bind cancellation teardown (software only, 2026-10-23):** The daemon control worker now checks its stop request *immediately after* a pending guarded NAP bind returns and before any subsequent durable ownership observation, session supervision, TLS admission or listener retention. A deterministic real-loopback/fake-backend regression pauses an already-bound socket, requests cancellation, releases the bind, then asserts the TCP port can be rebound and the backend received **zero** additional endpoint observations. Source `8265fd48e9f711ff111155a6d4c4b7d5612971a4`; [exact-head CI 39919568152](https://github.com/ekkus93/blueroute/actions/runs/39919568152) **passed** (format, locked build, Clippy, Rust tests and integrations). See [cancelled bind evidence](P7-004-CANCELLED-BIND-EVIDENCE-2026-10-23.md). This verifies only cancellation of an in-flight *bind* once the backend returns; blocked backend calls/TLS reads are not forcibly interrupted, real outbound PANU reconnect and independently verified enrollment are still missing, and physical Bluetooth/production JoinNetwork remain OPEN/DEFERRED. P7-003/P7-004/P6-004 stay IN PROGRESS.

**P7-004 post-bind durable network-switch revalidation (software only, 2026-10-22):** The running daemon now reloads durable local-host membership immediately *after* a guarded NAP TCP bind, retaining the new listener only if the bound network still equals the freshly persisted network. A deterministic fake-NAP/real-loopback regression switches the host network during the bind callback, requires the old socket to close, then proves fresh matching durable membership allows a replacement. Source `a0b423e3`, rustfmt correction `58f1446647961b3e69d263c659043897629969d1`; [exact-head CI 39911578707](https://github.com/ekkus93/blueroute/actions/runs/39911578707) **passed** (format, Clippy, locked workspace, tests and daemon integration). This only narrows a host-ownership TOCTOU window; user-verified key enrollment, real PANU transport/reconnect, production JoinNetwork and physical Bluetooth acceptance remain OPEN/DEFERRED. P7-003/P7-004/P6-004 stay IN PROGRESS.

**P7-004 daemon-owned bounded Heartbeat/Goodbye supervision (software only, 2026-10-22):** The running daemon now owns a guarded NAP control listener and up to 32 registered mutual-TLS sessions, polls each authenticated peer with a bounded 10 ms read slice, processes replay-checked inbound Heartbeat/Goodbye/EOF, maintains per-generation 30-second idle deadlines, and sends authorized Heartbeat every 5 seconds with a 100 ms write budget. A full-idle-budget socket timeout is now terminal even when elapsed milliseconds round down; short polling slices remain nonterminal. Worker formatting landed at `469b8f5545163aa0a95e275bb45f52373ea93641`; the timing regression at that head failed [CI 39870661020](https://github.com/ekkus93/blueroute/actions/runs/39870661020), fixed at `acd96713ac9ff230b9f6270bb3549e620b29aefc` with [exact-head CI 39871306504](https://github.com/ekkus93/blueroute/actions/runs/39871306504) **passed**. Evidence reconciled at `b0bc88e89c939658fb7e889ce4f821a4395e3115`, [CI 39871609948](https://github.com/ekkus93/blueroute/actions/runs/39871609948) **passed**. See `docs/P7-004-DAEMON-CONTROL-WORKER-EVIDENCE-2026-10-22.md`. This is software-only; independent key enrollment, full daemon lifecycle/reconnect fault injection, production PANU/JoinNetwork and physical two-node acceptance remain OPEN. **P7-004/P7-003/P6-004 stay IN PROGRESS; hardware acceptance DEFERRED.**



**P7-004 daemon worker cancellation ownership (software only, 2026-10-22):** The production daemon now retains a `DaemonControlWorker` RAII owner with an atomic cancellation request and wakeable parked poll/rebind intervals. Dropping the owner signals cancellation without blocking the async D-Bus executor; explicit `shutdown()` also joins the worker, whose loop retires its registered TLS owners and guarded listener. The loop checks cancellation before authenticated peer I/O and before accepting new candidates; two deterministic thread tests exercise wake-on-shutdown and nonjoining drop. Source `89ca005cc73f02161703fb4d7b0385c95f207c77`, formatting fix `5a2a9a2885cb55e9f111d569c7f8f40869f11ee2`, [exact-head CI 39877640079](https://github.com/ekkus93/blueroute/actions/runs/39877640079) **passed**. This does not guarantee immediate cancellation of an already-blocking TLS handshake/backend observation, and is not a running-daemon restart or physical PAN test. P7-004/P7-003/P6-004 remain **IN PROGRESS**, hardware acceptance **DEFERRED**.

**P7-004 post-accept durable corruption TOCTOU regression (software only, 2026-10-21 UTC):** A deterministic loopback probe corrupts persistent NAP membership *during the second guarded backend observation*, after a pending TCP candidate has been accepted. The listener must return a persistence error, close the untrusted socket, permanently retire itself, skip any additional backend call, and preserve the corrupted file without silently repairing it. Implemented at `4dd6f44e43e5e2284c1380afd16691c96acd7376`, rustfmt corrected at `2b2b9f5ca99e93ee0282c9f781c1de8a4d2b6a69`; [exact-head CI 39560630992](https://github.com/ekkus93/blueroute/actions/runs/39560630992) **passed**. Software-only defense-in-depth; not independent enrollment, daemon-run PAN/TLS supervision, production JoinNetwork, or Bluetooth physical acceptance. P7-003/P7-004/P6-004 stay open and hardware acceptance deferred.

**P7-004 corrupt durable membership listener rejection (software only, 2026-10-21 UTC):** The queued unauthenticated TCP candidate is closed and the listener retired when owner-only durable NAP membership has an unsupported schema, malformed header, or invalid UTF-8. The backend is not queried and corrupt bytes are not silently repaired; a retired listener cannot be reused. Regression introduced at `b3f9fc974993f0b1f78a0666f19d63b2e23def0b`, formatted at `99b2c5591e7e165c107da577e92bdd6cb9cd9b17`; [exact-head CI 39559363392](https://github.com/ekkus93/blueroute/actions/runs/39559363392) **passed**. This is a localhost, software-only listener guard, not independently verified enrollment, daemon-owned PAN/TLS session lifecycle, production JoinNetwork, or Bluetooth hardware acceptance. P7-003/P7-004/P6-004 remain open; hardware acceptance deferred.

**P7-004 awaited fresh NAP ownership polling (software only, 2026-10-21 UTC):** `ObservedControlListener::poll_with_async_observations` now supports genuinely awaited durable-membership/backend observations before TCP accept and independently after accepting a candidate. Idle polls require one fresh observation; post-accept drift or observation errors close the untrusted candidate and retire the listener. A common terminal gate keeps synchronous and asynchronous behavior consistent. Three deterministic localhost regressions cover idle/accepted observation counts, drift and backend failure with actual EOF/retirement. Implemented directly on `master` at `89c34c49d71d72b414db1dcfc66a5b7729c0beab`; [exact-head CI 39526519606](https://github.com/ekkus93/blueroute/actions/runs/39526519606) **passed**. This is an async listener primitive, **not** a daemon-wired PAN accept loop, independently approved enrollment, a durable session lease, production JoinNetwork or physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain open; hardware acceptance deferred.

**P7-004 replacement-channel stale callback regression (software only, 2026-10-16):** A two-generation, two-party localhost mutual-TLS integration test now proves that an expired callback cannot cancel a replacement authenticated channel or remove its registry entry, while a matching callback closes the socket and retires the slot. The replacement also transmits a heartbeat after the stale callback. Implementation test at `c73a0b2292db46b70e17b25838b16f738e4f052d` passed [exact-head CI 38953834551](https://github.com/ekkus93/blueroute/actions/runs/38953834551). This closes only the missing local stale-generation regression, **not** live daemon PAN callback wiring, independently confirmed enrollment, production JoinNetwork, or physical Bluetooth acceptance. See [generation cancellation evidence](P7-004-GENERATION-CANCELLATION-EVIDENCE-2026-10-16.md).

**P7-004 outbound post-hello stream (software-only, 2026-10-14):** `crates/blueroute-protocol/src/session_writer.rs` pairs a locally scoped Heartbeat/Goodbye encoder with the existing inbound replay/Goodbye parser: monotonic outbound sequence allocation after Hello/HelloAck, exporter-session and local-node envelope scope, invalid/self-peer and zero-session rejection, terminal Goodbye, and permanent sequence-overflow rejection. Deterministic peer round-trip, fragmentation, wrong-peer/exporter, and exhaustion tests passed [exact-head CI 38672265801](https://github.com/ekkus93/blueroute/actions/runs/38672265801) at `a8a30663e333955a34d2d3f011355088ff46e130`. **No mutual TLS verification, key approval UI, authenticated daemon channel, real reconnect transport, PAN traffic, or production JoinNetwork is established by these tests.**


**P7-005 hostile coalesced-batch atomicity (software only, 2026-10-14):** Five deterministic regressions establish that a valid heartbeat followed by a wrong-peer frame or replay in the *same read batch* cannot refresh the idle deadline, a Goodbye with a trailing partial header cannot become graceful, a 65-frame flood is rejected atomically, and two valid coalesced heartbeats are accepted. Exact-head [CI 38681277277](https://github.com/ekkus93/blueroute/actions/runs/38681277277) passed at `5d07bd8f3ccee0988e789f8ed6537e14dbbc3227`. This is **not** mutual TLS, authenticated key enrollment, daemon integration, physical PAN or production join evidence; P7-003/P7-004/P6-004 remain open.

**P7-005/P14-004 duplicate critical control-wire field rejection (software-only, 2026-10-21 UTC):** Added deterministic hostile JSON-wire regressions requiring strict rejection of repeated top-level version, network, sender, exporter-session, sequence and message fields, plus repeated Hello challenge, facts, software-version, neighbor, segment and nested capability fields—even where duplicate values agree. Source `bfb7a5399928679ad5a6610fd83b67dab9d82d77`, rustfmt correction `f32131a93e7432bf5ce4cc81911188b5df0b268d`; [exact-head CI 39578906539](https://github.com/ekkus93/blueroute/actions/runs/39578906539) **passed** (format, locked workspace checks, Clippy, tests and integration). This is parser-hardening evidence only, not operator-confirmed enrollment, daemon PAN/TLS runtime integration, production JoinNetwork or physical Bluetooth acceptance. P7-005 and P7-003/P7-004/P6-004 remain open; hardware acceptance deferred.

| P7-005 | `[x]` | **COMPLETE (software, 2026-12-14):** invalid peer data is now tested against both roles of the running daemon: the host's worker (15 post-Hello cases, fragmented and split frames, two-peer isolation, pre-TLS garbage) and, through the real outbound entry point, the joiner (`a_joiner_rejects_hostile_frames_from_the_authenticated_host`: 11 hostile frames plus the unsupported-message case; each ends the session as rejected ingress and frees its slot). Parser byte-level and structure-aware generated coverage: see P14-004. **Earlier summary:** parser fuzz-style deterministic mutation, frame truncation, version incompatibility and round-trip tests passed exact-head [CI 38399834487](https://github.com/ekkus93/blueroute/actions/runs/38399834487) at `964b7add`. Unknown fields within Hello message variants fail strict parsing ([CI 38480899801](https://github.com/ekkus93/blueroute/actions/runs/38480899801) at `51960025`). Strict nested capability claims and invalid zero-capacity/battery claims also fail closed ([CI 38484623688](https://github.com/ekkus93/blueroute/actions/runs/38484623688) at `06e5b38a`). Incremental frame decoder rejects EOF on any partial header/body; exact-head [CI 38490454756](https://github.com/ekkus93/blueroute/actions/runs/38490454756) passed at `0322101b`. Daemon wire integration/fuzz acceptance still depends on P7-004. *(Superseded 2026-12-14: P7-004 is software complete and both roles are covered.)* |
| P10-001 | `[x]` | **SOFTWARE COMPLETE:** Clap defines the global `--json`, help/version handling, and typed subcommand tree for implemented CLI operations in commit `84f05a6`. Existing typed exit taxonomy remains covered by P10-006. |
| P10-002 | `[-]` | **IN PROGRESS:** `status`, `capability show`, and `network list` have human/JSON output. `node list` and `node show <node-id>` parse with strict NodeId validation and typed version-gated daemon requests. A conservative daemon local-only NodeId summary is implemented; unknown remote IDs produce no record, never invented reachability. Real D-Bus broker and restart tests passed exact-head [CI 38607313157](https://github.com/ekkus93/blueroute/actions/runs/38607313157) at `0743af18`. Authenticated remote-node inventory, actual display names and live reachability remain pending P7/runtime integration; this is **not** end-to-end peer discovery. |
| P14-001 | `[x]` | **COMPLETE (threat model only):** `docs/P14-001-THREAT-MODEL.md`, [CI 38466101723](https://github.com/ekkus93/blueroute/actions/runs/38466101723); implementation safeguards and physical acceptance remain separate. |
| P14-002 | `[x]` | **SOFTWARE COMPLETE:** root-only system D-Bus service ownership, read-only default access, exhaustive PolicyKit mutation classification, denied dispatch tests (including network leave), and normal-user D-Bus client coverage passed under `dbus-run-session`. |
| P15-001 | `[x]` | **MANIFEST COMPLETE:** `docs/P15-001-PACKAGE-MANIFEST.md` defines Debian binary paths, system service and policy files, runtime dependencies, retained state, and gates empty frontend shells; P15-002 package build/install qualification remains separate. |
| P15-002 | `[-]` | **SOFTWARE BUILD COMPLETE / INSTALL ACCEPTANCE OPEN:** `packaging/debian/build-package.sh` creates a locked release `.deb`, then verifies its file list and runtime dependencies against the manifest. Debian clean-install qualification on multiple computer models remains open. |
| P15-003 | `[-]` | **IN PROGRESS:** package `postinst` enables and starts the daemon; fresh daemon startup has no network membership to reconcile. Clean-install behavior and GUI capability detection remain open; the desktop application is still a placeholder. **Code review (2026-11-13):** Superseded summary: the desktop app is real and packaged as `blueroute-desktop`; clean-install acceptance is still open. |
| P15-005 | `[-]` | **POLICY IMPLEMENTED / CLEANUP ACCEPTANCE OPEN:** package removal stops/disables the service and removes package-owned files through dpkg; ordinary removal retains durable state and purge deletes it. No-active-network cleanup needs an installed-system test. **Code review (2026-11-13):** CR-F5: removal cleanup implemented in software and isolated dpkg tests (`0b0beab`); installed-system qualification open (CR-QUALIFY). |
| P15-006 | `[x]` | **SOFTWARE COMPLETE:** `docs/P15-006-PACKAGING-BOUNDARY.md` defines Debian-specific integration and the requirements for another distribution package. |
| P8-001 | `[x]` | **SOFTWARE COMPLETE (observation model):** `NeighborObservations` keeps expiring untrusted discovered candidate peers separate from active observed `TopologyGraph` PAN links, with bounded capacity, monotonic timestamp ordering and capability annotations; [CI 38469158021](https://github.com/ekkus93/blueroute/actions/runs/38469158021) passed at `56208e3`. Live BlueZ/P7 ingestion remains P8 integration, not evidence of RF behavior. |
| P8-002 | `[-]` | **IN PROGRESS:** deterministic non-overlapping multi-segment private IPv4 allocation, host-prefix collision checks and owner-scoped *reservation* release passed [CI 38470193934](https://github.com/ekkus93/blueroute/actions/runs/38470193934) at `2c2c108`. A regression fix now revalidates newly observed foreign routes before reusing an existing reservation; exact-head CI 38477587852 passed at `ed628447`. Live kernel route/address ownership teardown and actual PAN segment integration remain; no physical hardware claim. |
| P8-003 | `[-]` | **IN PROGRESS:** deterministic fail-closed multi-PAN forwarding intent requires explicitly routing-capable local node and active links in at least two distinct PAN segments; [CI 38478135480](https://github.com/ekkus93/blueroute/actions/runs/38478135480) passed at `167221e`. Actual privileged forwarding reconciliation, owner-scoped lease and kernel network namespace qualification remain. |
| P8-004 | `[x]` | **SOFTWARE COMPLETE (desired-route calculation):** deterministic weighted node routes over active PAN graph respect explicitly routing-capable transit nodes, stable healthy paths and partitions; [CI 38471055209](https://github.com/ekkus93/blueroute/actions/runs/38471055209) passed at `32d4954`. Applying/distributing privileged routes remains P8-005 and physical multi-hop tests remain deferred. |
| P8-005 | `[-]` | **SOFTWARE PARTIAL:** (2026-12-14: S1, the signed record and its verification, and S2, the graph builder, are built as P9-004 T2 and T3; nothing is on the wire.) fail-closed route diff, ownership aliases and executor passed earlier CI; Linux IPv4 route-intent projection and five deterministic binding/route safety regressions, including node /32 enforcement, passed [CI 39049814583](https://github.com/ekkus93/blueroute/actions/runs/39049814583) at `a42f660`; owner-scoped Linux desired/observed route planning and five fail-closed collision/ownership regressions passed [CI 39051662010](https://github.com/ekkus93/blueroute/actions/runs/39051662010) at `c6e0c9f`; the observation-gated Linux route executor with seven fake-kernel regression tests passed [CI 39055021582](https://github.com/ekkus93/blueroute/actions/runs/39055021582) at `8d58890`; unique peer-to-IPv4 next-hop and destination-prefix binding guards passed [CI 39055838456](https://github.com/ekkus93/blueroute/actions/runs/39055838456) at `942f8ea`; cross-peer destination/observed-hop identity aliasing regression and input-order/valid-transit tests passed [CI 39060062626](https://github.com/ekkus93/blueroute/actions/runs/39060062626) at `f148037e`; direct-peer address matching and unused observed-peer destination consistency passed [CI 39063939963](https://github.com/ekkus93/blueroute/actions/runs/39063939963) at `b618fefd`; authenticated distribution, live PAN mapping and privileged kernel route mutations remain open. |
| P8-009 | `[x]` | **DESIGN COMPLETE:** Protocol comparison and initial defer-Babel decision in `docs/P8-009-DYNAMIC-ROUTING-ADR.md`; live authenticated routing and physical acceptance remain P7/P8/P9 work. |
| P14-004 | `[x]` | **COMPLETE (software, 2026-12-14):** every item is done and the acceptance is met: `crates/blueroute-protocol/tests/control_generated_messages.rs` adds structure-aware generated control messages (16,384 seeded cases of one to three changes to the JSON tree of every message type) and a seed-independent sweep of every field of every message type against every edge value. Each checks that decoding never panics and that whatever decodes satisfies the domain rules, written out again independently, and round-trips. Removing any one of 12 decoder rules makes them fail. **Earlier:** (2026-12-13: every listed item is done, including unsupported messages rejected on both sides of an authenticated session; the acceptance, fuzz/property coverage of parser and domain conversion, has not been re-reviewed.) Shared `DisplayName` rejects control/escape and Unicode bidirectional-override characters while preserving printable international names; unit tests pass [CI 38467939586](https://github.com/ekkus93/blueroute/actions/runs/38467939586) at `939935e`. Full peer-field limits, unsupported messages and fuzz/domain conversion review still outstanding. |
| P10-003 | `[-]` | **IN PROGRESS:** network creation and discovery start/stop delegate to PolicyKit-protected typed daemon API; parsing/validation tests pass [CI 38466994092](https://github.com/ekkus93/blueroute/actions/runs/38466994092) at `c786f77`. CLI `network join NETWORK_ID` now sends the typed join request and reports the daemon's fail-closed unsupported result; `network leave` invokes local-host teardown, but restart recovery and client leave are pending. Production join and full end-to-end lifecycle remain. |
| P10-004 | `[-]` | **IN PROGRESS:** explicit full-NodeId `peer trust`/`peer forget` invoke existing PolicyKit-protected D-Bus commands; tests and [CI 38466585585](https://github.com/ekkus93/blueroute/actions/runs/38466585585) at `8183225` passed. Pending requests/authenticated-join UX remain; trust is **not** TLS enrollment or membership. |
| P10-005 | `[-]` | **SOFTWARE PARTIAL:** `blueroute diagnostics show` now renders typed daemon/system adapter, conditional interface, route, topology and observed-peer details in bounded human form, preserving JSON. The production daemon obtains BlueRoute-owned local interface/address records from the active NetworkManager host backend, isolating other networks, while leaving unknown observations unavailable. [Exact-head CI 39095752322](https://github.com/ekkus93/blueroute/actions/runs/39095752322) passed at `762d6081`. Full live route/topology and authenticated peer observation, detailed troubleshooting, physical acceptance remain OPEN. |
| P10-006 | `[x]` | **COMPLETE (2026-11-12):** every documented exit status (0/1/2/3/4/5) and at least one command from every family (status, capability, diagnostics, network, node, peer, discover) is covered by executable and isolated real-broker tests, including wrong-kind responses and the JSON failure envelope; see the P10-006 section. Earlier evidence: CLI exit status 0/2/3 executable contract tests passed [CI 38693385185](https://github.com/ekkus93/blueroute/actions/runs/38693385185); exact typed D-Bus categories map `4` denied, `5` unsupported, `3` unavailable and `1` operational. Isolated real-broker CLI subprocess tests verify denial, unsupported and spoofed generic diagnostics with [exact-head CI 38695337220](https://github.com/ekkus93/blueroute/actions/runs/38695337220). Clap parsing is now implemented in commit `84f05a6`; remaining cross-command integration is still open. |
| P17-001 | `[-]` | **SOFTWARE PARTIAL:** `docs/USER_GUIDE.md` covers Debian development installation, local CLI status, hosting/discovery, recovery and hardware-neutral compatibility; production authenticated join and GUI/TUI remain unavailable. |
| All other tasks | `[ ]` | Not started unless explicitly documented in that task; remaining hardware acceptance is not a blocker for independent software work. |

**P3-003 durable membership zero-identity rejection (software only, 2026-10-20):** The membership persistence codec now refuses reserved all-zero NetworkId and NodeId sentinels when saving in-memory records and when parsing durable records, including otherwise syntactically valid trusted peers. A regression verifies rejected saves do not overwrite existing good state, corrupt loaded state is not silently rewritten, and restored valid records still load. Source `4b303692c61638959d330b65f807714cecdfa899`, formatting follow-up `f3c76cf9e6ac104249615c8ebb0a910a45b1f65e`, [exact-head CI 39447633725](https://github.com/ekkus93/blueroute/actions/runs/39447633725) **passed**. This hardens local durable state only; it is not independent P7 enrollment UX, live daemon-owned authenticated PAN/TLS session supervision, production P6-004 JoinNetwork, or physical Bluetooth acceptance. Those gates remain OPEN/DEFERRED.

**P7-003/P7-004 durable-pin-gated inbound control (software only, 2026-10-14):** `apps/daemon/src/pinned_ingress.rs` ties a previously authenticated post-Hello parser to a fresh on-disk network-approval and enrolled SPKI-pin check for every frame/EOF operation. The in-process trust mutex now encloses both authorization and parsing, preventing local revocation from interleaving between their checks. Unknown or wrong keys, trust-only approval, revocation/reapproval and forged/deadline-expired frames remain fail-closed and permanently terminate the modeled session. [Exact-head CI 38683882275](https://github.com/ekkus93/blueroute/actions/runs/38683882275) passed at `dc6721946a1553e37515f9f78d5ce5827a38132a`. **This is not real mutual TLS, independently approved enrollment UX, external-process locking, active daemon ingress, authenticated JoinNetwork, or physical PAN acceptance.** Those prerequisites remain open.

**P7-003/P7-004 durable-state corruption and simulated multi-peer isolation (software-only, 2026-10-14):** Two additional integration regressions show that a corrupt pin file permanently poisons the pending session, even after the on-disk state is repaired, and that separate enrolled peers cannot substitute their `NodeId`, SPKI fingerprint, or frames for another peer's session. [Exact-head CI 38684585143](https://github.com/ekkus93/blueroute/actions/runs/38684585143) passed at `c7152e70222a49455f7838ba4fdb4325eb9b22b4`. These simulate already-verified TLS context; **real mutual TLS, independent enrollment UX, cross-process locking, production daemon sockets and Bluetooth PAN remain unimplemented/unqualified**.

**P7-003/P7-004 type-level ingress precondition (software-only, 2026-10-14):** The daemon's `PinnedSessionIngress::after_verified_handshake` no longer accepts arbitrary caller-supplied `NetworkId`, `NodeId`, key fingerprint and exporter bytes as separate public arguments. It now consumes an opaque `VerifiedTlsIdentity` with private fields and **no production constructor**; only synthetic module-internal unit tests can create it until actual TLS certificate/key verification and exporter derivation are implemented. [Exact-head CI 38685477595](https://github.com/ekkus93/blueroute/actions/runs/38685477595) passed at `dceec21456052830b441b9e4efe83ff24d18ce13`. This is a fail-closed API barrier, not a real TLS handshake, channel binding, enrollment ceremony or production join. Those implementation and physical gates remain open.

**P7-003 public-API anti-forgery regression (software-only, 2026-10-14):** A Rust compile-fail doctest now ensures that another crate cannot construct `VerifiedTlsIdentity` by supplying arbitrary public `NodeId`, `NetworkId`, SPKI fingerprint and exporter bytes. [Exact-head CI 38685887069](https://github.com/ekkus93/blueroute/actions/runs/38685887069) passed at `0cc257fc2e5fa7bf631c42fa805203efd130b29f`. Production construction is still intentionally unavailable until the actual TLS verifier exists. This tests Rust API privacy, not TLS cryptography or device acceptance.

## Platform rule

BlueRoute targets **compatible Linux computers with Bluetooth PAN support**, not Dell Chromebook 3100 specifically. Dell Chromebook 3100 machines running Debian are available early test fixtures and should be used for useful evidence, but implementation code and product policy must remain hardware-agnostic.

The initial software/packaging baseline is Debian 13 with BlueZ, NetworkManager, systemd, and system D-Bus. NetworkManager is an initial backend, not a permanent core dependency.

## Release strategy

1. Establish the Rust/project baseline.
2. Prove Bluetooth PAN/BNEP on available Linux hardware and characterize capability differences.
3. Build hardware-independent Rust domain models and Linux adapter boundaries.
4. Make a daemon own the networking lifecycle.
5. Deliver a reliable single-star BlueRoute LAN.
6. Add authenticated control and routed interconnected-star topology.
7. Add automatic topology management driven by capabilities rather than device models.
8. Deliver CLI, TUI, and polished Tauri front ends around the same daemon API.
9. Harden, package, and validate across representative Linux/Bluetooth hardware.
10. Add optional Internet gateway support after local routed networking is solid.

---

# P0 — Repository and engineering baseline

## P0-001 — Define Rust workspace

- [x] Create root Cargo workspace.
- [x] Add:
  - `crates/blueroute-core`
  - `crates/blueroute-protocol`
  - `crates/blueroute-linux`
  - `crates/blueroute-client`
  - `apps/daemon`
  - `apps/cli`
  - `apps/tui`
  - `apps/desktop`
- [x] Build placeholder crates.

**Acceptance**

- `cargo check --workspace` succeeds.
- Shared domain types are not duplicated in applications.

## P0-002 — Pin development toolchain policy

- [x] Add `rust-toolchain.toml` or documented minimum stable Rust.
- [x] Document Debian development dependencies.
- [x] Document Node/package-manager requirements when Tauri frontend work begins.
- [x] State clearly that Debian is the initial development baseline, not the only architectural target.

**Acceptance**

- A clean supported Debian machine can run documented checks.

## P0-003 — Establish formatting and linting

- [x] Configure rustfmt.
- [x] Configure clippy policy.
- [x] Add frontend formatting/linting when frontend exists. *(Prettier formats; since 2026-11-12 oxlint lints (`npm run lint`, warnings fail, CI step in the frontend job) with the React hooks rules as errors. oxlint was the maintainer's choice because typescript-eslint does not support TypeScript 7. No rule is disabled or excepted: on 2026-11-13 every earlier exception was removed and its findings fixed in the code (classic JSX transform with React imported, a `useDaemon` loader without `try/finally` or self-reference, `<output>`/`<fieldset>` instead of roles, typed mocks, module-level test fixtures, stylesheet linked from `index.html`); see `docs/DEVELOPMENT.md`. A planted conditional hook and missing effect dependency were confirmed to fail it.)*

**Acceptance**

- `cargo fmt --all -- --check` passes.
- `cargo clippy --workspace --all-targets` passes under agreed policy.

## P0-004 — Establish CI baseline

- [x] Add GitHub Actions for formatting, clippy, tests, and build.
- [x] Add frontend checks when introduced. *(2026-11-12: the `desktop-frontend` CI job pins Node and npm, runs `npm ci`, Prettier, `tsc`, vitest and the Vite build on every push; the Rust job also builds the frontend into the desktop package.)*
- [x] Cache dependencies without masking lockfile errors.

**Acceptance**

- CI runs on pull requests and `master`.
- Deliberate formatting/test failures are detected.

**P0-004 deliberate Rust test-failure CI probe (software-only, 2026-10-23):** Added `crates/blueroute-protocol/tests/ci_failure_probe.rs`, with one ignored test that always panics when invoked directly, plus a dedicated CI step which runs **only** that test, asserts Cargo returns failure, and checks the expected named test actually reported `FAILED` and `1 failed` rather than accepting an arbitrary command error. Ordinary `cargo test --workspace --locked` skips the ignored fixture and stays green. Implementation `0706756c37826dff9692487ca08f138ba5b861a9`, [exact-head CI 39920496143](https://github.com/ekkus93/blueroute/actions/runs/39920496143) **passed**, including the expected-failure verification step. See [CI negative-probe evidence](P0-004-CI-NEGATIVE-TEST-EVIDENCE-2026-10-23.md). This qualifies the **Rust** failure-detection acceptance without deliberately breaking the required green `master` CI; frontend checks remain deferred until frontend code is present, so P0-004 stays IN PROGRESS.

## P0-005 — Add development documentation

- [x] Add contributor quick start.
- [x] Explain deterministic tests vs physical Bluetooth tests.
- [x] Document task-ID convention.
- [x] Document platform-support terminology: supported, tested, experimental, unsupported.

**Acceptance**

- Contributors understand that one successful computer model does not establish a universal hardware claim.

---

# P1 — Linux Bluetooth/PAN capability characterization

Do this early. Architecture must be informed by real Bluetooth PAN behavior, but it must characterize capabilities across systems rather than become specialized to one model.

## P1-001 — Inventory initial test systems

- [x] Record every available Linux test machine used for early work. (2026-12-11: the two rig machines, [rig reports](platforms/RIG-2026-12-11.md); the August P4 machines are in their own evidence files)
- [x] Record vendor/model only for reproducibility. (2026-12-11, [rig reports](platforms/RIG-2026-12-11.md))
- [x] Record Bluetooth controller/chipset identifiers. (2026-12-11, [rig reports](platforms/RIG-2026-12-11.md))
- [x] Record kernel driver/module and firmware information where useful. (2026-12-11, [rig reports](platforms/RIG-2026-12-11.md); H's firmware not recorded, it needs root)
- [x] Record distribution, kernel, BlueZ, NetworkManager, and systemd versions. (2026-12-11, [rig reports](platforms/RIG-2026-12-11.md))
- [x] Capture relevant `bluetoothctl show`, `btmgmt info`, `lsusb`/`lspci`, and network information. (2026-12-11, [rig reports](platforms/RIG-2026-12-11.md), without addresses)
- [ ] Include Dell Chromebook 3100 units as initial fixtures if available.

**Acceptance**

- Versioned reports exist under `docs/hardware/` or `docs/platforms/`.
- Reports describe capability evidence, not product requirements.

## P1-002 — Verify basic Bluetooth stability

- [x] Confirm adapter power state changes reliably. (2026-12-11: adapter off/on and unplug/replug on both roles, B2 and P13-004 in [join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [x] Confirm discovery. (2026-12-11: a join finds the host by scanning, RIG-19 in [join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [x] Pair two compatible Linux nodes. (2026-12-11, several times; [rig reports](platforms/RIG-2026-12-11.md))
- [x] Disconnect/reconnect repeatedly. (2026-12-11: link drops, `bluetoothd` and daemon restarts, blocks and unplugs, each followed by a reconnect; [join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [ ] Test after reboot.
- [x] Record driver/firmware quirks. (2026-12-11, quirks in [rig reports](platforms/RIG-2026-12-11.md))

**Acceptance**

- Reproducible pairing/reconnection procedures and results exist for the tested combination.

## P1-003 — Prove manual PANU/NAP connectivity

- [x] Create one NAP and one PANU with existing Linux tooling/APIs. (2026-12-11: BlueZ `NetworkServer1` NAP and `Network1` PANU, B1 in [Part B evidence](CR-QUALIFY-B-EVIDENCE-2026-12-11.md))
- [x] Confirm BNEP interface creation. (2026-12-11, B1 in [Part B evidence](CR-QUALIFY-B-EVIDENCE-2026-12-11.md))
- [x] Assign working IPv4 configuration. (2026-12-11: by hand in B1, from a NetworkManager profile when joining, RIG-05)
- [x] Ping both directions. (2026-12-11, [join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [x] Run TCP traffic. (2026-12-11: 16 MiB each way with matching hashes, iperf3; [join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [x] Run UDP traffic. (2026-12-11, [join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [ ] Disable Wi-Fi during acceptance to prove the data path. (Not run 2026-12-11: C's Wi-Fi must stay up. Traffic was addressed to the PAN addresses only.)

**Acceptance**

- Two compatible Linux nodes exchange ordinary TCP/IP over Bluetooth PAN.
- Exact hardware/software combination and commands are documented.

## P1-004 — Determine NetworkManager vs direct BlueZ responsibility

- [x] Prototype PAN setup through NetworkManager. (2026-12-11: RIG-05)
- [x] Prototype/inspect BlueZ network APIs where relevant. (`NetworkServer1`, `Network1`, `Device1`)
- [x] Record ownership of NAP registration, PANU connection, IP configuration, and teardown. ([P1-004 ADR](P1-004-PAN-BOUNDARY-ADR.md))
- [x] Write an ADR. ([P1-004-PAN-BOUNDARY-ADR.md](P1-004-PAN-BOUNDARY-ADR.md), 2026-12-11)

**Acceptance**

- Production boundary is chosen based on reproducible Linux testing, not Chromebook-specific behavior.

## P1-005 — Measure single-link baseline

- [x] TCP throughput. (2026-12-11, one adapter pair: 1.62/1.64 Mbit/s each way; [join evidence 2026-12-11](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [x] UDP behavior. (2026-12-11: paced 256 × 1 KiB lost 0; unpaced bursts lost 1–5)
- [x] latency/loss. (2026-12-11: idle RTT 28–32 ms, 1–3 s under bulk load; ping 100/100)
- [x] CPU/memory. (2026-12-11, after RIG-20/23/27/28: daemon CPU 0.07% idle, 0.58% hosting one client, 0.67% joined; resident memory 7.5 MiB hosting, 10.9 MiB joined; [rig reports](platforms/RIG-2026-12-11.md))
- [x] sustained transfer. (2026-12-11: 30 min TCP C→H at 1.60 Mbit/s average, 0 retransmits, link Healthy throughout, daemon memory flat; [rig reports](platforms/RIG-2026-12-11.md))
- [ ] practical distances/radio conditions.

**Acceptance**

- Results include complete platform/adapter/version metadata.

## P1-006 — Measure simultaneous PAN connection limits

- [ ] Add PANU clients one at a time.
- [ ] Exercise simultaneous traffic.
- [ ] Record stable and unstable counts.
- [ ] Record failure modes.
- [ ] Repeat on more than one adapter/controller class as hardware becomes available.

**Acceptance**

- BlueRoute has per-platform evidence and a conservative capability-policy approach.
- No global peer-count constant is inferred from one controller.

## P1-007 — Test suspend/resume and range loss

- [ ] Suspend NAP and PANU where platform supports suspend.
- [ ] Resume and inspect BlueZ/network state.
- [ ] Move a node out of range and back.
- [ ] Record stale interfaces/profiles/routes.

**Acceptance**

- Recovery requirements are documented without assuming every Linux node has identical suspend semantics.

## P1-008 — Create capability matrix format

- [x] Define fields for PANU, NAP, forwarding, practical connection limit, backend, and known quirks.
- [x] Distinguish discovered, measured, configured, and conservative-default capabilities.
- [x] Define how unknown capability is represented.

**Acceptance**

- Two different hardware profiles can be represented without code changes.

## P1-009 — Add second hardware-class validation

- [ ] Test at least one materially different Linux/Bluetooth system from the initial Chromebook fixtures before broad v1 portability claims.
- [ ] Repeat basic discovery, pairing, PANU/NAP, and traffic tests.
- [ ] Compare behavioral differences.

**Acceptance**

- Architecture assumptions that accidentally depend on one controller are identified before v1 support claims.

---

# P2 — Core domain model

## P2-001 — Define stable identifiers

- [x] `NodeId`.
- [x] `NetworkId`.
- [x] link/segment identity if needed.
- [x] Separate human-readable names from authorization identity.

**Acceptance**

- IDs serialize deterministically.
- Display-name changes do not change identity.
- Parsing/serialization tests exist.





## P2-002 — Define node capability model

- [x] Bluetooth adapter usability.
- [x] PANU capability.
- [x] NAP capability.
- [x] routing capability.
- [x] network-backend capability.
- [x] connection policy ceiling.
- [x] optional link-quality/power data.
- [x] reserve external-connectivity/gateway fields.
- [x] distinguish `has_internet` from `willing_to_share_internet`.
- [x] track capability source where useful.

**Acceptance**

- Core can represent heterogeneous Linux nodes without model-specific types.

## P2-003 — Define network membership model

- [x] local membership state.
- [x] trusted/known peers.
- [x] network name vs identity.
- [x] join/leave transitions.

**Acceptance**

- Tests cover legal/illegal transitions.

## P2-004 — Define link and PAN-segment model

- [x] Represent PANU/NAP relationship.
- [x] Represent link state/health/properties.
- [x] Keep a PAN segment separate from the logical BlueRoute network.

**Acceptance**

- Single-star and routed multi-star graphs are representable.

## P2-005 — Define topology graph

- [x] Graph operations for nodes/links.
- [x] Direct vs routed reachability.
- [x] Failed/unavailable links.
- [x] Deterministic snapshots.

**Acceptance**

- Tests cover connect/disconnect, partitions, redundant paths, and heterogeneous capabilities.

## P2-006 — Define route model

- [x] Prefix/segment destinations.
- [x] next hop and cost.
- [x] ownership metadata.
- [x] reserve default/Internet destination semantics.

**Acceptance**

- Model supports local-only v1 and future gateway routing without breaking redesign.

## P2-007 — Define health model

- [x] healthy/degraded/reconnecting/error concepts.
- [x] separate adapter, runtime prerequisite, membership, link, topology, and gateway health.
- [x] user-facing aggregation rules.

**Acceptance**

- A client-only node is not considered unhealthy merely because it lacks NAP capability.
- Tests cover representative combinations.

## P2-008 — Define typed error taxonomy

- [x] unsupported runtime.
- [x] missing/disabled adapter.
- [x] required capability unavailable.
- [x] BlueZ/backend unavailable.
- [x] pairing/auth errors.
- [x] PAN/address/route/topology errors.
- [x] protocol/state errors.

**Acceptance**

- UIs can show friendly messages while diagnostics retain low-level context.

---

# P3 — Configuration and persistence

## P3-001 — Define configuration schema

- [x] daemon settings.
- [x] display name.
- [x] address-pool policy.
- [x] topology/capability policy overrides.
- [x] network backend selection field or internal abstraction as appropriate.
- [x] gateway settings reserved and disabled.

**Acceptance**

- Configuration is versioned/validated and contains no hard-coded computer-model policy.

## P3-002 — Implement stable node identity persistence

- [x] Generate identity first run.
- [x] Persist securely.
- [x] Recover after restart.

**Acceptance**

- Reboot does not create a new logical node.

## P3-003 — Implement network membership persistence

- [x] known networks.
- [x] peer membership/trust data.
- [x] cleanup/forget semantics.

**Acceptance**

- Remembered network state survives intended restarts.

## P3-004 — Add schema migration framework

- [x] version persistent format.
- [x] migration entry points.
- [x] synthetic migration test.

**Acceptance**

- Schema evolution does not require deleting user identity/state.

## P3-005 — Secure persistent secrets

- [x] identify secrets.
- [x] restrictive permissions.
- [x] log/debug redaction.

**Acceptance**

- Tests cover redaction and permissions where feasible.

---

# P4 — Linux system adapters

## P4-001 — Create adapter trait boundaries

- [x] Bluetooth backend trait(s).
- [x] IP/network backend trait(s).
- [x] capability-discovery interfaces.
- [x] clock/event abstractions for deterministic tests.
- [x] keep core free of D-Bus types.

**Acceptance**

- Core tests run with fake adapters.
- Future non-NetworkManager backend can fit the interface without changing topology types.

## P4-002 — Implement BlueZ service/adapter discovery

- [x] Rust system-D-Bus connection.
- [x] enumerate adapters.
- [x] observe power state.
- [x] subscribe to changes.

**Acceptance**

- Probe reports adapter state without `bluetoothctl` parsing.

## P4-003 — Implement Bluetooth device discovery adapter

- [x] start/stop discovery.
- [x] device add/change/remove.
- [x] map properties into domain types.
- [x] bound discovery state.

**Acceptance**

- Nearby compatible Linux test nodes appear through Rust adapter.
- Hardware acceptance is recorded in `docs/P4-003-HARDWARE-EVIDENCE-2026-08-29.md`; the known Linux node `test-node-1` appeared through the Rust adapter.

## P4-004 — Implement pairing/trust adapter

- [x] initiate pairing.
- [x] handle agent/callback needs.
- [x] trust/untrust according to policy.
- [x] typed rejection/timeouts.

**Acceptance**

- Two test nodes complete pairing through Rust-controlled flow.
- Hardware acceptance is recorded in `docs/P4-004-HARDWARE-EVIDENCE-2026-08-30.md`; `test-node-2` paired with `test-node-1` through the Rust-controlled acceptor/initiator flow, and the initiator verified `paired=true` and `trusted=true`.

## P4-005 — Implement PANU connection adapter

- [x] establish PANU connection through selected API.
- [x] identify resulting interface.
- [x] observe loss.
- [x] idempotent disconnect.

**Acceptance**

- Hardware integration path creates a working PANU data plane on supported test hardware.
- Hardware acceptance is recorded in `docs/P4-005-HARDWARE-EVIDENCE-2026-08-30.md`; `test-node-2` established a Rust-controlled PANU link to `test-node-1` and carried IPv4/ICMP traffic over BNEP with 0% packet loss.
- Implementation/design notes and the hardware probe are documented in `docs/P4-005-PANU.md`.

## P4-006 — Implement NAP lifecycle adapter

- [x] register/start NAP.
- [x] accept PAN clients.
- [x] observe attach/detach.
- [x] idempotent stop/cleanup.
- [x] return capability error cleanly if local stack cannot provide NAP.

**Acceptance**

- Rust path replaces manual P1 setup for a supported NAP/PANU pair.
- Hardware acceptance is recorded in `docs/P4-006-HARDWARE-EVIDENCE-2026-08-31.md`; the Rust NAP on `test-node-1` accepted the Rust PANU from `test-node-2`, observed attach/detach, carried IPv4/ICMP traffic over BNEP with 0% packet loss, and completed repeated idempotent NAP teardown.
- Implementation/design notes and the hardware probe are documented in `docs/P4-006-NAP.md`.

## P4-007 — Implement NetworkManager backend

- [x] enumerate relevant connections/devices.
- [x] observe changes.
- [x] apply BlueRoute-owned addressing.
- [x] remove only BlueRoute-owned state.

**Acceptance**

- No production operation parses `nmcli` output.
- Hardware acceptance is recorded in `docs/P4-007-HARDWARE-EVIDENCE-2026-09-01.md`; the Rust NetworkManager backend on `test-node-1` enumerated live state, observed bridge/profile events, applied `10.254.89.1/30`, rejected cross-owner takeover without leaking state, completed repeated idempotent cleanup, and preserved all 15 baseline foreign NetworkManager profiles.
- Implementation/design notes and the hardware probe are documented in `docs/P4-007-NETWORKMANAGER.md`.

## P4-008 — Implement route adapter

- [x] inspect routes.
- [x] add/update/remove BlueRoute routes.
- [x] ownership identification.
- [x] reconcile after backend restart.

**Acceptance**

- Repeated application is idempotent and foreign routes are preserved.
- Implementation/design notes and the live route probe are documented in `docs/P4-008-ROUTES.md`.
- Hardware acceptance is recorded in `docs/P4-008-HARDWARE-EVIDENCE-2026-09-01.md`; the Rust NetworkManager backend on `test-node-1` installed and rediscovered `10.254.91.0/24 via 10.254.90.2 dev br-blue-rt` at metric 77 in the live kernel, reconciled a stale metric-177 variant without duplication, rejected cross-owner mutation without leaked state, completed repeated idempotent cleanup, preserved all 15 baseline foreign NetworkManager profiles, and left the pre-existing default route unchanged.

## P4-009 — Implement forwarding adapter

- [x] per-node forwarding abstraction.
- [x] enable only when routed topology requires it.
- [x] keep NAT/firewall separate for gateway phase.

**Acceptance**

- Routed implementation can enable forwarding without coupling to Internet NAT.
- Implementation/design notes and the live forwarding probe are documented in `docs/P4-009-FORWARDING.md`.
- Hardware acceptance is recorded in `docs/P4-009-HARDWARE-EVIDENCE-2026-09-01.md`; `test-node-1` completed a live kernel `0 -> 1 -> 0` forwarding lifecycle with a restrictive BlueRoute runtime lease, fresh-backend reconciliation, repeated idempotent release, lease removal, and default-route preservation, while a supplementary `test-node-2` run proved pre-existing forwarding remains enabled after BlueRoute releases its lease.

## P4-010 — Implement system capability report

- [x] BlueZ availability/version.
- [x] network backend/version.
- [x] Bluetooth adapters/controllers/drivers.
- [x] PANU/NAP capability observations where determinable.
- [x] forwarding capability.
- [x] practical/configured peer ceiling.
- [x] kernel/runtime prerequisites.

**Acceptance**

- Diagnostics explain why a system is fully supported, client-only, degraded, or unsupported.
- Hardware acceptance is recorded in `docs/P4-010-HARDWARE-EVIDENCE-2026-09-01.md`; `test-node-1` was correctly classified as fully supported from live BlueZ, NetworkManager, controller/driver, PANU/NAP, BNEP, forwarding, peer-ceiling, kernel, and runtime-prerequisite observations.
- Implementation/design notes and the read-only probe are documented in `docs/P4-010-CAPABILITIES.md`.

## P4-011 — Define network-backend abstraction tests

- [x] Fake backend contract tests.
- [x] NetworkManager implementation conformance tests.
- [x] Ensure topology/core never imports NetworkManager-specific types.

**Acceptance**

- A future backend can be tested against the same contract.
- The reusable contract, NetworkManager conformance strategy, and architecture guard are documented in `docs/P4-011-NETWORK-BACKEND-CONTRACTS.md` and exercised by `crates/blueroute-linux/tests/network_backend_contract.rs`.

---

# P5 — Local daemon protocol and service

## P5-001 — Define local API version

- [x] protocol version.
- [x] compatibility rules.
- [x] D-Bus service/object/interface naming.

**Acceptance**

- Client detects incompatibility before normal commands.
- Real-broker incompatibility enforcement is recorded in `docs/P5-005-CLIENT.md`; an incompatible replacement daemon was rejected with zero calls to its normal `Request` method.

## P5-002 — Define command/response types

- [x] status/capabilities.
- [x] network list/create/join/leave.
- [x] node list/get/name.
- [x] discovery.
- [x] trust/forget.
- [x] diagnostics.
- [x] reserve Internet-sharing command.
- [x] deterministic serialization/round-trip tests.

**Acceptance**

- Types live in shared protocol crate and are serialization tested.
- The stable JSON payload contract, validated identifier/name encoding, round-trip coverage, and reserved gateway behavior are documented in `docs/P5-PROTOCOL.md`.

## P5-003 — Define event types

- [x] network discovery.
- [x] peer/node changes.
- [x] capability changes.
- [x] membership.
- [x] link/topology/route.
- [x] health/authorization.
- [x] reserve Internet/gateway events.

**Acceptance**

- Event snapshots are deterministic enough for UI tests.

## P5-004 — Implement daemon D-Bus service skeleton

- [x] own service name.
- [x] expose version/status/capabilities.
- [x] emit test event.
- [x] reject malformed requests safely.

**Acceptance**

- Test client queries daemon and receives events.
- Service design, fail-closed behavior, and real-broker acceptance are documented in `docs/P5-004-DBUS-SERVICE.md`.

## P5-005 — Implement `blueroute-client`

- [x] connect.
- [x] version negotiation.

- [x] typed requests.

- [x] events.

- [x] reconnect after daemon restart.


**Acceptance**

- CLI/TUI/Tauri share the crate with no duplicate system-D-Bus networking logic.
- Client design, non-replay reconnect semantics, and real-broker acceptance are documented in `docs/P5-005-CLIENT.md`.

## P5-006 — Add systemd service

- [x] unit file.
- [x] restart policy.
- [x] startup ordering.
- [x] journald logging.

**Acceptance**

- Daemon starts at boot on supported Debian baseline and survives GUI logout.
- Hardware acceptance is recorded in `docs/P5-006-HARDWARE-EVIDENCE-2026-09-01.md`; the enabled system service started automatically after reboot, survived GUI logout/login with the same PID and InvocationID, restarted after forced `SIGKILL`, and retained restrictive systemd-managed state/runtime directories.

## P5-007 — Define D-Bus/Polkit authorization policy

- [x] read-only vs mutating operations.
- [x] authorization behavior.
- [x] no blanket front-end root access.

**Acceptance**

- Intended users can inspect status; unauthorized sensitive changes fail safely.
- Hardware acceptance is recorded in `docs/P5-007-HARDWARE-EVIDENCE-2026-09-01.md`; the normal Debian user read version/status without elevation, an unprivileged `nobody` mutation was denied before dispatch with a nonzero D-Bus call result, and the daemon remained active.

---

# P6 — Single-star BlueRoute LAN

This is the first complete product slice.

## P6-001 — Implement create-network operation

- [x] create logical network ID/name.
- [x] persist membership.
- [x] select local NAP only if capability permits.
- [x] establish local subnet.

**Acceptance**

- `CreateNetwork` yields stable daemon state on a NAP-capable Linux node.
- Unsupported NAP capability produces a clear error rather than a model-name special case.
- Hardware acceptance is recorded in `docs/P6-001-HARDWARE-EVIDENCE-2026-09-01.md`; the production daemon created network `26ed3f29d622ae9c5c68635f4d548bbe`, persisted stable member state, created `brb-26ed3f29` with `10.201.41.1/24`, registered a live NAP, and accepted `test-node-2` so the server-side Bluetooth interface `enxMAC-1` became a kernel member of that exact bridge.

## P6-002 — Implement discoverable BlueRoute network identity

- [x] identify nearby BlueRoute-capable peers/networks.
- [x] do not rely on display/Bluetooth name for security.
- [x] document limitations.

**Acceptance**

- Second compatible Linux node discovers a candidate network without manual MAC entry.
- Hardware acceptance is recorded in `docs/P6-002-HARDWARE-EVIDENCE-2026-09-02.md`; `test-node-1` created network `4bc4e5b829838b47c985ec66881306fa` and `test-node-2` discovered that exact logical `NetworkId` through the production discovery probe without receiving a Bluetooth MAC address.

## P6-003 — Implement join approval/trust workflow

- [x] pair if needed.
- [x] BlueRoute membership approval.
- [x] persist accepted membership.
- [x] reject unauthorized nodes.

**Acceptance**

- Joining requires intended trust under initial security model.
- Hardware acceptance is recorded in `docs/P6-003-HARDWARE-EVIDENCE-2026-09-02.md`; the production daemon on `test-node-1` approved `test-node-2` node `4d5f049ad9b6ea51d782250478fa3ebf` for network `4bc4e5b829838b47c985ec66881306fa` as `member=0, trusted=1`, repeated approval without changing the durable file hash, and then revoked the peer while preserving the network record.

## P6-004 — Implement join-network operation

**P6-004 matching PANU teardown groundwork (software-only, 2026-11-02):**
`LinuxJoinRuntime::disconnect_panu` now uses the production BlueZ backend
instead of returning `CapabilityUnavailable`. Before calling BlueZ Network1
Disconnect, `disconnect_matching_panu` re-observes the live PANU attachment:
an already-absent link is an idempotent success; a matching peer and interface
may be disconnected; a different peer or replacement interface fails closed.
Deterministic regressions reject mismatched/invalid attachments and preserve
absent-link no-op behavior. Implementation `d36c2b7`, formatting fixes
`c672987` and `671b2cf`; [exact-head CI 41514233093](https://github.com/ekkus93/blueroute/actions/runs/41514233093)
**passed**. This is only one rollback primitive, not a proven atomic BlueZ
ownership lease: concurrent replacement, restart reconciliation, production
PANU establishment, verified enrollment, control-session lifecycle, and
physical join acceptance remain OPEN. Production preflight remains fail-closed.

**Dependency:** The existing transactional coordinator, fail-closed state handling, rollback tests and authorization are implemented (see `docs/P6-004-JOIN-ORCHESTRATION.md`). The production `JoinNetwork` preflight *intentionally* returns `CapabilityUnavailable` until authenticated P7-001..P7-004 control sessions are available. Address assignment groundwork from P6-005 is complete but production join is not. Do not equate an acceptance-probe PANU connection with an authenticated member.

- [x] implement transaction/rollback and authorization orchestration groundwork.
- [x] establish PANU link. (hardware-test build on the rig, 2026-12-11)
- [x] obtain/assign IP. (hardware-test build on the rig, 2026-12-11)
- [x] start control session. (hardware-test build on the rig, 2026-12-11)
- [x] mark joined only after required networking succeeds. (wrong-key join refused and cleaned up on the rig, 2026-12-11)

**Acceptance**

- Compatible node joins without manual Bluetooth/network shell commands.

**P6-004 two-machine join proven on one adapter pair (2026-12-11):** with `be9ed69` gate-open
hardware-test builds, an Intel `8087:0a2a` client joined an Intel AX200 host using only BlueRoute
commands (after Bluetooth pairing), refused a wrong host key with full cleanup, left, rejoined,
and survived restarts, link loss and key revocation. Eight defects found there were fixed
(RIG-10..13, RIG-16, RIG-18, RIG-12). See [join evidence 2026-12-11](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md). The production gate is still closed: opening it
is a maintainer decision, and the acceptance above holds for this adapter pair only. Do not mark
P6-004 complete until that decision and the remaining items (P6-007 multi-client, reboots) are
settled.

**Maintainer decision (2026-12-11):** keep production join closed for now. Revisit after a run
with a third machine, or at least a reboot test, since reboots, multiple clients and the
two-way-load session drop are unproven.

**P6-004 hardware-test join switch (software-only, 2026-11-12):** **Maintainer decision (2026-11-12):** a default-off `experimental-join` Cargo feature, never a runtime setting. `open_join_gate_for_hardware_testing` opens the gate only in a feature build with the confirmed-host record, control TLS, commit-time authorization and restart record store all wired (otherwise a feature build fails to start); the build logs an `experimental_join_enabled` warning and reports `+experimental-join` in its diagnostics version. Tests cover every missing-dependency refusal, refusal without the feature, and a guard that the feature is never a default. Rig instructions are in `docs/HARDWARE_ACCEPTANCE_BACKLOG.md`. With P7-003 typed host enrollment, a two-machine join can now be attempted from the CLI on a rig; **no hardware run has happened and production JoinNetwork stays closed in every packaged and CI build.**

**P6-004 production wiring design PROPOSED (2026-11-07, docs only):** [P6-004-JOIN-ORCHESTRATION.md](P6-004-JOIN-ORCHESTRATION.md) now has an unreviewed addendum covering host identity (D1), the untrusted peer locator (D2), the pinned authenticated dial (D3), per-network session ownership and link loss (D4) and staged, default-off enablement (D5), with four open questions for the maintainer. No code changed and no subtask is ticked; production `JoinNetwork` stays fail-closed. **Review finding R1 (2026-11-07):** the existing peer approval/pin layer only authorizes nodes whose local `current_network` is the target, so it cannot authorize a joiner; the maintainer chose option A (a separate joiner-side pending-join record). **Software started (2026-11-07):** `apps/daemon/src/pending_join.rs` stores the operator-confirmed host (not membership, never changes `current_network`) with deterministic tests. API 1.2 now carries PolicyKit-gated `RecordJoinHost`/`ClearJoinHost` and the CLI has `peer set-join-host`/`peer clear-join-host`. The join commit now enrolls the confirmed host key and trusts the host before saving `Member` (rolled back on failure), and clears the pending record on commit or failed attempts. A peer locator, `establish_panu` and a supervised control session (one worker per network, panic-safe, stoppable) exist behind a default-off `hardware_verified` flag that nothing in production can set. **Review finding R2:** joined-client leave (stop supervisor, remove IP, disconnect PANU, then clear `Member`; retryable on failure) now exists in software and falls back to host leave for non-clients; restart reconciliation of a joined client (P6-009) does not exist and must be built before the gate can open. The remaining subtasks (restart reconciliation, two-machine hardware acceptance) are open; production `JoinNetwork` stays fail-closed.

**P6-004 join transaction concurrency guard (software-only, 2026-10-17):**
`TransactionalJoinNetworkOperations` now holds an atomic compare-and-swap
in-flight guard across durable membership reads, PANU/IP/control attempts,
final membership write, and all reverse-order rollback paths. Overlapping
same-network or different-network join requests fail with `InvalidState`
**before** any additional networking mutations; dropping a suspended async
join releases the guard without claiming membership. Deterministic
pending-preflight/cancellation tests verify serialization and recovery, with
the production P7 authentication preflight still fail-closed. The source
commit was `891d5d8d`; an overlapping change cancelled its CI before checks.
Another concurrently running session reconciled a rustfmt issue in
`fd2de94215ab04fdae8a16193ca14885551a012d`. Full
[exact-head CI 39100771543](https://github.com/ekkus93/blueroute/actions/runs/39100771543)
**passed** at `fd2de94215ab04fdae8a16193ca14885551a012d`.
**Limits:** this guard applies to a single live join coordinator; it is not
cross-process locking or daemon-restart ownership reconciliation. Production
PANU linking, independently approved TLS enrollment, authenticated control
session, successful joined-state transition and physical Bluetooth acceptance
remain OPEN. Do not mark P6-004 complete.

**P6-004 rollback-phase join concurrency regression (software-only, 2026-10-17):**
A deterministic fake-runtime test now suspends after a control-session
authentication failure *while reverse-order IP teardown is pending*. It
verifies that attempted same-network and different-network joins fail
closed before any additional PANU/IP mutation; releasing the cleanup
continues to PANU disconnect and preserves the original typed
`AuthenticationFailed` result. Subsequent join attempts can run,
and durable membership remains uncommitted after both failed joins.
[Exact-head CI 39101249045](https://github.com/ekkus93/blueroute/actions/runs/39101249045)
**passed** at `55c33b7e4cda70327056571d6c7fc31c15617beb`.
The test uses synthetic callbacks; it does not exercise live PANU,
privileged teardown, network recovery after cancellation during cleanup,
production authenticated TLS enrollment or physical Bluetooth traffic.
P6-004 stays IN PROGRESS.

**P6-004 ambiguous IPv4 failure safety (software-only, 2026-10-18):**
`TransactionalJoinNetworkOperations` now preserves its fail-closed join
reservation when `configure_ip` returns an error without an owned IP
lease. Even after a successful PANU disconnect, a partially applied
NetworkManager address/profile cannot be ruled out, so subsequent joins
are denied until P6-009 runtime observation/reconciliation. A deterministic
failure-injection regression checks that the second attempt makes no
additional PANU or IP mutations. Implemented on `master` at
`93f7df6d4e24674530800c54b4b1997a6d98c0ad`; [exact-head
CI 39105713905](https://github.com/ekkus93/blueroute/actions/runs/39105713905)
passed format, Clippy, Rust/workspace tests, fake socket and D-Bus
checks. The coordinator remains an in-process guard, not daemon-restart
recovery, production authenticated join, a live Bluetooth PAN test or
a general automatic reconciliation implementation.

**P6-004 zero-network API boundary (software-only, 2026-10-18):**
The join coordinator itself now rejects the all-zero `NetworkId` before
preflight, PANU/IP operations or durable membership writes. The
regression also verifies that a subsequent valid fake-runtime join
remains possible. Committed at
`f738b687c382baade04cea5f6f4292b636415b47`.
The implementation had no discoverable standalone CI run;
the first combined run 39106020524 failed rustfmt only, which
was corrected at `551aed4abc852b57aaafe69e5648f361a3db5fbc`.
[Exact-head CI 39106148876](https://github.com/ekkus93/blueroute/actions/runs/39106148876)
passed formatting, workspace checks, Clippy, unit/integration
tests and packaging checks. This does not enable live joining
or satisfy hardware acceptance.

**P6-004 ambiguous control-session startup failure (software-only, 2026-10-18):**
After `start_control_session` returns an error without an owned
`JoinControlSession`, the coordinator still performs reverse-order
IP lease removal and PANU disconnect, but now **keeps the join
reservation fail-closed** even if those two cleanups succeed: neither
operation proves that a partly opened TLS/control socket was closed.
Simulated control authentication failure and paused rollback tests
verify that no later join restarts preflight/PANU/IP work until a
separate P6-009 runtime reconciliation is available. This supersedes
the older rollback-phase test description that said a new join could
run immediately after cleanup. Implemented at
`a6cc7248325769b6c3952de31050fe3c1f8e72dc`.
Its initial run 39106451974 was canceled when a validation
of the older `f738b687` revision started; the subsequently
reconciled combined head `5993f862b3955956d21fb257d4c2eb7f4e567200`
[passed exact-head CI 39106611458](https://github.com/ekkus93/blueroute/actions/runs/39106611458)
including formatting, Clippy, Rust/workspace tests and broker checks.
This is a qualified rollback safety regression, **not** a live daemon
control session, production JoinNetwork or Bluetooth hardware acceptance.


**P6-004 wrong-network authenticated-session rejection (software only, 2026-10-21 UTC):**
The transactional join coordinator now independently verifies that a returned
authenticated control session belongs to the requested `NetworkId` *before*
persisting membership. Wrong-network session handles produce
`AuthenticationFailed` and run reverse-order control/IP/PANU cleanup; a
deterministic fake-runtime negative test proves no membership commit and a
clean retry guard. Source [433e6e9c](https://github.com/ekkus93/blueroute/commit/433e6e9c2e6daca9643b1521683e1219f0f92b9d),
rustfmt fix [94d0a83e](https://github.com/ekkus93/blueroute/commit/94d0a83e8a739ceb85ec7a177a27ec28686463ff),
[exact-head CI 39534920061](https://github.com/ekkus93/blueroute/actions/runs/39534920061)
**PASSED**. This proves only a simulated join transaction boundary, not an
independent enrollment UX, daemon-owned authenticated PAN/TLS session,
production P6-004 JoinNetwork or physical Bluetooth qualification;
P6-004/P7-003/P7-004 remain OPEN and hardware acceptance DEFERRED.


**P6-004 foreign IP lease ownership guard (software only, 2026-10-21 UTC):**
The transactional coordinator refuses to accept an IP lease whose durable owner
network or interface differs from the requested network and established PANU
link. Such a lease cannot authorize membership or be passed to an address
removal operation that might affect foreign state. The known PANU link is
disconnected; join attempts remain reserved pending separate P6-009 runtime
reconciliation, even if PANU teardown succeeds. Deterministic negative tests
cover both foreign-network and wrong-interface leases, no membership commit,
no foreign address removal and refusal of a second join. Source
[a5461036](https://github.com/ekkus93/blueroute/commit/a546103665472daa829194a805d7c125b309775c);
[exact-head CI 39535526491](https://github.com/ekkus93/blueroute/actions/runs/39535526491)
**PASSED**. This is simulated backend safety, not independently confirmed
TLS enrollment, a daemon-managed PAN control session, production JoinNetwork
or physical Bluetooth qualification; P6-004 and P7 authentication/runtime
acceptance stay OPEN and hardware acceptance remains DEFERRED.


**P6-004 private-IPv4 lease validation (software only, 2026-10-21 UTC):**
The generic join coordinator rejects a returned IP lease whose address is
public IPv4, loopback IPv4 or IPv6, even if its network and interface owners
match the established PANU link. The coordinator does not promote such a lease
to an authenticated control session or persist membership. It disconnects
the known PANU link but quarantines the unknown IP side effect: subsequent
join attempts require separate P6-009 ownership reconciliation rather than
blindly removing an untrusted address. Three deterministic fake-runtime
negative regressions cover public, loopback and IPv6 leases, absent control
setup/address deletion and fail-closed retries. Source
[311be72d](https://github.com/ekkus93/blueroute/commit/311be72d31dea419669b316b776955cdcb4c1cf4),
rustfmt [d517434c](https://github.com/ekkus93/blueroute/commit/d517434c9f7ad404087696e11239ae3dfc1219dc),
Clippy correction [d5ba57f5](https://github.com/ekkus93/blueroute/commit/d5ba57f53152e81f4447d13826b3f229583cd39e);
[exact-head CI 39541029380](https://github.com/ekkus93/blueroute/actions/runs/39541029380)
**PASSED**. This is a simulated v1 private-IPv4 boundary, not authenticated
daemon/PAN integration or production P6-004 JoinNetwork. P6-004/P7-003/P7-004
remain OPEN and hardware acceptance DEFERRED.


**P6-004 deterministic PANU IPv4 lease verification (software only, 2026-10-21 UTC):**
The transactional coordinator now derives the exact expected `first_client`
address/prefix for the requested `NetworkId` using its configured
`Ipv4AddressPool` **before** runtime mutations. After PANU/IP setup, a
same-owner same-interface private IPv4 lease from another star or with a
different prefix length is rejected as `AddressConflict`; the unknown
address is not blindly removed, the known PANU link is disconnected, no
control session starts and no membership is persisted. Retry remains
blocked pending separate P6-009 reconciliation. Two deterministic negative
tests cover foreign-star and wrong-prefix leases; a custom-pool test checks
the production coordinator preserves its supplied configuration and
still fails closed on unimplemented authenticated join. Source
[77325b34](https://github.com/ekkus93/blueroute/commit/77325b34107da51647b5119deebb56c37583f95e),
rustfmt fix [3bef80f4](https://github.com/ekkus93/blueroute/commit/3bef80f4c64f6e0c238b466832f9a1e5f3e37f57),
[exact-head CI 39541783338](https://github.com/ekkus93/blueroute/actions/runs/39541783338)
**PASSED**. This is software-only deterministic IP ownership validation, not
a live authenticated daemon/PAN TLS session, independently verified key
enrollment, production JoinNetwork or physical Bluetooth acceptance.
P6-004/P7-003/P7-004 stay OPEN and hardware acceptance remains DEFERRED.

## P6-005 — Implement IPv4 allocation for one star

- [x] select private subnet policy.
- [x] detect route conflicts.
- [x] assign addresses.
- [x] avoid unnecessary durable transient state.

**Acceptance**

- Repeated create/join cycles do not accumulate conflicts.
- **COMPLETE (scope: IP allocation, not P6-004 authenticated join):** merged at `c2db78108ba27c82e961bd0d0092d6a0ad459b42`, exact-head CI passed, two live NetworkManager apply/remove cycles recorded in `docs/P6-005-HARDWARE-EVIDENCE-2026-09-02.md`. See `docs/P6-005-IPV4-ALLOCATION.md`.

## P6-006 — Prove ordinary application traffic

**Two distinct gates:** Existing [PR #41](https://github.com/ekkus93/blueroute/pull/41) supplied the standalone host/client acceptance programs, kernel IPv4 adapter, TCP/UDP helper and runbook. The existing code was **reconciled directly onto `master`**, not reimplemented, at `eca4a3bed8d29d484f8ac35b46601580fbe3cea6`; exact-head [CI 38688388357](https://github.com/ekkus93/blueroute/actions/runs/38688388357) passed. PR #41 itself remains open after its earlier automated merge-gate attempt was rejected; direct code reconciliation is not a PR merge/closure. **SOFTWARE COMPLETE for the acceptance tooling; HARDWARE DEFERRED** for all original two-machine traffic requirements. This does not enable production JoinNetwork or establish Bluetooth data-path success.

- [x] qualify and reconcile existing PR #41 software acceptance tooling onto `master` (PR closure still pending; no duplicate PR).

**Additional P6-006 software qualification (2026-10-14):** Mocked socket contract tests now verify actual script sequencing, strict UDP payload/loss summary and TCP SHA-256 mismatch rejection ([exact-head CI 38689429987](https://github.com/ekkus93/blueroute/actions/runs/38689429987), `7af480b252eb0ad4e0ef6e69c1732af5e8dcb800`). Real localhost TCP and UDP end-to-end smoke tests using the original Python helper also pass [exact-head CI 38689620724](https://github.com/ekkus93/blueroute/actions/runs/38689620724) at `dfcdcc2205b1bfd8d50d6a46b378a457e4b13816`. These are **SOFTWARE COMPLETE / HARDWARE DEFERRED**, not proof of Bluetooth PAN, two computers, Wi-Fi exclusion, independent DNS, or authenticated production JoinNetwork. Additional fail-closed UDP-source validation prevents 256 valid datagrams from different source endpoints from being combined into a false single-transfer PASS; a deterministic adversarial regression and localhost smoke tests passed [exact-head CI 38690957388](https://github.com/ekkus93/blueroute/actions/runs/38690957388) at `5a92748d0535539d070edf398882492de9cce878`.
- [x] ping. (2026-12-11, through a BlueRoute join on one adapter pair: 100/100; [join evidence 2026-12-11](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md))
- [x] SSH. (2026-12-11: PASS over the PAN)
- [x] TCP bulk transfer. (2026-12-11: 16 MiB both ways, SHA-256 matched)
- [x] UDP test. (2026-12-11: paced 0 lost; bursts lost 1–5 of 256)
- [x] separate raw IP success from name-resolution behavior. (2026-12-11: raw IP passed; names resolve only through mDNS to the wired address)

**Acceptance**

- Applications require no BlueRoute-specific library.

## P6-007 — Add third and subsequent clients

- [ ] connect multiple PANU nodes up to conservative local capability/policy ceiling.
- [ ] concurrent traffic.
- [ ] expose capacity/capability diagnostics.

**Acceptance**

- Stable multi-client star works at documented count for tested adapter.
- Count is not treated as universal.

**P6-007 live authenticated-peer diagnostics (software-only, 2026-11-12):** the host control worker publishes the peers holding an authenticated control session every tick (cleared when the listener retires or the worker stops), and API 1.4 reports them in `DiagnosticSnapshot.authenticated_control_peers`. `blueroute diagnostics show` (and `--summary`) prints "N of a policy ceiling of M (source; not a measured controller limit); control sessions, not observed PANU links", and "unavailable" when not reported. A real-TLS worker test checks the list follows admission of two peers, revocation of one and shutdown; a CLI test checks the labels. **Still open:** an observed PANU-link count; the subtask boxes stay unticked.

**P6-007 policy-ceiling admission (software-only, 2026-11-12):** **Maintainer decision (2026-11-12):** enforce the ceiling by refusing the control session, not by dropping the PANU link (BlueZ attaches the radio link before any session exists and has no admission hook, and the host has no authenticated NodeId-to-device mapping). The host control worker now admits a newly authenticated peer only while fewer distinct peers than `connection_policy_ceiling` hold sessions; a peer that already holds one never counts twice, and an unknown or zero ceiling refuses everyone. A refused peer is sent Goodbye and its session is dropped (socket closed, registry generation retired); its PANU link is left alone, so its radio slot is not freed. Only the ceiling, which is configuration, is read from the startup capability snapshot; NAP ownership is observed separately, so a host whose adapter was off at daemon start is not locked out. The fixed 32-session cap remains as an upper bound. Tests: the rule (below, at and over the ceiling, repeat peer, unknown and zero ceiling) and a real mutual-TLS worker test with a ceiling of 1 (second peer refused and closed, first unaffected; after the first says Goodbye the second is admitted). A refused client's reconnector retries with backoff, then gives up. Physical multi-client behavior and the real per-adapter limit remain open.

**P6-007 concurrent reservation model (software-only, 2026-10-17):** A generation-scoped, mutex-serialized NAP admission ledger now counts in-flight reservations alongside active modeled clients, rejects duplicate pending attempts and overbooking, promotes only matching generations and ignores stale teardown callbacks. Four deterministic tests include a 16-thread/three-slot race, stale-generation retirement, idempotent activation and unknown-capability denial. This is **in-process policy only**: it is not wired to daemon PANU admission, independently authenticated attachment observations, actual radio client counts or concurrent physical traffic. Four ledger tests and locked workspace checks passed [exact-head CI 39066719628](https://github.com/ekkus93/blueroute/actions/runs/39066719628) at `7e56fb825040de1316846210851ae64ab0c5db57`.

**P6-007 NAP admission planner (software-only, 2026-10-17):** `blueroute_core::plan_nap_client_admission` evaluates a caller-supplied list of already authenticated active PANU NodeIds against explicit locally sourced adapter/NAP capabilities and `connection_policy_ceiling`. It refuses unknown/zero ceilings, duplicate/zero identities, impossible over-capacity observations and a new client at capacity, while allowing a repeat admission of an existing peer without consuming another slot. Five negative/positive deterministic tests passed [exact-head CI 39064441580](https://github.com/ekkus93/blueroute/actions/runs/39064441580) at `42cede7a93b5bd5fe8e1abbbd06fbc6d48f518dd`. The planner does **not** authenticate peers, serialize concurrent admission in the daemon, attach PANU hardware, send TCP/UDP traffic, or establish a device's real simultaneous-link ceiling. P6-007 remains IN PROGRESS; all three original checkboxes remain open for end-to-end completion. See [evidence](P6-007-MULTICLIENT-ADMISSION-POLICY-2026-10-17.md).

**P6-007 capacity CLI diagnostics (software-only, 2026-10-17):** `blueroute capability show` now prints a source-labeled NAP policy ceiling and explicitly marks active attached PANU count unavailable; `--json` retains the original typed response. This avoids inferring measured controller capacity or live client state from a conservative default. Formatter/JSON tests passed [exact-head CI 39064822988](https://github.com/ekkus93/blueroute/actions/runs/39064822988) at `c29f09760a82e57ec07e92031ef1995a4c89a238`. Runtime peer-count diagnostics and physical acceptance remain OPEN. See [evidence](P6-007-MULTICLIENT-ADMISSION-POLICY-2026-10-17.md).

**P6-007 unexpected owner-drop occupancy hardening (software-only, 2026-10-17):** A registered NAP control owner dropped after an independently observed PANU attachment now leaves its active generation-scoped capacity occupied, even if TLS ends or the owner is unwound; pending reservations still release normally. The owner exposes a cloneable exact detach ticket for later independently verified PANU teardown, and stale tickets cannot retire a replacement. Two deterministic regressions and strict locked workspace checks passed [exact-head CI 39089631145](https://github.com/ekkus93/blueroute/actions/runs/39089631145) at `a6be95912f48a8f162f503945e0c78502c2e319d`. **Production daemon BlueZ observation, orphan reconciliation, authenticated enrollment and physical multi-client traffic remain OPEN**; all P6-007 checkboxes remain unchecked. See [evidence](P6-007-MULTICLIENT-ADMISSION-POLICY-2026-10-17.md).

**P6-007 generation-scoped detach and failed-activation occupancy (software-only, 2026-10-17):** The NAP owner now accepts only a matching TLS exporter generation for confirmed-detach callbacks, closing its socket before releasing capacity. An independently observed PANU attachment is recorded *before* ledger activation, so a concurrent policy downgrade or failed activation retains pending occupancy through TLS loss/owner drop until independently verified detach or owned NAP shutdown. Two deterministic regressions and strict workspace checks passed [exact-head CI 39090162641](https://github.com/ekkus93/blueroute/actions/runs/39090162641) at `6a2ea7f18da6b6e626dda8850bef2e565590f0b0` (generation detach also passed [CI 39089969164](https://github.com/ekkus93/blueroute/actions/runs/39089969164) at `3fea6cdf7e4426e9a96dc2cf517a4a5fe23bf51d`). **Still no live BlueZ attach/detach observation, authenticated enrollment, production JoinNetwork or physical multi-client traffic**; all P6-007 checkboxes remain open. See [evidence](P6-007-MULTICLIENT-ADMISSION-POLICY-2026-10-17.md).

**P6-007 TLS-loss/active NAP capacity ownership (software-only, 2026-10-17):** `RegisteredNapControlOwner` wraps an already pinned, approved, registry-owned TLS control session and a NAP reservation. Pending reservations are released on TLS loss; activated reservations remain occupied until the caller independently confirms PANU detachment or completes owned NAP shutdown. Stale session callbacks cannot retire a replacement. The formatting and public API export corrections for commit `ea0224cf` passed [exact-head CI 39088779662](https://github.com/ekkus93/blueroute/actions/runs/39088779662) at `2251855bc55a7298502a195c0fd31acaa2552b67`. **No live daemon Bluetooth attachment/detach observation or physical multi-client test occurred.** The daemon must retain the exact detach ticket and reconcile independent PANU detach; unexpected owner drop now conservatively retains observed capacity. See [evidence](P6-007-MULTICLIENT-ADMISSION-POLICY-2026-10-17.md).

**P6-007 observed detach callback identity scope (software-only, 2026-10-17):** `RegisteredNapControlOwner::confirm_observed_detach_if_current` now requires an exact NetworkId, NodeId and TLS-exporter generation match to the reservation before closing the control socket or releasing NAP capacity. A mismatched or duplicate callback has no effect on the current attachment, and the existing generation-scoped ledger still prevents stale replacements from being retired. Negative tests for wrong network, wrong peer and stale generation, plus a two-client simulated callback-isolation regression, passed [exact-head CI 39090592243](https://github.com/ekkus93/blueroute/actions/runs/39090592243) at `7324f11e058650ab8ed43ce178b03d870b6981f2`. These are synthetic software checks: authenticating BlueZ detach observations and wiring them into the production daemon remain OPEN. [Evidence](P6-007-MULTICLIENT-ADMISSION-POLICY-2026-10-17.md).

**P6-007 concurrent retire/reconnect safety (software-only, 2026-10-17):**
A new 48-round synchronized regression in `nap_admission_ledger.rs` races
an attached peer's exact-generation retirement against same-peer readmission.
It verifies that an admitted replacement receives a distinct generation,
stale detach cannot free the successor's pending or active capacity, and
accounting returns to zero after explicit cleanup.
[Exact-head CI 39094475449](https://github.com/ekkus93/blueroute/actions/runs/39094475449)
passed at `192d7755783029e205f767b564036c91feb9264c`;
see [P6-007 evidence](P6-007-MULTICLIENT-ADMISSION-POLICY-2026-10-17.md).
**This does not implement authenticated production PANU attachment detection,
physical multi-client traffic or measured controller capacity. P6-007 remains
IN PROGRESS and all three physical/end-to-end criteria remain unchecked.**

## P6-008 — Implement leave-network operation

- [x] daemon API/CLI leave request performs idempotent teardown of an actively owned local-host NAP, advertisement, bridge and address; clears current member flags while retaining peer trust.
- [ ] tear down a joined client's PANU link, address and authenticated control session (depends on production P6-004 join runtime). **SOFTWARE COMPLETE / HARDWARE DEFERRED:** observation-based joined-client leave landed with P6-009 S3 (`apps/daemon/src/client_leave.rs`); it cannot run until the join gate opens.
- [ ] recover leave ownership after daemon restart instead of clearing membership when runtime ownership is unknown (depends on P6-009 reconciliation). **SOFTWARE COMPLETE / HARDWARE DEFERRED (2026-11-12):** when no host runtime is retained (a restart whose restore failed), host leave removes the NetworkManager addresses and profiles carrying this network's ownership (`remove_owned_network_state`, NetworkManager only so it works while `bluetoothd` is down) and then clears membership. BlueZ drops the NAP registration and advertisement with the old D-Bus connection, so nothing Bluetooth-side is left to remove. A retained runtime for another network or with mismatched state is still refused, and a failed cleanup keeps membership for a retry. A table test covers owned-only removal, foreign state kept, Bluetooth untouched and idempotence; the Linux path has no hardware run yet.

**Software partial (2026-10-15):** Local-host leave is available as `blueroute network leave`. It fails closed when durable membership exists but the daemon cannot confirm an active owned host runtime; restart recovery and client-side leave remain open. A failed runtime teardown keeps durable membership unchanged, and a failed membership write attempts to restore the host runtime. Trust is retained and peer member flags are cleared only after successful host cleanup.

**Rig evidence (2026-12-12, `d800003`, experimental-join build, one adapter pair):** an ordinary joined-client leave, a host leave with a joined client attached (run by the desktop user through PolicyKit's password prompt) and a joined-client leave after the host device was removed from the client's BlueZ all passed, with no change outside BlueRoute's own state on either machine ([evidence](BR-RIG-EVIDENCE-2026-12-12.md)). The third-device preservation case and the production gate remain open, so the boxes stay as they are.

**Rig evidence (2026-12-12 evening, `6151bd1`, the consolidated-review candidate)**
([record](BR-RIG-EVIDENCE-2026-12-12.md#ccr-qualify-01-and--03-the-rig-candidate-6151bd1-2026-12-12-evening)): after the C-02 transactional leave, a host leave with a joined client and a
joined-client leave while the host kept hosting both passed. The host leave's only change outside
the client was BlueRoute's own bridge profile, and the client's leave restored its NetworkManager
state to the pre-join list. The client ran the same source with the hardware-test join gate, so
the joined-client box above stays SOFTWARE COMPLETE / HARDWARE DEFERRED until production join
opens. The installed package's removal of a committed but unfinished host leave passed on the
client machine ([CCR-QUALIFY-04](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-qualify-04-installed-package-checks-on-the-client-machine-c-2026-12-12)). The earlier `d800003` results above stand at their
revision.

**Acceptance**

- Leave is idempotent and leaves no stale data-plane state.

## P6-009 — Implement daemon restart reconciliation

- [x] reload durable local-host membership on daemon startup and attempt idempotent NAP, advertisement, bridge and address restoration.
- [x] re-observe NetworkManager-owned addresses and active IPv4 prefixes with interface provenance; ignore only the exact persisted BlueRoute address on its owned interface.
- [x] keep durable membership intact and report degraded health if restoration fails, so a later daemon restart can retry.
- [ ] restore a joined-client PANU/control session (depends on production P6-004 and durable host/client role). **Design PROPOSED (2026-11-09):** [P6-009-CLIENT-RECONCILIATION.md](P6-009-CLIENT-RECONCILIATION.md); finding F1: startup reconciliation currently treats every persisted `Member` as a host and would start hosting a joined client's network, so a persisted role (schema v3) must land before the join gate can open. **S1 (persisted role, schema v3, refuse to host a client) implemented 2026-11-09. S2 (host-device hint), S3 (observation-based leave), S4 (reconciler logic), S5a (production runtime and bounded backoff), S5b (background reconnect, API 1.3 `GetClientLink`/`RetryClientReconnect`, health) and S5c (CLI `network link`/`network reconnect`, desktop retry) are SOFTWARE COMPLETE (2026-11-12, see the design doc). S6 wrote the two-machine checklist in [HARDWARE_ACCEPTANCE_BACKLOG.md](HARDWARE_ACCEPTANCE_BACKLOG.md#p6-009-joined-client-restart-checklist-s6-partly-run-2026-12-11) (not run). This subtask is **SOFTWARE COMPLETE / HARDWARE DEFERRED**: it cannot be exercised until the join gate opens, and every mutating client-runtime call shares that closed gate, so nothing here touches Bluetooth yet.**
- [ ] live acceptance with pre-existing PAN links and recovery after radio/service restart.

**Software partial (2026-10-15):** Startup reconciliation is implemented for locally hosted networks. It does not infer a host/client role from Bluetooth addresses or untrusted observations; current JoinNetwork remains fail-closed. Service restarts while the daemon stays running and physical PAN recovery remain open.

**Acceptance**

- Daemon restart requires no reboot/manual cleanup.

## P6-010 — Implement link-loss reconnect

- [ ] detect lost peer.
- [ ] degraded/reconnecting state.
- [ ] bounded backoff.
- [ ] restore health when peer returns.

**SOFTWARE COMPLETE / HARDWARE DEFERRED (2026-11-12, joined-client side):** `ClientReconnector` (`apps/daemon/src/client_link.rs`) keeps watching the supervised control session once a joined client is established, after a restart reconnect or a fresh join (`joined`, called after a successful `JoinNetwork`). When the session ends by itself (the supervisor's PANU, TLS or idle checks fail) it collects the worker and runs a fresh bounded reconnect with the P6-009 policy (25 attempts since 2026-12-11, was 8: about 30 minutes; 2 s doubling to a 60 s cap): `network link` shows `connecting`/`waiting` and health `Reconnecting`; it returns to `established` and Healthy when the host is back, or ends in `gave_up` (Degraded, membership kept) and waits for `blueroute network reconnect` or the desktop "Try connecting again". A session stopped by a leave is not a loss, and cancel or a newer run ends the watch. Tests use real supervised workers that end by themselves: loss then recovery, loss that exhausts the budget then a user retry, a fresh join watched without redialing, and a leave not treated as a loss. Detection is the client supervisor's: it checks the matching PANU link and the owned lease once a second and ends on a failed heartbeat write (every 5 s), plus a 1 s watch tick. The client reads no inbound idle deadline, so a host that stops answering while its PANU link stays up may go unnoticed until a heartbeat write fails. **Not done:** the host side does not reconnect (a lost client re-dials it), and nothing has run on a radio: every client-runtime mutation shares the closed join gate. The subtask boxes stay unticked until the acceptance below is shown on hardware.

**Rig observation (2026-12-12 evening, `6151bd1`, client on the hardware-test join build)**
([record](BR-RIG-EVIDENCE-2026-12-12.md#ccr-qualify-01-and--03-the-rig-candidate-6151bd1-2026-12-12-evening)): an induced Bluetooth disconnect on the client (no BlueRoute leave) was
detected within 2 s ("reconnecting", attempt 1) and recovered by itself in 10 s, health Healthy
again. This is an induced disconnect, not range loss, so the boxes stay open for the range-loss
acceptance.

**Acceptance**

- Range-loss/recovery works on physical test hardware without manual commands.

## P6-011 — A join refused before any link is made must not block later joins

Found in the 2026-12-12 rig run ([evidence](BR-RIG-EVIDENCE-2026-12-12.md#p6-011-a-refused-join-blocked-later-joins)):
a join refused because the client's BlueZ record of the host lacked its network service (RIG-21)
left the join guard held. Every later join failed with "another BlueRoute join operation is already
in progress or requires runtime reconciliation" until the daemon restarted, though nothing had been
set up: no BlueRoute-owned NetworkManager profile and no PAN interface.

- [x] find why `panu_attempt_retired` did not prove the refused attempt left nothing (or move the
      RIG-21 network-service check, and any other check that changes nothing, before
      `mutation_started`).
- [x] tests: a join refused by the network-service check, then a second join that is admitted.

**Software (2026-12-12):** the cause was in the BlueZ observation, not the join guard. A device
cached without its network service has no `org.bluez.Network1` interface, and BlueZ answers a read
of it with `org.freedesktop.DBus.Error.InvalidArgs` "No such interface 'org.bluez.Network1'"
(confirmed on H's BlueZ). `network_interface_is_absent` in `crates/blueroute-linux/src/pan.rs`
knew only `UnknownObject`, `UnknownInterface` and `DoesNotExist`, so `observe_panu` failed and
`panu_attempt_retired` could not prove the attempt left nothing. That exact reply now counts as
"no network interface", so such a device has no PAN link; any other `InvalidArgs` stays an error.
The same check serves `panu_device_present` and the host's client disconnect. Test:
`a_device_without_the_network_interface_has_no_link` (both zbus error forms, and two other
`InvalidArgs` replies that must stay errors). The join guard's release after a proven-clean failed
attempt was already covered (RIG-22); the two together have no end-to-end test (it needs a
stand-in BlueZ that answers like the real one), so the rig acceptance below stands in for it.

**Rig acceptance met (2026-12-12, C on 93e48cd, H on 37f435a)**
([evidence](BR-RIG-EVIDENCE-2026-12-12.md#p6-011-rig-check-of-the-fix)): with C's record of H
lacking the network service, three joins in a row were each refused with the RIG-21 message (never
the guard error); after pairing again with H's network running, C joined in 4 s, all without a
daemon restart. The open box above (an automated end-to-end test) is the only item left.

**End-to-end test (2026-12-12):** `join_network::refused_join_bus_tests::a_refused_join_does_not_block_the_next_over_a_private_bus` runs the real join coordinator and
`LinuxJoinRuntime` (gate opened for the test) on a private bus, with the real BlueZ and
NetworkManager backends. A stand-in BlueZ answers as H's BlueZ did: the host's record has no NAP,
and a read of its `org.bluez.Network1` properties gets `InvalidArgs` "No such interface
'org.bluez.Network1'". Three joins are each refused with the RIG-21 message, never the guard's.
After each refusal the retired check runs, with no owned profile and no link. With NAP then
listed, a fourth join gets past the check to NetworkManager's link setup, and a fifth is admitted
after that one fails. With `bluez_lacks_network_interface` disabled, the second join fails with
"another BlueRoute join operation is already in progress or requires runtime reconciliation", the
rig failure. It runs in CI. P6-011 is complete.

**Acceptance**

- On the rig, a join refused for a missing network service, followed by re-pairing, joins without
  a daemon restart.


## P6-012 — A join can miss a host advertisement that is rarely received

Found in the 2026-12-12 rig run on `6151bd1` ([evidence](BR-RIG-EVIDENCE-2026-12-12.md#observation-the-hosts-advertisement-is-rarely-received-p6-012)):
a join was refused after its 30 s scan with "no nearby device is advertising that BlueRoute
network", although H was advertising it. A `btmon` capture on C received H's BlueRoute
advertisement once in 25 s. C's BlueZ meanwhile cached H's previous network. The retry joined in
7.6 s. Nothing was set up by the refused attempt.

**Status (2026-12-13):** COMPLETE on one adapter pair (two Intel controllers), each tried as the
scanner. Fixed in `89c5fb8`; C scanning ([evidence](BR-RIG-EVIDENCE-2026-12-12.md#p6-012-the-network-scan-with-the-controllers-duplicate-filter-off-2026-12-13-89c5fb8)), H's AX200 scanning on `b227d5e`
([evidence](BR-RIG-EVIDENCE-2026-12-12.md#adapter-repair-on-b227d5e-and-p6-012-with-the-other-controller-scanning-2026-12-13)). Other controllers are untested.

- [x] find why H's network advertisement reaches C so rarely (advertising interval, the other
      advertisement H's controller interleaves, C's scan parameters), on more than one adapter.
      Found on C's controller: a plain scan turns on the controller's duplicate filter, so of H's
      two advertisements only the first heard is reported each scan cycle, and LE scanning pauses
      for the classic inquiry. H's AX200 as the scanner (2026-12-13): its duplicate filter is also
      on for the plain scan and off for the new one; first reports came 0.03 to 2.6 s into the new
      scan against 3.9 to 6.5 s for the old ([evidence](BR-RIG-EVIDENCE-2026-12-12.md#adapter-repair-on-b227d5e-and-p6-012-with-the-other-controller-scanning-2026-12-13)).
- [x] decide the fix: a longer or adaptive scan budget, explicit advertising intervals, or a
      refusal message that says the host may need a moment and to try again. Decided: BlueRoute
      network scans (join lookup, `discover start`) set an LE-only filter with an RSSI threshold
      of -127, so the kernel turns the controller's duplicate filter off; the 30 s budget is kept,
      and a refusal says to check the host and try again (`89c5fb8`).
- [x] tests for whatever changes; a rig run where a join made right after the host creates its
      network succeeds without a manual retry. Private-bus scenarios in `advertisement_lifecycle`
      (they fail without the filter call); on the rig, the network's advertisement arrived 0.8 to
      3.4 s into the new scan in 3 of 3 trials, against up to 25.3 s with the old scan.

**Acceptance**

- On the rig, joins made right after the host creates its network succeed without a manual retry,
  or the refusal tells the user plainly to try again.

---

# P7 — Inter-node control plane

**Critical prerequisite for P6-004:** Implement P7-001..P7-004 ahead of completing production join. Authenticated control sessions must bind approved NodeId and the intended NetworkId; MAC address, source IP, BlueZ `Trusted`, advertised identity and unverified hello messages are not authority. Test replay/malformed/duplicate-session cases without hardware. Follow immediately with P7-005 parser hardening and early P14 threat modeling; defer physical session acceptance, not security checks.

## P7-001 — Choose control-plane transport

- [x] evaluate transport over established IP PAN.
- [x] port/address discovery.
- [x] authentication binding to BlueRoute identity.
- [x] ADR.

**Design decision:** See `docs/P7-001-CONTROL-TRANSPORT.md`; TCP-over-PAN with mutually authenticated TLS 1.3 and explicit per-node key pinning. Production authentication/enrollment is **not implemented** (P7-003/004); `JoinNetwork` remains fail-closed.

**Acceptance**

- Source IP is not sole identity proof.

## P7-002 — Define control protocol envelope

- [x] version.
- [x] sender/network identity.
- [x] message type.
- [x] bounded payload.
- [x] freshness/replay approach.

**Software complete:** `crates/blueroute-protocol/src/control.rs`, exact-head CI `38397384422`; parser and replay guard do not authenticate untrusted identity.

**Acceptance**

- Malformed/oversized/unknown-critical data is safely rejected.

## P7-003 — Implement peer hello/capability exchange


**P7-003 bounded untrusted certificate candidate lifetime (software-only, 2026-11-01 PST):** The certificate-preface candidate now carries its monotonic observation timestamp, and independently matching SPKI confirmation rejects a candidate aged 300 seconds or more, including cloned candidates reused with a later caller-supplied enrollment deadline. The original candidate remains an unauthenticated discovery input; actual enrollment must still obtain independent human approval, fresh pinned mutual-TLS 1.3 private-key proof, exporter-bound Hello/HelloAck and current durable P6-003 approval. Source [`2a43241a`](https://github.com/ekkus93/blueroute/commit/2a43241a18152329990c0353ec6dc71d947d1369); [exact-head CI 41391102125](https://github.com/ekkus93/blueroute/actions/runs/41391102125) **passed** workspace verification and the localhost candidate-expiry regression. This does **not** implement PolicyKit-protected interactive enrollment, outbound PANU control runtime, production JoinNetwork, or physical Bluetooth acceptance; P7-003/P7-004/P6-004 remain IN PROGRESS and hardware acceptance DEFERRED.


**P7-003 local operator identity snapshot hardening (software-only, 2026-10-23):** `blueroute peer local-key` and `peer verify-local-key` now reject an all-zero daemon-reported NetworkId, incompatible API versions between status/diagnostics, and local NodeId/network/version changes detected by re-reading daemon status after diagnostics. A prospective unjoined PANU still permits an absent NetworkId but never a zero NetworkId. Regression coverage includes zero network even when `--network` is omitted, changed API version, changed local NodeId, and changed network between observations. Source `184eabd27666837e77a33dbd597a4d9c1971b479`, rustfmt fix `ee4cd6b9d4bef81ee904a05841a7d894c16c7371` ([exact-head CI 39923758373](https://github.com/ekkus93/blueroute/actions/runs/39923758373) **passed**), final-status recheck `3c7d881ccd722705be1955c33b48d0b408fc5490` ([exact-head CI 39924091796](https://github.com/ekkus93/blueroute/actions/runs/39924091796) **passed**). This is a read-only consistency check, not a cryptographically atomic or signed identity transcript; independent human confirmation, PolicyKit-gated pin persistence, production PANU/JoinNetwork and physical Bluetooth acceptance remain OPEN/DEFERRED. P7-003/P7-004/P6-004 stay IN PROGRESS.

**P7-003 operator-side identity comparison (software-only, 2026-10-23):** The CLI now exposes the daemon's current NetworkId alongside its local NodeId and SPKI SHA-256 in `blueroute peer local-key` (including JSON), and provides a read-only `blueroute peer verify-local-key <NodeId> <SPKI-SHA256> [--network <NetworkId>]` comparison against the candidate machine's own daemon. Supplied identities and canonical fingerprints are validated; optional network comparison requires matching status and diagnostics observations, while a not-yet-joined PANU may omit `--network` and explicitly reports that no network was verified. Wrong/zero identities, mismatched keys, changed network snapshots and absent key material fail closed. Source `2b0e3245`, bootstrap correction `5e7bf919`, rustfmt `edcb04dded64308d17af57378f9e440e765bc448`; [exact-head CI 39917758815](https://github.com/ekkus93/blueroute/actions/runs/39917758815) **passed** (format, locked build, Clippy, Rust tests, D-Bus, socket and packaging). See [operator comparison notes](P7-003-INDEPENDENT-KEY-COMPARISON.md). **This is a local comparison aid, not an end-to-end human enrollment ceremony or authorization grant**: no remote candidate acquisition, PolicyKit-gated pin persistence, production PANU/JoinNetwork, or Bluetooth acceptance was added. Keep P7-003/P7-004/P6-004 IN PROGRESS and physical acceptance DEFERRED.

**P7-003 competing NodeId first-start exclusion (software-only, 2026-10-20):** A deterministic two-worker barrier regression repeats four concurrent initialization races with different local NodeIds sharing one empty TLS identity directory. Exactly one NodeId may initialize the persisted certificate/key; the loser is rejected, and subsequent wrong-node reopen cannot rotate the winner's SPKI fingerprint. Regression commit [9c310629](https://github.com/ekkus93/blueroute/commit/9c3106297f2923c662d92ffb6b28b8ffd62d41c5), formatting correction [6e3ade24](https://github.com/ekkus93/blueroute/commit/6e3ade2442675a9f2a56ffa44c9361e9d5a74bb2), and [exact-head CI 39512774597](https://github.com/ekkus93/blueroute/actions/runs/39512774597) **passed**. This is only local startup identity-persistence assurance: P7-003 independent enrollment ceremony, P7-004 daemon PAN/TLS lifetime, P6-004 JoinNetwork, and physical Bluetooth acceptance stay open/deferred.


**P7-003 concurrent first-start TLS identity persistence (software-only, 2026-10-20):** A 12-worker simultaneous first-start regression checks that all daemon identity-store handles converge on exactly one durable local TLS certificate and SPKI fingerprint, with stable reopening and owner-only file/directory permissions. A wrong-NodeId reopen fails closed and leaves the original TLS identity unchanged. The test was committed at [71c0e36c](https://github.com/ekkus93/blueroute/commit/71c0e36c1937d0102e7026b304d63e6de14515e1), formatted at [ae4296e3](https://github.com/ekkus93/blueroute/commit/ae4296e3f09e2341bf18bd13d868d5b99e717b24), and qualified by [exact-head CI 39511903423](https://github.com/ekkus93/blueroute/actions/runs/39511903423) (**passed**). This proves only local identity persistence under concurrent software tests, not independent user enrollment approval, live daemon PAN/TLS session supervision, production JoinNetwork, or physical Bluetooth qualification; keep all P7-003/P7-004/P6-004 and hardware acceptance gates open.

**P7-003 all-zero peer identity trust rejection (software only, 2026-10-20):** Durable P6-003/P7 trust approval, revocation and authorization now reject the all-zero `NodeId` sentinel before state I/O, preventing a malformed logical peer identity from being persisted as trusted. A focused negative regression checks rejection of all three paths, no durable approval or key pin, and unaffected normal peer approval/revocation. Source [`cd6d1e23`](https://github.com/ekkus93/blueroute/commit/cd6d1e23e49ab977c0da802c5b2be56b354b0f54) passed [exact-head CI 39437369585](https://github.com/ekkus93/blueroute/actions/runs/39437369585) (format, locked workspace, Clippy, Rust tests and integrations). This does **not** establish an independent enrollment UI, a live daemon-owned PAN/TLS supervisor, production JoinNetwork, or physical Bluetooth acceptance; P7-003/P7-004/P6-004 remain IN PROGRESS and hardware remains DEFERRED.

**P7-003 enrollment confirmation deadline at storage lock (software only, 2026-10-20):** Independently confirmed TLS first-key enrollment now carries its deadline into the durable peer trust/pin transaction. The operation rejects expired confirmation after lock contention/disk reads and immediately before beginning any changed-pin save. The lock-contention regression proves an expired confirmation writes no persistent pin, while a fresh deadline still enrolls the approved matching key. Implementation commit [b79ac51c](https://github.com/ekkus93/blueroute/commit/b79ac51c6fc88ced9beaf83d8797332bd3f62aad), formatting commit [a2e47930](https://github.com/ekkus93/blueroute/commit/a2e47930fbd36391b64decb5b347a478b0588410), [exact-head CI 39430820625](https://github.com/ekkus93/blueroute/actions/runs/39430820625) **passed**. This is software-only deadline hardening, not an independently operated enrollment UI, live PAN TLS daemon runtime, production JoinNetwork, or physical Bluetooth acceptance; P7-003/P7-004 and associated hardware requirements remain open/deferred.

**P7-003 revocation after mutual TLS but before Hello blocks key enrollment (software-only, 2026-10-19):**
A synchronized two-peer localhost regression first discovers an untrusted
certificate candidate, completes a real pinned mutual-TLS 1.3 handshake,
then revokes the previously approved NodeId while the server pauses before
Hello/HelloAck. The resumed authenticated Hello succeeds, but the final
durable enrollment transaction rechecks current approval and refuses to
persist the independently confirmed key. The test checks the raw durable
pin store, not merely the approval-filtered allowlist. Source
`9d19d54befb308841a4498e5cbd9c5976a2e269d`;
[exact-head CI 39352191159](https://github.com/ekkus93/blueroute/actions/runs/39352191159)
**passed** the repository CI workflow. This is a software-only
post-handshake revocation regression; the human confirmation UX,
live daemon PAN listener/session supervisor, production JoinNetwork and
physical Bluetooth acceptance remain OPEN. Keep P7-003/P7-004/P6-004
IN PROGRESS and hardware acceptance DEFERRED.


**P7-003 corrupt durable pin-store fail-closed ingress/egress (software-only, 2026-10-19):**
A deterministic localhost TCP regression first enrolls an approved peer, then
corrupts the owner-only durable peer-key pin file. Both the inbound
durable-derived allowlist path and outbound pinned connection path reject
authorization with a persistence error before starting TLS, close their owned
TCP sockets, and leave the authenticated session registry empty. The test also
proves that the malformed on-disk trust record is not silently repaired or
rewritten by a failed connection attempt. Source
`cefedd61ff7f9e62769a08d2a8bd73d93a5a6f22` passed
[exact-head CI 39357673501](https://github.com/ekkus93/blueroute/actions/runs/39357673501).
This is software-only fail-closed trust-store qualification, **not** human
confirmation UX, live daemon PAN/TLS supervision, production JoinNetwork or
physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS;
hardware acceptance remains DEFERRED.

**P7-003 revocation after candidate discovery blocks key enrollment (software-only, 2026-10-19):**
A real localhost TCP regression discovers an untrusted candidate certificate for
an initially approved peer, then revokes the durable peer approval before
starting independently confirmed mutual TLS. Even with the originally matching
confirmed fingerprint, the composed enrollment helper rechecks current
membership, rejects the request, shuts down the TCP socket before
certificate exchange and leaves the durable SPKI pin registry empty.
Source `5fa66d4840a4704c79e40ea71a5d84a1339c5c9f` passed
[exact-head CI 39349421880](https://github.com/ekkus93/blueroute/actions/runs/39349421880)
(format, locked workspace, Clippy, Rust unit/integration, socket, D-Bus and
packaging checks). This is policy+localhost TCP evidence, not user confirmation
UX, live daemon/PAN admission or supervision, production JoinNetwork, or
physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS;
hardware remains DEFERRED.

**P7-003 mutually authenticated TLS without completed Hello rejects enrollment (software-only, 2026-10-19):**
A real two-peer localhost regression allows candidate certificate discovery and
successful pinned mutual-TLS 1.3 handshake, but the server closes the TLS stream
before completing authenticated Hello/HelloAck. The local confirmation attempt
fails, and the durable peer-key store remains empty despite separately approved
NodeId membership and a matching independently confirmed fingerprint.
Source `57ab26b0b7bddf9676e5d3b7e58921f8a7ba7d69` passed
[exact-head CI 39348795966](https://github.com/ekkus93/blueroute/actions/runs/39348795966)
(format, locked workspace, Clippy, Rust tests and integration/packaging steps).
This proves only a local post-TLS admission gate: there is no live daemon
PAN/TLS supervisor or human-verified enrollment UI, and production
JoinNetwork and physical Bluetooth acceptance remain OPEN.
Keep P7-003/P7-004/P6-004 IN PROGRESS; hardware DEFERRED.

**P7-003 confirmed enrollment absolute-deadline persistence guard (software only, 2026-10-19):**
The composed confirmed-key enrollment helper refuses an already-expired
operator/TLS budget before checking peer approval or exchanging a certificate,
closes the TCP connection, and rechecks the same absolute deadline *after*
the exporter-bound mutual-TLS Hello and *before* persisting an enrolled SPKI.
A localhost preflight regression asserts rejection, TCP EOF without certificate
disclosure, and no durable peer pin write for expired confirmation. Source
`f55f34a4450211fe3b541907fddf6babd3558680` passed
[exact-head CI 39348416581](https://github.com/ekkus93/blueroute/actions/runs/39348416581)
(format, locked workspace, Clippy, Rust unit/integration, socket, D-Bus,
authorization and packaging). This is a software-only expiry boundary, not
human enrollment UX, live daemon/PAN supervision, production JoinNetwork or
Bluetooth radio acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS;
physical acceptance remains DEFERRED.

**P7-003 authenticated enrollment idempotency and pin-rotation denial (software only, 2026-10-19):**
The real localhost mutual-TLS/Hello enrollment regression now performs a
second fully authenticated confirmation of the same independently matched
key and expects `Ok(false)` without rewriting the durable pin
(`1741daa5d7fd9a186e12b124b1aeec5c680bfb29`,
[exact-head CI 39346620429](https://github.com/ekkus93/blueroute/actions/runs/39346620429)
**passed**). A separate localhost negative regression first seeds an
already-approved NodeId with an existing durable pin, then performs a
**successful mutual-TLS and exporter-bound Hello** with a *different*
independently confirmed key claiming the same NodeId. The enrollment
operation rejects the conflicting key and retains the original pin.
Source `ee421698763e01208b2895210683bc189c108319`, formatting follow-up
`ee221a2a1de08763d09609e1320478f8576efd98`,
[exact-head CI 39347150492](https://github.com/ekkus93/blueroute/actions/runs/39347150492)
**passed** formatting, Clippy, tests and integration. The initial
existing-pin seed is a synthetic test policy helper, not an independent
human ceremony. These tests do **not** complete P7-003 user-confirmation UX,
P7-004 live daemon-owned PAN/TLS lifecycle, P6-004 production JoinNetwork,
or deferred physical Bluetooth acceptance.

**P7-003 candidate-to-TLS key substitution regression (software only, 2026-10-19):**
A second localhost integration test uses two independently generated certificates
with the *same* NodeId but different public keys. It first discovers the
untrusted candidate, then has the peer present a different certificate on
the fresh mutual-TLS connection. The client's confirmed SPKI check rejects
the substituted key, shuts down TCP, and leaves the durable enrollment pin
store empty. Source `730d758bffdc40f04f441eac86cd4c733dc51243`
required a rustfmt-only correction `b3ade2f8b6f7d7178f153998007e8e480d676ad9`;
[exact-head CI 39345915243](https://github.com/ekkus93/blueroute/actions/runs/39345915243)
**passed** formatting, Clippy, tests, and integrated checks.
This is an authenticated localhost software test, not the human enrollment
ceremony, a daemon-owned PAN listener, production join, or physical Bluetooth
acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS; hardware is DEFERRED.

**P7-003 independently confirmed candidate → mutual-TLS/Hello → durable enrollment primitive (software only, 2026-10-19):**
The new `apps/daemon/src/enrollment_transport.rs` composes the already-untrusted
certificate-candidate preface with explicit out-of-band SPKI confirmation,
existing durable same-network peer approval, a *fresh* mutually authenticated
TLS 1.3 connection, an exporter-bound Hello/HelloAck transcript, and only then
an owner-only durable peer-key pin write. On rejection it closes TCP without
enrolling or granting membership. A real localhost two-peer integration test
covers preapproval denial, mismatched confirmed fingerprint, successful
mutual-TLS/Hello key-possession proof, and persisted approved pin. Source
`73ea96fb7f924e611614a6834360aa82e5b43fc2` required a formatting
follow-up `069eec766430d1c4601694711f7ea4bc3253831c` with
[exact-head CI 39345052772](https://github.com/ekkus93/blueroute/actions/runs/39345052772)
**passed** (format, locked workspace, Clippy, Rust tests, simulated socket
and D-Bus integrations, packaging checks). **Remaining prerequisites:**
a real PolicyKit-protected human key-confirmation UX/service, a daemon-owned
PAN/TLS accept/connect/session supervisor, loss/reconnect lifecycle, and
production P6-004 JoinNetwork wiring. The helper is not called by the live
daemon and requires the caller to supply truly independent confirmation.
P7-003/P7-004/P6-004 remain IN PROGRESS and hardware acceptance DEFERRED.

**P7-003 valid-but-unapproved certificate preface rejection (software only, 2026-10-19):**
Two real localhost TCP negative tests present syntactically valid X.509 certificates
for (1) an unknown NodeId and (2) a known NodeId bearing a different SPKI key.
The approved-certificate pre-TLS filter rejects those candidates respectively
as an identity mismatch and a fingerprint mismatch, then closes the borrowed
TCP socket rather than continuing into TLS. Source
`c38440989628cbd22d65b273dced7085bbcaca5f` passed
[exact-head CI 39337988696](https://github.com/ekkus93/blueroute/actions/runs/39337988696)
(format, locked workspace, Clippy, Rust/integration, socket, D-Bus and packaging).
These are software-only preflight regressions, not independently approved key
enrollment, live daemon PAN/TLS session supervision, production JoinNetwork or
physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS;
hardware acceptance remains DEFERRED.

**P7-003 borrowed TCP timeout restoration (software only, 2026-10-19):**
A two-sided real localhost approved-certificate preface regression sets distinct
read/write timeouts on both TCP sockets, completes the independently pinned
certificate exchange and verifies the original timeout policy is restored
before returning each borrowed socket to its caller. The first test commit
`06f30e34307676aba879fb9dc8a400e910fbe8d5` failed Clippy on a
test-only moved-value error; corrected at
`075f98dca6920eb86551342e364128864cedc897`, with
[exact-head CI 39326145116](https://github.com/ekkus93/blueroute/actions/runs/39326145116)
**passed** formatting, locked workspace, Clippy, tests and integrations.
This is pre-TLS socket-policy qualification only, **not** independent
user-approved key enrollment, live daemon PAN/TLS supervision, production
JoinNetwork or physical Bluetooth acceptance. P7-003/P7-004/P6-004
remain IN PROGRESS; hardware acceptance remains DEFERRED.

**P7-003 pre-TLS approved-key allowlist uniqueness and alias defense (software only, 2026-10-19):**
`exchange_control_tls_certificate` now uses ordered sets to reject duplicate
NodeIds and repeated public-key fingerprints in the pre-handshake allowlist,
replacing repeated quadratic full-list scans with ordered uniqueness checks.
Expanded real localhost negative tests require rejection and TCP EOF before
a certificate is disclosed when two NodeIds share one fingerprint or an
entry claims the daemon's own NodeId; previously covered empty, duplicate,
zero-network and foreign-network cases remain. Source
`2c6e12ee51c9e70cf706b64e86535cdf502054b2` passed
[exact-head CI 39324855212](https://github.com/ekkus93/blueroute/actions/runs/39324855212)
(format, locked workspace, Clippy, Rust/integration, socket and D-Bus checks).
This is only pre-TLS policy validation. It does not perform independently
confirmed enrollment, verify a live daemon-owned PAN transport, enable
production JoinNetwork or satisfy physical acceptance. Keep P7-003/P7-004/
P6-004 IN PROGRESS and physical acceptance DEFERRED.

**P7-003 strict certificate SAN cardinality and sentinel rejection (software only, 2026-10-19):**
Three real localhost attacker-certificate preface regressions verify that a
syntactically signed X.509 certificate without any NodeId DNS SAN, a certificate
with two otherwise valid NodeId DNS SAN entries, and a certificate claiming the
all-zero NodeId never become enrollment candidates. Missing/ambiguous SANs
fail as `CertificateIdentityMismatch`; the zero NodeId fails as
`InvalidIdentity`. Source `eab374c38498fa5576bd64878413c9961b3dd499`,
formatting follow-up `7a296bf7b412475b1a65ece05cdf4e7dbbb1a1e8`,
and [exact-head CI 39323732524](https://github.com/ekkus93/blueroute/actions/runs/39323732524)
**passed** formatting, locked workspace checks, Clippy, Rust tests, simulated
socket tests, D-Bus integrations and authorization packaging validation.
These are software-only hostile-input tests: they do **not** implement
independently confirmed peer key enrollment, the running daemon's authenticated
PAN/TLS listener, production JoinNetwork or physical Bluetooth acceptance.
Keep P7-003/P7-004/P6-004 IN PROGRESS and hardware acceptance DEFERRED.

**P7-003 canonical signed NodeId SAN (software only, 2026-10-19):**
The X.509 identity parser now requires the certificate's sole DNS SAN
to exactly equal the canonical `node-<lowercase NodeId>` string. General
user-facing NodeId parsing still accepts uppercase text, but that textual
alias cannot enter a signed control TLS identity. A real localhost
certificate-preface regression constructs a syntactically valid signed
certificate with an uppercase-hex SAN and verifies rejection before it
becomes an enrollment candidate. Source
`f5cedf93e6c559a0ee431b48db539b4ba668ccc5`, Rust type correction
`948ab48738e5b5c38f10100ee7a20e39b85b91da`, and
[exact-head CI 39316527020](https://github.com/ekkus93/blueroute/actions/runs/39316527020)
**passed** formatting, locked workspace, Clippy and integrations.
This is canonicalization defense, not an independent human confirmation
ceremony, a live daemon PAN control loop, production JoinNetwork or physical
Bluetooth acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS.

**P7-003 invalid-pin preflight closes borrowed TCP sockets (software only, 2026-10-19):**
The public pre-TLS certificate-exchange API now shuts down its borrowed
TCP socket when the allowed peer set fails the initial validation, rather
than returning an error while leaving the unauthenticated socket open.
Four real localhost negative cases verify that missing approval pins, a
zero NetworkId, duplicate peer entries, and pins for a different network
all fail before sending a certificate; each client observes EOF with no
certificate bytes. Commit `368d06650a0be9ed5f279591aa72b11c90101b0a`
passed [exact-head CI 39314525695](https://github.com/ekkus93/blueroute/actions/runs/39314525695)
(formatting, locked workspace, Clippy, tests and integration validation).
This tightens fail-closed preflight, but does **not** complete independent
user-verified enrollment, live authenticated daemon PAN/TCP integration,
production JoinNetwork or physical Bluetooth acceptance.
P7-003/P7-004/P6-004 remain IN PROGRESS; hardware is DEFERRED.

**P7-003 own-identity reflection and zero-network candidate denial (software only, 2026-10-19):**
Two real localhost TCP regression tests reject a syntactically valid X.509
candidate certificate whose claimed NodeId equals the receiving daemon's
own NodeId, and reject an all-zero NetworkId before the daemon sends a
certificate or accepts any untrusted candidate. The second case also
checks that the peer observes socket EOF with no certificate bytes.
Implementation `dd4e96a489b1c0cb9ef4702c567ba1ee591b177f` passed
[exact-head CI 39313400421](https://github.com/ekkus93/blueroute/actions/runs/39313400421)
(formatting, workspace checks, Clippy, tests and integration checks).
These are software-only enrollment input guards, **not** independently
confirmed key enrollment, live daemon TCP/PAN supervision, production
JoinNetwork, or physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain
IN PROGRESS; physical acceptance remains DEFERRED.

**P7-003 candidate certificate body negative regressions (software only, 2026-10-19):**
The localhost adversarial candidate-certificate preface suite now additionally
rejects an EOF after a valid header declares more certificate bytes than were
received, and rejects a complete length-delimited but malformed X.509 DER
body. Both fail before a certificate can become an enrollment candidate.
Implementation `b689dd5716bd6cf8cb67d24fd3853955b243ff2c` passed
[exact-head CI 39237619869](https://github.com/ekkus93/blueroute/actions/runs/39237619869)
(format, locked workspace, Clippy and integration tests). These tests do
**not** provide independent human fingerprint confirmation, remote key
possession proof, live daemon PAN transport or production JoinNetwork.
P7-003/P7-004/P6-004 remain OPEN; physical acceptance is DEFERRED.

**P7-003 candidate-preface partial-stall deadline regressions (software only, 2026-10-19):**
Two localhost TCP tests keep the attacker's write side open after sending
only half of the certificate-length header or a short fragment of a declared
certificate body. Both must expire the same absolute whole-exchange deadline
rather than hang waiting for EOF; the existing no-byte stall case shares the
same helper. Implementation `aa3b8ae93f544934194c2ae70ed083b4e37cd0fc`
required a rustfmt-only correction at
`cf88cd8c5b48abcada1545aa320e2191dae0e1b7`; [exact-head CI
39243278556](https://github.com/ekkus93/blueroute/actions/runs/39243278556)
passed (format, Clippy, locked workspace and tests). This is untrusted
candidate-parser timing evidence only, **not** independent enrollment,
authenticated daemon PAN transport, production JoinNetwork or physical
Bluetooth acceptance. P7-003/P7-004/P6-004 remain OPEN.

- [x] software/protocol version represented in envelope/hello.
- [x] stable identity claimed by envelope sender (not authenticated yet).
- [x] node capability facts are typed and validated.
- [x] canonical IPv4 segment and direct-neighbor facts are represented and bounded.
- [x] implement software key-pin matching against durable network/NodeId approval, with revocation and persistence tests.
- [x] validate bidirectional hello/ack transcript challenge echoes, immutable claimed capabilities, peer/network/session scope and replay (software-only, not TLS authentication; [CI 38455747473](https://github.com/ekkus93/blueroute/actions/runs/38455747473) at `dd51f9c`).
- [x] implement user-verified key enrollment, TLS peer certificate proof, authenticated hello/ack exchange and channel binding (depends on P7-004). (2026-12-13: each operator reads their key with `blueroute peer local-key` and the other side types it, `peer set-join-host` on the joiner and `peer enroll` on the host (maintainer decision 2026-11-12); the joiner's commit stores the confirmed host pin and undoes it on failure (`join_authorization.rs`); the join session (`join_control.rs`) and the host's worker (`control_worker.rs`) run pinned mutual TLS 1.3 with the exporter-bound Hello. Join, a wrong-key refusal and revocation passed on one rig pair with hardware-test builds, [evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md). The candidate-certificate enrollment primitive (`enrollment_transport.rs`) is built and tested but unused, replaced by typed keys.)

**P7-003 host-side typed key enrollment (software-only, 2026-11-12):** **Maintainer decision (2026-11-12):** the host operator types the joiner's key, mirroring the joiner's `peer set-join-host`; the pending-request flow over the existing candidate primitives may follow later. API 1.5 adds PolicyKit-gated `EnrollPeerKey`, and `blueroute peer enroll <node> <fingerprint>` trusts the peer in the current network and pins exactly that key (idempotent; a different existing pin is refused; refused in no network; `peer forget` removes both). Values come from the joiner's own `blueroute peer local-key`, compared out of band. Tests: the trust layer (pins only that key, the listener check passes for it and fails for any other, idempotence, conflict, zero identity, no network, forget), CLI parsing and the broker exit matrix, and a real mutual-TLS host worker admitting joiners enrolled this way. With this, both ends of a join can be configured from the CLI. **Still open for this checkbox:** the desktop flow (P12-006) and two-machine evidence; the join gate stays closed.

**Qualified P7-003 groundwork:** `crates/blueroute-protocol/src/peer_pin.rs` requires matching approved network, logical NodeId, and verified TLS SPKI fingerprint. `apps/daemon/src/peer_pin_store.rs` persists key pins with `SecretFileStore` (owner-only directory/file, atomic update, fail-closed malformed/future/duplicate/symlink rejection). `apps/daemon/src/peer_trust.rs` checks persisted pins in addition to P6-003 trust, removes pins on revocation, and refuses trust-only runtime for crypto authorization. Exact-head [CI 38448995440](https://github.com/ekkus93/blueroute/actions/runs/38448995440) passed. **Not yet an actual TLS verified peer**: key generation, user-verified enrollment ceremony, rustls mutual certificate checking, session channel binding and live hello exchange remain unchecked. Old NodeId-only records do not automatically become key pins; hardware tests remain deferred.

**Additional P7-003 software qualification (2026-10-13):** Production daemon startup now loads the owner-only pin store, refusing corrupted/insecure records; exact-head [CI 38479338847](https://github.com/ekkus93/blueroute/actions/runs/38479338847) at `7bd47af5` passed. A same-network public-key alias across different logical NodeIds now fails closed both in memory and on disk, and a policy helper requires matching independently confirmed and already-TLS-verified key fingerprints plus durable NodeId approval before recording enrollment; exact-head [CI 38480341965](https://github.com/ekkus93/blueroute/actions/runs/38480341965) at `36596f2f` passed. Canonical lowercase 64-digit SHA-256 SPKI fingerprint parsing/formatting and persisted storage now share a single strict implementation ([CI 38481217364](https://github.com/ekkus93/blueroute/actions/runs/38481217364) at `76cddd52`). **Neither a real mutual-TLS verifier nor user confirmation UI/service exists yet.** Exporter context, label and exact exporter-session-ID transcript checks have negative tests ([CI 38496556498](https://github.com/ekkus93/blueroute/actions/runs/38496556498) at `37e56d3c`). The future TLS stack must derive the exporter output from a fully authenticated connection; this helper does not establish proof or enroll keys. Do not pass unverified claimed fingerprints into this helper or enable production join; the checked software subtasks and deferred physical tests remain separately tracked.

**P7-003 durable peer-key write serialization (software only, 2026-10-14):** `DurablePeerTrustOperations` now serializes the daemon's membership approval, key enrollment, pin revocation, and pin-authorization read/modify/write paths behind an in-process fail-closed mutex, preventing simultaneous daemon requests from overwriting peer records or resurrecting keys on overlapping revocation. A 12-worker synchronized enrollment test verifies that all distinct approved NodeIds and their separately verified key pins survive durable persistence; revocation followed by NodeId reapproval still does not restore a pin. [Exact-head CI 38675135882](https://github.com/ekkus93/blueroute/actions/runs/38675135882) passed at `b0c62ed3403a3a9e488fc6ee64e14bdd37a51998`. **The lock coordinates only this one daemon instance**, not external file writers or additional processes; verified TLS key proof, user enrollment ceremony, live revocation of active TLS channels, and production JoinNetwork remain unimplemented. Test digests are synthetic and are not TLS/Bluetooth acceptance evidence.

**Acceptance**

- Peers negotiate capability without knowing each other's computer model.

**P7-003 process-lock and authorization-concurrency correction (software-only, 2026-10-14):** A cooperating-daemon, owner-only persistent process file lock now participates in durable peer approval. The RAII guard explicitly drops that lock *before* its local mutex; otherwise a racing local worker could spuriously fail with `InvalidState` despite no second daemon. The 12-thread enrollment regression and external lock-denial checks passed [exact-head CI 38687746163](https://github.com/ekkus93/blueroute/actions/runs/38687746163) at `cd4498d26444e0b4f9e2d97d19bf50a2cbebac09`. This does not prove cryptographic TLS, tamper resistance against noncooperating writers, an independently approved enrollment interface, or physical hardware.

**P7-003 fail-closed zero-identity enrollment (software-only, 2026-10-14):** The peer-key registry refuses an all-zero `NetworkId` or `NodeId` both on enrollment and authorization; owner-only durable pin loading also rejects records containing either identity rather than persisting invalid approval state. Negative in-memory, on-disk and preserved-valid-peer tests passed [exact-head CI 38692365152](https://github.com/ekkus93/blueroute/actions/runs/38692365152) at `efd0708bf5c14e8fff92d57cb525a94c8186f8b8`. **No actual TLS verification, independently approved enrollment UX, authenticated daemon session or hardware acceptance is established.**

**P7-003/P7-004 TLS implementation (commit `84f05a6`, 2026-10-15):** `apps/daemon/src/control_tls.rs` generates a stable local TLS identity, validates the certificate's NodeId and key match, persists the identity in owner-only storage without replacing an existing key, exchanges a bounded cleartext candidate-certificate preface that is matched against approved `(NetworkId, NodeId, SPKI-SHA256)` pins, establishes TLS 1.3 mutual authentication by an absolute deadline, derives the channel exporter session ID, and exchanges authenticated Hello/HelloAck on the same TLS stream. Opaque peer evidence is rebound to that exact stream before entering `PinnedSessionIngress`, which rechecks durable membership and key approval. Tests cover loopback mutual key possession, unknown-key rejection, exporter binding, authenticated Hello and ingress, cross-channel evidence rejection, restart persistence, corruption failure and atomic concurrent first creation. The daemon loads its identity on startup. The four locked workspace checks passed locally after this commit; no CI claim is made. Independent user enrollment UX/ceremony, wiring real PAN sockets into the helper, reconnect/runtime lifecycle wiring and production JoinNetwork remain open.


**P7-003 first-key enrollment bootstrap groundwork (commit `f88e1f3`, 2026-10-15):** `exchange_control_tls_candidate` returns only a bounded, parsed but explicitly untrusted certificate candidate for independent NodeId/fingerprint display. It can become an exact-leaf TLS trust input only when the caller supplies a matching independently confirmed SPKI fingerprint; the existing pinned connection helpers still recheck the certificate on the connection. Loopback tests verify peer identity extraction, matching confirmation, wrong-fingerprint rejection, and subsequent mutual-TLS proof. This primitive does not provide a user ceremony, enroll a durable pin, authorize membership, or enable JoinNetwork.

**P7-003 local public-key comparison display (software-only, 2026-10-16):** `blueroute peer local-key [--json]` shows the persisted daemon NodeId beside its TLS SPKI-SHA256 fingerprint using the version-checked read-only daemon API; invalid/missing/zero identities or malformed fingerprints fail closed, and CLI regression tests pass [exact-head CI 38929324205](https://github.com/ekkus93/blueroute/actions/runs/38929324205) at `4b05c3c4c7e8f35429a1e673a3f401030da17b97`. This supports independent out-of-band comparison but is **not** a remotely obtained candidate certificate, authenticated proof of a remote key, peer enrollment ceremony, key-pinning authorization, live PAN daemon listener, or production JoinNetwork. P7-003/P7-004/P6-004 remain open.

**P7-003/P14-004 strict certificate DER and bounded key parsing (software-only, 2026-10-18):**
`apps/daemon/src/control_tls.rs` now rejects a nonempty remainder from
both X.509 DER parsing paths before extracting a peer NodeId or
SPKI-SHA256 fingerprint; a valid leaf certificate followed by additional
ASN.1 bytes must not become an enrollable pin or a local TLS identity.
That fix passed [exact-head CI 39113195327](https://github.com/ekkus93/blueroute/actions/runs/39113195327)
at `e3afd8787166065bdb31d6230049f26018e861a9`.
The public local identity constructor now also rejects empty or
oversized (>16 KiB) private-key DER before cloning or parsing, matching
the owner-only persistence record bound; a valid generated key still
loads. The source at `a79df601b6555d987bc132301cb754111ee077aa`
needed a rustfmt-only follow-up, qualified at
`69f084d5350a7f37879026b21ade5e665576999a`
([CI 39113555971](https://github.com/ekkus93/blueroute/actions/runs/39113555971)).
Finally, a real localhost TCP candidate-certificate exchange now
proves that an attacker-supplied valid certificate plus trailing DER
is rejected **before** first-key confirmation
(`e0ec85d53a79871b30f3259ccb90279d81fc6dfb`,
[exact-head CI 39113806090](https://github.com/ekkus93/blueroute/actions/runs/39113806090)
passed). These are parser and identity-storage security checks, **not**
independently verified production enrollment, running-daemon control
listener, PAN authentication or physical Bluetooth acceptance.
P7-003/P7-004/P14-003 and production P6-004 remain OPEN.


**P7-003 hostile candidate-certificate preface qualification (software-only, 2026-10-18):**
`apps/daemon/tests/control_certificate_preface_adversarial.rs` exercises actual localhost
TCP candidate-certificate exchange against five unauthenticated hostile peer inputs:
bad magic, partial preface header, declared certificate size over the 16 KiB
limit, zero certificate length, and a peer that holds the socket open past
the absolute exchange deadline. All five regressions passed in
[exact-head CI 39116378364](https://github.com/ekkus93/blueroute/actions/runs/39116378364)
at `064fdbb1b951e4db3934d4d03d5aaa52f2ecab86`. This qualifies only
the unauthenticated enrollment-candidate parser and socket deadline;
it does **not** independently confirm a user-visible peer fingerprint,
verify possession of a remote key via TLS, wire daemon-owned PAN sessions,
enable production JoinNetwork, or establish physical Bluetooth acceptance.
P7-003/P7-004/P6-004 remain IN PROGRESS; hardware acceptance is DEFERRED.

## P7-004 — Implement control-session lifecycle

**P7-004 outbound authenticated Heartbeat emission (software only, 2026-11-02):** The exported `run_registered_panu_supervision_until_stopped` helper now sends a TLS-authenticated Heartbeat no more often than every five seconds **after** fresh BlueZ PANU, NetworkManager source-lease and durable peer-pin checks. Writes have a 100 ms absolute deadline; failure closes the exact registered TLS generation, and a stop during backend observation prevents an additional write. Deterministic tests cover cadence, failed-send schedule preservation and clock regression. Source `c18f1b6b7d07cca95ba6cccb1c00c19e12c126bc`, formatting `f3af7f06c1d5cb1762dca8c9fb3d2e782317feff`; [exact-head CI 41555468820](https://github.com/ekkus93/blueroute/actions/runs/41555468820) **PASSED**. See [evidence](P7-004-OUTBOUND-HEARTBEAT-WRITES-2026-11-02.md). This exported helper is **not yet daemon-started**; inbound frame/Goodbye processing, direct link-loss wakeups, reconnect, independently authorized enrollment and production JoinNetwork remain OPEN. Physical Bluetooth acceptance DEFERRED.

**P7-004 bounded outbound PANU supervision loop (software only, 2026-11-02):** Added an exported, synchronous, once-per-second supervisor for a previously authenticated registered PANU TLS owner. It checks a daemon stop flag before/after observations, revalidates the original PANU attachment, IP lease and pinned durable approval on each tick, and closes the owned TLS socket/retire its exact registry generation on every exit, including pre-start stop or observation failure. Deterministic cancellation, repeated-tick and injected PAN-loss tests passed [exact-head CI 41547847820](https://github.com/ekkus93/blueroute/actions/runs/41547847820) at `e375580e4440eb278dacf214a3f62280a995c803`. See [evidence](P7-004-BOUNDED-OUTBOUND-SUPERVISION-LOOP-2026-11-02.md). **This is not yet automatically invoked by the daemon** and does not implement authenticated frame/heartbeat I/O, exact-attachment loss subscriptions, reconnect, independently authorized key enrollment, production JoinNetwork or physical Bluetooth acceptance. Keep P7-003/P7-004/P7-005/P6-004 IN PROGRESS and hardware DEFERRED.



**P7-004 active outbound PANU supervision seam (software-only, 2026-11-02):** Added the exported `supervise_registered_panu_control_session` entry point for an **already authenticated and registered** outbound TLS generation. On each explicit caller invocation it revalidates the registered NetworkId/NodeId, deterministic PANU route, current durable TLS approval, live NetworkManager-owned source IPv4 and exact active interface/prefix, and live BlueZ peer/interface attachment; it rechecks authorization after potentially blocking observations. Any failure cancels the owned TLS socket and retires only its exact registry generation. A deterministic cancellation contract regression covers ownership loss, PAN loss, revocation and successful retention. Source `f6267615`, formatting `233dc8ba`, public export `86903e7a`; [exact-head CI 41540397862](https://github.com/ekkus93/blueroute/actions/runs/41540397862) **PASSED** formatting, locked build, Clippy, Rust and integration checks. See [evidence](P7-004-OUTBOUND-ACTIVE-SUPERVISION-SEAM-2026-11-02.md). **Critical limit:** the production daemon does **not yet invoke this seam on a recurring tick** or own an outbound PANU session, and backend checks are point-in-time; this is not continuous automatic supervision, reconnect orchestration, independently authorized enrollment, production JoinNetwork or Bluetooth hardware acceptance. P7-003/P7-004/P6-004 remain OPEN; physical acceptance DEFERRED.


**P7-004 outbound post-authentication PANU ownership revalidation (software-only, 2026-11-02):** The registered outbound PANU TLS 1.3/Hello bootstrap now re-observes NetworkManager-owned source IPv4, the active interface/prefix and the exact BlueZ peer/interface attachment **after** TLS/Hello/registry admission, then rechecks durable peer-key authorization and the handshake deadline. Any failed post-authentication check drops the registered session owner, closing its TLS socket and retiring the exact generation; a drop-tracked regression verifies failure and success ownership behavior. Implementation `749b9a9e`, formatting `b99f0ad3`; [exact-head CI 41531162834](https://github.com/ekkus93/blueroute/actions/runs/41531162834) **PASSED** format, locked build, Clippy, Rust tests and integration. See [evidence](P7-004-PANU-POST-AUTH-OWNERSHIP-2026-11-02.md). This is point-in-time validation, not continuous PANU supervision, independent enrollment, production `LinuxJoinRuntime`/JoinNetwork integration, or physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain OPEN; hardware DEFERRED.


**P7-004 exact-attachment PANU loss observation (software-only, 2026-11-02):** The BlueZ PANU event subscription now treats an observed replacement interface on the *same* Bluetooth peer as loss of the original PANU attachment, both at subscription startup and after relevant BlueZ signals. Previously, any nonempty attachment for that peer could incorrectly keep the old generation alive. A deterministic exact-attachment/missing/replaced/wrong-peer regression was added; source `388aceb53247f4ed30b1991cf24762b6294573d5`, [exact-head CI 41524752052](https://github.com/ekkus93/blueroute/actions/runs/41524752052) **PASSED**. This closes a stale-link observation gap, but does not wire the subscription into an outbound authenticated daemon supervisor, establish continuous BlueZ ownership, complete P7-003 enrollment, enable JoinNetwork, or prove Bluetooth hardware acceptance. P7-004/P6-004 remain OPEN.


**P7-004 fresh BlueZ PANU attachment before outbound TLS (software-only, 2026-11-02):** The outbound device-bound control dial now queries the live BlueZ Network1 PANU attachment *after* NetworkManager address/active-prefix checks and *before* any TCP SYN. A disappeared attachment is rejected with `PanFailure`; a replacement interface or peer fails closed with `InvalidState`; malformed/non-PANU handles fail input validation. The original join attachment is carried unchanged into this check, and durable peer-key authorization is rechecked after the potentially blocking BlueZ observation. Source `d9659e8a0312be7b163d206d8cd3b5a2feb5d408`, formatting `c2806b2fece0631eb2d4ab0056e943da7a6522e6`; [exact-head CI 41523865608](https://github.com/ekkus93/blueroute/actions/runs/41523865608) **PASSED** format, locked build, Clippy, Rust tests and integrations. This is a point-in-time pre-dial guard with deterministic fake-observation tests, not a BlueZ ownership lease, continuous link-loss supervision, independent key enrollment, live outbound join integration or physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain OPEN; hardware acceptance DEFERRED.


**P7-004 outbound PANU device-bound TCP dial (software-only, 2026-11-02 UTC):** The outbound authenticated PANU control bootstrap now sets Linux `SO_BINDTODEVICE` on the still-unconnected TCP socket using the locally observed PANU interface, **before** binding the deterministic source IPv4 address and sending any SYN. Missing, malformed or unauthorized interface binding fails closed without fallback to a source-only dial. The Linux adapter retains the older source-only helper for non-PAN callers, while production-oriented `connect_registered_panu_control_session` exclusively uses the new device-bound entry point. Nonexistent-device and malformed-name rejection tests plus a permission-aware loopback device test passed formatting, locked build, Clippy, Rust and integration CI at `512f32fa85840371574654f50f6ed0b274b9c51d` ([run 41505918201](https://github.com/ekkus93/blueroute/actions/runs/41505918201)). See [evidence](P7-004-PANU-SOCKET-DEVICE-BIND-2026-11-02.md). This closes the pre-dial kernel-interface routing fallback in the outbound helper, **not** independent enrollment, production LinuxJoinRuntime wiring, session ownership/reconnect, authenticated JoinNetwork or physical Bluetooth acceptance. Keep P7-003/P7-004/P6-004 OPEN; hardware acceptance DEFERRED.

**P7-004 same-interface alias rejection and post-observation approval recheck (software-only, 2026-11-02):** Outbound PANU control pre-dial validation now rejects an active duplicate of the expected IPv4 host address even when the conflicting prefix (/24 versus /32) is reported on the *same* PANU interface; an exact matching active lease must be unique by both interface and prefix. The dial also rechecks durable (NetworkId, NodeId, SPKI) approval immediately after potentially blocking NetworkManager observations, before allowing a TCP SYN, narrowing the revocation race between the initial pin check and dialing. Source `ac1aae14c6e10f49d66aaf2a768667c0d169dff8`; [exact-head CI 41496210299](https://github.com/ekkus93/blueroute/actions/runs/41496210299) **PASSED** locked formatting, build, Clippy, tests and integration. This is point-in-time validation only, not kernel device binding, continuous link supervision, independent enrollment UX, production `LinuxJoinRuntime` wiring, `JoinNetwork`, or physical Bluetooth acceptance. Keep P7-003/P7-004/P6-004 OPEN and hardware DEFERRED.

**P7-004 live PANU address ownership pre-dial guard (software-only, 2026-11-02):** The outbound authenticated PANU dial now requires a fresh NetworkManager BlueRoute-owned address observation **and** an active IPv4-prefix observation on the exact PANU interface before sending a TCP SYN. A stale/inactive profile, missing owned address, unknown interface provenance, wrong interface, or foreign NetworkId fails closed; the existing source-address bind, TLS 1.3 pin verification and exporter-bound Hello remain mandatory. Deterministic positive/negative observation regressions were added in `apps/daemon/src/outbound_control.rs` at `dfd4006e9c402abbf683f1c40a390ec7d39b70ee`, formatted at `04180c7af7318b0470167826187c2a0ae9cf2217`; [exact-head CI 41469889198](https://github.com/ekkus93/blueroute/actions/runs/41469889198) **PASSED** formatting, locked build, Clippy, Rust and integration checks. This is a point-in-time software preflight, **not** a socket-level SO_BINDTODEVICE guarantee, continuous PAN ownership monitoring, independent operator key enrollment, wired outbound PANU lifecycle/reconnect, production JoinNetwork or physical Bluetooth acceptance. Keep P7-003/P7-004/P6-004 OPEN and physical acceptance DEFERRED.


**P7-004 source-bound outbound PANU TCP dial (software-only, 2026-11-02 UTC):** The outbound authenticated PANU control seam now binds its Linux TCP socket to the exact verified client IPv4 lease **before sending a SYN**, instead of relying on a post-connect source-address check. `blueroute-linux::connect_tcp_from_ipv4` uses a nonblocking, CLOEXEC rustix socket, source bind, monotonic-deadline poll and SO_ERROR inspection; it returns a blocking stream for pinned mutual TLS only after verifying the bound source. Missing/unassigned source addresses and expired deadlines fail without dialing; deterministic loopback, unassigned-source and expired-deadline regressions pass. Source `323495829b868362d55d0880abb8141a7c6ef286`, formatting/compile corrections through `e167183c199376e440d8f27cd178ae8b0d357976`; [exact-head CI 41462941365](https://github.com/ekkus93/blueroute/actions/runs/41462941365) **PASSED** formatting, locked workspace, Clippy, tests and integrations. **Limits:** binding a local IPv4 source does not prove the selected Bluetooth interface or live PANU ownership; production LinuxJoinRuntime, independent enrollment, outbound supervisor/reconnect, JoinNetwork and physical Bluetooth acceptance remain OPEN/DEFERRED. No P7/P6 completion checkbox is changed.

**P7-004 outbound PANU lease-bound authenticated dial seam (software-only, 2026-11-02 UTC):** Added `apps/daemon/src/outbound_control.rs` to derive the NAP control TCP target exclusively from the deterministic network IPv4 plan and an exact owner/network/interface/PANU client-address lease. The outbound dial prechecks the independently enrolled remote (NetworkId, NodeId, SPKI) pin *before* TCP, refuses a socket whose actual source IP differs from the owned PANU lease, then composes pinned mutual TLS 1.3, exporter-bound Hello and exact-generation registry admission. Unit tests cover the expected host/port, zero/foreign networks, wrong owner/interface/client IP and a wrong-network pin denied before dialing. Source `e449d2cacefe56870c68eb1e5a0cec1676c13ac5`, formatted/refactored through `ea005f8e4116eee1f7ff36e0cfc32b6cb868039d`; [exact-head CI 41458256059](https://github.com/ekkus93/blueroute/actions/runs/41458256059) **PASSED** formatting, locked build, Clippy, tests and integrations. **Limits:** this is an exported library seam, not yet invoked by the production LinuxJoinRuntime or a running outbound PANU supervisor; it cannot replace independently confirmed pre-join enrollment, actual PANU discovery/link ownership, bounded reconnect or physical Bluetooth evidence. P7-003/P7-004/P6-004 remain OPEN and hardware acceptance DEFERRED.

**P7-004 active-TLS durable-host-leave regression (software-only, 2026-11-01 PST):** A running localhost NAP control worker establishes real pinned mutual-TLS 1.3, exporter-bound Hello and a registered client Heartbeat using synthetic prior key enrollment. Clearing durable host membership while the fake backend continues to report the stale NAP causes both the authenticated TLS socket and the listener to close; the worker refuses to rebind across a full retry interval and never silently restores membership. Source `cce77f5f6520442ebeb3a8e4a387194de4006537`, [exact-head CI 41398445467](https://github.com/ekkus93/blueroute/actions/runs/41398445467) **PASSED** (format, locked build, Clippy, Rust tests and integration checks). This is software-only loss/leave isolation; it does not qualify independent key enrollment, outbound PANU reconnect, production JoinNetwork or physical Bluetooth teardown. P7-003/P7-004/P6-004 remain IN PROGRESS; hardware DEFERRED.

**P7-004 two-peer daemon-worker revocation isolation (software-only, 2026-11-01 PST):** A live localhost regression establishes two distinct, pinned mutual-TLS 1.3/Hello sessions through the running NAP control worker, each with an independent client registry. After durable revocation of only the first peer, its actual TLS socket terminates; the second peer retains its registered transport, sends another Heartbeat and remains nonterminal. Host membership and listener ownership remain intact, and worker shutdown closes the second socket. The initial CI run caught rustfmt changes; a second caught a test-fixture mistake (sharing the client registry for two sessions of the same host). Both were corrected. Qualified source `c4be6e6e68cc929a0773d5847efe619f188973a9`, [exact-head CI 41398173945](https://github.com/ekkus93/blueroute/actions/runs/41398173945) **PASSED** (format, locked build, Clippy, workspace and integration tests). The pins are synthetic test fixtures: this does **not** establish independently authorized enrollment, outbound PANU control/reconnect, production JoinNetwork, concurrent physical Bluetooth PAN clients or hardware capacity. P7-003/P7-004/P6-004 remain IN PROGRESS; hardware acceptance DEFERRED.


**P7-004 live daemon-worker authentication/revocation regression (software-only, 2026-11-01 PST):** The running daemon NAP-control worker now has an end-to-end localhost regression that establishes real mutually authenticated TLS 1.3, an exporter-bound Hello/HelloAck and a registered session with simulated independently enrolled pins, exchanges a Heartbeat, revokes the peer's current durable approval and checks that the live client observes socket teardown. It separately asserts that local host network membership and the NAP listener remain intact despite peer-specific revocation. Source [`e71e6db6`](https://github.com/ekkus93/blueroute/commit/e71e6db6ba83fc48f101dd53809bf628910dc235), complete source restoration/formatting [`75b327d4`](https://github.com/ekkus93/blueroute/commit/75b327d4c85dd70ad338d68a871c77fbd1bf6aa7); [exact-head CI 41392352637](https://github.com/ekkus93/blueroute/actions/runs/41392352637) **passed** formatting, locked build, Clippy and tests. The intermediate CI attempts failed (formatting and truncated-file write); they were corrected and must not be cited as successes. **Limits:** The candidate pins are installed synthetically within a unit-test fixture; this does not implement PolicyKit-gated independent enrollment, live PANU outbound control/reconnect, production JoinNetwork or physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS, physical acceptance DEFERRED.


**P7-004 daemon-worker durable leave regression (software only, 2026-10-22 PDT):** A real localhost worker test clears durable host membership while a fake backend continues to report the stale NAP. The worker retires the bound listener and refuses to rebind across the next retry interval. A follow-up regression verifies fresh listener recovery after durable host membership is restored; [exact-head CI 39903478048](https://github.com/ekkus93/blueroute/actions/runs/39903478048) passed at `41cd9620bfa3b9017ba8ea412b428dd1c26b7dc9`. Code `dc28c4e2d493b06998a96cd8dfeaf52be5a6e21c`, formatting `4847ee04167169d18f70bc4323459d8a71c9da50`, [exact-head CI 39902832374](https://github.com/ekkus93/blueroute/actions/runs/39902832374) **PASSED**. Independent enrollment, production PANU/JoinNetwork and physical Bluetooth acceptance remain OPEN/DEFERRED; P7-003/P7-004/P6-004 stay IN PROGRESS.

**P7-004 running-worker unenrolled TCP rejection (software only, 2026-10-22 PDT):** A live localhost test now exercises the launched daemon control worker against a real bound NAP listener and a TCP client with no durable enrolled peer key. The worker rejects that connection with EOF before granting a TLS session, retains the independently owned listener for legitimate future requests, leaves persisted network membership unchanged, and releases the socket on shutdown. Implementation `486010b0f4b0e1d0a85f4fbaa7b3f927d12ae3ce`, formatting `431ef8bbca5a59ef27e4b24fd57720ef3506bbb1`, [exact-head CI 39895517743](https://github.com/ekkus93/blueroute/actions/runs/39895517743) **PASSED** (format, locked workspace, Clippy, Rust, integrations and packaging). The test uses localhost and no pin store: it does **not** implement or qualify out-of-band user key enrollment, authenticated remote capability/membership, production PANU/JoinNetwork, or physical Bluetooth operation. P7-003/P7-004/P6-004 remain OPEN; hardware DEFERRED.

**P7-004 running-worker guarded listener loss/recovery regressions (software only, 2026-10-22 PDT):** A real localhost bound TCP listener now has CI-qualified daemon-worker tests proving cancellation releases its listening socket, independently observed NAP ownership loss retires the active listener and prevents rebinding while the backend remains unowned, and restoration permits a *fresh* guarded listener that also closes on shutdown. The fake backend never infers trust from a source IP or changes membership. Formatting repair `cfc165884ad2e7b37e5e0fa388162d59e567b55d` passed [exact-head CI 39894178736](https://github.com/ekkus93/blueroute/actions/runs/39894178736); loss test `467618bc8974c2b400e0d6ffed799a6aa9fa7f77` passed [CI 39894440264](https://github.com/ekkus93/blueroute/actions/runs/39894440264); restoration extension `fd024ccd731a70e8ccb4f5fb3ed5ebba64e744b9` passed [CI 39894760586](https://github.com/ekkus93/blueroute/actions/runs/39894760586) (format, locked check, Clippy, Rust and integration). This is loopback/fake-NAP software evidence only; independently confirmed enrollment, production PANU/JoinNetwork, authenticated end-to-end daemon sessions and physical Bluetooth qualification remain OPEN/DEFERRED. Do not mark P7-004 or P6-004 complete.


**P7-004 daemon-owned guarded control listener (software only, 2026-10-22):** The production daemon now starts a dedicated worker for the existing freshly observed NAP TCP binder, durable pinned mutual-TLS 1.3/Hello authorization, registry admission and repeat ownership/approval rechecks. Bounded short-lived sessions protect against indefinitely retained unactioned registrations while per-peer authenticated Heartbeat/Goodbye, active-deadline scheduling, full daemon-process acceptance tests, independently confirmed enrollment UX and production JoinNetwork remain OPEN. Implementation `1c37154704443969d73dc6676a5b864ec682a995`, rustfmt follow-up `f052ecb36f8205daab303c1ffd8a263a6eb0039f`, build correction `69075403ecb5643edc0a16a6fe6128309cdc8f59`; [exact-head CI 39861673461](https://github.com/ekkus93/blueroute/actions/runs/39861673461) **passed** and documentation-only head [CI 39862063853](https://github.com/ekkus93/blueroute/actions/runs/39862063853) **passed**. See [daemon worker evidence](P7-004-DAEMON-CONTROL-WORKER-EVIDENCE-2026-10-22.md). This is a partial software runtime integration, **not** completed P7-003/P7-004/P6-004 or Bluetooth hardware acceptance; retain those tasks IN PROGRESS, physical acceptance DEFERRED.



**P7-004 eager cancellation ownership before first poll (software-only, 2026-10-21 UTC):** The registered TLS session-supervision API was changed from a lazy `async fn` to a function that eagerly moves the authenticated session owner vector into the returned future upon construction. Consequently, even dropping an **unpolled** supervision future releases all registered TLS sockets and exact generation slots; cancelling a pending backend observation retains the previously qualified teardown property. A genuine localhost mutual-TLS negative regression validates the pre-first-poll cancellation case without issuing any backend query. Source [476d9e09](https://github.com/ekkus93/blueroute/commit/476d9e096bf3aa758ff602ed710d1907af928dd7), rustfmt correction [6bfa6aae](https://github.com/ekkus93/blueroute/commit/6bfa6aae2ea33f46b0de6174a911cc4e582ec2aa), [exact-head CI 39568421115](https://github.com/ekkus93/blueroute/actions/runs/39568421115) **PASSED**. This guard is still **not invoked by the running daemon** and does not establish independent enrollment UI, continuous PAN/TLS session scheduling/reconnect, production P6-004 JoinNetwork or physical Bluetooth acceptance; P7-003/P7-004/P6-004 stay OPEN and hardware DEFERRED.


**P7-004 fail-closed authenticated NAP supervision tick (software-only, 2026-10-21 UTC):** `ObservedControlListener::supervise_registered_from_durable_network_operations` now moves the complete vector of active registered TLS session owners into each awaited fresh NAP ownership observation. On cancellation the future drops those owners, closes their sockets and retires their exact peer registry generations; on network/endpoint loss or backend failure it retires the listener and every session. Matching ownership rechecks per-peer durable approval and retains only currently authorized registered peers, without allowing one revoked peer to close unrelated sessions. Genuine localhost mutual-TLS integration tests check a surviving valid poll followed by revocation, and a deliberately pending backend observation cancelled after registration, leaving no socket/registry owner. Implementation [a153f2a7](https://github.com/ekkus93/blueroute/commit/a153f2a76b306b441185a11c5986d9f92e96a7f8) passed [exact-head CI 39566142513](https://github.com/ekkus93/blueroute/actions/runs/39566142513); cancellation negative regression at [8d2aceee](https://github.com/ekkus93/blueroute/commit/8d2aceee7463932e288843829bf6cbcca28f9b3a), formatting corrections through [fee81523](https://github.com/ekkus93/blueroute/commit/fee8152349cbe623f50e750ced42dc295462cf8a) passed [exact-head CI 39567081992](https://github.com/ekkus93/blueroute/actions/runs/39567081992) (locked formatting/Clippy/workspace tests and integration). **This is only an explicit library supervision tick; no daemon task schedules it or owns its future, no live PAN/TLS multi-peer accept/reconnect loop is qualified, and no operator-approved enrollment UX, production P6-004 JoinNetwork, or Bluetooth hardware acceptance is completed.** P7-003/P7-004/P6-004 remain IN PROGRESS; hardware remains DEFERRED.


**P7-004 composed durable NAP inbound mutual-TLS accept (software-only, 2026-10-21 UTC):** `ObservedControlListener::poll_registered_from_durable_network_operations` now composes (1) independent before/after durable membership and guarded NAP endpoint observations around an untrusted TCP accept, (2) durable enrolled `(NetworkId, NodeId, SPKI)` pin allowlisting and real TLS 1.3/Hello/HelloAck, (3) exact-generation registered session admission, and (4) a third fresh durable NAP ownership check before releasing the session. A setup for a different listener network is rejected before TCP accept. Localhost authenticated positive and mid-post-auth durable-revocation negative regressions verify the registered TLS session is not returned on ownership loss. Source [97d49956](https://github.com/ekkus93/blueroute/commit/97d49956bba304043faf4a315dbf725e53d78d7e), rustfmt-qualified at [38aae209](https://github.com/ekkus93/blueroute/commit/38aae209aa06c3a5c39198fd2ca2f3a1a1a37fb5) with [exact-head CI 39565246797](https://github.com/ekkus93/blueroute/actions/runs/39565246797) **PASSED** (format, locked workspace, Clippy, Rust, tests/integration and packaging checks). This is a **caller-invoked library entry point**, NOT a started daemon/PAN accept-loop, simultaneous per-peer authenticated session supervisor, operator-confirmed key enrollment UX, production P6-004 JoinNetwork, or physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain OPEN; hardware DEFERRED.


**P7-004 durable post-TLS NAP ownership release (software-only, 2026-10-21 UTC):** The post-handshake `ObservedControlListener::release_registered_from_durable_network_operations` now reuses the same fresh, before/after durable membership and independent NAP endpoint observation required before accepting TCP. A registered mutual-TLS/Hello/HelloAck session is only released after the owning network and endpoint still match; revoked, malformed or concurrently changed membership, endpoint drift and backend failure close the owned TLS session and retire the listener. Six additional localhost scenarios assert the pre-revocation zero-backend-call guard, rejection after a mid-observation change and non-repair of corrupt durable state. Implementation [55a8c6dd](https://github.com/ekkus93/blueroute/commit/55a8c6ddedab61c4c330cf57cc04b1fe5dbebbe3), rustfmt correction [7d27db82](https://github.com/ekkus93/blueroute/commit/7d27db827cbcc936b186abd0bc0be3fa795bbf7f), [exact-head CI 39562530598](https://github.com/ekkus93/blueroute/actions/runs/39562530598) **PASSED**. This is a caller-invoked post-TLS library composition, **not** a continuously supervised daemon PAN accept loop or durable runtime session lease. Independent human key enrollment, production P6-004 JoinNetwork and Bluetooth hardware acceptance remain **OPEN/DEFERRED**.




**P7-004 durable network+endpoint polling composition (software-only, 2026-10-21 UTC):**
`ObservedControlListener::poll_from_durable_network_operations` now composes
the current `NetworkMembershipStore` and the existing guarded
`NetworkOperations::observed_owned_control_endpoint` callback. It reloads
durable membership before and after each awaited backend query, repeats
the distinct query after accepting an unauthenticated TCP candidate, and
permanently retires the listener when membership is revoked/replaced,
the backend errors, or ownership becomes inconsistent. Three loopback
tests verify idle versus post-accept query counts, actual queued-socket EOF,
mid-observation durable membership revocation, backend failure, and
no revival or duplicate backend calls after listener retirement. Source
[b555375b](https://github.com/ekkus93/blueroute/commit/b555375b43ec4518cc81a66de5957b127ff3029c),
rustfmt correction [10cec898](https://github.com/ekkus93/blueroute/commit/10cec898a1bd2c50083c53702b03818deb0fd734);
[exact-head CI 39542704054](https://github.com/ekkus93/blueroute/actions/runs/39542704054)
**PASSED**. This is a software-only observation seam, not a running
daemon-managed PAN accept loop or a durable TLS session lease. Every TCP
candidate still requires enrolled mutual TLS, Hello/HelloAck, exact registry
admission and continued loss/revocation monitoring. Independent key
confirmation, production JoinNetwork and physical Bluetooth acceptance
remain OPEN/DEFERRED.

**P7-004 awaited post-TLS ownership release (software only, 2026-10-21 UTC):**
`ObservedControlListener::release_registered_if_current_async` now awaits a
fresh trusted NAP/membership observation after mutually authenticated TLS,
Hello/HelloAck and registry admission, before releasing a registered session.
It preserves the synchronous post-handshake durable trust/revocation and exact
registry generation checks; pending cancellation drops the owned session
without granting an enduring network lease. Existing localhost TLS cases
exercise matching, backend-error, revocation and replacement-generation
releases across the synchronous and asynchronous boundaries. Source
[98e5e088](https://github.com/ekkus93/blueroute/commit/98e5e088181e6789b8c32e843ab79ef2245d58af),
[exact-head CI 39538729269](https://github.com/ekkus93/blueroute/actions/runs/39538729269)
**PASSED**. This is a reusable, unwired listener/session boundary, not a
daemon-managed PAN accept loop, independently confirmed key enrollment,
production JoinNetwork or physical Bluetooth acceptance. P7-003/P7-004/P6-004
remain OPEN and hardware acceptance DEFERRED.

**P7-004 awaited-observation cancellation safety (software only, 2026-10-21 UTC):** New loopback integration regressions prove that cancelling an asynchronous NAP ownership poll during its first observation cannot accept a queued TCP candidate, and cancelling during the post-accept observation drops the unauthenticated accepted socket. A later poll must independently reobserve ownership and retire the listener and queued sockets on drift; cancellation never confers trust or membership. Implemented at `89b6953dc78dff59751f8936c5546212a4be0159`, formatted at `408aa521673875252cc32ea171319479b6543601`, and qualified by [exact-head CI 39538082393](https://github.com/ekkus93/blueroute/actions/runs/39538082393) (**passed**). This is not a daemon-wired PAN listener, independently confirmed enrollment, a production JoinNetwork path or physical Bluetooth evidence; P7-003/P7-004/P6-004 remain IN PROGRESS and physical acceptance DEFERRED.

**P7-004 pre-accept backend-error queued-socket isolation (software only, 2026-10-20):** A localhost regression now proves that a fresh NAP ownership backend error before TCP accept permanently retires the listener, closes three queued unauthenticated candidates, prevents reobservation on a retired listener, and leaves an unrelated listener usable. Source `89fea7be5df929e23acc3c96d3395fd8efd3140a` passed [exact-head CI 39507216537](https://github.com/ekkus93/blueroute/actions/runs/39507216537) (format, workspace, Clippy, tests and integration). This does **not** wire the listener into the live daemon, enroll a peer, establish authenticated production JoinNetwork, or prove physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS; physical acceptance remains DEFERRED.



**P7-004 pre-accept ownership-drift queue isolation (software only, 2026-10-20):** A new localhost integration regression covers missing local network, wrong-network observation, and NAP endpoint drift before TCP acceptance. All queued unauthenticated candidates are discarded, the listener cannot be revived, and a retired listener performs no further backend observation. Source commit `95ce423d70ac35900524cd7daeb31c5cf10b0e1e`, formatting correction `1ecbcce89078c630cf45eae0c8103b7dc196fdea`, [exact-head CI 39498913530](https://github.com/ekkus93/blueroute/actions/runs/39498913530) **passed**. This is not daemon-owned PAN accept-loop integration, independently confirmed enrollment, authenticated production JoinNetwork, or physical Bluetooth acceptance; P7-003/P7-004/P6-004 remain OPEN and hardware acceptance DEFERRED.

**P7-004 post-TLS listener-release registry replacement regression (software only, 2026-10-19):**
A real localhost mutual-TLS integration regression now simulates loss of the
original registered exporter generation after handshake and admission, then
installs a different synthetic registry generation before listener release.
The stale TLS owner is denied despite matching fresh NAP endpoint observations;
its teardown cannot delete the replacement registry slot or retire an otherwise
correctly owned listener. Revoked-pin and host-loss negative cases remain in
the same suite. Source `d2e9955b52412407eac2c81e1bdda6ef1d49c142` passed
[exact-head CI 39318901542](https://github.com/ekkus93/blueroute/actions/runs/39318901542)
(format, locked workspace, Clippy, tests and integration). The replacement is
a synthetic registry entry, **not** a second verified live TLS channel, a
daemon PAN accept loop, independently confirmed enrollment, production
JoinNetwork or physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain
IN PROGRESS; hardware acceptance remains DEFERRED.

**P7-004 post-handshake durable revocation gate (software only, 2026-10-19):**
`ObservedControlListener::release_registered_if_current` now rechecks durable
peer approval and the exact active registry generation after a fresh matching
NAP ownership observation, immediately before releasing a registered TLS
session to its caller. If a previously approved peer was revoked after mutual
TLS/Hello and registry admission, the session is closed and its exact registry
slot retired without retiring an otherwise correctly owned listener. The
localhost mutual-TLS regression also covers endpoint drift, missing NAP
ownership, backend observation errors, and wrong-network sessions. Source
`1a1320af37e1219acc5aaaf57ac97b924d423338` and formatting correction
`bd62025ab49ab3802540415b4bde83a868544a25` passed [exact-head CI
39236697009](https://github.com/ekkus93/blueroute/actions/runs/39236697009)
(format, Clippy, locked workspace and integration tests). **This is a
software-only post-handshake guard, not a running daemon PAN accept loop,
independent user enrollment, production JoinNetwork or physical Bluetooth
acceptance.** P7-003/P7-004/P6-004 remain OPEN.

**P7-004 fresh-ownership listener polling seam (software only, 2026-10-19):**
`ObservedControlListener::poll_with_fresh_observations` now invokes a caller-supplied
fresh trusted-membership and guarded NAP endpoint observation before every
nonblocking accept attempt, repeats that observation after an accepted TCP
candidate, and permanently retires the listener on observation failure even
when no socket was queued. Three localhost regressions prove idle single-poll
behavior, two observations for an accepted candidate, and EOF/retirement on
a failed post-accept observation. Implementation
`99688c53bdc85c729211dc580c0572aa7ce161c2` passed
[exact-head CI 39222431265](https://github.com/ekkus93/blueroute/actions/runs/39222431265)
(format, locked Clippy, workspace tests and integration).
This is a reusable, **unwired** daemon listener boundary: the caller must
supply independently fresh observations; TCP source identity is not trusted,
no mutual-TLS session or independent enrollment was performed, production
JoinNetwork stays fail-closed, and physical Bluetooth acceptance remains
DEFERRED. P7-003/P7-004/P6-004 stay IN PROGRESS.

**P7-004 post-accept NAP ownership revalidation (software only, 2026-10-19):**
`ObservedControlListener::accept_with_revalidation` now permits an untrusted
TCP candidate to leave the listener owner only after a second caller-supplied,
independently fresh NAP network/endpoint observation. A changed network,
missing endpoint or observation error closes the accepted TCP socket and
irreversibly retires the listener, rather than exposing a candidate from
a stale pre-accept snapshot. Two localhost regressions cover loss/error EOF,
listener retirement and a matching candidate; implementation
`bfa55b818915cae5dcf0271b9710055badbb8b67` passed
[exact-head CI 39215478458](https://github.com/ekkus93/blueroute/actions/runs/39215478458)
(format, locked Clippy, workspace tests and integration).
**This helper is not wired into the live daemon accept loop**; it does not
authenticate a TCP source, replace the mandatory TLS/pin/Hello check, independently
enroll keys, close already active PAN sessions, activate JoinNetwork or prove
physical Bluetooth operation. P7-003/P7-004/P6-004 remain IN PROGRESS;
hardware acceptance remains DEFERRED.

**P7-004 bound listener and ownership identity integration seam (software-only, 2026-10-18):**
`StarHostRuntime::bind_guarded_control_listener` and
`NetworkOperations::bind_guarded_control_listener` now provide an
optional `ObservedControlListener` that carries the actual active
NAP NetworkId and non-wildcard endpoint, rather than handing the
future daemon loop an unscoped `TcpListener`. The Linux runtime
holds the same transition guard across active-host inspection,
fresh NetworkManager address observation, exact owned address
validation, TCP bind and listener construction. Generic/fake or
idle runtimes return `None`; transition-contention regressions
fail closed. Implementation at
`24228e3414eb4a08609903621e3046499b361ed9`
required a rustfmt-only forwarder fix at
`8061636c9fa5668a40fd7dfc79f3170908369423`;
[exact-head CI 39212192949](https://github.com/ekkus93/blueroute/actions/runs/39212192949)
**passed** (format, workspace, Clippy, tests and integration).
This is a reusable software seam; **the actual daemon has not yet
started or supervised the listener**, authenticated a socket via
durable independently verified mutual TLS, coordinated active socket
teardown on PAN loss or enabled production JoinNetwork. Do not
complete P7-003/P7-004/P6-004 or deferred physical acceptance.

**P7-004 exact-endpoint construction and queued-connection denial (software only, 2026-10-18):**
`ObservedControlListener::new` now requires a separate fresh observed
NAP endpoint and refuses an already-bound socket at any different IPv4
address/port, in addition to its zero-network and wildcard checks.
Once independently observed network/endpoint ownership is lost, a
pending untrusted TCP connection is denied without a subsequent accept.
Two further localhost regressions cover wrong initial bind address and
queued TCP loss. Initial source `a06592b2f291bc811d67dba367ffd4775b9e9fb2`
needed a rustfmt assertion wrap; corrected at
`3ba9c254faa2c4eb9427e17a3d850ebd06528f9b`,
[exact-head CI 39211528784](https://github.com/ekkus93/blueroute/actions/runs/39211528784)
**passed** (format, Clippy, workspace checks, tests and integration).
The bound listener owner still relies on independently fresh runtime
observations and is **not wired into the live daemon accept loop**;
socket acceptance does not confer authenticated membership. P7-003
independent enrollment, full P7-004 PAN/TLS lifecycle, production
P6-004 JoinNetwork and new physical Bluetooth acceptance stay open.

**P7-004 observed-NAP listener ownership gate (software only, 2026-10-18):**
`ObservedControlListener` now owns a nonblocking, non-wildcard IPv4
TCP listener and refuses to poll/accept when either the fresh
locally observed NAP endpoint or the trusted network identity is
missing, mismatched, or changed. It retires the listener on ownership
loss and cannot resume accepting after retirement; source addresses
are **never** authenticated identities. The caller must obtain its
snapshots from local durable membership and guarded NetworkManager
observation, independently revalidate during TLS/session activation,
and close existing sessions on teardown. Three localhost regression
tests cover matching idle/accepted TCP, missing/wrong network or endpoint,
irreversible retirement, zero NetworkId and wildcard refusal.
Initial implementation `66d16f74ef354921dc09a826a28150803d51059a`
needed a complete `lib.rs` restore after a bounded read
(`bafe5b79ee1ec8c8ec7376f6aa1ff199536e193c`), then a rustfmt
correction `1f4f4a5fcf7616cef0481a9c2b67744ac0cb7ded`.
[Exact-head CI 39210898782](https://github.com/ekkus93/blueroute/actions/runs/39210898782)
**passed** (format, Clippy, workspace build, tests, integration).
This is an **unwired library guard**, not daemon listener startup,
durable independently verified key enrollment, pinned TLS acceptance,
session shutdown on PAN loss, production JoinNetwork or physical
Bluetooth acceptance. Keep P7-003/P7-004/P6-004 **IN PROGRESS**,
physical acceptance **DEFERRED**.

**P7-004 host ownership and transition-safe diagnostics (software-only, 2026-10-18):**
`LinuxStarHostRuntime::start_host` refuses an idempotent re-start unless
the complete active `(NetworkId, bridge, InterfaceAddress)` matches the
requested host configuration; differing network, interface and address
claims have negative regression tests. The new ownership check was
implemented in `494b17a85f53266db980699f5d619aeeb6453215`, but
its initial CI failed only at rustfmt; the incident and platform-level
write denials are documented in
[the host ownership incident](P7-004-HOST-OWNERSHIP-INCIDENT-2026-10-18.md).
A subsequent exact-head formatting correction was committed at
`fde1cc8c357b1c1e35d4928e1fd1d8e1c8a0aaaf`.
`LinuxStarHostRuntime::diagnostic_interfaces` now holds the same NAP
transition guard during active-host observation and backend address
query, failing closed on concurrent startup/teardown; a regression
verifies transition refusal and recovery for an idle runtime. That
change was committed at `8fd15ebc862cf6ef9a41dca6f36a6b56ea78070c`.
[Exact-head CI 39200480659](https://github.com/ekkus93/blueroute/actions/runs/39200480659)
**passed**, including formatting, workspace, Clippy, tests and integration
checks. Earlier intermediate CI 39200332129 was cancelled by a later
push and is not claimed as a pass. This evidence does **not** establish
a live daemon listener/accept loop, independently confirmed TLS peer
enrollment, complete PAN session/teardown lifecycle, production
JoinNetwork or physical Bluetooth acceptance. Keep P7-003/P7-004/P6-004
IN PROGRESS and hardware acceptance DEFERRED.

**P7-004 owned NAP endpoint observation seam (software only, 2026-10-18):**
`NetworkOperations::observed_owned_control_endpoint` and the corresponding
`StarHostRuntime` backend now expose a transition-guarded, fresh
NetworkManager-derived address snapshot without attempting to bind another
TCP socket. The Linux backend checks that active NAP ownership, bridge and
deterministic host prefix agree and shares this validation with the
existing guarded listener bind path; idle/fake backends return `None`.
Regression tests reject observation during host startup/teardown and
confirm idle-host behavior on both layers. Implementation
`5c6f67fbe23f8f35189773d53fbc9b2f5d544f77`, rustfmt correction
`04ced096888890c4563115d1141a563f8f0b4ba8`;
[exact-head CI 39186125452](https://github.com/ekkus93/blueroute/actions/runs/39186125452)
**passed** (format, workspace, Clippy, tests, integration gates).
The endpoint is a momentary ownership observation, **not** a lease or
proof that later accepts are safe; the running daemon still has no
active listener supervisor, TLS accept loop, PAN teardown ownership,
independently confirmed enrollment, production JoinNetwork or new
physical Bluetooth acceptance. P7-003/P7-004/P6-004 remain IN PROGRESS,
hardware acceptance DEFERRED.

**P7-004 foreign network bridge provenance regression (software only, 2026-10-18):**
`owned_nap_control_address` now fails closed when a foreign NetworkId
claims the selected NAP bridge, even with a different host IP.
Implementation `b7d6f533ad232b6788337bde03d749d1b4b0c8f3` required a
rustfmt-only correction at `29bbc7e223408b8bef5147468db02c71ebedcacc`;
[exact-head CI 39185600504](https://github.com/ekkus93/blueroute/actions/runs/39185600504)
**passed**. This is a backend address-ownership check, not daemon
authenticated-listener activation or real Bluetooth acceptance.

**P7-004 control-listener host-transition exclusion (software only, 2026-10-18):**
`LinuxStarHostRuntime::bind_owned_control_listener` now claims the same
host transition guard as NAP startup/teardown across active-host inspection,
fresh NetworkManager address observation, and guarded TCP socket binding.
A deterministic regression rejects a bind while a host transition owns the
guard and confirms an idle host still returns no listener when the guard is
released. Implemented at `84df9af` with source-pagination and rustfmt
follow-ups `39d64a0` and `fefa57560d3f37917c2bed3df180a360339acd3d`;
[exact-head CI 39171394428](https://github.com/ekkus93/blueroute/actions/runs/39171394428)
**passed**. This prevents a simultaneous NAP transition during bind, but it
does **not** install the listener in the running daemon, own its lifetime
through subsequent host teardown, establish independently enrolled mutual
TLS sessions, enable production JoinNetwork or prove physical Bluetooth.
P7-003/P7-004/P6-004 remain IN PROGRESS; hardware acceptance DEFERRED.

**P7-004 active NAP backend listener preparation (software only, 2026-10-18):**
The `LinuxStarHostRuntime::bind_owned_control_listener` implementation
now checks that a currently active NAP host's owner, bridge and
configured deterministic IPv4 plan agree, requests a fresh read-only
`NetworkManagerBackend::addresses()` observation, and invokes the guarded
port-46071 listener binder. This capability propagates through
`SingleStarNetworkOperations`; idle hosts and generic/fake runtimes return
`None`, never a wildcard listener. A deterministic idle-host test checks
both boundaries. Source `d56f1f46e17600c3b04b4f041f9559ec31c9352c`
required a formatting correction at
`c124029ac2d8c4b9c26b965ae09e9adb85b39d48`;
[exact-head CI 39165572871](https://github.com/ekkus93/blueroute/actions/runs/39165572871)
**passed**. This still does **not** activate a listener in the running
daemon, guarantee listener lifetime follows PAN teardown, independently
enroll keys, accept mutual-TLS control sessions, or enable JoinNetwork.
No physical Bluetooth behavior has been demonstrated. Keep P7-004/P7-003
and P6-004 IN PROGRESS; hardware acceptance DEFERRED.


**P7-004 NAP control listener bind-address boundary (software only, 2026-10-18):**
`apps/daemon/src/control_listener.rs` exports `owned_nap_control_address`
and `bind_owned_nap_control_listener`. They use P7-001's reserved TCP port
46071 and the deterministic NAP .1 host IPv4, checking a fresh
backend-reported address against the exact BlueRoute NetworkId, hosted
bridge identity and expected prefix before attempting a non-wildcard bind.
Missing host addresses, zero network identities, conflicting locally owned
bridge addresses, and ambiguous cross-interface/network ownership fail
closed. Four deterministic tests cover positive address selection,
duplicate observations, foreign/wrong-interface rejection and unavailable
host refusal. Initial implementation `3c3b0b04209cf6b24887953c6348ad576c800063`
required rustfmt and Clippy corrections; final source
`3a99e81d385803e014139595428c993946534e98` passed
[exact-head CI 39164935307](https://github.com/ekkus93/blueroute/actions/runs/39164935307).
**Scope limitation:** This is a library bind-address seam only. The running
daemon still does NOT start the listener, accept registered mutual-TLS
sessions, enforce active PAN teardown, independently enroll keys or enable
production JoinNetwork. Backend-owned IPv4 records alone cannot prove
a live Bluetooth link; hardware acceptance remains DEFERRED. P7-003/P7-004
and P6-004 remain IN PROGRESS.


**P7-004 durable-derived inbound TLS allowlist (software-only, 2026-10-16):** `DurablePeerTrustOperations::approved_control_pins` now builds a deterministic incoming peer allowlist only by intersecting current on-disk network approval with separately enrolled SPKI pins, under existing authorization locks. `accept_registered_from_durable_approval` closes the owned TCP socket on an invalid preflight, then performs pinned mutual-TLS 1.3, exporter-bound Hello/HelloAck, durable activation and registry admission. A revoked/orphaned pin or wrong-network entry does not authorize a peer; trust-only requests and invalid network preflights fail before TLS, while corrupt pin state is not treated as an empty but trusted registry. Real localhost TLS and negative socket EOF tests plus new orphaned/cross-network/corruption regressions pass in [exact-head CI 38900079715](https://github.com/ekkus93/blueroute/actions/runs/38900079715) at `b8bd390ccda03a811bf54e2b20b17f707a24babc` (prior commits `90358903`, `8b3a9056`, `74133b5e`, `bd4651b2`; formatting repair `b8bd390c`). **Still NOT live daemon/PAN listener**, independently verified enrollment UI, connected reconnect ownership, production JoinNetwork, or physical Bluetooth acceptance; P7-003/P7-004/P6-004 remain open and hardware acceptance deferred.


**P7-004 combined approved-TLS handshake and registry admission (software-only, 2026-10-16):** The daemon library now exports `connect_registered_control_session` and `accept_registered_control_session`, which return only registered TLS session owners. Each combines durable pin preauthorization, real TLS 1.3 peer proof, channel-bound Hello/HelloAck, active-session authorization and bounded per-peer session-registry admission. A distinct typed error class separates crypto/control failure from duplicate/replay/capacity admission rejection. The real localhost mutual-TLS integration test exercises this full entry point. The original write response was ambiguous but exact-head inspection confirmed commit `31105fa98903a3eb81a90c47f758c20e79ce9ab4`; the file transfer then required restoring a truncated test-module tail (`c231f651`) and correcting rustfmt (`6bf9d9e1`). [Exact-head CI 38897994102](https://github.com/ekkus93/blueroute/actions/runs/38897994102) **passed** at `6bf9d9e12fb166b743047f36119b45b649f2f97a`. These preferred functions remain reusable library primitives, **not yet live daemon/PAN socket binding**, operator-approved key enrollment, reconnect orchestration or production JoinNetwork. Those acceptance tasks remain open; physical tests remain deferred.


**P7-004 verified TLS session registry ownership (software-only, 2026-10-16):** `apps/daemon/src/registered_transport.rs` now consumes only an already active and durably pinned TLS channel to register its cryptographic exporter session ID under the verified `(NetworkId, NodeId)`. Admission fails closed on simultaneous duplicate sessions, replay, capacity or registry lock poisoning; no caller-supplied identity is accepted. Successful registrations own heartbeat/Goodbye/ingress and retire only their exact generation. Owner destruction shuts down its TLS socket **before** releasing the registry slot, preventing connection overlap on replacement. Real localhost two-channel mutual-TLS tests prove a second authenticated channel cannot replace an active peer or mutate its registry entry; owner-drop tests verify exact registration cleanup. The existing authenticated Goodbye/EOF test was stabilized to preserve both monotonic time and the five-second closing budget. Implementation commits `40143f09`, `315133ea`, `272a4a8e`, `e531758b`, `e35fa6bc`, `96414e34`, `83c4e300`, `482bcde8`; [exact-head CI 38896913511](https://github.com/ekkus93/blueroute/actions/runs/38896913511) **passed** at `482bcde8fa233f202a5370af9f8bcc624a9c0cec`. Earlier runs included formatting failures and a test-clock regression, both resolved. **Still OPEN:** these software helpers are not yet invoked by the running daemon, do not bind to an owned PAN interface, do not independently enroll a user-verified key, do not integrate reconnect attempts with the live socket owner, and cannot activate production JoinNetwork. Bluetooth hardware acceptance remains **DEFERRED**.


**P7-003/P7-004 composed approved-TLS socket establishment (software-only, 2026-10-16):** `apps/daemon/src/approved_transport.rs` now exposes owned-socket outbound and inbound setup helpers that precheck durable per-network NodeId/SPKI approval, execute the existing bounded pinned mutual-TLS 1.3 certificate exchange, verify the exporter-bound Hello/HelloAck, and activate the existing durably reauthorized session. A real localhost two-peer TLS test exercises this full composition and a trust-only but unenrolled peer is rejected before starting TLS (including socket EOF). Original implementation `6be652d08b1b8b8ff03210bad243caf07e09c3ae`, formatted and qualified at `5c105bf772ed5a92b07f53c1e40e974d01150dea`, [exact-head CI 38890172262](https://github.com/ekkus93/blueroute/actions/runs/38890172262) passed. Test enrollment is explicitly synthetic; these helpers are **not yet invoked from the running daemon** and do not create a listener, bind to BlueRoute-owned PAN interfaces, collect out-of-band key confirmation, coordinate reconnect generations, grant membership, or activate production JoinNetwork. The runtime and hardware-dependent acceptance remain OPEN.


**P7-004 active mutual-TLS read deadline and durable pre-read authorization (software-only, 2026-10-16):** The active TLS session now checks durable peer approval and the monotonic logical clock before blocking, measures actual TLS read completion against the absolute idle deadline, and refuses a late completion even when the caller's supplied pre-read time is stale. Timeout and transport terminal paths do not renew authorization or extend the session. A real localhost mutual-TLS regression holds the peer connection open through the idle deadline, and companion pre-read revocation, expiration, regressed-clock and Goodbye/EOF checks remain active. The change was committed at `1c3b6cfe13506db4dad7e20bfa2bf3295a4646c3` and formatted at `387e8fd488bd21480d14f6e45393857b38d2d29d`; [exact-head CI 38888233325](https://github.com/ekkus93/blueroute/actions/runs/38888233325) passed. **P7-004 remains IN PROGRESS:** active sockets and reconnect machinery are not yet integrated with a live daemon-managed PAN transport; independent first-key enrollment, production JoinNetwork, and physical Bluetooth acceptance remain open. These localhost TLS checks are not PAN or complete daemon-runtime acceptance evidence.


**P7-004 regressed-clock socket teardown (software only, 2026-10-15):** A pending-handshake failure now closes its owned TCP socket and, if scheduler bookkeeping rejects a regressed monotonic timestamp, retires the socketless in-flight retry generation rather than leaving an unrecoverable occupied slot. It never schedules a retry on a clock error; a fresh loss generation must be explicitly scheduled, and stale callbacks cannot cancel its socket. Deterministic localhost EOF, stale-generation and fresh-recovery tests passed [exact-head CI 38758360123](https://github.com/ekkus93/blueroute/actions/runs/38758360123) at `98d2c8f743bbad26bf99c253270868ac49330037`. The first implementation failed formatting in [CI 38758225495](https://github.com/ekkus93/blueroute/actions/runs/38758225495); see [diagnostics](P7-004-REGRESSED-CLOCK-DIAGNOSTICS-2026-10-15.md). This is an **unwired socket/retry primitive**, not mutual TLS, user-approved enrollment, authenticated daemon transport, PAN traffic, or production JoinNetwork. All physical acceptance remains deferred.

**P7-004 pending TCP socket teardown primitive (software only, 2026-10-15):** `apps/daemon/src/attempt_socket.rs` now owns and closes in-flight TCP sockets by `(peer, generation)` on watchdog expiry, ordinary handshake failure, explicit cancellation and owner drop. Deterministic localhost socket tests cover actual EOF, stale-generation isolation, retry delay and two-peer independence. The primitive is deliberately **not yet wired into an authenticated daemon TLS runtime** and cannot authorize peers. After formatting/Clippy corrections, [exact-head CI 38750430778](https://github.com/ekkus93/blueroute/actions/runs/38750430778) passed at `238bb7488f814d54f6856bb6ecc8bd0a219a88ef`. The CI/write reconciliation trail is in [socket diagnostics](P7-004-SOCKET-CI-DIAGNOSTICS-2026-10-15.md). Production mutual TLS 1.3, independently approved key enrollment, verified exporter binding, authenticated daemon runtime and P6-004 JoinNetwork remain **open**. Physical Bluetooth acceptance remains **DEFERRED**.

**P7-004 stalled-handshake watchdog (software only, 2026-10-15):** The bounded reconnect scheduler requests cancellation once after a 20-second connect/TLS/Hello budget and never starts an overlapping retry before the transport owner acknowledges teardown. Deterministic stale-generation, clock, and simulated two-peer tests passed [CI 38733222967](https://github.com/ekkus93/blueroute/actions/runs/38733222967) at `74857c42fb966093474dea5878176cc6166e72c0`; see [evidence](P7-004-HANDSHAKE-WATCHDOG-EVIDENCE.md). Real TLS, independent enrollment, daemon socket cancellation, authenticated JoinNetwork and physical Bluetooth remain unimplemented or deferred.

**P7-004 bounded session-ID replay horizon (software only, 2026-10-15):** The logical `ControlSessionRegistry` now rejects an already-retired TLS-exporter session ID even after peer replacement or explicit removal, while preserving idempotent exact-active registration. A bounded 4,096-ID in-process history and deterministic ABA/capacity/eviction regressions passed [exact-head CI 38727902721](https://github.com/ekkus93/blueroute/actions/runs/38727902721) at `c1896ef89718efb50aac87632ce2323cea704f73`. This is defense-in-depth over a **simulated authenticated session registry**, not cryptographic replay protection across daemon restarts, actual mutual TLS, independent key enrollment, production JoinNetwork, or Bluetooth hardware acceptance. The P7-003/P7-004 gates remain open.

**Additional P7-004 EOF fault-injection qualification (2026-10-14):** `SessionControlStream::finish()` now treats graceful Goodbye+EOF as terminal, rejects abrupt EOF without Goodbye and refuses any transport reuse; deterministic tests pass exact-head [CI 38604630252](https://github.com/ekkus93/blueroute/actions/runs/38604630252) at `5c57bc069ef92e6bf559727ba950ebae71df3bdb`. This is parser lifecycle hardening, **not** authenticated TLS or physical network evidence.

**Additional software-only P7-004 hardening (2026-10-14):** `crates/blueroute-protocol/src/session_stream.rs` bounds decoded post-hello frames to one expected (NetworkId, NodeId, TLS exporter session ID), rejects sequence replay/staleness after handshake messages 1/2, rejects extra Hello/HelloAck and post-Goodbye traffic, and poisons the entire session on malformed or mismatched frames. A partial batch is never returned after a later invalid frame. Exact-head [CI 38601668411](https://github.com/ekkus93/blueroute/actions/runs/38601668411) passed on `9878dca724f4d208ed007093869fd21a57a9ea8b`. **Critical:** this is parser/scope groundwork, not authentication: no real mutual TLS, cryptographic exporter derivation, approval UX, daemon socket integration or production JoinNetwork was added. Hardware acceptance remains deferred.

- [x] establish authenticated TLS after data-plane availability. (2026-12-13: the joiner dials only after its BlueRoute-owned PANU address is observed, from that address and bound to the PANU interface (`outbound_control.rs`); passed on one rig pair, [evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md).)
- [x] model logical session loss and stale event isolation (software model).
- [x] model reconnect/replacement and session capacity (software model).
- [x] reject duplicate concurrently active logical-peer sessions (software model).
- [x] reject reused session IDs across retained peers and after loss/reconnect; enforce ordered TCP/TLS/hello/active stages and deterministic 5s/10s/30s deadline budgets (software-only; [CI 38458952233](https://github.com/ekkus93/blueroute/actions/runs/38458952233) at `f4bb6906`).
- [x] implement real TLS peer-key binding, runtime transport and bounded loss/reconnect cleanup. (2026-12-13: implemented in the running daemon on both sides; restart reconnection and link-loss recovery passed on one rig pair, [evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md). **Acceptance (software, 2026-12-14):** `apps/daemon/tests/reconnect_leaks.rs` runs 53 supervised reconnect cycles over loopback with pinned mutual TLS 1.3 and the exporter-bound Hello, the host dropping each session like a lost link; after every cycle both peer registries are empty, no supervisor remains, and the process's thread and open-file counts are back at their baseline. A deliberately leaked session makes it fail. Repeated reconnects over a real Bluetooth link have not been measured for leaks.)

**Not fully accepted:** `crates/blueroute-protocol/src/session.rs` includes a bounded retry budget, deterministic 250ms–30s exponential delay, stale-session isolation, retained-peer nonce uniqueness and ordered timeout budgets. Exact-head [CI 38458952233](https://github.com/ekkus93/blueroute/actions/runs/38458952233) passed at `f4bb6906`. `control_io.rs` now also has absolute whole-frame TCP read/write deadlines and slow-peer timeout tests ([CI 38495495929](https://github.com/ekkus93/blueroute/actions/runs/38495495929) at `fa6d9590`), but **not authenticated TLS**; duplicate loss/reconnect transitions now fail closed ([CI 38481440066](https://github.com/ekkus93/blueroute/actions/runs/38481440066) at `dd5c71cf`); the deadline model still requires cancellable real TLS I/O integration, verified certificate/channel binding, and production join remains fail-closed. A deterministic bounded per-peer retry scheduler with one-attempt wakeups, independent peer budgets, monotonic time checks, stale-generation cleanup and exhaustion tests is now qualified ([CI 38496100665](https://github.com/ekkus93/blueroute/actions/runs/38496100665) at `52b873e7`); it does not open sockets or authorize peers.

**P7-004 outbound post-hello stream (software-only, 2026-10-14):** `crates/blueroute-protocol/src/session_writer.rs` pairs a locally scoped Heartbeat/Goodbye encoder with the existing inbound replay/Goodbye parser: monotonic outbound sequence allocation after Hello/HelloAck, exporter-session and local-node envelope scope, invalid/self-peer and zero-session rejection, terminal Goodbye, and permanent sequence-overflow rejection. Deterministic peer round-trip, fragmentation, wrong-peer/exporter, and exhaustion tests passed [exact-head CI 38672265801](https://github.com/ekkus93/blueroute/actions/runs/38672265801) at `a8a30663e333955a34d2d3f011355088ff46e130`. **No mutual TLS verification, key approval UI, authenticated daemon channel, real reconnect transport, PAN traffic, or production JoinNetwork is established by these tests.**

**Further P7-004 bounded post-hello I/O (software only, 2026-10-14):** The outbound `SessionControlWriter` now has absolute-deadline Heartbeat/Goodbye send methods that poison the entire logical session after timeout, interrupted/partial failure or late transport completion. The inbound `SessionControlStream::read_one_with_deadline` validates each fully read frame's NodeId, NetworkId, exporter-session ID and monotonic sequence, and irreversibly poisons on truncated/expired/malformed read or wrong context. Deterministic deadline-memory adapter, partial-write, truncated header/body, wrong-context, and terminal Goodbye tests passed [exact-head CI 38674558022](https://github.com/ekkus93/blueroute/actions/runs/38674558022) at `3f065deac13147199f8051d3417db32b6fccec06`. Both operate on **caller-supplied simulated verified sessions only**; they do NOT verify mutual TLS, perform independent key enrollment, establish runtime reconnect or authenticate BlueZ traffic. **P7-003/P7-004 and production P6-004 remain open.**


**P7-004 authenticated-inbound activity deadline coupling (software-only, 2026-10-14):** `crates/blueroute-protocol/src/session_activity.rs` now connects a previously validated post-Hello frame parser to its active-stage monotonic idle clock: incomplete frames, empty polls and malformed/wrong-peer control messages cannot renew liveness, while deadline expiry, clock regression, invalid scope and unexpected EOF terminate the logical session. Goodbye moves into bounded closing, with terminal EOF handling. Deterministic simulated-peer/unit regression coverage passed [exact-head CI 38678299553](https://github.com/ekkus93/blueroute/actions/runs/38678299553) at `71a8fc8b117a320ce7a956198d4aaad8254c466d`. This helper assumes an independently authenticated channel; **no mutual TLS, user-approved enrollment, real daemon socket, physical Bluetooth or production JoinNetwork is implemented by it**. P7-003/P7-004 security gates and hardware acceptance remain open.

**P7-004 bounded Goodbye/EOF (software-only, 2026-10-14):** `AuthenticatedInboundActivity::finish_at` now refuses a late EOF after a verified Goodbye, and any unexpected plaintext after Goodbye irreversibly terminates the logical session. Separate regression cases distinguish clean Goodbye+EOF, early EOF, timeout expiry, and post-Goodbye violations; exact-head [CI 38679210137](https://github.com/ekkus93/blueroute/actions/runs/38679210137) passed at `bda3176aa6b25e3a479283c03ae290576b3347b7`. This is bounded simulated transport logic; **actual mutual TLS, independent key enrollment, daemon integration, authenticated join and physical Bluetooth validation are not complete**.


**Acceptance**

- Repeated PAN reconnects do not leak sessions/tasks.

**P7/P14 wire-identity hardening (software-only, 2026-10-14):** The common control-frame encoder/decoder and verified-session replay context reject zero `NetworkId` or sender `NodeId`; claimed Hello neighbors reject zero `NodeId` even if otherwise syntactically valid. Deterministic hostile raw-wire and valid Heartbeat tests passed in [CI 38687746163](https://github.com/ekkus93/blueroute/actions/runs/38687746163) at `cd4498d26444e0b4f9e2d97d19bf50a2cbebac09`. These checks harden unauthenticated input only; they do not establish peer identity, mutual TLS, session enrollment, or PAN acceptance.

**Additional P7-003/P7-004 exporter preflight hardening (software only, 2026-10-14):** Exporter context construction rejects zero `NetworkId` or `NodeId` inputs and the claim-only Hello/HelloAck helper now rejects zero network/local/remote identities before sending even a single byte. A mock transport verifies no read/write timeouts or outbound bytes for invalid requests; [exact-head CI 38690485129](https://github.com/ekkus93/blueroute/actions/runs/38690485129) passed at `091d94e8c796dfff85596b455e5aafa667e66f68`. This does **not** authenticate any TLS connection, verify key possession, implement an independently approved enrollment UI, or enable production JoinNetwork.

**P7-004 watchdog clock-regression teardown (software-only, 2026-10-16):** The pending-handshake socket owner now closes an unauthenticated TCP socket and retires only its matching retry generation when the watchdog receives a regressed scheduler clock. A deterministic localhost regression proves actual EOF, independent second-peer survival and stale-generation isolation. Exact-head CI [38878330621](https://github.com/ekkus93/blueroute/actions/runs/38878330621) passed at `ce593ca07e4e70ee3811f0df41aaa35977cd67cf`. See [evidence](P7-004-WATCHDOG-CLOCK-REGRESSION-EVIDENCE-2026-10-16.md). This remains a software-only pending-socket primitive, not live mutual TLS, independently approved enrollment, authenticated daemon transport, production JoinNetwork or physical Bluetooth acceptance. Keep P7-003/P7-004 and P6-004 open.

**P7-004 running-worker authenticated Goodbye/reconnect (software only, 2026-11-02 UTC):** A new regression in `apps/daemon/src/control_worker.rs` opens a real localhost pinned mutual-TLS 1.3 channel with exporter-bound Hello/HelloAck, sends a valid authenticated Goodbye and TLS close-notify, and requires the running daemon worker to acknowledge Goodbye. After the client releases its local registry owner, the **same** approved NodeId successfully reconnects through the retained NAP listener and exchanges a Heartbeat; host membership and enrolled pins remain unchanged, and shutdown releases the listener. Source `84f8ab3e69843f4e34d42fa012bd3b141ed26af6`, rustfmt correction `48db316d94fc82f198bff4a2102dfa8aeafb4dbe`; [exact-head CI 41411842546](https://github.com/ekkus93/blueroute/actions/runs/41411842546) **PASSED** (format, locked workspace, Clippy, Rust and integration tests). This qualifies the inbound daemon's graceful authenticated session-retirement/replacement path, **not** independently confirmed production enrollment, outbound PANU reconnect, complete P7-004 runtime acceptance, P6-004 JoinNetwork, or physical Bluetooth traffic. P7-003/P7-004/P6-004 remain OPEN; hardware acceptance stays DEFERRED.

## P7-005 — Fuzz/property-test parser

**P7-005 split-body authenticated isolation (software-only, 2026-11-02 UTC):** The running NAP/TLS worker now receives a valid length prefix followed, after a 400 ms cross-poll delay, by malformed JSON over an already mutually authenticated TLS 1.3/Hello channel. A second independently pinned peer remains authenticated and exchanges Heartbeat; the hostile peer's generation is retired and that same peer reconnects successfully. Durable membership, both enrolled test pins, the listener and orderly shutdown are preserved. Source `a3d0da4429ba26d4802f6fe8d6ca203503fa0ae5`; [exact-head CI 41452377489](https://github.com/ekkus93/blueroute/actions/runs/41452377489) **PASSED** formatting, locked build, Clippy, Rust tests and integrations. This qualifies bounded deterministic **inbound daemon parser integration** only: enrollment is synthetic, no production outbound PANU control/reconnect or authenticated JoinNetwork is enabled, and Bluetooth hardware acceptance remains deferred. P7-003/P7-004/P7-005/P6-004 remain OPEN.

**P7-005 fragmented authenticated malformed-frame isolation (software-only, 2026-11-02 UTC):** Refactored the running daemon's two-peer mutual-TLS 1.3/Hello isolation regression to share one authenticated fixture and added a second hostile case: an oversized frame length header split across two writes separated by 400 ms, crossing at least one worker poll. The first peer's incomplete/invalid frame must be retired without dropping the other approved peer's authenticated session, host membership, either enrolled pin, or the NAP listener; the first peer can reconnect and send Heartbeat, and worker shutdown still closes the other TLS session. Source `55514c2bf7128bcc8b235a50e3edcd056864596c`; [exact-head CI 41449132429](https://github.com/ekkus93/blueroute/actions/runs/41449132429) **PASSED** (format, locked build, Clippy, Rust and integration tests). This is deterministic localhost TLS coverage with synthetic prior enrollment, not a comprehensive fuzz campaign, independently authorized key enrollment, outbound PANU session/reconnect, production JoinNetwork or physical Bluetooth acceptance. P7-003/P7-004/P7-005/P6-004 remain OPEN; hardware acceptance remains DEFERRED.


**P7-005 malformed authenticated peer isolation (software-only, 2026-11-02 UTC):** A new running NAP-control-worker regression establishes two independently pinned, genuinely mutual-TLS 1.3/Hello sessions with distinct NodeIds. After one peer sends an invalid oversized control-frame header as encrypted post-Hello plaintext **without closing its TLS socket**, that same peer reconnects and exchanges a Heartbeat; the other peer's registered generation remains live, exchanges another Heartbeat, and closes only on orderly worker shutdown. Both enrolled pins, durable host membership, and the guarded listener survive the malformed peer. Source `056a60d2878a73de08260129b5cbd3510ecdc9a7`; [exact-head CI 41439251232](https://github.com/ekkus93/blueroute/actions/runs/41439251232) **PASSED** (format, locked workspace, Clippy, Rust tests, integration checks). Enrollment pins are synthetic test fixtures and transport is localhost TCP; this does **not** implement independent user-verified enrollment, outbound PANU session/reconnect, production authenticated JoinNetwork, or physical Bluetooth acceptance. Keep P7-003/P7-004/P7-005/P6-004 open and hardware acceptance deferred.

**P7-005 running-worker authenticated JSON and binary rejection (software-only, 2026-11-02 UTC):** The daemon-owned NAP/TLS worker regression now covers **14** hostile post-Hello wire cases, adding a zero-length framed body, invalid UTF-8, a JSON array instead of a control envelope, a string-valued sequence number, and an unknown critical `route_authority` envelope field. Every attack follows genuine pinned mutual-TLS 1.3 and exporter-bound Hello/HelloAck; the malicious socket remains open while the same approved peer must reconnect and exchange Heartbeat. The test also checks retained durable host membership, peer pins, listener ownership and shutdown teardown. Source `2cb25d6bcf1a16497b648e6d34976c15135a8e3e`; [exact-head CI 41431595331](https://github.com/ekkus93/blueroute/actions/runs/41431595331) **PASSED** (format, locked build, Clippy, Rust and integration tests). Test enrollment is synthetic and the cases are deterministic, not a comprehensive fuzz campaign. Independent user-verified enrollment, outbound PANU control/reconnect, production JoinNetwork and physical Bluetooth acceptance remain OPEN/DEFERRED; do not mark P7-005/P7-003/P7-004/P6-004 complete.



**P7-005 running-worker authenticated wire-grammar rejection (software-only, 2026-11-02 UTC):** Extended the running NAP control-worker localhost mutual-TLS 1.3/Hello regression from four to nine adversarial post-handshake cases. New cases spoof the authenticated sender NodeId, inject an unsupported control protocol version, inject an unknown control message type, duplicate the JSON `sequence` key, and append garbage inside a correctly length-prefixed JSON frame. Each case keeps the hostile TLS socket open while the same approved peer must establish a fresh pinned TLS session and successfully send Heartbeat, proving the rejected generation does not poison subsequent sessions. The regression also checks retained durable host membership, peer pins, NAP listener and clean worker shutdown. Implementation `51c4dcc7af0610313a0c4705e27948ee82f5d01a`, rustfmt/file-boundary correction `2c920ac47509ed47e0cb43ba16efea58b83baaf0`; [exact-head CI 41423320382](https://github.com/ekkus93/blueroute/actions/runs/41423320382) **PASSED** (format, locked build, Clippy, Rust and integration tests). Pins are synthetic fixtures: this is not independent user enrollment, a comprehensive fuzz campaign, outbound PANU integration, production JoinNetwork or physical Bluetooth acceptance. Keep P7-003/P7-004/P7-005/P6-004 IN PROGRESS and hardware DEFERRED.


**P7-005 running-worker authenticated replay/context isolation (software only, 2026-11-02 UTC):** The actual NAP-control worker now receives four adversarial post-Hello frame sequences over genuinely pinned mutual-TLS 1.3 and exporter-bound Hello/HelloAck: a replayed valid Heartbeat, a validly framed wrong NetworkId, a substituted TLS-exporter session ID, and an unexpected second Hello. In each case, the malicious TLS socket remains open while a fresh connection from the same approved NodeId must authenticate and send a Heartbeat, demonstrating rejection and exact-generation retirement rather than merely client EOF. The test also verifies preserved host membership, durable pins and listener ownership, followed by clean shutdown. Source `9bd68f8b65270c6f86818d5a3bb934796f6ec2fc` (initial test `37f3b18`, formatting correction `9bd68f8`); [exact-head CI 41417400242](https://github.com/ekkus93/blueroute/actions/runs/41417400242) **PASSED** formatting, locked workspace, Clippy, Rust and integration tests. Enrollment pins remain synthetic test fixtures. This does **not** prove a comprehensive daemon fuzz campaign, independently authorized production enrollment, outbound PANU control/reconnect, JoinNetwork or physical Bluetooth behavior. Keep P7-005's broader acceptance checkbox and P7-003/P7-004/P6-004 OPEN; physical acceptance DEFERRED.

**P7-004 CI race-fixture correction (software only, 2026-11-01 PST):** A subsequent documentation-only CI run [41402577267](https://github.com/ekkus93/blueroute/actions/runs/41402577267) exposed an unrelated ordering race in `apps/daemon/tests/control_worker_bind_race.rs`: the fake backend published its completed-bind counter *before* writing the injected durable network switch, so the test could observe the counter with the old membership file. The callback now publishes completion only after `save_host` returns, without weakening the production post-bind membership check. Fix `0b42942aa7559a7256f332e619d12696f1153c04`; [exact-head CI 41402810637](https://github.com/ekkus93/blueroute/actions/runs/41402810637) **PASSED** across formatting, locked build, Clippy, Rust and integration tests, including the new authenticated hostile-frame worker regression. This is test-harness synchronization, not new PAN or production join acceptance.

**P7-005 running-worker authenticated hostile-frame recovery (software only, 2026-11-01 PST):** The live daemon NAP-control worker now has a regression in `apps/daemon/src/control_worker.rs` that completes actual pinned mutual-TLS 1.3 and exporter-bound Hello/HelloAck, then sends an oversized post-Hello frame header as encrypted TLS plaintext. The hostile connection remains open while a fresh connection from the **same** approved NodeId successfully authenticates and sends a Heartbeat, demonstrating that malformed authenticated ingress retired the previous registry generation without killing the worker or NAP listener. Durable host membership and pins remain intact; shutdown releases the listener. Source `633aab835954f5fa0fabd71527e5b6afe7a6005a` with syntax correction `513d547f8fc8116a244a9d020e50a9120a3b53b9`; [exact-head CI 41402356702](https://github.com/ekkus93/blueroute/actions/runs/41402356702) **PASSED** (format, locked build, Clippy, Rust and integration tests). This complements pre-TLS hostile ingress and authenticated daemon-*library* fuzzing; it does not test every post-Hello mutation through the running worker, independently confirm production enrollment, prove Bluetooth PAN traffic, or enable JoinNetwork. Keep the broader P7-005 transport acceptance checkbox and P7-003/P7-004/P6-004 OPEN until their separate gates pass; physical acceptance remains DEFERRED.

**P7-005 running-worker hostile TLS ingress recovery (software-only, 2026-11-01 PST):** The actual daemon NAP-control worker receives an invalid raw TCP/TLS record from an unauthenticated client, closes that socket with EOF, retains the guarded listener, and subsequently admits a separately pinned, genuinely mutually authenticated TLS 1.3/Hello peer that exchanges a Heartbeat and closes on worker shutdown. This exercises malicious pre-TLS ingress against the running worker rather than only an isolated parser helper. Source `94a92a603cb5e940ce842b17eddc262169bcd65b`, [exact-head CI 41399016773](https://github.com/ekkus93/blueroute/actions/runs/41399016773) **PASSED** (format, locked build, Clippy, Rust and integration tests). The pins are synthetic test fixtures, and the malformed input is **pre-TLS**, not authenticated post-Hello control-frame fuzzing. The P7-005 daemon-parser acceptance checkbox remains open for hostile authenticated frames; independent enrollment, production PANU/JoinNetwork and physical Bluetooth acceptance remain open/deferred.

**Additional P7-005 session-idle fault injection (software-only, 2026-10-14):** `crates/blueroute-protocol/tests/session_activity_faults.rs` covers every possible single split point of a bounded Heartbeat at the absolute idle deadline, two separately scoped peer sessions, replay poisoning, abrupt EOF and 2,048 reproducible hostile frame mutations. Exact-head [CI 38680491093](https://github.com/ekkus93/blueroute/actions/runs/38680491093) passed at `b377d98dce55551a7f940c4fa3ae9fe6c80440db`. All tests use synthetic already-verified channel assumptions; they **do not** authenticate peers, exercise daemon TLS, or prove any real Bluetooth behavior. Keep P7-005 daemon integration and physical acceptance open.

- [x] deterministic malformed/truncated/oversized/unknown-field input tests for control parser.
- [x] per-message round-trip and frame-mutation tests.
- [x] control-version rejection/compatibility tests.
- [x] connect the strict parser to the running daemon's authenticated **inbound** TLS transport and show hostile peer data does not crash the worker (15 deterministic post-Hello cases plus two-peer fault isolation; broader P7-004/P7-005 acceptance and outbound PANU remain open).

**Additional P7-005 deterministic session-stream qualification (2026-10-14):** `crates/blueroute-protocol/tests/control_session_fuzz.rs` tests every selected fragmentation width across ordered Heartbeat/Goodbye transcripts and 2,048 reproducible hostile wire mutations, asserting no panics and irrecoverable poisoning on frame rejection. These tests run only against a simulated already-verified context (no TLS verification, enrollment, daemon transport, or Bluetooth hardware). Exact-head [CI 38649890223](https://github.com/ekkus93/blueroute/actions/runs/38649890223) passed at `1f92c50e6c5708f5a55b00d3c641b0856287aaab`. Authenticated daemon parser integration and malicious peer crash acceptance remain open until P7-003/P7-004 are implemented.

**Parser software tests qualified** at `964b7add` (exact-head CI `38399834487` passed), with strict nested Hello variant field rejection added at `51960025` ([CI 38480899801](https://github.com/ekkus93/blueroute/actions/runs/38480899801)); incremental EOF/truncation detection added at `0322101b` ([CI 38490454756](https://github.com/ekkus93/blueroute/actions/runs/38490454756)); clean EOF now terminally closes the decoder, rejecting subsequent bytes or parser reuse at `0743af18` ([CI 38607313157](https://github.com/ekkus93/blueroute/actions/runs/38607313157) passed); deterministic checks exercise the shared protocol parser but not an authenticated daemon session or physical Bluetooth device.

**Acceptance**

- Tested invalid peer data cannot panic daemon. *(Met 2026-12-14 for both roles: the host's running worker and the joiner's outbound session; see the status row.)*

## P7-006 — Tell joined clients when the host closes the network

Found in the 2026-12-12 rig run ([evidence](BR-RIG-EVIDENCE-2026-12-12.md)): a host leave gives its
joined clients no notice. Each client sees only a lost link and keeps retrying for about 30
minutes before it gives up.

- [x] add a terminal `NetworkClosed` control message, sent only by a host, under control version 1
      (an older peer rejects the unknown message and ends the session, which is today's behaviour).
- [x] host leave asks the control worker to send `NetworkClosed` to every authenticated client
      session and waits for it (bounded) before any teardown, so the message can still reach the
      clients; a failed or timed-out send never blocks or fails the leave.
- [x] a joined client that receives `NetworkClosed` from its pinned, authenticated host stops
      reconnecting and reports `NeedsAttention` with a fixed reason telling the user to leave. It
      keeps `Member` and all its owned state: a peer message never changes local membership.
      `RetryClientReconnect` and leave keep working.
- [x] a client never accepts `NetworkClosed` outside an authenticated session; a host that
      receives it from a client just ends that session.
- [x] tests: protocol encoding and terminal semantics, the host worker sending it before teardown
      and acknowledging with no sessions, the client mapping it to `NeedsAttention` without a
      reconnect, and an ordinary session loss still reconnecting.

**Software (2026-12-12):** `ControlMessage::NetworkClosed` is terminal like Goodbye (`is_terminal`); the host's `LeaveNetwork` calls `AuthenticatedControlPeers::announce_network_closed` (3 s budget, returns at once with no clients, withdraws a request still pending at the deadline) before any teardown, and the control worker sends it to every session within 500 ms each and ends them. The joined client's frame drain maps it to `host_closed_network()`, the supervisor to `SupervisedState::HostClosed`, and `ClientReconnector` to `NeedsAttention` with `HOST_CLOSED_NETWORK_REASON` and no redial. CLI, TUI and desktop say to leave. Tests: protocol terminal semantics both ways, a real pinned-TLS worker session receiving it after the announcement, the withdrawn request, the drain mapping, and the reconnector not redialing (each checked to fail when its code is disabled). **COMPLETE (2026-12-12):** the rig acceptance below passed with H and C both on 37f435a ([evidence](BR-RIG-EVIDENCE-2026-12-12.md#p7-006-host-leave-tells-the-client)): C stopped within a second of H's leave, said the host closed the network, made no reconnect attempt, and its leave then completed in 0.4 s.

**C-02 (2026-12-12, software):** the host leave is now transactional so that what clients are told always agrees with the host's durable state: read-only preparation, then a durable closing intent (`closing-host-v1`, the commit point), then the announcement (500 ms per session, capped at 5 s, scoped to the listener generation, new admissions refused), teardown, the `NotMember` save and clearing the intent. After the commit nothing restores hosting (save-failure rollback removed); unfinished cleanup is retried by the tick with backoff, by a repeated leave and at startup, and a partial leave is `org.blueroute.Error.LeaveCleanupPending` (CLI exit 6). Evidence: `apps/daemon/src/closure_tests.rs` (real dispatch, worker, mutual TLS, client reconnector); see SPEC section 37 item 14. On the rig (H and C on `8512c66`, [evidence](BR-RIG-EVIDENCE-2026-12-12.md#c-01-and-c-02-build-on-the-rig)) the successful leave through the new committed path still told C at once and finished with H Healthy; the rig re-run with a deliberately failing teardown remains hardware evidence.

**Amendment (2026-12-13, CCR-R1 and CCR-R2, software):** the order above is now: read-only
preparation, a preparation record, the membership role set to unknown (the older-reader guard),
each write checked, then the closing intent. A failure before the intent rolls both back. The
announcement is best effort: "what clients are told" above means the message attempted, not
receipt, and `LeaveCleanupPending` proves the commit only. The current order is SPEC invariant 14;
see the [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md) and
[CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md). The paragraph above is kept as written.

**Rig re-check after C-02 (2026-12-12 evening, `6151bd1`)** ([record](BR-RIG-EVIDENCE-2026-12-12.md#ccr-qualify-01-and--03-the-rig-candidate-6151bd1-2026-12-12-evening)): the client
logged "host closed the network; not reconnecting" at once, read "the host closed this network"
0.5 s later, and made 0 reconnect attempts in 4 minutes. Its leave then took 0.37 s. The acceptance
first met at `37f435a` still holds with the transactional leave.

**Acceptance**

- On the rig, a host leave makes the joined client stop reconnecting at once and say the host
  closed the network; leaving then completes normally.

---

# P8 — Routed interconnected-star networking

**Software-first:** Use deterministic topology graphs, simulated peers and Linux namespaces/veth with kernel IP forwarding/routing where feasible; exercise loss/convergence/cleanup. Physical two-hop and interconnected-star Bluetooth traffic under P8-006/P8-007 stays **HARDWARE DEFERRED**, not completed by virtual networking.

**P7-005 pinned mutual-TLS hostile-frame regression (software-only, 2026-10-17):**

`apps/daemon/src/control_tls.rs` now runs seven fresh, real localhost
mutual-TLS 1.3 exchanges with exporter-bound Hello/HelloAck, matching local
user-approval/pin test fixtures and active daemon-library ingress. Each
authenticated channel receives an independently corrupted post-Hello frame:
wrong NetworkId, wrong NodeId, wrong TLS exporter session ID, replayed
handshake sequence, unexpected second Hello, unknown critical envelope field
or a grossly oversized framing header. The receiver rejects each frame,
closes the TLS transport and refuses subsequent reuse of the terminal session.
The first CI run 39097745162 failed rustfmt only; the corrected test passed
[exact-head CI 39097834651](https://github.com/ekkus93/blueroute/actions/runs/39097834651)
at `3429a46fd2dca0f2fcfa98fc2b8ddc6e70ac52b2`.
**Scope limit:** This runs the real authenticated daemon *library* session,
not an installed daemon-owned listener, an independently confirmed production
key-enrollment ceremony, a live Bluetooth PAN link or actual physical peer
traffic. Keep the P7-005 transport-acceptance checkbox and P7-003/P7-004/
P6-004 production gates OPEN until those separately required integrations
are demonstrated.

**P7-004 registered-owner malicious-frame cleanup (software-only, 2026-10-17):**
The seven fresh TLS sessions above additionally enter the exact-generation
`RegisteredControlSession` registry, and each malformed post-Hello frame
must now retire the corresponding `(NetworkId, peer NodeId, exporter ID)`
entry before `receive_next_at` returns. The next read and owner destruction
must not reopen or resurrect the retired slot. The expanded regression passed
[exact-head CI 39098282217](https://github.com/ekkus93/blueroute/actions/runs/39098282217)
at `5ea52c4c7aceee5303c8ac2e5482a743bd23d092` after resolving formatting
and a test-only Mutex import error. No running daemon listener, independent
operator enrollment, production PANU linkage, authenticated JoinNetwork, or
physical Bluetooth traffic was exercised. P7-004/P7-005 remain IN PROGRESS.

**P7-005/P14-003 authenticated registered-session replay and revocation (software-only, 2026-10-18):**
At `2de832e0c59aca3bd7ff19a5379f9cae1d45a15e`, a genuine
mutual-TLS 1.3, exporter-bound Hello/HelloAck session rejects a malformed
TLS-plaintext frame and retires its authenticated registry slot
([CI 39099834770](https://github.com/ekkus93/blueroute/actions/runs/39099834770)).
At `978a761f4b1582b3e72252732d64b23df8c43457`, the receiver
accepts a valid heartbeat but rejects an identical sequence replay
in a separate read, closing the transport and retiring its registry
slot ([CI 39100307249](https://github.com/ekkus93/blueroute/actions/runs/39100307249)).
At `6d1e96e45072862a60b34b570c1bfcc0cf28aebc`, a registered
peer whose durable approval is revoked cannot send another outbound
heartbeat without waiting for a separate revalidation call. The
combined locked workspace, Clippy, unit/broker integration, package
checks and formatting passed at exact head
`fd2de94215ab04fdae8a16193ca14885551a012d`
([CI 39100771543](https://github.com/ekkus93/blueroute/actions/runs/39100771543)).
Intermediate runs 39100575260 and 39100677928 failed only
rustfmt and were corrected; concurrent P6-004 changes were preserved.
**Scope limit:** This proves localhost authenticated daemon-library
regressions, not production PAN listener wiring, independently
confirmed enrollment, physical Bluetooth traffic, a wired
reconnect supervisor or production JoinNetwork. P7-003/P7-004/
P7-005/P14-003/P6-004 remain IN PROGRESS; physical acceptance remains
DEFERRED.

## P8-001 — Build neighbor observation model

- [x] direct PAN links derived from verified active topology graph, not peer advertisements.
- [x] candidate discovery observations represented separately from active links.
- [x] locally measured monotonic timestamps, 120s expiry and older-observation suppression.
- [x] bounded per-candidate capability annotations (256 candidates; untrusted until verified).

**Software model complete:** `crates/blueroute-core/src/neighbor.rs` separates discovery and active PAN states; exact-head [CI 38469158021](https://github.com/ekkus93/blueroute/actions/runs/38469158021) passed at `56208e3`. This module does not authenticate peers, ingest production BlueZ events, or establish physical routing; actual integration belongs to P7/P8-005 and radio acceptance remains deferred.

**Acceptance**

- Physical/candidate graph is distinct from active routed graph.

## P8-002 — Implement distinct subnet allocation per PAN segment

- [x] deterministic non-overlapping prefix reservations per SegmentId, preserving P6-005 bootstrap subnet.
- [x] detect configured RFC1918 pool and local active host-route/address conflicts; bound candidate probing.
- [x] idempotent owner-scoped *reservation* reclamation with independent segment allocations preserved.
- [ ] wire reservations to the privileged Linux backend and prove ownership-safe address/route teardown across restart/reconciliation.

**Software model qualified:** `crates/blueroute-core/src/segment_allocator.rs` with exact-head [CI 38470193934](https://github.com/ekkus93/blueroute/actions/runs/38470193934) at `2c2c108`. A subsequent regression test at `ed628447` ([CI 38477587852](https://github.com/ekkus93/blueroute/actions/runs/38477587852)) ensures an existing reservation fails closed if new foreign host routes overlap it, without mutating the owned lease. The allocator does not install or remove kernel routes; real multi-hop Bluetooth acceptance under P8-006..007 stays **HARDWARE DEFERRED**.

**Acceptance**

- Multiple PAN stars coexist without address overlap.

## P8-003 — Implement forwarding on routing nodes

- [x] compute desired IPv4 forwarding only for explicitly routing-capable nodes with live links on at least two distinct PAN segments (pure software policy).
- [ ] apply/release forwarding through the existing privileged Linux ownership lease only when desired state changes.
- [ ] preserve host security policy and unrelated forwarding ownership during reconciliation.
- [ ] cleanup when unnecessary; qualify simulated topology loss/recovery and Linux namespaces where available.

**Software model qualified:** `crates/blueroute-core/src/forwarding_policy.rs` passed [exact-head CI 38478135480](https://github.com/ekkus93/blueroute/actions/runs/38478135480) at `167221e`. Unknown routing capability denies forwarding, a single L2 PAN star does not request global IPv4 forwarding, and disconnected/failed links cannot sustain forwarding intent. This is not a kernel/sysctl integration or real Bluetooth acceptance.

**P8-003 file-backed forwarding lease integration (software-only, 2026-10-21 UTC):** File-backed Linux forwarding-controller tests now run the actual topology-to-backend reconciliation with a temporary sysctl and owned lease, exercising forwarding across a simulated daemon restart, external sysctl drift, loss of all routing segments, rejection of incomplete topology snapshots without lease mutation, and preservation of a foreign pre-existing forwarding baseline. Source `613ec6b3c7c70a60d590cf996ec076389c42f8f1`, formatting correction `b7ade9477e49262149bb06413874ac3ba4eedd84`; [exact-head CI 39693092794](https://github.com/ekkus93/blueroute/actions/runs/39693092794) **passed** (format, locked workspace/Clippy, Rust tests, D-Bus and packaging). This is simulated file-backed Linux behavior, **not** active daemon topology monitoring, live PAN or privileged kernel namespace / physical Bluetooth evidence; keep P8-003 runtime and hardware criteria open.

**P8-003 host-global forwarding snapshot qualification (software-only, 2026-10-21 UTC):** The forwarding reconciliation helper now combines demand across every locally supplied BlueRoute topology, retaining the host-wide forwarding lease when any eligible network still needs routing; the empty complete snapshot releases the lease. Malformed nonempty snapshots that omit the local node from any supplied topology now fail before backend mutation, regardless of input order. Source `8821d544a60540c36fde1ad82d5f0e96a9b1f204`, rustfmt recovery `d47a4b955966946daad405847a4a731fb9854448` ([exact-head CI 39635873543](https://github.com/ekkus93/blueroute/actions/runs/39635873543) passed), and fail-closed multi-network regression `ec965799fdb46e31a665345b573cb4b9ed710f5b` ([exact-head CI 39636392037](https://github.com/ekkus93/blueroute/actions/runs/39636392037) passed). These are directly invoked Linux-backend software seams, NOT a production daemon topology watcher, complete ownership lease integration, actual kernel namespace/router forwarding evidence, authenticated route distribution, or Bluetooth acceptance. Keep P8-003 pending checkboxes and the physical acceptance backlog open.

**P8-003 forwarding-policy/Linux-backend reconciliation seam (software-only, 2026-10-21 UTC):** `crates/blueroute-linux/src/forwarding_reconciliation.rs` now composes the locally observed topology forwarding policy with the existing `IpNetworkBackend::set_ipv4_forwarding` ownership-aware lease boundary. Three deterministic fake-backend regressions cover two-segment enable, link-loss release, unknown local identity, non-routing-capable local nodes, and propagation of backend failures. Source `5b505a368f8756565de5fed19ab93e5ca47cb9b8`; [exact-head CI 39606935261](https://github.com/ekkus93/blueroute/actions/runs/39606935261) **passed**. This is a callable integration seam, **not** a running daemon topology watcher, physical Linux sysctl/namespace qualification, PAN traffic, authenticated route distribution, or complete P8-003 acceptance; leave remaining checkboxes open.


**Acceptance**

- Routing node forwards BlueRoute traffic between test PAN segments.


## P8-004 — Implement route computation v1


- [x] compute paths over observed active PAN link graph with nonzero link metrics.
- [x] deterministic desired node-route set owned by the explicit BlueRoute NetworkId.
- [x] stable-path preference using degraded-link penalty, hop-count and first-hop tie-break.
- [x] unreachable/failed/disconnected detection without inventing default Internet routes.
- [x] require affirmative routing capability on transit nodes (unknown is not approval).

**Software route planner qualified:** `crates/blueroute-core/src/route_planner.rs`, exact-head [CI 38471055209](https://github.com/ekkus93/blueroute/actions/runs/38471055209) passed at `32d4954`. This module does **not** authenticate remote topology claims, distribute route updates, modify Linux routes or prove Bluetooth traffic. P7 and P8-005/006/007 remain separate gates.

**Acceptance**

- Unit tests cover line/tree/redundant/partitioned and heterogeneous-capability graphs.

## P8-005 — Implement route distribution/application

**Design ACCEPTED as direction, implementation DEFERRED (maintainer, 2026-11-12)** until the first two-node single-star join passes on hardware; answers are in the doc. [P8-005-TOPOLOGY-DISTRIBUTION.md](P8-005-TOPOLOGY-DISTRIBUTION.md) proposes origin-signed, bilaterally confirmed link-state with routes computed locally and never distributed, plus five open questions for the maintainer (key distribution to non-adjacent members, transit authorization, a per-network role set, the bilateral-confirmation bar and timing). It requires SPEC and threat-model changes before any code, because today's wire deliberately carries no topology (P14-003). No subtask is ticked; all remaining P8 runtime work depends on it.

- [ ] distribute desired routes.
- [ ] apply through Linux backend.
- [ ] remove stale routes.
- [ ] reject foreign/non-member routes.

**Acceptance**

- Route table matches expected topology after changes.

**SOFTWARE PARTIAL (2026-10-17):** `crates/blueroute-core/src/route_reconciliation.rs` adds a deterministic desired/observed route-intent diff scoped to one nonzero `NetworkId`. It plans atomic upserts and stale owned-route removals, preserves other networks, refuses foreign desired routes and exact destination collisions with foreign observed routes, duplicate owned destinations, invalid identities/prefixes and implicit Internet routes, and includes idempotence/negative tests. The zero-length prefix guard also rejects default routes encoded as prefixes; [exact-head CI 39017388224](https://github.com/ekkus93/blueroute/actions/runs/39017388224) passed at `135e41b636a7f7269b54cada0130932eff9ff294` (initial route-diff CI 39017121040 passed). **No authenticated remote route distribution, Linux kernel route application, active PAN integration, or physical multi-hop acceptance is implied.** All P8-005 acceptance checkboxes remain open until the privileged runtime is wired and qualified.

**P8-005 observed route executor (software-only, 2026-10-17):** `OwnedRouteOperator` and `execute_route_reconciliation` now apply route-intent plans using fresh pre/post observations and backend atomic ownership/previous-state preconditions; foreign routes are preserved and partial failures require re-observation. Six fake-backend regressions passed [exact-head CI 39021539274](https://github.com/ekkus93/blueroute/actions/runs/39021539274) at `5da26e4861cbcfcc502bd308b5ac84f94ea4dafe`. Privileged Linux backend, authenticated route distribution and physical acceptance remain OPEN. See [evidence](P8-005-P8-008-ROUTE-RECONCILIATION-2026-10-17.md).

**P8-005 canonical route-prefix guard (2026-10-17):** Desired IPv4 and IPv6 prefix destinations with nonzero host bits now fail validation, preventing alternate encodings of the same kernel route from becoming independent logical ownership intents. Canonical positive and host-bit negative tests passed [exact-head CI 39022369709](https://github.com/ekkus93/blueroute/actions/runs/39022369709) at `3baa6030d8035e6d079ed6615873eb8ea21de49e`. The privileged backend and authenticated distribution remain OPEN.

**P8-005 Linux IPv4 projection (software-only, 2026-10-17):** `project_ipv4_route_intents` maps per-network logical routes to deterministic `LinuxRoute` descriptions using explicit caller-provided destination and first-hop bindings. Missing/foreign bindings, noncanonical or public/default prefixes and duplicate kernel destinations fail closed; direct host routes use on-link semantics. Five deterministic tests, including a node /32 host-prefix guard, passed [exact-head CI 39049814583](https://github.com/ekkus93/blueroute/actions/runs/39049814583) at `a42f660`. This does **not** authenticate binding inputs, mutate kernel routes or prove Bluetooth behavior. See [evidence](P8-005-LINUX-IPV4-ROUTE-PROJECTION-2026-10-17.md). Runtime distribution/application and physical acceptance remain open.

**P8-005 Linux desired/observed route planning (software-only, 2026-10-17):** `plan_linux_route_reconciliation` computes deterministic per-network Linux-route upsert and stale-owned-removal intents using canonical observed prefix keys. It rejects invalid owned routes, aliases of foreign destinations, duplicate owned destinations, unsafe gateways and default routes; unrelated foreign routes remain untouched. Five focused regressions passed [exact-head CI 39051662010](https://github.com/ekkus93/blueroute/actions/runs/39051662010) at `c6e0c9f85089577a179e8abb82641e19d2fb37be`. This planner does not mutate kernel routes or authenticate peer/binding observations: full kernel route table visibility, privilege-site ownership compare-and-swap, PAN/runtime integration and physical acceptance remain open. See [evidence](P8-005-LINUX-ROUTE-RECONCILIATION-2026-10-17.md).

**P8-005 stale-route removal foreign-alias safeguard (software-only, 2026-10-17):** Before generating any removal intent, the Linux planner checks all owned observed destinations against all foreign observed destination keys after canonicalization, regardless of arrival order. This prevents treating a stale owned route as exclusively owned when a foreign route aliases its kernel prefix. Both observation orders are covered by a new regression, passed [exact-head CI 39052205507](https://github.com/ekkus93/blueroute/actions/runs/39052205507) at `23e4f17`. This does not replace privileged backend ownership verification.

**P8-005 direct-host next-hop identity gate (software-only, 2026-10-17):** The IPv4 projection now rejects an on-link `/32` whose destination NodeId differs from the observed first-hop NodeId despite sharing its address, rather than treating a foreign logical node as directly reachable. A positive real first-hop case remains valid. [Exact-head CI 39053134616](https://github.com/ekkus93/blueroute/actions/runs/39053134616) passed at `34d9288`, including this correction and the core stale-prefix ownership regression. This is not a verified PAN binding or actual kernel route test. See [projection evidence](P8-005-LINUX-IPV4-ROUTE-PROJECTION-2026-10-17.md).

**P8-005 adversarial Linux route-removal regressions (software-only, 2026-10-22 UTC):** Three fake-kernel executor tests now reject a backend that acknowledges stale-route removal without removing it, ensure failed atomic compare-and-swap removal preserves the route, and reject a fresh foreign-route observation before cleanup without writing any route. Tests committed at `8d927a46bf6d08d5dc02f7dab836d955f6e6bfe9`, formatting corrected at `6db520c6fcfee76a8c0e942c13a949c0ae9349a8`; [exact-head CI 39807088727](https://github.com/ekkus93/blueroute/actions/runs/39807088727) **passed** including locked Rust tests, formatting, Clippy, broker integration and packaging checks. The `LinuxOwnedRouteOperator` remains a fake-kernel contract: these tests do **not** implement privileged kernel route ownership checks, authenticated inter-node route distribution, daemon PAN integration or real Bluetooth acceptance. P8-005 and applicable hardware checkboxes remain open.

**P8-005 Linux route executor (software-only, 2026-10-17):** `LinuxOwnedRouteOperator` and `execute_linux_route_reconciliation` require a complete foreign-inclusive fresh observation, backend atomic expected-previous-state ownership checks, before/after verification, upserts before stale-owned removals, and replan on partial failure rather than blind rollback. Seven fake-kernel regressions passed [exact-head CI 39055021582](https://github.com/ekkus93/blueroute/actions/runs/39055021582) at `8d588909e3e2ffe9821c2d1e1702731da607640b`. This is a backend contract **not a privileged kernel implementation**. Existing owned-only `IpNetworkBackend::routes` does not satisfy this contract. Full kernel observations, trustworthy ownership attribution, per-network serialization, daemon/PAN integration, authenticated route distribution and physical acceptance remain open. See [evidence](P8-005-LINUX-ROUTE-EXECUTOR-2026-10-17.md).

**P8-005 unique IPv4 binding policy (software-only, 2026-10-17):** The Linux route projection rejects distinct logical destinations claiming the same IPv4 kernel prefix and distinct next-hop peer identities claiming one IPv4 address, even when an ambiguous binding would otherwise go unused. Positive tests preserve distinct peer bindings. [Exact-head CI 39055838456](https://github.com/ekkus93/blueroute/actions/runs/39055838456) passed at `942f8ea85a7301dd68784e497438a77218029fa3`. Authentication of binding sources, kernel route mutation and physical acceptance remain open. See [projection evidence](P8-005-LINUX-IPV4-ROUTE-PROJECTION-2026-10-17.md).

**P8-005 cross-peer IPv4 alias regression (software-only, 2026-10-17):** The route projector refuses any NodeId destination binding that claims an observed next-hop IPv4 address belonging to another NodeId, including unused bindings and regardless of binding order or the chosen route next hop. The previously ignored regression is active; additional tests verify both input permutations and valid direct/transit paths. [Exact-head CI 39060062626](https://github.com/ekkus93/blueroute/actions/runs/39060062626) passed at `f148037eabeb87b99858324de58962bd851de633`. This does **not** authenticate observed peer/address bindings, implement privileged Linux kernel routing, enable production join or satisfy physical multi-hop acceptance. See [cross-peer alias review](P8-005-CROSS-PEER-IPV4-ALIAS-REVIEW-2026-10-17.md).

## P8-006 — Prove two-hop TCP/IP

```text
client A -> router B -> client C
```

- [ ] ping.
- [ ] TCP.
- [ ] UDP.
- [ ] record performance vs direct link.

**Acceptance**

- A and C exchange normal IP traffic without a direct PAN link.

## P8-007 — Prove interconnected stars

```text
A/B clients -> hub 1 -> hub 2 -> C/D clients
```

- [ ] two PAN segments.
- [ ] route across hubs.
- [ ] bidirectional traffic.

**Acceptance**

- Cross-star traffic works without giant layer-2 bridging.

## P8-008 — Implement route recovery after node loss

- [ ] remove failed next hop.
- [ ] alternate route when available.
- [ ] unreachable state otherwise.
- [ ] restore on return.

**Acceptance**

- Redundant physical topology survives router removal where alternate links exist.

**P8-008 simulated routing failover (software-only, 2026-10-17):** `reconcile_observed_topology_routes` connects active-topology route planning to ownership-gated reconciliation. Tests cover primary path failure, backup next-hop selection, partition withdrawal, restoration, foreign ownership and partial-write retry. [Exact-head CI 39021827816](https://github.com/ekkus93/blueroute/actions/runs/39021827816) passed at `252eb27db6b1da479e9664881384942a2d3f2c32`. Live daemon/PAN, Linux route acceptance and real Bluetooth remain OPEN. See [evidence](P8-005-P8-008-ROUTE-RECONCILIATION-2026-10-17.md).

## P8-009 — Evaluate dynamic routing protocol option

- [x] compare BlueRoute orchestration with Babel or other mature option.
- [x] evaluate convergence, security, observability, complexity, portability.
- [x] ADR adopt/reject.

**Acceptance**

- Decision is evidence-based.

**DESIGN COMPLETE (2026-10-17):** [P8-009 dynamic-routing ADR](P8-009-DYNAMIC-ROUTING-ADR.md) compares daemon-owned route reconciliation against Babel (RFC 8966/8967/8968) and alternatives. Retain BlueRoute-authenticated route ownership for the initial routed LAN; revisit Babel only with measured convergence, security and overhead. This design decision does **not** implement P8-005/P8-008, authenticated route distribution or physical Bluetooth acceptance.

---

# P9 — Automatic topology management

**Software-first:** Test capability-aware placement, minimal plan changes, safe rollback, anti-flapping and simulated hub loss. Keep real Bluetooth hub-loss reformation (P9-005) **HARDWARE DEFERRED**.

## P9-001 — Define topology policy inputs

- [x] connection capacity/capabilities.
- [x] direct-neighbor availability.
- [x] link quality/stability where portable.
- [x] hop/path cost.
- [x] topology stability.
- [x] battery/power placeholder.
- [x] future gateway preference.

**Acceptance**

- Inputs are explicit/testable and do not include hard-coded product models.

**SOFTWARE COMPLETE (2026-10-16):** `crates/blueroute-core/src/topology_policy.rs` defines explicit heterogeneous capability, neighbor, link, stability, power and gateway inputs with validation. These are untrusted policy inputs until the daemon authenticates their origin; no hardware capability is inferred.

## P9-002 — Implement NAP role selection v1

- [x] choose capable hub nodes automatically.
- [x] respect per-node capacity.
- [x] avoid unnecessary hubs.
- [x] permit client-only nodes.

**Acceptance**

- Deterministic tests produce expected assignments across heterogeneous capabilities.

**SOFTWARE COMPLETE (2026-10-16):** `select_nap_hubs` produces deterministic capacity-bounded proposals, denies unknown support, and reports unserved nodes. This is not live BlueZ NAP role assignment.

## P9-003 — Implement topology plan diff

- [x] desired vs active topology.
- [x] minimal ordered changes.
- [x] keep working path until replacement exists where possible.

**Acceptance**

- Small metric changes do not rebuild whole network.

**SOFTWARE COMPLETE (2026-10-16):** `diff_nap_topology` preserves unchanged links, plans independent make-before-break, reports interrupting client migrations, and respects host capacity. Five deterministic regressions and exact-head CI [38998276234](https://github.com/ekkus93/blueroute/actions/runs/38998276234) passed. No live Bluetooth topology change is implied.

## P9-004 — Implement topology executor

- [ ] create links.
- [ ] remove obsolete links.
- [ ] coordinate routing.
- [ ] reconcile partial failures.

**Acceptance**

- Injected failure leaves daemon able to recover to valid state.

**Design proposed (2026-12-14):** [P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md](P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md) covers running a multi-hub topology in the daemon. Every node computes the same plan from origin-signed inputs and changes only its own links; the stars are joined by a spanning tree of uplinks (today's selection leaves them disconnected); clients are admitted across hubs through vouched membership. It is staged T0 to T7, with five open questions for the maintainer. No code until it is accepted.

**Design accepted, T1 built (software, 2026-12-14):** the maintainer accepted the recommendations (question 3, answered later the same day: build schema v4 in software but keep it switched off until multi-client hardware evidence exists). `crates/blueroute-core/src/topology_connect.rs` adds `connect_nap_stars`, which joins the stars with a minimum spanning tree of router-approved uplinks. It reports partitions, moves clients displaced by an uplink, and removes the incidental hub-as-client links `select_nap_hubs` can produce. The same file adds the per-node projection `local_nap_part` and `diff_local_nap` (admit, detach, attach, release, with releases held until allowed). `nap_selection_cost` accepts a hub that is also one uplink's client. Ten table tests; nothing runs in the daemon. SPEC 14.4 and P14-001 (T17 to T19) record the design.

**T2 and T3 built (software, 2026-12-14):** `crates/blueroute-protocol/src/topology_record.rs` defines the origin-signed `LinkState` record, with the P9-004 capability, candidate and attachment fields, and the `MemberVouch` record. Both have a canonical, strictly validated encoding, domain-separated signing, and verification against the signer's pinned key digest; cryptography stays behind traits. `apps/daemon/src/control_tls/records.rs` implements those traits with the control TLS key (ECDSA P-256), so a record verifies only against its origin's TLS pin. `crates/blueroute-core/src/topology_reports.rs` stores reports and vouches forward-only (replay, rollback and same-sequence equivocation refused; expiry; bounded). It builds planning inputs from bilateral candidate edges, and the active graph from links both ends report, consistent with the client's uplink, dropping conflicting segment or prefix claims. It also evaluates vouch chains: at most three vouches back to a local approval, bound to the key each vouch verified against; a local revocation breaks every chain through the revoked node, disagreeing keys fail closed, and router approval travels with the vouch. Tests: `tests/topology_records.rs` (hostile and canonical-form cases, 8,192 generated mutations of a signed record that never verify to a different body, the control wire still rejecting both records, and an end-to-end run from signed records to one connected plan and graph), seven core table tests and two daemon ECDSA tests. Nothing sends, relays or accepts records; that is T5.

**T5a, the wire (software, 2026-12-14):** `ControlMessage` gains `LinkState` and `MemberVouch`, each carrying a signed record. The decoder checks the record's form and that it names the session's network, so a relayed record may come from a sender other than its origin. The session layer treats both records like a heartbeat: they neither end nor restart a session. Records in other networks, non-canonical or unknown fields, and a vouch carried as link-state are all refused. The daemon ignores both records for now. Sending (T5b) will be offered only where the receiver accepts them, behind a default-off setting in `experimental-join` builds, because an older peer ends the session on an unknown message. SPEC invariant 15 states the rule.

**T5b, the exchange (software, 2026-12-14):** `apps/daemon/src/topology_exchange.rs`. Every 20 s each node re-signs its record: capabilities, its hosted segment (a host, only when its listener address is the one the address plan gives it), its uplink (a client) and its live control-session peers as links and candidates (cost 100 until radio metrics exist). A host also signs a vouch (not a router vouch) for each client it serves. Each session is offered every unexpired record held, vouches first, at most 128 per 20 s, and a receiver counts at most 128 record frames per sender in that window. A received record counts only after its signature verifies against the session peer's pin, or a key vouched for through a bounded chain from that pin. It then goes into the forward-only stores and is relayed unchanged. Unverifiable records, echoes of a node's own records and records over budget are ignored without ending the session. The sequence is the wall clock in milliseconds (or one more than the last, if larger), so it moves forward across restarts while the clock does. Two store fixes came with this. The stores now keep the last accepted sequence per origin after expiry, so a record replayed with a fresh receipt-based lifetime is refused. An identical copy relayed later is now a duplicate, not an equivocation, and keeps the held expiry. Sending is off unless an `experimental-join` build is started with `BLUEROUTE_TOPOLOGY_RECORDS=1`. Receiving and storing are always on and change nothing. A running-worker test over real mutual TLS covers the exchange (and fails when the receiver verifies against the wrong key). Diagnostics are T5c.

**T5c, diagnostics (software, 2026-12-14, API 1.12):** `GetDiagnostics` gains `proposed_topology`. It is the plan this node computes from the verified records it holds (`build_policy_inputs`, then `connect_nap_stars`), with an inputs digest that ignores sequences and lifetimes, so it is unchanged while the facts are. It lists the record origins, hubs, star links, uplinks, unserved nodes and partitions, or the reason no plan could be computed. The CLI and TUI show it from one shared summary, and support bundles redact its IDs and digest. Tests: every member of a host with two clients computes the identical plan and digest after the exchange; a routine re-sign keeps the digest; a client dropping its edge moves the digest and leaves it unserved. No router approval exists yet, so no uplink is planned. Nothing acts on the plan; T6 is the acting stage.

**T4a, membership schema v4 (software, 2026-12-14, switched off):** `NetworkMembership` gains `uplink`, the parent hub of a hosting member (D7). The store writes v4 (`BLUEROUTE_MEMBERSHIP_V4`, one more field on each network record) only when some network records an uplink. Otherwise it writes v3 byte for byte, and the CCF-INTEGRATION-02 format test still passes. Only the `multi-hub-schema` feature of `blueroute-linux` reads or writes v4, and only the daemon's `experimental-join` enables it. Without it, a v4 file is refused as an earlier daemon refuses it, and an uplink is never saved. An uplink on anything but a hosting member, an all-zero or malformed one, a v4 record without the field and a v3 record with it are all refused. SPEC invariant 16. Nothing sets an uplink yet. T6 must clear it wherever the role is cleared or made unknown (the leave paths and the C-02 older-reader guard); until it does, such a save is refused (fail closed).

**T4b, vouched admission (software, 2026-12-14, switched off):** with `experimental-join` and `BLUEROUTE_TOPOLOGY_RECORDS=1`, a hub admits a member it holds no record of (no approval, pin or revocation). The member must be covered by an unexpired vouch chain from the hub's own approvals, for exactly the key TLS verified. This applies both on the inbound allowlist (`admitted_control_pins`) and at every approval recheck. Two T5b shortcuts are fixed: chain roots and a host's vouches now come from its own durable approvals (`LocalTopology::approved`), never from every live session, so a member admitted by vouch can neither root a chain nor be vouched for by that hub. Every `experimental-join` build now makes ForgetPeer record a durable revocation first (`revoked-members-v1` beside the key pins, same lock, bounded at 4096, refused rather than trimmed). The revocation stops every vouch for that member, as member or voucher, until an explicit enrollment lifts it. Other builds write no revocation and admit exactly as before. SPEC invariant 17, threat T19. Tests cover:
- the trust layer: vouched admission, a wrong key, a local pin, another network, without the feature, revocation across a restart and an enrollment lifting it;
- the exchange: roots, revoking the member or the voucher, and no vouch for a vouched-in client;
- the running host worker over real mutual TLS: a vouched client is admitted, then cut off and refused after ForgetPeer, even though the vouch is still held. The test fails when revocations are ignored.

Not yet: a client accepting a hub it did not pin because of a vouch (the outbound side), which T6 needs.

**T6 split (2026-12-14):** T6a router approval; T6b the per-node operator (pure, D4/D5 with the rebuild gate); T6c the outbound side of vouches and plan-scoped hub admission; T6d the executor on real backends behind its own switch, tested against stand-ins. T7 is routes, forwarding and hardware. Router approval comes first because D3 and D9 allow uplinks only through approved routers, and none could exist before.

**T6a, router approval (software, 2026-12-14, API 1.13, switched off):**
- `SetRouterApproval { node, approved }` is PolicyKit-gated (CLI `peer approve-router` / `peer revoke-router`). It is accepted only in `experimental-join` builds with topology records, and refused elsewhere with `CapabilityUnavailable`.
- It applies only to a member this node approved and pinned itself. Approvals are stored in `router-approvals-v1` beside the key pins, and ForgetPeer clears them.
- The host signs the approval as the router flag on its vouch for the member. Planning passes `connect_nap_stars` the members whose admission carries a router approval (`VouchStore::router_approved`): this node's own, or an admitted voucher's flag for the same key. A voucher admitted only through the member never counts (the self-promotion test). Routers are part of the inputs digest and appear as `routers` in `proposed_topology`.
- Relayed records are now checked against this node's revocations too.
- Tests:
  - two hubs that approved each other as routers compute the same plan, joined by one uplink, and split into two partitions when either withdraws;
  - a client confirms only the routers its own host approved;
  - the trust layer refuses approval without the feature or a pin, honours withdrawal, and ForgetPeer clears it;
  - CLI parsing and the exit-status contract;
  - the authorization and D-Bus service integration tests still pass.

**T6b, per-node operator (software, 2026-12-14, pure, not wired):** `blueroute_core::LocalNapOperator` turns the computed plan into this node's ordered local steps (D4, D5, D10). It refuses proposal persistence under 45 s (two record refreshes). It changes nothing until its `TopologyRebuildGate` adopts a plan, then projects the adopted plan onto the node and diffs it against the observed local links: admissions first, detach before attach, and a hub releases a client assigned away only once that client is seen on its new hub or after 60 s. Steps must be reported before the next tick; a failure drops the adopted plan and replans behind the failure backoff. Tests: a client moves only after the agreement time and breaks before it makes; a hub releases on the new link or the wait; admissions follow only the adopted plan; failure backoff; a flapping proposal never moves anything; short persistence and inconsistent plans are refused. Sabotage checked: always releasing, and not holding unreported steps, both fail the tests. SPEC invariant 19.

**T6c, vouched hubs and plan-scoped admission (software, 2026-12-14, not wired):**
- `DurablePeerTrustOperations::control_pin_for(network, node)` gives the key to expect when dialling a member: its own approval and pin or, with vouched admission, the vouched key. Unknown, revoked and zero identities are refused, and the per-frame check still applies.
- `LocalNapOperator::assigned_hub()` is the only hub a client may dial. It is `None` before adoption and after a failure.
- `LocalNapOperator::admissible_clients(active)` is the hub's NAP allow-list: the adopted plan's clients, plus the clients still linked while their release waits. Before adoption it is only the clients already linked.
- Control sessions stay open to every admitted member, because topology records travel over them.
- Tests are in the operator and trust-layer suites. Three sabotages were checked: admitting every plan client, dialling before adoption, and returning a pin for an unknown member each fail the tests.
- Next: T6d.

**T6d1, the actuator (software, 2026-12-14, switched off, not constructed in production):**
- `apps/daemon/src/topology_actuator.rs`. `TopologyActuator` runs a `LocalNapOperator` against a `LocalNapBackend` (observe, admit, withdraw, release, attach, detach).
- Each tick it observes, lets the operator decide, and withdraws every NAP admission the adopted plan does not permit. Then `execute_local_steps` runs the steps one at a time, observing after each and requiring exactly its effect.
- On the first error or mismatch it stops and reports a failure, so the operator drops its plan and backs off.
- It is on only with `experimental-join`, `BLUEROUTE_TOPOLOGY_RECORDS=1` and `BLUEROUTE_TOPOLOGY_ACT=1`.
- Tests against a stand-in radio:
  - a client moves only after adoption (detach, then attach);
  - a hub narrows its allow-list and releases a client once it has moved;
  - a hub admits only its assigned client;
  - a failed or unobserved step stops the run and backs off;
  - mismatched steps are refused;
  - the actuator is off without the switch.
- Sabotage checked: skipping the post-step check, and skipping the narrowing, each fail the tests.

**T6d2, the Linux backend:** release maps to a BNEP disconnect and attach to a PANU connect. Attach needs a way to find a hub's radio from its node. Advertisements carry only the network, and several hubs advertise the same one. The maintainer chose (2026-12-14) to carry each node's adapter address as a signed locator hint in its `link_state` record.

**T6d2a, the radio hint (software, 2026-12-14):**
- `LinkStateBody.radio_address` is optional. It holds 12 lowercase hex digits and must be a unicast address that is not all zeros or broadcast. It is omitted when unknown, so older records encode unchanged.
- `LocalTopology.radio` signs it into the node's record. `TopologyExchange::radio_hint(node, now)` reads it from the node's current verified record.
- Tests:
  - the hint is signed, canonical and unicast; altering it breaks the signature;
  - it travels through a relay and expires with its record.
- Sabotage checked: accepting a multicast address fails the record test.
- The daemon does not fill it from the adapter yet; that comes with the backend.

**T6d2b, the radio backend (software, 2026-12-14, switched off, not constructed in production):**
- `blueroute_linux::RadioLinks` and `LinuxRadioLinks` provide:
  - the kernel's BNEP sessions and the ports of this network's bridge;
  - BlueZ PANU connect and disconnect by address;
  - the RIG-02 client release (BlueZ device disconnect, then the kernel session), only for a client bridged into this network.
- The daemon's `RadioNapBackend` implements `LocalNapBackend` over it.
  - It names links only through the radio hints in verified records (`TopologyExchange::radio_directory`).
  - An address two members claim names neither.
  - An unnamed NAP client is not counted.
  - A PANU link to an unnamed device, or to two hubs, fails the observation.
- Tests against a stand-in radio:
  - names come only from unambiguous hints, and a duplicate claim refuses release;
  - end to end, a client leaves hub 1 and joins hub 2 at their addresses, and hub 1 releases it once it has moved.
- Sabotage checked: accepting a duplicated address fails the test.
- Not yet:
  - the allow-list held here is consulted by nothing outside the actuator;
  - the daemon neither fills its own radio hint nor constructs the actuator;
  - no private-bus BlueZ stand-in test;
  - no hardware. A PANU session is told apart from a NAP session only by its role, which is unconfirmed on a node that is both hub and client.
- Next: T6d3 wiring, then T7.

**T6d3a, NAP admission follows the plan (software, 2026-12-14, switched off):**
- `NetworkNapAdmission` holds a `NapPlanScope`. It is unrestricted until restricted, and then refuses a reservation for any client outside it, with `AuthenticationFailed`. A reservation already held stays.
- **Caveat:** the production host does not construct `NetworkNapAdmission` yet (the P6-007 capacity ledger is exposed but unused), so this hook enforces nothing in a running daemon today. Until it is wired, an unassigned client is cut off only by the operator's release step, after the 60 s wait.
- `RadioNapBackend::with_plan_scope` publishes the actuator's allow-list into it on every observation, so enforcement starts at the first tick.
- The actuator now also admits clients that are linked and still permitted, so a reconnecting control session can reserve again.
- Tests:
  - the scope refuses unassigned clients;
  - end to end, a hub's real NAP admission lets in only linked clients from the first tick, adds the client the plan adopts, and never admits an unassigned one;
  - a hub with no clients is restricted too.
- Sabotage checked: removing the scope check, the publish on observation, or keeping linked clients each fail the tests.
- Next: T6d3b, filling the radio hint from the adapter and constructing the actuator in the daemon.

**T6d3b, the host acts (software, 2026-12-14, switched off):**
- With `experimental-join`, `BLUEROUTE_TOPOLOGY_RECORDS=1` and `BLUEROUTE_TOPOLOGY_ACT=1`, a running host's control worker reads its adapter address (`BluezBackend::adapter_address`) and signs it in as its radio hint. Without acting, the record carries no address.
- After each record refresh it ticks a `HostActuator` (`tick_host_actuator`). The actuator is built over `LinuxRadioLinks` for the host's adapter and bridge (`NetworkOperations::hosting_radio`). It works from `TopologyExchange::planning_view`: inputs, the proposed selection, the active stars from reported uplinks, and the uplinks used as moved-up evidence.
- It uses the hardware-test policy `ACTING_POLICY`: 45 s persistence, 2 min dwell, and backoff from 30 s to 10 min. A failure to build or tick is logged and retried on the next refresh.
- Tests:
  - the planning view shows the active star and the uplinks, and expires with the records;
  - the running-worker test confirms that a host without acting signs no address;
  - strict BlueZ address parsing;
  - the adapter name is taken from the adapter's path.
- Not yet:
  - a joined client does not act, so the client side of a move is not wired;
  - the NAP admission ledger (T6d3a caveat);
  - no private-bus BlueZ stand-in test of `tick_host_actuator`;
  - no hardware test.

**Re-plan (2026-12-14):** a client cannot move until a second hub can exist. Today only the network's creator hosts, there is one segment per network, and every client takes `.2`. Remaining order, agreed with the maintainer:
1. T6e1, per-hub addressing (pure).
2. T6e2, the second-hub runtime: a member starts and stops hosting its own segment while keeping its uplink, and the operator gains host and unhost steps. Behind the switches, without waiting for single-star hardware acceptance.
3. T6d3c, client re-targeting.
4. T6d3e, the stand-in BlueZ test.
5. T6d3d, the NAP admission ledger.
6. T7.

**T7 split (2026-12-15):** routes are never sent between nodes (design D9, P8-005): every node computes its own from the verified records. So the stages are:
1. T7a, the pure planner: which remote segments this node routes to, through which router, and whether it must forward.
2. T7b, the Linux side: bind each route to a prefix, next-hop address and interface, and apply and withdraw it on BlueRoute-owned profiles only.
3. T7c, daemon wiring behind the acting switch: reconcile routes and the forwarding lease on each tick, and remove both on leave, on loss of approval and when acting is off.
4. T7d, a test against real kernel routing where CI allows (network namespaces), then hardware. Two hubs and a routed client need a third NAP-capable machine.

**T7a, the route planner (software, 2026-12-15, pure):** `blueroute_core::plan_segment_routes` and `segment_forwarding`.
- A node routes each segment it can reach but is not on to a router on one of its own segments.
- A member carries traffic between segments only with both a router approval and its own routing claim. Links count only when both ends report them.
- A segment whose prefix overlaps another segment's is neither routed to nor through.
- Only an approved, routing member on two or more segments forwards.
- Tests: two stars, a three-star chain, two routers under one hub, a missing approval, a missing claim, overlapping prefixes, an unconfirmed link and a lone star. Sabotage checked: ignoring the approval, keeping overlapping segments and naming the far router as the next hop each fail the tests.
- The Linux route projection consumes its output. Daemon wiring remains open.

**T7b, Linux route binding (software partial, 2026-12-15):** The Linux adapter projects each
locally planned segment route using the first hop's role and address on the selected star and
the verified local PAN attachment. It rejects missing, stale or ambiguous bindings and
destinations outside the network's configured IPv4 pool or segment size. The destination
regression was checked by reproducing the acceptance of an out-of-pool prefix before the fix. The
reconciler rejects foreign IPv4 prefix overlaps before upserts and permits ordinary default
routes to coexist. With a fake operator, tests apply a route and withdraw it on loss of router
approval while preserving foreign routes.

Privileged application and withdrawal were still open at that point. NetworkManager's route enumeration
reads BlueRoute-owned profiles. The documented NetworkManager version checks cover settings or
applied-connection changes and provide no atomic kernel-table ownership or collision check.
A privileged operator still needs complete foreign-inclusive route observation and atomic
ownership and previous-state checks at the write boundary before the daemon can use it.
[NetworkManager profile API](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.Settings.Connection.html)
and [device API](https://www.networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.Device.html).

In a disposable `unshare --user --map-root-user --net` namespace on Linux 6.12.118 with
iproute2 6.15.0, `ip -4 route add` on `lo` accepted both a `/15` and an overlapping `/24`
at metric 20, and accepted the same `/24` at metric 21. Repeating the `/24` at metric 21
returned `File exists`. Exclusive insertion alone cannot enforce the executor's
prefix-collision rule.

Two additional checks in disposable user and network namespaces on the same kernel narrowed the
options for a live writer:

- Two exclusive IPv4 route inserts sent in one `NETLINK_ROUTE` datagram returned success for the
  first insert and `EEXIST` for the second. The first route remained installed. Batching route
  requests does not provide a transaction. The kernel documents `NLM_F_ATOMIC` as unused and
  defines exclusive creation per object. [Linux netlink documentation](https://kernel.org/doc/html/next/userspace-api/netlink/intro.html)
- A dedicated routing table with a main-table lookup suppressing the default route, followed by
  a destination-scoped lookup in the dedicated table, preserved the ordinary default path and
  let a newly added overlapping main-table route win. A later rule for an overlapping prefix in
  another table lost to the dedicated lookup. This setup cannot preserve arbitrary existing or
  concurrently added policy routing. [Linux policy-routing manual](https://man7.org/linux/man-pages/man8/ip-rule.8.html)

**T7b, isolated IPv4 route writer (software complete, 2026-12-16):** The maintainer chose a separate
network namespace with explicit application access. The Linux writer creates a fresh namespace on
a dedicated thread and checks that it is still in that namespace before reconciling. It confirms
the live attachment address, carrier and gateway, observes foreign destinations across the
namespace's IPv4 tables, and uses exclusive insertion, exact-key replacement and exact deletion.
Metric changes delete the previous entry before inserting the new key. An ambiguous acknowledgement
stops further writes in the affected namespace. The ownership ledger is scoped to the lifetime of
the namespace and never inferred from the kernel protocol tag alone. T7c still needs to provision
PAN attachments and application access in this domain, run the reconciler behind the acting gate,
and manage forwarding and shutdown.

On Linux 6.12.118 with iproute2 6.15.0, two kernel tests passed with
`unshare --user --map-root-user --net cargo test -p blueroute-linux --test isolated_routes --locked -- --ignored`.
They exercised insertion, next-hop and metric changes, idempotence, stale-address and carrier
checks, preserving foreign routes across tables and exact-key replacements, withdrawal after
carrier loss, and refusal to run after leaving the private namespace. The carrier-loss test failed
before the ownership check accounted for the kernel's transient `linkdown` flag.

**T7c, routing policy and forwarding lease (software partial, 2026-12-16):** A member hub now
signs its upstream link on the upstream star and its downstream links on its own star. Previously,
every link in a dual-role record used the hosted segment, so the graph could not confirm the
hub's uplink. The daemon route tick takes a single snapshot of current reports and router
approvals. It checks the report key against current admission and uses the T7a planner to
project routes and eligible forwarding attachments. The tick withdraws isolated state when
acting is off, no live attachment is supplied, the local report expires, or the tick fails.
The namespace begins with forwarding disabled even when its initial sysctl is enabled. It
enables forwarding only after successful reconciliation and validation of all attached
segments, and releases forwarding on failure, policy withdrawal and worker exit. An isolated
kernel test holds the namespace open after worker exit and verifies that forwarding is off.

**T7c, Linux MACVLAN attachment backend (software, 2026-12-16):** The isolated worker accepts a
carrier observation from its parent namespace after the caller has checked BlueRoute ownership.
It rechecks the carrier's interface index, MAC address, link state and lack of host IPv4 addresses.
It refuses an occupied child name or a conflicting IPv4 prefix, creates a MACVLAN directly in
the isolated namespace, and leases the planned IPv4 address there. The worker verifies the
child's MAC, type and parent index before acting on it. An owned child can be cleaned up after a
rename, carrier loss or worker exit. Carrier and foreign routes are preserved. The daemon's
route tick reads the worker's live owned attachments.

The real-kernel test covered stale carrier observations, foreign links and routing tables,
address placement, traffic to a virtual peer, cleanup after a rename, and cleanup while another
process can still hold the namespace. Run it with
`unshare --user --map-root-user --net cargo test -p blueroute-linux --test isolated_routes --locked -- --ignored`.

The same worker can bind a nonblocking control listener or dial a directly attached peer from
the verified namespace address and interface. The kernel test transfers both sockets to a
thread in the carrier's namespace and exercises TCP in both directions. It rejects an
off-segment dial and a listener request after the attachment loses its expected interface name.
The existing control workers still need to adopt these sockets and revalidate their ownership
through join, restore, reconnect, and leave.

**T7c, daemon route owner and control handoff (software partial, 2026-12-16):** The
long-lived namespace worker owns the route tick, listener binding, peer dials and explicit
detach. The TCP handshake waits outside the route owner so a slow peer cannot block route
reconciliation. NetworkManager can configure a BlueRoute-owned PANU profile as a Layer 2 carrier
with IPv4 and IPv6 disabled. The kernel check verifies that the resulting PANU interface has no
IPv4 addresses in the parent namespace.

A private D-Bus test exercises migration of an already active, addressed PANU profile to
carrier mode, repeated connects and removal. It uses an unaddressed dummy link in a disposable
namespace. Run with `cargo test -p blueroute-linux --test networkmanager_carrier --locked -- --ignored`.

A disposable network namespace test checks source-bound outbound TCP, inbound listener ownership,
an idle NAP bridge, invalidation when the carrier acquires a foreign IPv4 address, and cleanup
while a socket still holds the namespace open. Run with
`cargo test -p blueroute-daemon --features experimental-join --lib --locked -- --ignored --exact topology_route_worker::tests::the_route_owner_serves_control_and_releases_attachments_on_stop`.

**T7c, live attachment integration remains open:** The current NetworkManager profiles own the
test network's addresses in the host namespace. The TLS listener and reconnector bind and
revalidate those addresses and interfaces there. Linux 6.12 restricts Bluetooth sockets to
the initial network namespace, so moving the Bluetooth control stack into the routing
namespace is unavailable on that baseline. [Linux Bluetooth socket implementation](https://github.com/torvalds/linux/blob/v6.12/net/bluetooth/af_bluetooth.c#L104-L109)

The candidate integration keeps the BlueZ and NetworkManager links in the host namespace as
layer-2 carriers. Give each verified carrier one MACVLAN interface in the routing namespace and
put the existing BlueRoute IPv4 address on that interface. Create the bound inbound and outbound
TCP sockets in the namespace and hand their descriptors to the existing TLS workers. This requires
changes to address and control-session ownership on join, restore, reconnect and leave, plus an
unprivileged application entry point. A synthetic TCP listener proved descriptor handoff across
namespaces on Linux 6.12.118.

In three disposable namespaces with a veth uplink and a Linux bridge modeling the two carriers,
IPvlan L2 reached its own addresses but did not carry transit traffic. Its receive path demultiplexes
by destination IP. MACVLAN uses the destination MAC and passed two pings in each direction across
the two segments while the carrier interfaces had no host IPv4 addresses. Turning off forwarding
in the routing namespace stopped transit. Linux BNEP supports full Ethernet headers for frames
with different source or destination MACs, but this MACVLAN setup has not been exercised over
Bluetooth. The production daemon does not yet provision the namespace or run the route tick on
live PAN links.
[Linux IPvlan receive path](https://github.com/torvalds/linux/blob/v6.12/drivers/net/ipvlan/ipvlan_core.c#L680)
· [Linux BNEP frame handling](https://github.com/torvalds/linux/blob/v6.12/net/bluetooth/bnep/core.c#L389-L440)

**T7c slice 3b-1, client uplink logic (software, 2026-12-18, nothing constructs it):** `client_isolated` holds what a routes-mode client decides without the kernel: the uplink MACVLAN's name (one per network), attaching the uplink on the segment the hub hosts (idempotent for the same address and segment, refused rather than replaced for anything else), reporting it to the reconciler as an address on the link it rides on, the carrier lease, and detaching it (a failed detach is an error; no worker is success). The runtime trait gained two defaulted methods, `apply_lease_for` (given the approved host, so the segment can be named from the hub) and `adopt_lease`; the reconciler uses them and the cancellation wrapper delegates them, so a runtime that overrides them is never bypassed. `start_supervised_control` takes the transport. Eleven new unit tests; four sabotages (accepting another hub's uplink, swallowing a detach failure, the reconciler ignoring either new method) each fail one. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c slice 3b-2, the runtimes in routes mode (software, 2026-12-18, nothing constructs it):** `SystemClientRuntime` and `LinuxJoinRuntime` take `with_routes(IsolatedClient)`, chosen once when the runtime is built. In routes mode they connect a bare carrier (`connect_managed_carrier`: the same segment, pairing and BlueZ checks and cleanups as `connect_managed_panu`, with `connect_owned_panu_carrier` so both IP methods are off), attach the planned client address on the segment the approved hub hosts (`apply_lease_for`, and `configure_ip` from the operator's confirmed host), report the namespace uplink to the reconciler as an address on the carrier and adopt it as a carrier lease, dial and supervise through the worker's transport, and detach the uplink before the carrier goes on leave, release and cleanup (a failed detach fails the step so it is retried). `apply_lease` without a host is refused in routes mode. In the default mode nothing changes. Eight new unit tests with a fake worker (`client_isolated::test_support`); three sabotages (the join transport ignoring routes, a swallowed detach failure, the client's `adopt_lease` ignoring routes) each fail one. Not proven: the real NetworkManager carrier connect, BlueZ and kernel behaviour, which need slice 5 and the rig. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c slice 4a, the owner starts and stops synchronously (software, 2026-12-18, nothing calls it yet):** `RouteOwner::ensure(network)` starts the worker now (or returns the running one) and pins the network, so a create or join, which commits membership last, is not undercut by the 5 s tick; the pin ends when membership names the network or after ten minutes. It fails before any mutation when the worker cannot start, and refuses while a worker for another network still runs. `RouteOwner::stop_network(network)` waits for the teardown result for a leave that has already detached and removed the carrier; nothing running is success, and a failed teardown is remembered and returned on every retry (the worker's result never changes), so the leave stays unresolved until the daemon restarts, while another network is not blocked. Both are behind the `RouteWorkers` trait the runtimes will take. Six new unit tests with a fake worker; two sabotages (the tick ignoring the pin, a failed teardown not remembered) each fail tests. Slice 4b wires the runtimes and `main`. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c slice 4b, the runtimes call the owner and `main` builds routes mode (software, 2026-12-20, off unless records, acting and `BLUEROUTE_TOPOLOGY_ROUTES=1` are all on):** `HostAddressing::Isolated` and `IsolatedClient` carry the `RouteWorkers` handle. The host calls `require_worker` at the top of `start_host`, before BlueZ or NetworkManager is touched, so a worker that cannot start fails a create or restore with nothing to undo; a join and a reconnect do the same through `ensure_worker` before the carrier connects. A host leave (`stop_host`) and a client leave (`leave_joined`) call `release_worker_after(network, cleanup)` last: a failed cleanup keeps the worker for the retry and is the error returned, a failed teardown is returned so the leave stays unresolved, and a member hub's `stop_member_host` keeps its worker because its client side still uses it. `RoutesMode::new(owner, node)` builds both ends from one owner, so both see no worker until the owner has one, and `main.rs` keeps the owner's handle and applies the mode to the host runtime (`with_addressing`) and the join operations (`with_routes`). Eight new unit tests with fakes; five sabotages (a release that ignores a failed cleanup on each side, a join and a host start that skip the worker, a source that never sees the worker) each fail a test. Not covered: the order inside `finish_stop`, `stop_host` and the client leave against real BlueZ and NetworkManager, which only the private-bus tests or slice 5 can show. Slice 4c, the start-up mode-mismatch report, is not written. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c slice 4c, the start-up mode mismatch (software, 2026-12-20, routes mode only):** with routes mode on, `RoutesMode::check_at_startup` lists the owned addresses NetworkManager shows and, for each network whose host address is on its own bridge profile (left from the default mode, where the same IP on the bridge and on its MACVLAN would answer twice), records it, reports it as one JSON line (a count, no ids) and refuses to start routing for it: the worker lifecycle both ends call goes through a guard that fails `ensure` with an InvalidState telling the person to leave and set the network up again, and never refuses `release`, so leave still finishes. If NetworkManager cannot be read at start-up nothing is shown clean and nothing starts until the next start-up. A client's PANU address needs no guard: `connect_owned_panu` rewrites the profile in place in either mode. Four new unit tests with a fake NetworkManager listing; four sabotages (the guard ignored, client addresses flagged too, a failed look not blocking, release refused too) each fail tests. Not covered: the real NetworkManager read. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c slice 5, routes mode against a real namespace (software, 2026-12-20, routes mode only):** `routes_namespace_tests.rs` runs the real route workers, started and stopped through `RoutesMode`, in a disposable user and network namespace (each test re-runs its own binary under `unshare --user --map-root-user --net`) with a bridge and veth pairs as stand-in carriers. Three ignored tests, each with a CI line and a `CLAUDE.md` entry: a host (address on a MACVLAN on its bridge, listener bound there) and a client (address on a MACVLAN on its carrier) attach, dial and exchange data, then leave in the design's order, leaving only the carrier with no address; a daemon killed with `SIGKILL` leaves no address (design rule 4; the test waits until nothing answers, since a refusal means the namespace is still being destroyed) and a restart attaches the same carrier and address again; a replaced carrier is not a live attachment and is rebuilt. The last one found a defect in the route writer: a stale attachment kept its segment, carrier and name occupied, so attaching again was refused until the worker restarted. `attach_pan` now removes a conflicting attachment that is no longer live before it checks for conflicts, and a live conflict is still refused; removing that call makes the replaced-carrier test fail. Each test passed 10 to 20 runs in a row. Not covered: NetworkManager, BlueZ and a radio; the order inside `finish_stop` against the real backends; neighbour caches after a restart (a peer keeps the old MAC for the IP for up to about a minute, recorded for the hardware test). With slices 1 to 5 written, T7c is SOFTWARE COMPLETE and HARDWARE DEFERRED. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7d, first radio run of routes mode and the idle-host defect it found (2026-12-20, one adapter pair, routes mode only):** the first join in routes mode on the two-machine rig failed at the control dial with "connection refused". The cause was in the host: with no client, its bridge has no carrier once a port has joined and left, and the attachment was reported "not live" because liveness required carrier. The running host's repair then rebuilt the MACVLAN every 15 s and the control listener bound to the old one heard nobody. A host bridge no longer needs carrier to be live (`MacvlanAttachment::is_live`; a PAN carrier still does), and the new ignored test `an_idle_host_stays_live_and_keeps_its_listener_until_a_client_arrives` fails without the change. The three earlier namespace tests missed it because their bridge always had a port. With the fix, the same pair joined in 2 s with the address on a MACVLAN in the namespace, none in the main namespace and the carrier profile at IPv4 `disabled`; 50 pings inside the namespace 50/50 at 32 ms; a client restart reachable 0.05 s after `established`; a `SIGKILL` left no address and re-attached; a replaced carrier was rebuilt; leave stopped both workers and left no interface or profile. Throughput, measured back to back and in the evidence document: the radio was slower in the afternoon (default mode 0.4 to 0.5 Mbit/s); routes mode moved share between the directions (C→H 0.20 to 0.33 against 0.37 to 0.47, H→C 0.63 to 0.70 against 0.49) without lowering the sum, and 4 of 6 routes-mode runs showed a latency backlog after load that two default runs did not; limiting GSO on the MACVLANs changed nothing, and the cause is open. This stays SOFTWARE COMPLETE / HARDWARE PARTIAL: one pair, one host and one client, no second hub. Evidence: [P9-004-RIG-ROUTES-EVIDENCE-2026-12-20.md](P9-004-RIG-ROUTES-EVIDENCE-2026-12-20.md).

**T7d, a listener bound to a rebuilt MACVLAN (2026-12-20, routes mode only):** the host's control listener is bound to its MACVLAN device. If that child is rebuilt for any reason (for example NetworkManager recreating the host's bridge), the new child has a new kernel index, the old listener hears nothing, and the observed endpoint, an address and a port, is unchanged, so supervision kept the dead listener and every client was refused while the host looked Healthy. The worker now records the child's index when a listener is bound, reports the endpoint as not current once the child has another index, and the control worker's existing retire-and-rebind loop binds a new listener; a new bind replaces the record. Found by reading the code after the first radio run, reproduced in a namespace test (`a_host_whose_bridge_was_replaced_still_hears_its_client`, which fails without the change) and not seen on hardware. This stays SOFTWARE COMPLETE / HARDWARE PARTIAL.

**T7d, two hubs in real namespaces (2026-12-23, software only):** `two_hub_namespace_tests` runs a host, a member hub and a client of the hub, each with its own real route worker and namespace, the real worker tick and the others' signed records; a client connects across the hub to a listener in the host's namespace, and withdrawing the hub's router approval removes the routes and the hub's forwarding. It passes only when the client also approves the host directly: a client that trusts only its member hub never sees the hub as a router. Decided: the client enrols the approving host's key itself, with no change to the join or the vouch rules, recorded in [the multi-hub design](P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md#two-hubs-against-real-namespaces-2026-12-23-software). Two sabotages fail it (no forwarding; routers never withdrawn). No hardware: a third NAP-capable machine is needed. This stays SOFTWARE COMPLETE / HARDWARE DEFERRED.

**T7d, the enrolment notice (2026-12-23):** API 1.14 adds `uncounted_router_hub` to the proposed topology (this node's own hub, when it reports an uplink and is no router here), and the CLI and TUI diagnostics print a note telling the client to enrol the approving host's key. Information only. Unit tests in `blueroute-protocol`, the CLI and the TUI, and a daemon test (`a_client_that_enrolled_only_its_hub_sees_no_router_until_it_enrols_the_host`, which two sabotages fail); no hardware, since the second hub has none.

**T7c slice 3a, client control transport (software, 2026-12-18, nothing constructs it):** `PanuControlRoute` carries a `ControlTransport` that makes the connection and, in routes mode, proves the lease. The default (`HOST_TRANSPORT`) is the earlier dial and the NetworkManager lease proof, unchanged, including the supervisor's every-30-seconds-or-on-change reread. `IsolatedTransport` dials through the route worker's `dial_control` and proves the lease from the worker's live attachments (same segment, network, MACVLAN and address), every supervision tick, since there is no NetworkManager change notice for it. `JoinIpLease::on_carrier` records the link's interface for a lease whose address is on a MACVLAN, and the join and dial checks compare that carrier with the link. With no worker, the isolated proof and dial fail. Not in 3a: the client runtimes that attach the address and build the transport (join, restore, reconnect, leave), which are slice 3b. Seven new unit tests; three sabotages (ignoring the transport's proof, ignoring the carrier, not comparing the attachment's address) each fail one. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c slice 2, dial split (software, 2026-12-18, no behaviour change):** `connect_registered_panu_control_session_with` takes the connect step as a parameter (`ControlConnector`). The default, `connect_in_host_namespace`, is exactly the earlier source-bound, device-bound dial, and `connect_registered_panu_control_session` calls it. Every guard (route, pin, deadline, durable approval, live lease, BlueZ attachment, approval again) still runs before the connector, and a socket that did not leave from the owned source address is shut down and refused whatever connected it. Five unit tests cover the arguments the connector receives, the source refusal, a connector failure, the default connector's error mapping, and that a guard refusal never reaches the connector; one sabotage fails a test. Slice 3 supplies the worker's `dial_control` as the connector. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c slice 1, host seam (software, 2026-12-18, nothing constructs it):** `host_addressing` keeps a hosting node's planned address either on the owned NetworkManager bridge profile (the default, unchanged) or on a MACVLAN in the route worker's namespace, chosen once when the runtime is built. `LinuxStarHostRuntime` now routes address ensure, liveness, observation, removal, rollback, listener binding and endpoint observation through it. With the isolated mode and no worker, every operation fails instead of using the host namespace, and removing an address from a stopped worker succeeds. Ten unit tests with a fake worker and a fake NetworkManager cover both modes, including that the isolated mode never calls NetworkManager. Not covered: the runtime's start, repair and leave in the isolated mode against a real bridge, which needs the namespace and bus tests of slice 5. Design: [P9-004-T7C-ATTACHMENT-DESIGN.md](P9-004-T7C-ATTACHMENT-DESIGN.md).

**T7c, route owner lifecycle (software, 2026-12-18, switched off):** `topology_route_owner` keeps exactly one `TopologyRouteWorker` for the network this node belongs to, and none otherwise.
- It runs only in an `experimental-join` build with `BLUEROUTE_TOPOLOGY_RECORDS=1`, `BLUEROUTE_TOPOLOGY_ACT=1` and the new `BLUEROUTE_TOPOLOGY_ROUTES=1`, so single-star networks never create a namespace.
- A supervisor thread reads the current network from the durable membership every 5 s. A different network stops the old worker before the new one starts. A failed start waits 30 s before the next try. A worker whose teardown failed is dropped and reported, because its result cannot change.
- Tests use a fake worker: one worker per network, stop before start, failed teardown, start backoff, and a pending retry cleared on leave. Sabotage checked: keeping the old worker, ignoring the retry pause and keeping a worker after a failed teardown each fail a test.
- Not yet: the worker still attaches nothing. Leave does not wait for the worker's teardown (the supervisor notices within one tick), and no join, restore or reconnect path hands it a carrier. Those are the next T7c steps.

**T6e1, per-hub addressing (software, 2026-12-14, pure):** `blueroute_core::hub_addressing` (design D8).
- `choose_hub_segment` gives a hub other than the bootstrap host the allocator's deterministic choice for its `segment_id`. It avoids the bootstrap segment, other hubs' announced segments and the host's own routes.
- `hub_must_yield` settles overlapping announcements the same way on every node:
  - a hub yields to the bootstrap segment, or to an overlapping hub with a smaller NodeId;
  - two hubs on the bootstrap segment means one is faulty or lying (the T17 bar), and the smaller NodeId keeps it.
- `hub_address` is `.1`. `client_address` derives a client's address from its NodeId, probing past earlier claimants of the same star, so every node computes the same address. A client that collides with nobody keeps its address as others come and go.
- Tests: avoidance and determinism, overlap settlement, distinct addresses inside the segment including a forced collision, and refusals.
- Sabotage checked: removing the probing, and letting a hub keep a segment that overlaps the bootstrap, each fail the tests.

**T6e2 decision (2026-12-14):** a member's hub role lives only in memory (option 1). After a restart the member is a plain client, and the plan promotes it again. No new membership format. Split: T6e2a, the listener accepts a hub's own segment; T6e2b, hosting steps; T6e2c, the member-hub runtime; T6e2d, leave and restart.

**T6e2a, the listener accepts a hub's own segment (software, 2026-12-14):** `owned_nap_control_address_at(network, host, observed)` runs every existing ownership check against a given hub address. `owned_nap_control_address` keeps the bootstrap behaviour through it. Test: a member hub's address passes; the bootstrap address in its place, a foreign owner and a missing observation are refused.

**T6e2b, hosting steps (software, 2026-12-14, pure and switched off):**
- `LocalNapPart.hub` marks a star's hub, even with no clients.
- `LocalNapStep::StartHosting` comes before any admission. `StopHosting` comes only after every client held is released.
- `LocalNapOperator::with_fixed_hosting_role` keeps the network's first host hosting whatever the plan says. `HostActuator` uses it.
- `LocalNapBackend` gains `start_hosting` and `stop_hosting`, which refuse by default. `execute_local_steps` checks each by observation and refuses `StopHosting` while a client is linked.
- `RadioNapBackend::hosting()` marks the first host.
- Tests:
  - the diff starts hosting first and stops only when empty;
  - a promoted member starts hosting and a fixed host never stops;
  - through the stand-in radio, a member is promoted (start, admit, leave its hub) and later demoted (attach, release, withdraw, stop).
- Sabotage checked: stopping while a release waits, ignoring the fixed role, and stopping with a client linked each fail the tests.
- Next: T6e2c, the member-hub runtime.

**T6e2c split (2026-12-14):** the member side has no per-node logic loop, and reusing the host start routine unchanged would make a member hub look like the network's first host. So:
- T6e2c1: the host runtime binds and reports from its own stored address;
- T6e2c2: a backend that starts and stops a member's hosting on a segment from `choose_hub_segment`, against stand-ins;
- T6e2c3: run that logic from the member's outbound session, behind the switches.

**T6e2c1, the host binds and reports from its own address (software, 2026-12-14):**
- `hub_segment_of(network, pool, host)`: the bootstrap host's exact address serves the bootstrap segment; a `.1` of a pool segment of the pool's size serves that segment; anything else is refused.
- The Linux host runtime checks its active address with it, then binds and observes through `owned_nap_control_address_at` and `bind_owned_nap_control_listener_at`.
- The control worker's reported segment uses the same rule.
- SPEC invariant 20. The first host's behaviour is unchanged.
- Tests: the address-to-segment rule; the reported segment for the bootstrap address, a member hub's `.1`, and client addresses.
- Sabotage checked: accepting any address in a pool segment, and accepting any address on the bootstrap segment, each fail the tests.

**T6e2c2, a member's hosting backend (software, 2026-12-14, not wired):**
- `MemberHosting` (start at a host address, stop, observe) and `MemberHub`.
- A member takes the allocator's choice for its own segment id, avoiding the bootstrap segment, every other hub's segment from verified records (`TopologyExchange::hub_segments`) and its own foreign prefixes. It hosts at that segment's `.1`. Its own earlier announcement does not push it elsewhere.
- `RadioNapBackend::with_member_hub`:
  - observation shows the member as a hub while it hosts at an address the plan allows, and fails closed on any other;
  - stopping clears the NAP allow-list;
  - the network's first host, and a backend with no member hub, refuse to start or stop.
- Tests: segment choice past every other hub and foreign prefix; the refusals; an address the plan does not allow; the exchange's hub segments.
- Sabotage checked: avoiding its own announcement, skipping the address check, and letting the first host start a member's hosting each fail the tests.
- Not yet: yielding when `hub_must_yield` says so, and the Linux `MemberHosting`. Both come in T6e2c3.

**T6e2c3 split (2026-12-14):** once a member hosts, the existing control worker serves it, so two writers of its record and two actuators on its radio must be ruled out first. T6e2c3a: one record and one signer, and the fixed-role actuator for the first host only. T6e2c3b: the Linux `MemberHosting` over the host's setup and teardown. T6e2c3c: the member's actuator from its outbound session behind the switches, with yielding.

**T6e2c3a, one record and one signer (software, 2026-12-14):**
- `TopologyExchange` role notes, each lapsing 15 s after its last renewal (`ROLE_NOTE_LIFETIME`):
  - the control worker notes hosting on every pass while it holds a listener, and clears it when the listener goes;
  - the outbound session notes its uplink and pinned key on every pass, and signs nothing while hosting is noted.
- The control worker signs the noted uplink into the record (as uplink, session peer and approval). It also signs with no clients yet, so a new member hub's record does not lapse.
- The fixed-role actuator runs only on a listener at the bootstrap address.
- SPEC invariant 21.
- Tests: notes lapse unless renewed; the uplink merge; the first-host check.
- Sabotage checked: running the fixed actuator on any address, dropping the uplink, and keeping a note one millisecond too long each fail the tests.

**T6e2c3b, the member hub runtime calls (software, 2026-12-14, not wired):**
- `NetworkOperations::start_member_hub`, `stop_member_hub` and `member_hub_address`:
  - they run under the create/leave transition guard;
  - only for a client member of the current network with no closure pending;
  - only at a plan-allowed hub address off the bootstrap segment, on the network's own bridge.
- `StarHostRuntime::stop_member_host` and `hosted_address`. The Linux stop tears down only the active host's own state. With nothing hosted it does nothing: it never takes the network-wide removal that `stop_host` falls back to, which on a member would remove its uplink. Its teardown is shared with `stop_host` (`finish_stop`).
- `OperationsMemberHosting` adapts these calls to the actuator's `MemberHosting`.
- SPEC invariant 22.
- Test: a client member starts and stops as a member hub; the first host, a non-member, the bootstrap address and a disallowed address are refused; stopping with nothing hosted does nothing; the wide stop is never used; the bootstrap address is never reported as a member hub's.
- Sabotage checked: skipping the member check, allowing the bootstrap segment, using the wide stop, and reporting the first host's address each fail the test.
- Not yet: the adapter is exercised only once T6e2c3c wires it.

**T6e2c3c, a member acts on its own plan (software, 2026-12-14, switched off):**
- Startup builds `MemberActing` only in an `experimental-join` build with both `BLUEROUTE_TOPOLOGY_RECORDS=1` and `BLUEROUTE_TOPOLOGY_ACT=1`, and hands it the network operations once they exist. The join control config carries it to the outbound session.
- Every 5 s the outbound session runs `tick_member_actuator`:
  - first, a member hub that another hub's verified segment outranks stops hosting (`yield_if_outranked`) and drops its actuator;
  - then it builds the actuator if needed: `RadioNapBackend` over the member's radio (`NetworkOperations::member_radio`: its powered adapter and the network's bridge), with a `MemberHub` over `OperationsMemberHosting`, and an operator without a fixed role;
  - then it ticks on the planning view.
  - Errors are reported and never end the session.
- SPEC invariants 19 and 22 updated.
- Tests:
  - a member hub stops only when outranked (bootstrap, or an overlapping smaller NodeId), never for its own record, a larger NodeId or a distinct segment;
  - a member does not act before startup hands over the operations, and without a radio it does not build an actuator and asks again on the next tick.
- Sabotage checked: yielding without stopping, and inverting the yield rule, each fail the tests.
- Known gaps:
  - foreign prefixes are not passed to the segment choice (the host setup refuses a colliding segment);
  - the client re-targeting of T6d3c (dialling the assigned hub's control listener) is not done, so a client moved to a member hub has a radio link but no control session to it yet.
- Hardware: a member hub needs a third NAP-capable Linux machine; nothing here is hardware-tested.

**T6d3c split (2026-12-14):** the client side is the riskiest code, so:
- T6d3c1: a pure client target;
- T6d3c2: the dial and lease accept a target, and the pin check accepts a vouched key as SPEC invariant 19 allows;
- T6d3c3: the reconnector moves the session when the actuator attaches the client elsewhere.

Re-targeting is runtime only, like a member hub's role: after a restart the client reconnects to the host it joined.

**T6d3c1, where a client dials (software, 2026-12-14, pure, not wired):**
- `client_target` takes the hub from the client's adopted plan.
- From verified records it takes:
  - the hub's segment, which must be one the plan allows;
  - the hub's unambiguous radio address.
- `pin_for` (`control_pin_for`) gives the key, which must be scoped to that hub and network.
- The client's own address is `client_address` over that hub's clients in the same plan. The endpoint is the hub's `.1`.
- Any missing or inconsistent piece means no target.
- Tests: a client of a member hub, a second client of it, a member hub's own uplink, and a hub with none; each missing or wrong piece refuses.
- Sabotage checked: skipping the segment check, and accepting a key for another member, each fail the tests.
- Found: the existing join and reconnect path gives every client the bootstrap plan's `first_client` (`.2`), so two clients of one star would collide. A target uses `client_address` instead. T6d3c2 must reconcile the two.

**T6d3c2 decision (2026-12-14, maintainer):** every client gets its own address (option 2), taken from its NodeId alone, and the hub refuses a client whose address an admitted client holds. Not probing, because a joining client cannot know the star's other clients. Not a UUID, because the problem is the 8-bit space, not the ID. Not hub-assigned or IPv6, which need more work.

**T6d3c2a, a client's own address everywhere (software, 2026-12-14; HARDWARE RE-TEST NEEDED):**
- `client_address(segment, node)` is `.2` plus the first four NodeId bytes modulo the client slots, with no probing.
- `colliding_client` names an admitted client with the same address. `Ipv4StarAddressPlan::client(node)`.
- The join path (`connect_managed_panu`, `managed_panu_lease`, the coordinator's expected lease via `JoinRuntime::client_address`) uses the joining node's address.
- So do restart reconnection (`ClientRuntime::local_node`) and the dial (`PanuControlRoute.node`, `planned_panu_control_endpoint`).
- The coordinator computes the address after the read-only preflight, still before any mutation.
- The hub refuses a client whose address an admitted session peer holds (`address_free`, next to the policy ceiling). With no known segment, as with a loopback test listener (a production listener always has one, invariant 20), it compares nothing.
- `client_target` refuses when another client of the star shares the address.
- SPEC §15.3 and P6-009 updated.
- Tests:
  - exact addresses from NodeId bytes, and that the address ignores the rest of the star;
  - the collision check, and the hub's refusal;
  - a lease of another node's address is not this node's;
  - the client target's collision case.
  - Every existing join, reconnect and closure test, and the private-bus join and closure tests, pass with the new addresses.
- Sabotage checked: admitting a colliding client, skipping the lease check, and using only the first NodeId byte each fail the tests.
- Hardware: the two-machine rig join and reconnect ran with `.2`. They now use a NodeId-derived address and must be re-run before the join path counts as tested again.
- Still T6d3c2b: the dial and lease for a member hub's target, and the vouched-key pin check.

**T6d3c2b, the dial and lease for a member hub (software, 2026-12-14, not wired):**
- `star_addresses(network, pool, hub_segment, node)` gives one star's segment, hub `.1` and this client's address:
  - the bootstrap star with no segment;
  - otherwise the hub's segment, which must be one the plan lets a hub serve.
- `PanuControlRoute.segment`, `planned_panu_control_endpoint`, `connect_managed_panu` and `managed_panu_lease` take that optional segment. Every existing caller passes none, so the bootstrap path is unchanged. `client_target` uses the same helper.
- The pin check needed no change: `require_approved_pinned_tls_peer` already accepts a key vouched through a chain from this node's approvals when vouched admission is on (D6). TLS still proves possession, and every frame rechecks it.
- Tests:
  - the bootstrap star and a member hub's star, with refused segments;
  - a member hub's endpoint from the client's own lease there. The bootstrap lease does not fit it, and a disallowed segment selects nothing.
- Sabotage checked: skipping the segment check, and dialling the first host instead of the member hub, each fail the tests.
- Next: T6d3c3, the reconnector moves the client's link and session when its actuator attaches it to another hub.

**T6d3c3 decision (2026-12-14, maintainer): option (a).** The actuator only records the hub, and the reconnector carries out the whole move, so the client's link has one owner.

**T6d3c3a, the reconnector carries out a move (software, 2026-12-14, not wired):**
- `ClientReconnector::retarget(network, Option<ClientTarget>)` holds the target in memory only.
  - The same target again changes nothing.
  - Otherwise it stops the current run and session, drops the link (`ClientRuntime::release_link`, owned PANU profile removal behind the closed gate), and reconnects.
  - If the link cannot be dropped, it forgets the target and reconnects where it was.
- A reconnect to a target:
  - finds the hub's radio device (`ClientRuntime::radio_peer`) and dials only that, never the locator;
  - dials from `client_address(segment, node)` and expects the target's pin;
  - is refused when the target names another address, or a pin for another hub or network.
- One that ends degraded or gives up forgets the target, drops the link and reconnects to the first host. A leave forgets the target.
- The client runtime methods take the hub's optional segment, through to the supervised control route.
- Tests: the move and the way back; the same target twice; a fallback for an unknown radio and for a session that needs a person; the target checks; a leave and a non-client.
- Sabotage checked: not forgetting a failed target, not dropping the link, skipping the address or pin check, ignoring the target. Each fails the tests.
- Next: T6d3c3b.
  - The member actuator runs on its own thread, because a move ends the session whose loop ticks it today.
  - Its client-side `attach` and `detach` go through `retarget`, waiting with a bound for the observed link.

**T6d3c3b1, the actuator's moves through the reconnector (software, 2026-12-15, not wired):**
- `ClientMoves` (leave, join).
  - `RadioNapBackend::with_client_moves` sends `attach` and `detach` through it instead of the radio.
  - The actuator gives the backend its adopted plan before any step (`LocalNapBackend::adopted`). A join needs that plan and sees only unambiguous radio hints.
- `ReconnectorMoves`:
  - leave parks the reconnector (`ClientReconnector::park`);
  - join to the first host (`first_host`) clears the target, and join to a member hub sets the `client_target` of the adopted plan;
  - a join returns once the session is up, within `MoveInputs::limit`, and fails at once when the move fell back.
- A park drops the link and reconnects nothing until `retarget`, or until `PARK_LIMIT` (60 s) passes, which reconnects to the first host. If the link cannot be dropped, the client reconnects where it was.
- Tests:
  - leave, then join a member hub and back;
  - a park that no join ends;
  - a join off the plan, and one that fails;
  - the backend's delegation.
- Sabotage checked, each failing the tests:
  - a parked client not moved by a same-target join;
  - no link drop on park;
  - a park that never ends;
  - no first-host case;
  - a join that does not wait;
  - attach linking the radio itself.
- Next: T6d3c3b2.
  - The member actuator on its own thread, with `ReconnectorMoves` built in `main` from the reconnector, the exchange and `control_pin_for`.
  - The outbound session loop stops ticking it.

**T6d3c3b2, the member actuator on its own thread, wired (software, 2026-12-15; HARDWARE NOT RUN):**
- `spawn_member_acting` ticks every `MEMBER_TICK_INTERVAL`:
  - only for the network this node is a joined client of (`ClientReconnector::joined_network`);
  - only once the operations, the reconnector and the trust are set (`MemberActing` gains `node`, `reconnector`, `trust`).
- `tick_member_actuator` builds the radio backend with `ReconnectorMoves`: hub segments from the exchange, `control_pin_for` for keys, and `MOVE_LIMIT` (60 s) per move.
- `main` sets the inputs and starts the thread only in an `experimental-join` build with both switches on and a client runtime.
- The outbound session loop no longer ticks it. `JoinControlConfig.acting` and `JoinerTopology.acting` are gone.
- Tests:
  - a member acts only with all three inputs and a radio;
  - only a joined client names a network to act for.
- Sabotage checked: dropping the joined-client check fails the tests.
- Whether the built actuator really uses `ReconnectorMoves` has no unit test, since building one needs a radio. It is code-reviewed only, and the first three-machine run must confirm it.
- With this, a client can move between hubs in software (T6d3c complete in software). On hardware this needs a third NAP-capable machine.

**T6d3d, the running host admits only what its plan assigns (software, 2026-12-15; HARDWARE NOT RUN):**
- `HostActuator` owns a `NapPlanScope`. It hands it to its radio backend, which restricts it from the first observation.
- The control worker's admission adds `plan_admits` after the policy ceiling and the address check.
  - With acting off, or before an actuator for this network exists, nothing changes.
  - An actuator for the network admits only its plan's clients; an unreadable scope refuses.
- Tests:
  - the admission rule across no actuator, another network, an unrestricted scope and a restricted one;
  - the backend restricting the very scope admission reads.
- Sabotage checked: admitting outside the plan fails the tests.
- Not unit-tested: the worker call site, since a host actuator needs a real radio. The private-bus stand-in test (T6d3e) is the place to cover it.
- Still open: a member hub's sessions against its own plan (its actuator runs on another thread).

**T6d3e, the running host's actuator over a private bus (software, 2026-12-15):**
- `topology_actuator::host_bus_tests` (CI step and CLAUDE.md entry added) drives the real `tick_host_actuator` through the real `LinuxRadioLinks` and `BluezBackend`, against a stand-in BlueZ and a stand-in kernel BNEP table.
  - The plan comes from real signed records: the first host, a member hub it approved as a router, and two clients. The kernel still shows one client bridged after that client's own record names the member hub.
  - Before adoption nothing is released and both clients may keep sessions. The plan is adopted only after the agreement minimum.
  - Then the moved client is released, BlueZ first and the kernel session second (RIG-02). The other client is untouched, no PANU link changes, and the host's admission refuses the moved client.
- Production change: `LinuxRadioLinks::with_bnep_control`. The BNEP access is now a `Box<dyn BnepControl>`, the kernel in production. `tick_host_actuator_with` builds the actuator from supplied links.
- Sabotage checked, each failing the test:
  - releasing the kernel session before BlueZ;
  - not handing the allow-list to admission;
  - ignoring a client's own move.
- Still not covered: the control worker's call to `plan_admits` itself. Covering it needs the whole worker with acting on.

**T6d3d follow-up, the worker's admission call tested (software, 2026-12-15):**
- The worker publishes the actuator's allow-list on its peer board (`AuthenticatedControlPeers::publish_plan_scope`) after each record refresh, only with acting on. Admission reads it there (`plan_admits` on the board; an unreadable board refuses).
- `running_worker_admits_only_the_clients_the_published_plan_assigns` connects two real clients over mutual TLS to a running worker with a published allow-list:
  - the client outside it is told Goodbye and never listed;
  - the client inside it is admitted;
  - once the plan assigns the second client too, it is admitted on retry.
- With T6d3e (the actuator maintains that allow-list over the real radio code), admission is covered from the plan to the worker's decision, short of the one line that copies the allow-list onto the board.
- Sabotage checked, each failing the test: dropping the worker's admission call, and not publishing.

**Rig re-test 2026-12-15 (one adapter pair, build `fa588ae`):** join with the NodeId address (`.121`, not `.2`), traffic, client daemon and `bluetoothd` restarts, a 20 s link block, leave and rejoin, and a host restart all passed with acting off. With acting on, records flowed and the topology was proposed, but two defects showed: RIG-30 (a leave during a reconnect left the link behind; fixed) and RIG-31 (the host refused a returning client's session for good; fixed, decision 2026-12-15: a hub refuses only sessions its adopted plan puts elsewhere). Both passed the same day's re-run with `6290d0c` ([rig re-test 2026-12-15](P9-004-RIG-RETEST-EVIDENCE-2026-12-15.md)). Seen there: RIG-33 (a client's first reconnect after its restart was refused once in setup and not retried; a manual reconnect worked in 3 s) and RIG-32 (a briefly locked approval store ended a client's session once; it reconnected at once), one cause, fixed in software the same day (durable authorization waits up to 1 s for the approval lock; hardware re-test needed); the diagnostics heading "nothing acts on it", stale with acting on, now reads "a proposal, not the adopted plan". Still open: a failed member-actuator tick every 5 s for about 20 s after start until the hub's radio hint arrives (harmless noise).

**T6d3d for member hubs (software, 2026-12-15; HARDWARE NOT RUN):**
- `MemberActuator` owns a `NapPlanScope`, handed to its radio backend, which restricts it from the first observation.
- The member acting thread publishes it after each tick (`publish_member_scope`) in its own board slot (`publish_member_plan_scope`), and clears it when the actuator goes. `MemberActing` gains `peers`.
- The board admits a client only if every published allow-list admits it, the first host's and a member hub's alike.
- Tests:
  - the board rule across both slots, another network, and a cleared slot;
  - the worker admission test runs once with each slot.
- Sabotage checked: ignoring the member slot fails both tests.
- Not unit-tested, as for the first host: the hand-off of the scope inside the built member actuator and the thread's publish call, which need a real radio.

**SOFTWARE PARTIAL (2026-10-16):** `NapTopologyOperator` and `execute_nap_plan` define an observation-gated backend-neutral executor with ordered link intents, route reconciliation, stale-state rejection and failure-stop/replan behavior. Fake-backend tests pass exact-head CI [38998619932](https://github.com/ekkus93/blueroute/actions/runs/38998619932); production BlueZ, authenticated membership, live Linux routes and daemon lifecycle integration remain open. See [evidence](P9-003-P9-004-TOPOLOGY-RECONCILIATION-2026-10-16.md).

## P9-005 — Implement hub-loss reformation

- [ ] detect loss.
- [ ] select capable replacement/path.
- [ ] reconnect.
- [ ] recompute routes.

**Acceptance**

- Physical test recovers where radio/capability graph permits.

**P9-005/P9-006 confirmed hub-loss retry integration (software only, 2026-10-17):** `HubRecoveryRetryState` and `execute_confirmed_hub_loss_recovery_with_backoff` add explicit bounded exponential retry gating around the P9-005 observation-verified recovery planner/executor. Hub-loss observations continue while retries are deferred, and no route/link mutations occur during backoff. Recovery success or the original hub's return clears retry history; stale timestamps and invalid policy fail closed. Software regression tests and locked workspace CI passed at `2e2876517dc4570a2f2303747351ca8919f8a0f9`, [exact-head CI 39013976520](https://github.com/ekkus93/blueroute/actions/runs/39013976520). **NOT live BlueZ/PAN daemon integration, authenticated peer enrollment, production JoinNetwork or physical radio acceptance**; P9-005/P9-006 remain open pending those runtime and hardware gates.

## P9-006 — Add topology anti-flap policy

- [x] hysteresis/stability thresholds. *(Software, 2026-12-14: `TopologyRebuildGate`, cost-improvement threshold, minimum dwell, proposal persistence.)*
- [x] failure backoff. *(Software, 2026-12-14: doubling from the base delay to the maximum after each failed rebuild.)*
- [x] prefer known-good links. *(Software, 2026-12-14: `select_nap_hubs` keeps a working hub at equal coverage, and the gate keeps the running plan unless it breaks or a proposal is clearly and persistently better.)*

**Acceptance**

- Noisy metrics do not trigger continuous rebuild. *(Met in software 2026-12-14; see below. Physical topology churn is not tested.)*

**SOFTWARE COMPLETE / DAEMON INTEGRATION AND HARDWARE DEFERRED (2026-12-14):** `crates/blueroute-core/src/topology_rebuild.rs` adds `nap_selection_cost` (cost of a plan on current observations, `None` once it cannot be realized) and `TopologyRebuildGate`, which decides whether a fresh `select_nap_hubs` proposal may replace the running plan: hysteresis on cost, minimum dwell, a persistence wait for the same proposal, immediate replacement of a broken plan, and doubling failure backoff (SPEC 14.5). The acceptance test samples jittery metrics once a second for an hour (each link's cost ±8, quality 40–80). More than 1,000 samples propose a different plan, yet the default gate allows no rebuild. Hysteresis alone and persistence alone each also hold the plan, while a gate with neither rebuilds over 100 times. Further tests: a lasting improvement is applied once after dwell and persistence and then held under wobble; two alternating better proposals never settle; a broken plan is replaced at once and failures back off 1, 2, 4, 8, 8 s; coverage outweighs cost; unrealizable proposals and backwards clocks are refused. The daemon does not yet run a multi-hub topology (P9-004/P9-005), so the gate has no live caller. Wiring it in belongs with that work, and hardware churn is untested.

**P9-006 known-good hub continuity regression (software-only, 2026-10-22 UTC):** `select_nap_hubs` now prefers an already-working hub over an unproven replacement when both cover the same number of clients; explicit adapter-unusable evidence still forces replacement selection. The deterministic test covers both the continuity and failover cases, without enabling unauthenticated peer claims, bypassing the independent stability gate, or representing actual BlueZ operations. Implemented at `b7b13b957759c74bd66f00636f04fbbb2bba5ed3`, [exact-head CI 39808573904](https://github.com/ekkus93/blueroute/actions/runs/39808573904) **passed** (format, Clippy, Rust tests and integration). Full daemon lifecycle integration and physical hub-loss acceptance remain OPEN; do not mark P9-006 or P9-005 complete.

**P9-006 reciprocal link-stability regression (software-only, 2026-10-22 UTC):** NAP selection now counts a prospective client link as stable only when *both* observed endpoints report stability; a one-sided optimistic stable flag cannot displace a reciprocally stable client at a capacity-limited hub. Deterministic regression proves the higher-cost but mutually stable client wins at capacity one and the lower-cost client is restored once its reciprocal stability observation recovers. Source `46a10b105aa435d96c3d3b767f262141d38c419a`, formatting correction `2c36fe8727707bd4976f3e17671d812bc0736863`, [exact-head CI 39812270924](https://github.com/ekkus93/blueroute/actions/runs/39812270924) **passed**. Inputs remain untrusted until independently authenticated; this does not integrate the live daemon/BlueZ topology executor or prove Bluetooth recovery. P9-006/P9-005 and physical acceptance remain OPEN.

**P9-006 reciprocal path metrics (software only, 2026-10-22 UTC):** `select_nap_hubs` now conservatively combines *both* endpoints' path costs (higher observed cost), reported quality (lower corroborated score, or unknown if either endpoint lacks a measurement), and reciprocal stability. Unilateral optimistic data cannot displace a better supported client at a capacity-limited NAP. Regression source `ab66bcf8f20185bd961319651eb0980a276302f1`, rustfmt follow-up `ec9f382fe5143992059639d1501b6e07c9c9741b`; exact-head [CI 39855148721](https://github.com/ekkus93/blueroute/actions/runs/39855148721) **passed** at `604ebd4e0ed6547690e115f1669c89cd353309c1`. This is policy-only and does not establish authenticated peer data, production BlueZ topology mutation, radio stability or physical acceptance.

**P9-006 reciprocal quality tie-break across hubs (software only, 2026-10-22 UTC):** Where hubs serve the same number of clients and have no currently hosting incumbent, their mutually corroborated link quality now breaks equivalent selection ties before power/gateway/cost preferences; one-sided quality still ranks as unknown. An already-working eligible hub remains preferred to prevent quality-driven churn. Regression source `34c0b95c434688c6a06372fb4894e1476bceadb8`, formatting `604ebd4e0ed6547690e115f1669c89cd353309c1`, [exact-head CI 39855148721](https://github.com/ekkus93/blueroute/actions/runs/39855148721) **passed** (rustfmt, locked workspace checks, Clippy, Rust tests, integration). P9-006 topology stability and hub-loss reformation still require daemon/BlueZ/P7 lifecycle integration and physical Bluetooth acceptance; retain P9-006/P9-005 as OPEN/HARDWARE DEFERRED.

**SOFTWARE PARTIAL (2026-10-16):** `topology_stability.rs` provides deterministic cost-improvement hysteresis, minimum dwell, bounded failure backoff and clock-regression rejection. Tests passed [CI 38999358388](https://github.com/ekkus93/blueroute/actions/runs/38999358388). Daemon integration and physical acceptance remain open.

---

# P10 — CLI

**Execution priority raised:** Implement status/diagnostics/trust CLI soon after core P6/P7 dependencies, before multi-hop and GUI work. Read-only commands may start even earlier. Use `blueroute-client`/D-Bus; no direct privileged networking logic in the CLI.

## P10-001 — Create CLI skeleton with clap

- [x] complete clap-based global options/parser for implemented operations, including global `--json`, help/version and typed subcommands.


- [x] daemon handling via version-gated shared system D-Bus client for read-only commands.
- [x] version display.
- [x] consistent full error/exit taxonomy (usage `2`, daemon unavailable/incompatible `3`, authorization `4`, unsupported capability `5`, operational `1`; see P10-006).

**Software completion (2026-10-15, commit `84f05a6`):** `apps/cli/src/main.rs` now uses Clap's parser and command tree while retaining BlueRoute-specific NodeId and display-name validation. Workspace checks passed after the change; no CI claim is made for this commit.

**Architecture guard (2026-11-12):** `apps/cli/tests/front_end_boundary.rs` fails the build if any front end (CLI, TUI, desktop bridge, Tauri shell) depends on `blueroute-linux`, names the BlueZ or NetworkManager D-Bus services, or spawns a process, and checks that the CLI links zbus only for tests (moved to `[dev-dependencies]`). A planted `org.bluez` reference was confirmed to fail it.

**Acceptance**

- CLI contains no direct BlueZ/NetworkManager networking code.

## P10-002 — Implement status commands

- [x] `blueroute status` (typed D-Bus status; human/JSON).
- [x] `blueroute capability show` (typed capability summary; human/JSON).
- [-] `blueroute node list/show` (CLI human/JSON and daemon D-Bus local-node-only behavior qualified at `0743af18` including real-broker and daemon-restart tests; authenticated remote peers, names and reachability not integrated).

**Authenticated peers listed (software, 2026-11-12):** on a host, `ListNodes`/`GetNode` (and so `node list`/`node show`, the TUI and the desktop device list) now include every peer holding an authenticated control session, as `DirectLink`, after the local node; diagnostics' `visible_nodes` counts the same set. Discovery, trust alone and advertisements still never produce a node, the local node is never duplicated, and a peer disappears when its session ends. The protocol carries no display name, so a peer is labelled `Device <first 8 hex of its NodeId>`, never used for identity. **Still open:** peer display names, joined-client views of other members (P8-005), and hardware evidence; the box stays partial.
- [x] `blueroute network list` (read-only typed D-Bus, human/JSON; software-qualified under CI #38463280247 on `1471551`).

**Software partial:** stable JSON serialization round-trips and no direct BlueZ/NetworkManager access; exact-head [CI 38461039721](https://github.com/ekkus93/blueroute/actions/runs/38461039721) passed.

**Acceptance**

- Human output is useful and JSON is stable/tested.

**Additional P10-002 software evidence (2026-10-14):** CLI node list/show read-only commands, JSON serialization and negative full-NodeId parsing tests passed [CI 38603399314](https://github.com/ekkus93/blueroute/actions/runs/38603399314) at `bc11bacb`. Daemon `ListNodes`/`GetNode` now return only its own explicit local NodeId and `Local` reachability; unknown remote NodeIds are never synthesized. Real isolated D-Bus broker tests and shared-client queries before/after a daemon restart passed exact-head [CI 38607313157](https://github.com/ekkus93/blueroute/actions/runs/38607313157) at `0743af18`. Actual remote peer inventory, verified live reachability and device display names are **not** available and depend on P7/runtime integration. No hardware evidence is claimed.

## P10-003 — Implement network lifecycle commands

- [x] create (`blueroute network create <name>`; typed daemon/PolicyKit command, validated display name).
- [ ] join (production `JoinNetwork` must remain fail-closed until P7 TLS authentication).
- [x] leave (`blueroute network leave` delegates to the PolicyKit-gated daemon `LeaveNetwork` command; owned local-host teardown is implemented under P6-008; joined-client leave remains pending P6-004).
- [x] discover start/stop (typed daemon/PolicyKit commands).

**Software partial:** argument validation and delegation pass exact-head [CI 38466994092](https://github.com/ekkus93/blueroute/actions/runs/38466994092) at `c786f77`; this is not physical PAN or authenticated join acceptance.

**P10-003 leave-status reconciliation (2026-11-02):** The CLI parser, shared-client request, and daemon `LeaveNetwork` handler already implement local-host leave, as separately recorded under P6-008. The stale P10-003 leave checkbox is now marked implemented; it does **not** imply joined-client leave, production authenticated join, complete end-to-end lifecycle acceptance or physical Bluetooth qualification. [Exact-head CI 41432027050](https://github.com/ekkus93/blueroute/actions/runs/41432027050) passed on the inspected code revision.

**Acceptance**

- Single-star network can be managed end-to-end through daemon.

## P10-004 — Implement trust commands

- [ ] pending requests where applicable (key enrollment/approval UX still incomplete).
- [x] approve/trust (`blueroute peer trust <node-id>`, explicit full identifier; PolicyKit-gated by daemon).
- [x] forget/revoke (`blueroute peer forget <node-id>`, PolicyKit-gated; daemon revokes durable cryptographic pin if configured).

**Software partial:** [CI 38466585585](https://github.com/ekkus93/blueroute/actions/runs/38466585585) passed at `8183225`. These commands manage explicit P6-003 trust, **not** P7 peer-key enrollment or authenticated membership; do not mark P10-004 accepted until the final authorization/UX checks pass.

**Acceptance**

- Unauthorized join is never silently approved by defaults.

## P10-005 — Implement diagnostics command

- [x] concise and detailed output (`blueroute diagnostics show --summary` gives a short summary and plain `diagnostics show` the bounded detailed view; both keep unknown distinct from empty and are unit-tested. What is still missing is daemon-side data, live routes, PAN and topology, tracked by the acceptance below.)
- [x] JSON (versioned daemon `DiagnosticSnapshot`, through `blueroute diagnostics show --json`).
- [x] redact secrets (2026-11-12 review: the snapshot holds no secrets; the only key material is the public control-key fingerprint. `crates/blueroute-protocol/tests/diagnostics_redaction_contract.rs` proves unknown secret-like producer fields are dropped, and the fields added since (owned interface addresses, authenticated peer NodeIds) are not secret. Re-review whenever a field is added. 2026-12-14: `topology`, `routes` and `recent_link_transitions` hold NodeIds, the local device name and states, none secret; support bundles replace the IDs and names.)
- [x] show platform/capabilities/backend (typed daemon/kernel/BlueZ/NetworkManager versions, adapter details and BlueRoute-owned local interface addresses; route observation separately pending; [CI 39095752322](https://github.com/ekkus93/blueroute/actions/runs/39095752322)).

**Software partial (2026-10-14):** `apps/daemon/src/lib.rs` now serves `GetDiagnostics` read-only over system D-Bus using the existing typed `DiagnosticSnapshot` contract. The CLI displays the daemon's actual health, network and capabilities in human or JSON form, and labels node counts local-only until P7 authenticated peers exist. An empty local identity yields zero reported nodes; remote discovery/trust is never treated as authenticated reachability. Unit and D-Bus broker integration tests passed [exact-head CI 38692903150](https://github.com/ekkus93/blueroute/actions/runs/38692903150) at `9ac40ea6b3c7212d1842854bcde41a7b268fae71`. **No TLS peer authentication, PAN network path, physical controller diagnostics or hardware acceptance is implied.**


**Acceptance**

- Diagnostics expose enough system/PAN/route/capability state to troubleshoot heterogeneous hardware.

**P10-005 sourced human-readable diagnostics expansion (software-only, 2026-10-17):**
The `blueroute diagnostics show` human formatter now renders the daemon's
typed Bluetooth-adapter metadata, observed-peer inventory, interface addresses,
routes, and topology nodes/links when present. It clearly distinguishes
`None` (not reported) from `Some([])` (reported empty), explicitly avoids
equating daemon-observed peers with authenticated remote membership, escapes
interface labels, and bounds human inventory output to 32 items per section.
The `--json` response is unchanged. Two tests cover missing/empty/available
fields, hostile control characters, truncation, and JSON round-trip.
[Exact-head CI 39095206735](https://github.com/ekkus93/blueroute/actions/runs/39095206735)
passed at `b9016c7ca1677528f9b18b3e7703bea4e8e63bef`.
**Remaining:** The production daemon still lacks independently authenticated
remote inventory, detailed live interface/route/topology observations and full
troubleshooting coverage. This is display of explicitly supplied snapshot
fields only; it is not PAN/radio or physical acceptance. P10-005 stays OPEN.

**P10-005 production local interface observation (software-only, 2026-10-17):**
The daemon now queries the active hosted-NAP NetworkManager backend via the
existing read-only `IpNetworkBackend::addresses` interface when servicing
`GetDiagnostics`; the host-runtime abstraction and `NetworkOperations`
propagate `Option<Vec<DiagnosticInterface>>`. Only addresses tagged with
the **current hosted NetworkId** are projected. Foreign network ownership
is excluded; duplicate backend records are deduplicated with stable ordering.
An inactive or unsupported host returns `None` (unavailable), **not** a
fabricated empty live interface inventory. A deterministic ownership test
covers filtering and deduplication. All formatting, Rust workspace, Clippy,
tests, D-Bus and packaging gates passed
[exact-head CI 39095752322](https://github.com/ekkus93/blueroute/actions/runs/39095752322)
at `762d6081801043dfad00dbac8fe3e0b57b415243`.
This reports **backend-owned local address records**, not kernel-verified
carrier/link traffic, authenticated remote peers, current network routes, or
Bluetooth physical acceptance. Route/topology observation and complete
troubleshooting remain OPEN.


**P10-005 diagnostic data minimization and bounded CLI rendering (software-only, 2026-10-18):**
The typed `DiagnosticSnapshot` round-trip now has negative tests proving that unknown
secret-like producer fields and raw error details are dropped, and that absent
system/peer/interface/route/topology data is not fabricated. The tests were
committed at `2f66ccdd75403b7f216af0816603cdbd50185fe2`; its
formatting-only CI failure was corrected at
`d745d3fb7c805117a707d8cbd2b66a56e70f7d33`
([exact-head CI 39156383544](https://github.com/ekkus93/blueroute/actions/runs/39156383544),
passed). Human-readable daemon-supplied diagnostic fields are additionally
capped at 256 Unicode scalar values before terminal display, preserving valid
UTF-8 and existing control-character escaping. A regression checks oversized
fields, invisible terminal controls, and unchanged lossless JSON.
Change `6cf542df1635f04c87be338d74f686de91e9307a` passed
[exact-head CI 39156780711](https://github.com/ekkus93/blueroute/actions/runs/39156780711).
These safeguards do **not** demonstrate complete secret redaction across
future fields, production live kernel-route observations, authenticated
remote inventory, daemon-owned PAN runtime wiring or physical Bluetooth.
Keep P10-005 and dependent production/hardware acceptance OPEN.

## P10-006 — Define exit-code contract

- [x] success (0).
- [x] usage/config (2; preliminary parser).
- [x] daemon unavailable or incompatible (3).
- [x] unsupported capability (typed daemon D-Bus error exits `5`, qualified against isolated real-broker mock).
- [x] authorization (PolicyKit-gated CLI mutations preserve typed denied-access errors as exit `4`; isolated broker acceptance).
- [x] general operational failure (1).

**Software partial (2026-10-14):** Executable CLI subprocess tests now verify `--help`/`--version` exit `0`, malformed and duplicate options exit `2`, and an intentionally unusable `DBUS_SYSTEM_BUS_ADDRESS` exits `3` without a daemon or hardware. [Exact-head CI 38693385185](https://github.com/ekkus93/blueroute/actions/runs/38693385185) passed at `45744890455cfc0eedecc92cc07535f59c3620ba`. `blueroute-client` now maps only **exact typed D-Bus error names** to distinct categories, and the CLI preserves these instead of flattening transport errors to strings. Authorization failures exit `4`, unsupported capabilities `5`, unavailable daemons `3`, and unknown operational failures `1`. Anti-spoofing error-name tests and typed-error unit tests passed [exact-head CI 38694742077](https://github.com/ekkus93/blueroute/actions/runs/38694742077) at `073031ee5ca0e089e03336a717356c51fd08a067`. Isolated real-broker subprocess tests now exercise exact typed D-Bus `AccessDenied` / `NotSupported` responses and a generic failure whose human text includes “AccessDenied”, asserting exit `4`, `5`, and `1`, respectively. [Exact-head CI 38695337220](https://github.com/ekkus93/blueroute/actions/runs/38695337220) passed at `d097fcf0f733844182ba24b55fe07eb546e6a9f9`. Clap parsing and final cross-command integration remain open. This is **not** authenticated joining or radio acceptance.

**CLI typed failure guidance (2026-11-03, software only):** The CLI now maps typed exit categories to actionable troubleshooting/help links; `--json` errors return a stable JSON failure envelope on stderr while preserving exact exit codes (2 usage, 3 unavailable, 4 authorization, 5 unsupported, 1 operational). Executable subprocess tests cover unavailable daemon and malformed usage, and unit tests enforce typed-category links and JSON escaping; existing isolated real-broker error tests continue to pass. Source `bc609319`, follow-up fixes `f1a0a704`, `02b8a59c`, and `17484d423c`; [verified exact-head CI #41743681295](https://github.com/ekkus93/blueroute/actions/runs/41743681295) passed (format, build, Clippy, Rust tests, broker tests and packaging). This improves the CLI contract but does not establish production authenticated joining or complete GUI/TUI integration.

**Cross-command exit integration (2026-11-12, software):** the isolated real-broker test `cli_exit_statuses_propagate_typed_broker_failures` now covers every command family against a fake daemon: typed refusals on reads and mutations (`diagnostics show` 5, `capability show` 5, `peer trust` 4, `network reconnect` 4, `network leave` 5, `network join` 5), a failed `status` (1), generic failures and spoofed text (`network list`, `peer forget` 1), a well-formed response of the wrong kind (`discover start` 1, never success), a missing record (`node show` 1), the `--json` failure envelope's code, and successes on stdout only with empty stderr (`network create`, `--json network create`, `network link`, `--json network link`). With the existing subprocess tests for help/version (0), usage (2) and an unavailable daemon (3), every documented exit status has a script test. **COMPLETE** (no hardware acceptance applies).

**Acceptance**

- Script tests verify representative exits.

---

# P11 — TUI

## P11-001 — Create Ratatui application shell

**Code review (2026-11-13):** CR-F1: the daemon now publishes every observable change as `StateChanged` (API 1.7, `4de29b1`); CR-F2: watchers recover from idle owner loss (`e283b4e`).

- [x] event loop.
- [x] daemon subscription.
- [x] resize.
- [x] daemon disconnect/reconnect.

**Ratatui shell (software, 2026-11-12):** `apps/tui` is now a full-screen Ratatui 0.29 application (alternate screen and raw mode, restored on exit and on panic). The main thread handles keys and redraws; a loader thread fetches views so a slow daemon never freezes input; a watcher thread holds a version-checked daemon event subscription and reconnects with 1 s doubling to 30 s backoff, reporting only connected/changed/disconnected, after which the visible view is re-read. A lost daemon shows a banner while the last view stays visible, then its reload explains the failure; a returning daemon refreshes it. Rendering is resize-aware and shows a notice below 40×10. State and drawing are I/O-free and tested with `TestBackend` (startup load, navigation and wraparound, no duplicate in-flight loads, help overlay, quit keys, signal banner and reload, resize and the too-small notice, scrolling). Smoke-run in a 100×30 pseudo-terminal with no daemon: tabs, footer and the lost-contact banner render. **Acceptance still open:** a run in a real text-only Linux console against a live daemon.

**Acceptance**

- TUI starts in text-only supported Linux session and renders status.

**Software partial (2026-11-03, P11):** The existing line-oriented terminal shell now queries the real version-checked `blueroute-client` over system D-Bus for read-only status, known networks, reported nodes and diagnostics. Numbered view navigation and explicit `r` refresh re-establish a fresh checked client after daemon loss/return without replaying privileged mutations; an unavailable daemon stays visible as a recoverable error, never a fabricated healthy snapshot. Deterministic renderer/navigation tests and the complete locked workspace/real-broker CI passed at `575ef47731ea6b30a72d7cfc2cd563d30f6f5df0`, [exact-head CI #41760734245](https://github.com/ekkus93/blueroute/actions/runs/41760734245). This is **not yet Ratatui**, does not subscribe to live events, handle terminal resize, automatically recover/repaint after changes, or enable interactive create/join/leave. P11-001 remains OPEN; no physical Bluetooth acceptance is implied.

## P11-002 — Implement overview/status screen

- [x] node/network (version-gated local daemon status).
- [x] overall health (explicitly labeled local-only).
- [x] device count (on a host, "Connected devices: N" counts authenticated control sessions from API 1.4 diagnostics; "not reported" otherwise, never a guessed zero; 2026-11-12). *(2026-12-13: since the 2026-12-11 rebuild to match the desktop, the TUI shows "N devices", the network's member count (this computer and the approved members), not authenticated sessions. When the network record cannot be read it shows "devices not reported"; it showed a guessed 0 until this fix, which has a regression test.)*
- [x] concise capability warnings (local adapter/host/client reported/unknown).
- [x] Internet placeholder hidden until implemented (the overview no longer mentions Internet sharing at all; a test asserts it; 2026-11-12).

**Acceptance**

- Friendly default wording.

## P11-003 — Implement networks screen

- [ ] nearby/known networks.
- [ ] create/join/leave.

**TUI redesign (2026-12-11):** the Overview and Networks views merged into one **Network** view matching the desktop app (network name instead of its ID, coloured health, connected-device count from the live device list, the joined client's link to its host with `network reconnect` offered only when it is needed, and outside a network a readiness checklist and remembered networks); a styled frame (rounded borders, highlighted tabs, a live/connecting badge and a full-width lost-contact banner); key hints in the footer. Untrusted names and reasons still pass through the diagnostics escaping. Checked by rendering against a live host on the rig.

**Rebuilt like the desktop app (maintainer request, 2026-12-11):** the TUI now has the desktop app's four pages and wording: Network (Your network with Leave this network, Connection to the host with Try connecting again, a Devices preview with See all; outside a network Get started with Start a network and a disabled Join, and the This computer readiness list from the shared `platform_check`, which moved from the desktop crate into `blueroute-protocol`), Devices (rows open the desktop's device window), Diagnose (the same findings as `diagnose.ts`, other things to try, Save to Downloads through `support_bundle::save_new_in`, now shared with the desktop bridge, and folded technical details) and Settings (rename, connection limit, remembered networks; no appearance choice, the terminal sets the colours). Buttons and rows take the focus with Tab or the arrow keys and Enter chooses; ← → change page. The page is one scrolling column of cards that keeps the focus in view.

**TUI actions (maintainer decision, 2026-12-11, replacing 2026-11-12):** the TUI makes the desktop app's changes itself: `l` leave (confirmed), `c` create (typed, validated name) and `t` retry a joined client's link when it gave up or needs attention. Each is one fixed daemon command run on its own thread, one at a time, with a status line for progress and outcome. The 2026-11-12 premise was wrong: PolicyKit's password window comes from the desktop session's agent (on the rig, MATE's), not from the terminal, so nothing has to launch `pkttyagent`. Without an agent (SSH, a text console) the daemon refuses and the TUI names the `sudo blueroute …` command instead. Join stays unavailable (production join is closed). Unit-tested with Ratatui's `TestBackend`; the password window itself is checked by hand on the rig host.

**Superseded (2026-11-12):** the TUI stays read-only (superseded for create, leave, retry and rename by the 2026-12-11 maintainer decision in [P11-003](#p11-003--implement-networks-screen); admitting or removing a peer key stays a shell command). A mutation needs a PolicyKit prompt, which a full-screen raw-mode terminal cannot host, and production code may not launch `pkttyagent`. The networks view instead shows the exact command to run in a normal shell, with the current network filled in: `blueroute network leave` (and `network link`) in a network, `blueroute network create NAME` otherwise, and that join is not available yet. The create/join/leave box stays open with this recorded.

**Acceptance**

- Normal single-star workflow works without CLI.

## P11-004 — Implement devices screen

- [x] direct/routed indication. (2026-12-11: every reachability shown in plain words; routed is
  rendered but the daemon does not report it until multi-hop routing exists.)
- [x] connection state. (2026-12-11: a filled dot for a reachable device, an open one for an
  unreachable one, and the joined client's link to its host on the Network view.)
- [ ] details/trust actions. (2026-12-11: details done: arrow keys select a device and Enter opens how it is reached, its own report (version, can host / can join), its device ID and, for this computer, the key fingerprint to compare; `e` renames this computer. Trust actions (enroll/forget) stay shell commands, as in the desktop app, so the box stays open.)

**Devices view (2026-12-11):** this computer first, then the others, each with a coloured dot and how it is reached in plain words ("Connected directly", "Not reachable right now"), so PAN role terms are not needed. Trust actions stay shell commands.

**TUI trust actions (2026-11-12):** read-only by the same decision as P11-003; the devices view shows `blueroute peer local-key`, `blueroute peer enroll NODE_ID FINGERPRINT` (with where to read the values) and `blueroute peer forget NODE_ID` to run in a shell.

**Acceptance**

- PAN role terminology is not required for normal understanding.

## P11-005 — Implement diagnostics screen

- [x] topology (typed observations rendered when supplied; daemon does not yet expose live topology). *(2026-12-14: the daemon now reports topology from live authenticated control sessions, P13-008.)*
- [x] capabilities (local values, unknowns, and provenance displayed via shared snapshot).
- [x] interfaces/routes (typed details rendered if supplied; live observation provider still pending). *(2026-12-14: the daemon now reports the host's and a joined client's owned interfaces and the empty single-star route table, P13-008.)*
- [x] errors/transitions (bounded API failures displayed; link transitions still unavailable). *(2026-12-14: see below.)*

**Link transitions (software, 2026-12-14, API 1.11):** the daemon records each authenticated control session starting (`Active`) or ending (`Disconnected`) as the control worker publishes its session list, and when a joined client's host session is published or its guard drops; a newer session to the same host is not a gap, and a tick that changes nothing records nothing. The latest 16 are kept in memory (`AuthenticatedControlPeers::recent_transitions`) and reported as `recent_link_transitions` in `GetDiagnostics`; the TUI and `blueroute diagnostics show` list them oldest first, and support bundles replace their peer IDs like every other ID. A link transition says when a session came or went, not why, and nothing about radio quality. Tests: `diagnostics_list_link_transitions_as_sessions_start_and_end`, `link_transitions_are_listed_oldest_first`, the bundle redaction test. Not yet seen on the rig. P11-005's remaining acceptance (advanced detail without cluttering the primary UI) is met by the folded diagnostics view.

**Acceptance**

- Advanced detail is available without cluttering primary UI.

**Software partial (2026-11-04, P11-005):** The terminal diagnostics view now renders the actual version-checked `DiagnosticSnapshot`: sourced local capabilities, safely displayed adapter/system metadata, observed peer inventory with an explicit *not authenticated* warning, interface/address rows, owned route intents, topology nodes/links, and recent typed API failures. Collections show **unavailable (not observed)** for `None`, not fabricated zeros; present collections are capped to eight displayed records and untrusted diagnostic strings escape terminal/bidirectional controls with bounded length. The future Internet feature stays hidden and link transitions remain explicitly unavailable. Deterministic rich/unknown/hostile-field tests and full workspace CI passed at `0f9eb3b91924d31d30577efcd991155927a02fdb`, [exact-head CI #41805165769](https://github.com/ekkus93/blueroute/actions/runs/41805165769). **P11-005 stays OPEN** pending live authenticated topology/interface/route providers and transitions, plus full Ratatui integration; this does not validate Bluetooth or remote membership.

## P11-006 — TUI usability review

- [x] on-screen key hints (1–4, r, h, q in current line-oriented shell).
- [x] predictable back/quit (full-screen shell: Esc always closes the help overlay and never quits; q or Ctrl-C always quits, including from help; Tab/Shift-Tab and 1–4 move between views).
- [x] no mouse requirement (line-oriented keyboard navigation).

**Maintainer review (2026-12-11):** "how do I choose something here? I can only navigate to the different tabs": the read-only TUI gave no way to act on what it listed. Answered by the actions and device selection above; each view's footer now lists that view's keys first. The acceptance stays open until the maintainer has tried the new version.

**Acceptance**

- Primary actions are discoverable.

---

# P12 — Tauri desktop application


## P12-001 — Bootstrap Tauri desktop app

- [x] Tauri 2 (`apps/desktop/src-tauri`, `tauri` 2.12.5 / `tauri-build` 2.7.4, no plugins or commands registered, empty capability set, restrictive CSP). *(2026-12-13, CCR-R3-05: true at bootstrap; P12-002 later registered ten commands, each granted individually.)*
- [x] TypeScript frontend.

- [x] React preferred unless ADR changes it (React 19, Vite).
- [x] formatting/type-check/tests (prettier, `tsc`, vitest; Node 26.13.0 / npm 11.20.0 pinned).


**Acceptance**

- App builds on initial supported Debian baseline.

**Software complete (2026-11-07):** `apps/desktop/src-tauri` (Tauri 2.12.5, no plugins/commands, empty capability set, restrictive CSP) loads a Vite + React 19 + TypeScript frontend (`apps/desktop`, prettier/`tsc`/vitest). Node 26.13.0 and npm 11.20.0 are pinned in `.node-version`, `package.json` `engines` and CI; dependencies are exact-pinned and locked. Source `6f53ac9e0b7bd0f6d5d48fcf1d9af6bac5b6d188`, [exact-head CI #42408573995](https://github.com/ekkus93/blueroute/actions/runs/42408573995) **passed** (Rust job including the Tauri crate, plus the new Desktop frontend job). A local `npx tauri build --debug --no-bundle` produced the binary on Debian 13. **Not demonstrated:** a release/bundled `.deb` build, a clean-machine build, or the window actually rendering on a desktop session; Debian packaging of the desktop app remains gated on P12 completion (P15). The shell has no daemon access yet (P12-002) and is not a usable application.

## P12-002 — Implement Tauri-to-daemon bridge

**Code review (2026-11-13):** CR-F2: watcher recovery and stale labelling (`e283b4e`); CR-F6: effect-generation resource ownership in `useDaemon` (`25e6984`).

- [x] Rust backend uses `blueroute-client` (typed read-only bridge foundation, not yet a Tauri runtime).
- [x] narrow Tauri commands (`platform_check`, `overview`, `networks`, `devices` registered; each individually granted via the app manifest and default capability).
- [x] safe event forwarding (payload-free `daemon-signal` connected/changed/disconnected only; bounded 1s–30s reconnect backoff; capability grants listen/unlisten, never emit).
- [x] no arbitrary command execution (2026-11-07 audit: no Tauri plugins, no `std::process`/shell/fs use in desktop or `src-tauri`, exactly four app commands each granted individually *(2026-12-13, CCR-R3-05: now ten, still each granted individually)*, no `core:default`, no `withGlobalTauri`/dangerous config, restrictive CSP).

**Acceptance**

- Frontend renders live daemon state without direct system D-Bus access.

**Software partial (2026-11-07, signals and read-only UI):** `apps/desktop/src/watch.rs` forwards only payload-free `connected`/`changed`/`disconnected` signals (daemon event payloads are never sent to web content). The React UI (`useDaemon`, coalesced refresh on each signal) renders live typed snapshots in plain language: first-run readiness, the network and device lists with friendly reachability wording (for example \"Connected through another device\"), IDs only under collapsed \"Technical details\", and actionable messages for each daemon error. Create/join buttons are intentionally disabled with an explanatory note; there is no Internet-sharing UI. Source `799d01203fd1b5cf606675a9062d0159d96f95a1`, [exact-head CI #42412516220](https://github.com/ekkus93/blueroute/actions/runs/42412516220) **passed**; the debug binary was also started locally and ran without crashing. **All P12-002 subtasks are done, but the acceptance is not claimed:** the UI has not been observed rendering live daemon state in a visible window or against a running daemon, only through jsdom tests with a faked daemon. P12-002 stays OPEN pending that observation. No Bluetooth hardware acceptance is claimed.

**Software partial (2026-11-07; ten commands since, see the audit line above):** The Tauri 2 shell registers exactly four read-only commands (`platform_check`, `overview`, `networks`, `devices`), declared in `src-tauri/build.rs`'s app manifest and individually granted by `capabilities/default.json` (no plugins, shell, filesystem or opener access). Bridge types now have stable snake_case serde wire shapes, and the frontend has a typed `invoke` wrapper (`ui/src/daemon.ts`) with vitest coverage. Source `891e6cd8987dd623d57c4883607acbd2e995675d`, [exact-head CI #42409652334](https://github.com/ekkus93/blueroute/actions/runs/42409652334) **passed**. **P12-002 remains OPEN:** safe event forwarding, a final no-arbitrary-execution audit of the Tauri surface, and the acceptance (frontend rendering live daemon state in the running app) are not done; the commands were not exercised against a live daemon through the GUI. No Bluetooth hardware acceptance is claimed.

**Software partial (2026-11-04):** `apps/desktop/src/lib.rs` now contains a compiled, typed **read-only desktop daemon bridge** built on the shared version-gated `BlueRouteClient`: `overview`, `networks`, and `devices` queries return typed values and coarse errors without exposing raw D-Bus, arbitrary command dispatch, or privileged mutations to the future web frontend. The overview explicitly leaves authenticated remote-peer counts unknown and Internet sharing unavailable even when local health is good. Unit tests cover fail-closed UI claims and typed error classification. Workspace dependencies are locked and the full CI suite passed at `e22a5b090da375f92250692cd9a102ed268feba6`, [exact-head CI #41810282987](https://github.com/ekkus93/blueroute/actions/runs/41810282987). **P12-002 remains OPEN:** Tauri 2 app initialization, command registration, event forwarding, frontend integration, and Debian desktop acceptance have not been implemented or demonstrated. No Bluetooth hardware acceptance is claimed.

## P12-003 — Design visual/component system

- [x] typography/layout (CSS tokens for type scale, spacing, radius; one card per workflow section).
- [x] status indicators (`StatusBadge`: icon plus text for health and the client link; tone never carried by color alone).
- [x] controls/dialogs (`Button` primary/secondary/danger, default `type="button"`; a bordered confirmation panel for leave).
- [x] error/empty/loading states (`Notice` with `alert` for errors and `status` otherwise, `EmptyState`, `Loading` with `aria-busy`).
- [x] accessibility basics (decorative icons hidden from screen readers, labelled regions, visible focus, light and dark tokens).

**Software complete (2026-11-12):** `apps/desktop/ui/src/components.tsx` and `App.css` define the system and every current workflow uses it (get started, create, network and client link, leave, devices, diagnose). Every text/background token pair meets WCAG AA in both themes (computed minimum 5.26:1 light, 7.89:1 dark). Component tests cover the badge icon and text, notice roles, button defaults and variants, labelled cards, and empty versus loading; the 22 existing workflow tests pass unchanged. **Not done:** a look at the real Tauri window; the system is unit-tested, not visually reviewed.

**Redesign (2026-12-11):** The app moved to Material 3 at the maintainer's request. Google's `@material/web` components provide buttons, text fields, radios and dialogs; cards, chips, notices, lists and a snackbar use the Material color roles generated from one seed (`scripts/theme.mjs`, SchemeVibrant, plus harmonized success and warning). A navigation rail splits the app into Network, Devices, Diagnose and Settings, so no page holds everything. Creating, leaving and renaming each open a dialog that stays open with the reason on failure and confirms success with a snackbar. Light, dark and "match my system" themes are a local display preference. Screens carry labels, icons and status chips, not explanations: longer explanations sit behind a "?" button that opens a short popup (BlueRoute, joining, this computer, the connection limit). Every text/background pair checked meets WCAG AA (minimum 4.90:1 light, 5.17:1 dark). Checked in the real WebKitGTK window under the app's CSP; component and app tests (45) cover the same behavior as before plus navigation and theme.

**Acceptance**

- Main workflows use consistent components.

## P12-004 — Implement first-run/platform-check screen

- [x] explain BlueRoute plainly ("Get started" now says what BlueRoute does in one plain paragraph; tested, 2026-11-12).
- [x] detect missing/disabled Bluetooth (`adapter_missing_or_disabled` versus `adapter_unverified`, with actionable wording; tested since 2026-11-04/07).
- [x] detect unsupported required capabilities/runtime (PANU/NAP roles, network backend, daemon health; unknown treated as unsupported; tested).
- [x] offer appropriate create/join actions only when available (create is enabled only when hosting prerequisites were observed and is a real daemon mutation; join is shown disabled with the reason until the join gate opens).

**Acceptance**

- User sees actionable capability explanation, never “unsupported Chromebook” logic.

**Software partial UI (2026-11-07):** The \"Get started\" section renders `platform_check()` in plain language (each `PlatformIssue` has actionable wording; no model-specific logic). Create/join controls are shown disabled because no mutating commands exist yet. Covered by jsdom tests at `799d012` ([CI #42412516220](https://github.com/ekkus93/blueroute/actions/runs/42412516220)). **P12-004 remains OPEN:** actual create/join availability, live platform acceptance and a visible-window check are not done.

**Software partial (2026-11-04):** The typed desktop daemon bridge now exposes `platform_check()` backed by the version-checked local `DaemonStatus`. Its pure `PlatformCheck` model distinguishes missing/disabled versus unknown adapters, PANU versus NAP roles, the supported NetworkManager backend, and degraded/reconnecting/error daemon health; it computes separate create/join prerequisite states without treating unknown as supported. Production Join remains **disabled even when prerequisites are observed**, and Internet sharing remains hidden. Deterministic tests cover unknown, fully observed, unsupported and asymmetric PAN role cases. CI passed at `2b5d607fc41f043416ba040f2dbc63dc21810b0f`, [run #41815978661](https://github.com/ekkus93/blueroute/actions/runs/41815978661). **P12-004 remains OPEN**: Tauri/React first-run screen, UI integration, live platform acceptance and final action availability require implementation; this is a read-only model, not hardware evidence or permission to join.

## P12-005 — Implement create-network workflow

- [x] name/create/progress/success/error (form with trimmed, locally validated name; \"Creating…\" progress; confirmation; plain-language errors).

**Acceptance**

- Non-technical user creates working network on a capable Linux node without terminal commands.

**Software complete / acceptance OPEN (2026-11-07):** `create_network` is the single mutating Tauri command, individually granted in the capability and backed by `DesktopBridge::create_network`, which builds the fixed `CreateNetwork` daemon command; the daemon still enforces PolicyKit (the user may be prompted for a password). The form is enabled only when the platform check observed hosting prerequisites, and join/leave remain disabled. Source `0f73b18e35bbaf18690c6b8b2a752aed90378ba8`, [exact-head CI #42414350989](https://github.com/ekkus93/blueroute/actions/runs/42414350989) **passed**. **Not demonstrated:** a real create from the GUI against a running daemon with a PolicyKit prompt, or on Bluetooth hardware; the tests fake the daemon. Because acceptance requires that, P12-005 is **SOFTWARE COMPLETE / ACCEPTANCE (live daemon, hardware) DEFERRED**, not COMPLETE.

## P12-006 — Implement nearby-network join workflow

- [ ] discovery list.
- [ ] identity presentation.
- [ ] pairing/trust prompt.
- [ ] progress/actionable errors.

**Acceptance**

- Compatible Linux node joins entirely through GUI.

**BLOCKED (2026-11-07):** Not started. A GUI join needs a production `JoinNetwork`, which `CLAUDE.md` and the spec keep fail-closed until authenticated P6-004/P7 transport exists (advertisements, names and trust-only approvals are not authenticated membership). The Join button therefore stays disabled; a discovery list and trust prompt would present unauthenticated identities as joinable.

## P12-007 — Implement connected-network dashboard

- [x] friendly health (plain-language status, now a labelled badge).
- [x] device list/count (devices card; per-network device count).
- [x] “connected through another device” wording (routed reachability text).
- [x] leave (confirmed, PolicyKit-gated `leave_network`; refusal keeps the network shown).

**Reconciled 2026-11-12:** all four were implemented and tested by 2026-11-07 (see below) but never ticked. **Acceptance stays OPEN:** tracking real topology changes needs live multi-node data.

**Acceptance**

- Dashboard tracks topology changes accurately.

**Software partial (2026-11-07):** The dashboard now has \"Leave this network\" with a confirmation step, backed by a second individually granted Tauri mutation, `leave_network` (no arguments; the daemon enforces PolicyKit and cleans up only BlueRoute-owned resources). A refused leave shows the actionable reason and keeps the network shown. Health, device count and \"Connected through another device\" wording were already present. Source `011c8dee1e1cf9759f0788d26741dcc8d3ae580d`, [exact-head CI #42431795156](https://github.com/ekkus93/blueroute/actions/runs/42431795156) **passed**. **P12-007 remains OPEN:** the leave button is not demonstrated against a live daemon, and topology-change accuracy has no live check; the daemon-side leave behavior is covered by its own tests.

## P12-008 — Implement device/details UI

- [x] display name. (Each device's name as the daemon reports it; this computer's can be
  changed in Settings.)
- [x] online/offline/path. (2026-12-11: selecting a device opens its details: Online or Offline
  and how it is reached in plain words; routed is shown but not reported until multi-hop routing
  exists. No offline history: the protocol carries none.)
- [x] advanced capability/technical details. (2026-12-11: "Technical details" folds the device
  ID, and for this computer its key fingerprint, each with a copy button. For another computer it
  also shows the BlueRoute version and whether it reports a usable adapter and can start or join
  a network, from the Hello of its live authenticated session (local API 1.9), labelled
  "Reported by this device". A joined client now lists its host while that session is up.)

**Software partial (2026-11-12):** a host's device list now includes authenticated peers ("Connected directly", with the full NodeId under Technical details), from the daemon change above. Real display names, offline history and per-device capability details are not available: the control protocol carries none of them yet.

**Acceptance**

- Friendly and diagnostic data are visually separated.

## P12-009 — Implement settings UI

- [x] device name (2026-11-12: the daemon implements `SetDeviceName` with an owner-only `device-name-v1` store, loaded at startup and shown for the local node; Settings has a rename form, the CLI has `blueroute node set-name`; the NodeId never changes).
- [x] remembered networks (Settings lists every remembered network, read-only; "Your network" now shows only the one this computer is in).
- [ ] discovery/preferences (deferred: starting discovery has no visible effect until the app can list nearby networks, which waits on join).
- [x] advanced policy area (2026-11-12: a collapsed, read-only "Advanced" part of Settings shows how many computers may connect at once while this computer hosts, with its source in plain words, labelled as a setting rather than a measured Bluetooth limit; "not reported" when the daemon has no value. Changing it stays with the administrator's configuration.)
- [x] future Internet Sharing section hidden/disabled (absent: no Internet Sharing UI exists, and a test asserts Settings never mentions it).

**Software partial (2026-11-12):** `set_device_name` is a fourth individually granted Tauri mutation (CLAUDE.md updated); the daemon still enforces PolicyKit. The daemon's command dispatch moved into a bus-free `execute` method so commands can be unit-tested; new tests cover a rename persisting and changing only the label (same NodeId), a daemon without a name store refusing, and the client-link dispatch. UI tests cover rename, unchanged or empty names being blocked, a refused rename and remembered-network scoping. **Acceptance** (display-name change does not alter identity) is shown in software; not checked in a real window or against a live daemon.

**Acceptance**

- Display-name change does not alter identity.

## P12-010 — Implement friendly diagnostics UI

- [x] “Diagnose a Problem” (the desktop section; findings only for conditions the daemon reported).
- [x] Bluetooth off/missing (`adapter_missing_or_disabled`).
- [x] required PAN capability unavailable (PANU or NAP unsupported).
- [x] daemon/backend unavailable (service unavailable, version mismatch and an unsupported network manager).
- [x] permission denied (PolicyKit denial).
- [x] peer unreachable (devices reported unreachable are named).
- [x] address conflict (2026-11-12: the daemon returns the typed `org.blueroute.Error.AddressConflict` for create/join and the desktop shows plain-language guidance; tested from daemon to UI).
- [x] stale/reconnecting state (reconnecting health and a lost service link; since 2026-11-12 also a joined client's link that gave up or needs attention).
- [ ] routed peer unavailable.
- [ ] driver/firmware quirks.

**Reconciled 2026-11-12:** the ticked items were implemented and tested on 2026-11-07 (see below) but never ticked. Routed-peer loss and driver/firmware quirks stay open: the app cannot observe them, so they appear only as general tips. The address-clash tip now describes the overlap the daemon actually detects.

**Acceptance**

- Common UI errors point to useful guidance.

**Software partial (2026-11-07):** A \"Diagnose a problem\" section (`ui/src/diagnose.ts`) turns the typed snapshot into guidance: Bluetooth off or missing, missing PAN capability, unsupported network manager, service unavailable, permission denied, version mismatch, reconnecting or degraded service, still-checking state and unreachable peers. Findings appear only for conditions the daemon reported. Address conflicts, routed-peer loss and driver/firmware quirks cannot be observed yet, so they are general tips under \"Other things to try\", not detected findings. Source `0d1518e738e8db90914829cc0dce022cb5d8b08c`, [exact-head CI #42431172553](https://github.com/ekkus93/blueroute/actions/runs/42431172553) **passed**. **P12-010 remains OPEN:** those three need daemon-side signals, and no live-window check was done.

## P12-011 — Desktop accessibility pass

- [x] keyboard navigation. The app is built from Material 3 web components (`@material/web` 2.5.0: buttons, icon buttons, text field, radio, dialog, progress, ripple, list and list item), which bring their own keyboard handling, and native `<button>`s in the navigation rail. Lists are `md-list` with `md-list-item` rows; a device row is a button row: Tab reaches the list, the arrow keys move between rows, and Enter or Space opens the details dialog (checked with real key presses in Chromium on 2026-12-13; the unit tests check the row type and `aria-haspopup`). The library announces these rows as list items, not buttons, and names them by their text. Create and rename are labelled forms that submit from the keyboard (tested). No action is pointer-only. The keyboard behaviour inside the Material components comes from the library and is still to be checked in the real Tauri window, with the screen reader, under the open acceptance below. *(Reworded 2026-12-13 at the maintainer's request. The 2026-11 text, "only native buttons, inputs and forms in document order; no custom widgets or pointer-only actions", described the app before the 2026-12-11 Material 3 redesign; CCR-R3-05 flagged it. The hand-built list row was replaced by `md-list-item` the same day.)*
- [x] focus states (`:focus-visible` outline on a dedicated focus token in both themes).
- [x] semantic labels (labelled card regions, labelled forms and lists, alerts versus polite status, decorative icons hidden).
- [x] contrast (2026-11-12: every text/background token pair computed at WCAG AA or better in light and dark; minimum 5.26:1).
- [x] reduced motion where relevant (no animation; `prefers-reduced-motion` disables any).

**Acceptance stays OPEN:** join is not available, and keyboard operation has not been checked in the real Tauri window with a screen reader. *(2026-12-13: the live pass to run is the [keyboard and screen-reader checklist](P12-011-LIVE-ACCESSIBILITY-CHECKLIST.md).)*

**Acceptance**

- Primary create/join/leave workflow is keyboard operable.

**Software partial (2026-11-07):** Create is a labelled native form that submits from the keyboard (tested), `:focus-visible` outlines are set, sections have headings and landmark labels, and `prefers-reduced-motion` is honored (the UI has no animation). Secondary text opacity was raised for contrast. Source `0d1518e738e8db90914829cc0dce022cb5d8b08c`, [exact-head CI #42431172553](https://github.com/ekkus93/blueroute/actions/runs/42431172553) **passed**. **P12-011 remains OPEN:** join and leave do not exist yet, contrast has not been measured with a tool, and no screen-reader or live keyboard pass was done.

## P12-012 — Desktop end-to-end tests

- [x] fake/test daemon (2026-11-12: `apps/desktop/tests/bridge_end_to_end.rs` runs the real `DesktopBridge` and `BlueRouteClient` against a scripted fake daemon on a private D-Bus; CI runs it under `dbus-run-session`).
- [ ] create/join (create covered end to end: the trimmed name reaches the daemon and invalid names never leave the bridge; join waits on the join gate).
- [x] capability-limited states (adapter off: the adapter issue is reported, create is blocked, join and Internet Sharing stay off, no remote peer count is invented).
- [x] reconnect/error states (typed PolicyKit denial, unsupported and operational refusals map to their desktop errors, a wrong-kind reply is never shown as data, and a vanished daemon reads as unavailable; the UI's own reconnect banner and refresh are covered by the jsdom tests).

The test also checks the bridge only ever sends its fixed commands. The UI and bridge are still tested separately: no test drives the real Tauri window.

**Acceptance**

- UI regressions are testable without physical Bluetooth for every run.

---

# P13 — Reliability, reconciliation, diagnostics hardening

## P13-001 — Central desired-vs-observed reconciliation loop

- [x] startup reconciliation re-enumerates powered BlueZ adapters before restoring hosted NAP state.
- [x] startup reconciliation re-queries NetworkManager devices, owned addresses and active interface-scoped IPv4 prefixes.
- [x] compare durable local-host membership with observed backend state before restoring.
- [x] bound startup corrective work to the deterministic host bridge/address/NAP/advertisement plan and preserve rollback behavior.
- [x] keep one long-running desired-vs-observed loop for BlueZ, NetworkManager, interface/address/route changes while the daemon stays up.

**Routes join the loop (software, 2026-12-14):** every running host check now also compares the routes the network wants (`desired_host_routes`: none for a single star) with the routes on BlueRoute-owned NetworkManager profiles, plans with `plan_linux_route_reconciliation` and removes this network's unwanted routes (`reconcile_host_routes`, `apps/daemon/src/single_star.rs`). Routes of other networks and on unowned profiles are never touched; an owned route sharing a destination with one of them, or one that fails validation, fails the check instead of being guessed at; a failed removal fails the check and the next pass retries. The check never adds routes: P8 must add them through the P8-005 executor, which sees the whole kernel table. A route added to the owned profile is noticed by the existing profile signal. Six deterministic tests (`single_star::tests::host_routes`). Not yet run on the rig: no route has been added by hand to a hosting machine's profile to watch it go. Joined clients' PANU profiles are not checked for routes.

**Event-driven host check (software, 2026-12-11):** a `blueroute-host-changes` thread subscribes (`blueroute_linux::HostChanges`, on a bus connection of its own) to BlueZ's and NetworkManager's names changing owner, NetworkManager's profile, device, IP4Config and active-connection signals, and BlueZ adapter property, appear and remove signals; remote-device and scan signals and other senders are filtered out. Each burst (gathered for `HOST_CHANGE_SETTLE`, 1 s) wakes the runtime worker, which runs the same probe and `reconcile_running` as the 15-second tick; a failed subscription is retried with a growing wait (1 s to 60 s) while the timer still covers. Tests: `watch_host_changes` (one check per burst, ends with the subscription) and the private-bus `host_changes` test against stand-in BlueZ and NetworkManager, which fails if the scan filter is removed. **Rig (the rig host H hosting, daemon built from the change, 2026-12-11):** powering the adapter off and on moved health to Degraded and back to Healthy 1.2 s after each change (the timer alone could take 15 s). Restarting BlueZ dropped the NAP and advertisement and the host was repaired 0.9 s after BlueZ returned, 9 s after the previous check, so 6 s before the timer was due; one advertisement was active again. In 30 idle seconds no signal that counts arrived, the watcher thread used no measurable CPU, and the daemon used 1.8 to 1.9 % hosting idle against 1.7 % for the previous build (most of it the control worker, unchanged here). Wired link and Wi-Fi stayed up. **Still open for this box:** routes only (a single star applies none; P8 must join this loop). *(2026-12-14: routes joined the loop; see the box above.)*

**Running host check (software, 2026-11-12):** the 15-second runtime worker now also calls `NetworkOperations::reconcile_running` on every tick. For a persisted `Host` it re-asserts the runtime from observation, not remembered success: it compares the BlueZ and NetworkManager unique bus names recorded at host start with the live ones (`host_repairs_after_restart`), and checks that the owned address is still present. A changed BlueZ owner means BlueZ dropped the NAP and advertisement, so they are registered again on a freshly selected powered adapter; a changed NetworkManager owner or a missing address re-ensures the owned bridge and address (idempotent, owned only). With no active runtime (a failed start or restore) it retries the start, so a failed startup restore is now retried live. A service that is gone is an error. Health follows the latest check rather than the startup result, and logs record only repairs, new failures and recoveries. Joined clients, hosts in transition and nodes in no network are skipped. **Still open for this box:** routes (a single star applies none yet; P8) and adapter swaps while BlueZ keeps running (P13-004).

**Software partial (2026-10-15):** P6-009 adds an ownership-aware startup reconciliation pass with deterministic re-observation and fail-closed collision handling. This is not yet the central continuous loop; service-owner change events, route reconciliation and live adapter reset handling remain open.

**Software partial (2026-11-03):** The production daemon now owns a 15-second read-only `SystemCapabilityProbe` monitor on a separate thread (`apps/daemon/src/runtime_health.rs`) and publishes live BlueZ, NetworkManager and adapter availability changes to the shared D-Bus status/diagnostics health. Unknown probe results degrade health; a failed startup host restoration cannot be masked as healthy merely when services return. The monitor is shutdown-aware, emits transition-only structured logs, and has deterministic loss/recovery, shared-status and unchanged-state tests. Source `a81dd131`, formatting correction `ec6c5029`; [exact-head CI #41706036131](https://github.com/ekkus93/blueroute/actions/runs/41706036131) passed. **This is observation/health reporting only**: no live service-owner subscription, controlled PAN/route restoration, continuous owner-scoped reconciliation or physical reset/restart acceptance. Keep P13-001/002/003 open.

**Software partial (2026-11-03, live capability/adapter refresh):** The same daemon-owned 15-second monitor now refreshes locally probed `NodeCapabilities` and `SystemDiagnosticMetadata` (powered adapter inventory, adapter replacement, BlueZ/NetworkManager versions and availability) alongside health, instead of retaining stale startup values. An entirely failed probe clears public capability and system observations to unknown rather than presenting cached success. Updates preserve durable membership, trust and existing PAN ownership; status and diagnostics use the same underlying D-Bus service state. A follow-up fixes concurrent health/adapter snapshot generation mixing with a consistently ordered two-lock snapshot and a concurrent updater test. Sources `3d92be35`, `d20405ae`, `9805538a`, `152542d1`, `f518d2ac`; [exact-head CI #41738880491](https://github.com/ekkus93/blueroute/actions/runs/41738880491) **passed** (format, check, Clippy, Rust tests, integration and packaging). **Still open:** the backend's active NAP/PANU role/capability re-selection, actual owner-change subscriptions and resource/route reconciliation, authenticated peer observations, daemon-restart/fault-injection and physical adapter acceptance. This is reporting, **not** proof of networking recovery; keep P13-001/002/003/004 and P13-008 open.

**C-01 and C-02 (2026-12-12):** the running host repair keeps its repair pending until a real
cleanup succeeds, and health stays Degraded until the hosting state is complete. A committed host
leave is finished, never restored, by the tick, a repeated leave or startup, and startup reads the
current network again after it (`6151bd1`). Rig: adapter repair at `8512c66`
([record](BR-RIG-EVIDENCE-2026-12-12.md#c-01-advertisement-repair-after-the-adapter-goes-away-br-03-test-4-ccr-qualify-02-passed)); installed restart that finishes a closure on `6151bd1`
([record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-qualify-04-installed-package-checks-on-the-client-machine-c-2026-12-12)). The long-running loop box stays open.

**Acceptance**

- Recovery does not depend on remembered success of prior calls.

## P13-002 — Handle BlueZ restart

- [x] detect disappearance (the runtime worker sees no BlueZ owner; the host check fails and health degrades).
- [x] health transition (Degraded while BlueZ is gone or re-registration fails; back to Healthy after a successful repair).
- [x] re-enumerate/reconcile (on a new BlueZ owner: a powered adapter is selected again and the NAP and advertisement are registered again; tested as a pure owner decision and through `reconcile_running`).

**SOFTWARE COMPLETE / HARDWARE DEFERRED (2026-11-12, host side):** see the P13-001 note. Not run against a real `bluetoothd` restart; joined clients recover through the P6-010 reconnector when their session ends. *(2026-12-13, CCR-R3-05: superseded in part. On 2026-12-11 a real `bluetooth.service` restart on the rig host was repaired in 15.5 s without a BlueRoute restart; second-device rediscovery is still unrecorded. See [the tracker](HARDWARE_ACCEPTANCE_BACKLOG.md).)*

**Acceptance**

- BlueZ restart does not require BlueRoute restart.

## P13-003 — Handle NetworkManager restart

- [x] detect disappearance (no NetworkManager owner: the host check fails and health degrades).
- [x] preserve desired state (durable membership and the active runtime record are never cleared by the check).
- [x] reconcile after return (a new NetworkManager owner, or a missing owned address, re-ensures the owned bridge and address idempotently).

**SOFTWARE COMPLETE / HARDWARE DEFERRED (2026-11-12, host side):** see the P13-001 note. Not run against a real NetworkManager restart.

**Acceptance**

- No duplicate/stale route accumulation.

## P13-004 — Handle Bluetooth adapter reset/change

- [x] power off/on. (2026-12-11, one adapter pair: a client waits for a powered adapter and
  reconnects by itself; a host keeps its NAP and advertisement; see
  [join evidence 2026-12-11](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md).)
- [x] adapter disappearance/reappearance. (2026-12-11, simulated by unbinding the USB driver: the
  client reconnects by itself; the host re-registers its NAP and advertisement, RIG-26.)
- [x] multiple adapters if present. (2026-12-14, software only: see the note below.)
- [x] capability refresh if active adapter changes.
  (2026-12-12 closeout review: if the adapter's object path disappears, e.g. hci0 replaced by
  hci1, the running host repair stops at the old advertisement or NAP check before choosing an
  adapter and repeats that every pass, so it never moves to the new adapter. Return on the same path
  works (RIG-26). See [the review](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-closeout-01-independent-review-2026-12-12-at-0af93b9).)
  Fixed in software (2026-12-13): the backend checks BlueZ's adapter list before stopping the
  advertisement or the NAP. If the adapter is gone, BlueZ dropped both with it, so only
  BlueRoute's local advertisement object and NAP record are cleared. The repair treats a missing
  adapter as replaced and registers on the adapter it selects now. A host leave on a vanished
  adapter also completes instead of staying pending. Tests: `a_replaced_adapter_moves_the_host_to_the_new_one`,
  `an_unreadable_adapter_fails_the_pass_without_moving_the_host`, the private-bus scenario
  `scenario_an_advertisement_on_a_removed_adapter_stops_locally_and_moves` and
  `a_nap_on_a_removed_adapter_is_forgotten_without_asking_bluez`; each fails without its change.
  Still open: a real adapter change to a second adapter on the rig, and the capability refresh
  itself.
  *(2026-12-14: the capability refresh is done in software; see below.)*

**Multiple adapters and capability refresh (software, 2026-12-14):** each `BluetoothAdapter` now
records whether BlueZ offers `NetworkServer1` and `LEAdvertisingManager1` on that adapter's own
object (both are listed on the adapter on this machine and on the rig). A host starts on, or moves
to, the first adapter by object path that is powered and offers both (`select_hosting_adapter`);
a powered adapter missing either is passed over, and none able to host fails as
`CapabilityUnavailable`, distinct from `AdapterDisabled`. The `nap` capability is judged the same
way per adapter (`hosting_capability`) instead of from any BlueZ object, is read again on every
probe (each 15 s tick and each adapter appear, remove or property signal), and is unknown when the
adapters cannot be read. A joined client already searches every powered adapter. Tests:
`the_hosting_adapter_is_the_first_that_can_host`,
`adapters_record_their_own_nap_server_and_le_advertising`,
`hosting_capability_follows_the_adapter_that_can_host`. **Not hardware tested:** no machine with
two adapters has been used, so moving between two real adapters stays open (P16-006); one
adapter's result says nothing about others.

**C-01 rig check (2026-12-12, `8512c66`)** ([record](BR-RIG-EVIDENCE-2026-12-12.md#c-01-advertisement-repair-after-the-adapter-goes-away-br-03-test-4-ccr-qualify-02-passed)): after the host's adapter was unbound
and rebound, the running host repaired its NAP and advertisement in about 2 s without a restart,
and the other computer rediscovered and joined it. Not repeated on the later candidate `6151bd1`.
The repair path's later changes (`bfd3800`, `fc324c3`) are a refactor of the health check and
tests, and the candidate's private-bus repair test covers them (CCR-VALIDATE).
Repeated on `b227d5e` (2026-12-13), after the P13-004 change to the stop calls, three times:
repaired 1.5 to 2 s after the rebind with no restart, then rediscovery, a 5 s join, ping and
host close ([evidence](BR-RIG-EVIDENCE-2026-12-12.md#adapter-repair-on-b227d5e-and-p6-012-with-the-other-controller-scanning-2026-12-13)). Same adapter path; a different adapter is still untested.

**Acceptance**

- UI reports degradation/recovery correctly.

## P13-005 — Handle suspend/resume

- [x] detect sleep/resume if needed. (2026-12-11: logind's `PrepareForSleep(false)`, matched to
  logind's own name; tested against a stand-in logind on a private bus.)
- [x] avoid retry storms. (A resume runs one host check and restarts only a client reconnect
  that gave up; that reconnect is the existing bounded backoff.)
- [ ] reconcile on resume. (Software done: the host check runs at once and a given-up client
  reconnect restarts. Stays open until a real suspend/resume is observed on a suspend-capable
  machine; the rig cannot be suspended.)

**Acceptance**

- Tested suspend-capable platforms return to recoverable state.

## P13-006 — Add bounded retry/backoff

- [x] classify transient transport errors separately from permanent authentication/protocol/configuration failures.
- [x] bounded per-peer exponential backoff with retry exhaustion and no parallel attempts.
- [x] reset only after authenticated success or explicit cancellation; close pending sockets before retry.


**Software partial (2026-10-15):** `ErrorKind::is_retryable_transport_failure` and `PendingHandshakeSockets::failed_with_kind` now retire permanent failures without retry and schedule transient transport failures through the bounded per-peer scheduler. Existing scheduler tests cover exhaustion, peer isolation, deadlines, clock regression and retry reset policy. The real authenticated session manager is not wired into daemon runtime yet, so overall P13-006 acceptance remains open with P7-003/P7-004 integration.

**Acceptance**

- Unreachable/unsupported peers do not busy-loop CPU/logs.

## P13-007 — Add structured journald logging

- [x] emit one-line JSON request records with stable component/event/operation/outcome/failure-class fields; systemd captures daemon stderr in journald.
- [x] use a process-local opaque request correlation ID and omit peer-controlled labels, addresses, payloads, credentials and key material.
- [x] log success/failure outcomes for every decoded daemon API request, including authorization failures.
- [x] cover malformed payload logging and ensure request payloads are absent from structured records.

**Software partial (2026-10-15):** The daemon API emits structured JSON logs with opaque correlation IDs and coarse typed failure classes. It intentionally excludes user/peer payloads and secret diagnostics. Detailed error diagnostics remain in the D-Bus response and CLI; richer safe diagnostic codes and adapter lifecycle events are still needed for full acceptance.

**Acceptance**

- Failed join can be diagnosed without leaking secrets.

## P13-008 — Add diagnostic snapshot model

- [x] daemon/kernel and BlueZ/NetworkManager versions plus adapter inventory and capability facts in one API 1.1 snapshot.
- [x] authenticated peers, interfaces/addresses, routes and topology (model fields are present as unavailable until a live observation provider exists).

**Live fields (software, 2026-12-14):** `GetDiagnostics` now fills `topology` from the live authenticated control sessions (the nodes `ListNodes` lists, one `Active`/`Healthy` link from this computer to each peer; `control_session_topology`, `apps/daemon/src/lib.rs`), reports `routes` as the empty BlueRoute route table of a single star, and reports a joined client's PANU interface with its live owned addresses as well as the host's bridge (`diagnostic_client_interfaces`, `apps/daemon/src/single_star.rs`). Unknown stays `None`: no control worker means no topology; on a client an unreadable store or unreachable NetworkManager leaves interfaces unknown. `observed_peers` stays `None` because discovery is not authenticated. The CLI and TUI already render these fields; the desktop app lists the same `NodeSummary` nodes through `ListNodes` and has no topology view (P19-003). Tests: `diagnostics_topology_follows_live_authenticated_sessions`, `diagnostics_topology_is_unknown_without_a_control_worker`, `diagnostic_interfaces_cover_a_joined_client_and_nothing_else`. Not yet seen on the rig; the client path is behind the closed join gate.
- [x] bounded recent API failures with timestamp, operation and coarse failure class.

**Software partial (2026-10-15):** `DiagnosticSnapshot` is the shared CLI/API model. Startup capability metadata and the last 16 daemon API failures are populated; unavailable live interface, route, peer and topology observations are represented as `None`, not fabricated empty results. This task remains open until one live Linux observation provider fills those fields and front ends consume them.

**Acceptance**

- CLI/TUI/GUI consume one representation.

## P13-009 — Add support bundle export

- [x] optional post-v1 if needed. (2026-12-11: `blueroute diagnostics export [PATH]`, and in the
  desktop app Diagnose → Support bundle → Save to Downloads. Both use
  `blueroute_client::support_bundle`, so they write the same redacted file.)
- [x] redact secrets. (The daemon API returns no private keys or secret-store contents; IDs and
  their 8-digit prefixes, key fingerprints, Bluetooth/MAC addresses in any form and display names
  become stable placeholders, including inside free text. Checked on a live host and a joined
  client: no real identifier left.)
- [x] user review/warning. (The CLI, and the desktop app's "?" next to Support bundle, say what
  the file holds and to read it before sharing; the file is owner-only and never overwrites an
  existing one.)

**Acceptance**

- Redaction tests cover all known secret fields.

---

# P14 — Security and threat model

## P14-001 — Write formal threat model

**COMPLETE — document only:** [P14-001-THREAT-MODEL.md](P14-001-THREAT-MODEL.md) inventories attacker classes, protected assets, trust boundaries, T01–T15 concrete threats, existing versus pending mitigations, residual risk, authenticated-session authorization order and negative-test/release criteria. P14-002..006 and P7 TLS remain open.

Cover:

- untrusted nearby Bluetooth devices;
- paired-but-not-member devices;
- malicious member;
- spoofed/replayed/malformed control messages;
- privilege escalation through daemon APIs;
- hostile metadata/display names;
- route injection;
- future malicious gateway.

**Acceptance**

- Threats, assumptions, mitigations, residual risk documented.

## P14-002 — Harden local D-Bus authorization

- [x] allowed callers: root alone may own the system-bus service name; local callers may send requests but do not gain mutation authority.
- [x] read/write policy: read-only commands bypass PolicyKit, every mutation has an exhaustive explicit action mapping.
- [x] denied-access tests confirm unauthorized create/join/leave/trust do not dispatch; missing PolicyKit fails closed.
- [x] normal-user D-Bus client tests run under an isolated session bus.

**SOFTWARE COMPLETE (2026-10-15):** The existing policy and implementation were re-audited after adding leave. `authorization_is_read_only_by_default_and_polkit_gates_mutations` passes under `dbus-run-session`; D-Bus service/client and CLI typed-error broker tests also pass there. This does not replace distro package installation or manual desktop-agent acceptance.

**Acceptance**

- Arbitrary local process cannot perform unprotected privileged changes.

## P14-003 — Harden inter-node authentication

- [x] TLS peer identity, NodeId, NetworkId, certificate fingerprint and exporter-bound Hello/HelloAck are tied to one verified control session.
- [x] activation and inbound session processing require durable same-network peer approval and matching enrolled key pin.
- [x] current wire protocol accepts no route/topology/membership mutations; forged extensions fail strict decoding, including when batched after a valid heartbeat. *(Revised 2026-12-14, P9-004 T5a: the wire now also carries origin-signed `link_state` and `member_vouch` records, which are facts verified by the receiver, not mutations; every route, membership and gateway command name is still refused, including batched after a valid heartbeat, by `tests/remote_route_denial.rs`.)*
- [x] wire verified sessions into the live daemon/PAN transport and complete the independent user key-enrollment ceremony. (2026-12-13: the packaged daemon always runs the host's pinned inbound worker; the joiner's session is wired but its gate stays closed outside hardware-test builds. The ceremony is the typed-key comparison of the 2026-11-12 maintainer decision, accepted as complete by the maintainer on 2026-12-13. The wire still carries no route, topology or membership messages.)

**Software partial (2026-10-15):** TLS 1.3 mutual-certificate verification, NodeId/NetworkId binding, exporter-bound Hello, durable pin/membership checks, revocation checks and strict route-command denial are implemented in tested primitives. These are not wired to live daemon PAN sockets, and no independent key-enrollment UX is enabled. Route/topology control remains deny-by-absence. P14-003 remains open.

**Acceptance**

- Non-member cannot inject accepted routing/topology updates.

## P14-004 — Validate peer-controlled fields

- [x] complete lengths/characters/ranges/bounds review for the current Hello/control envelope metadata; unimplemented route/topology fields remain rejected as unsupported.
- [x] prevent C0/C1 control sequences, terminal ESC and common Unicode bidirectional-override/isolate characters in shared `DisplayName` (including deserialized peer labels); preserve printable multilingual names.
- [x] unsupported-message behavior across fully integrated authenticated daemon transport. (2026-12-13: both sides are covered. The host's running worker rejects an extra message type over an authenticated session (`control_worker.rs`, `running_worker_rejects_authenticated_replay_scope_and_handshake_frames`). On the joining side, `approved_transport.rs` `a_joiner_rejects_an_unsupported_message_from_the_authenticated_host` runs the real outbound entry point over loopback mutual TLS 1.3 and the exporter-bound Hello: the joiner accepts a valid Heartbeat, then rejects a `route_update` from the host, ends the session and frees its registry slot; 30 of 30 repeated runs passed. A valid frame batched with an unsupported one is rejected whole.)

**Software partial:** `crates/blueroute-core/src/id.rs` input checks and negative tests passed exact-head [CI 38467939586](https://github.com/ekkus93/blueroute/actions/runs/38467939586) at `939935e`. Further reject leading/trailing raw control characters *before* trimming and Unicode line/paragraph separators, preserving printable multilingual names; committed at `acc9686c`, corrected in `43b4f697`, and qualified by [CI 38606590270](https://github.com/ekkus93/blueroute/actions/runs/38606590270) at `19472acc`. Control Hello metadata now has boundary regressions for software-version character/length limits, 32 direct neighbors, and canonical IPv4 segments. Remaining peer-field review and authenticated daemon transport integration are open.

**Software partial (updated 2026-11-02):** The running daemon's **inbound** NAP control worker now consumes the strict bounded decoder over pinned mutual TLS 1.3 and exporter-bound Hello; deterministic malformed-frame, replay, wrong-scope, unknown-message, split-frame and two-peer isolation regressions show rejected sessions do not crash the worker or poison unrelated peers. The P14-004 unsupported-message checkbox remains open for fully integrated **outbound PANU** transport and broader end-to-end acceptance. These localhost fixtures use synthetic enrollment and do not prove physical Bluetooth behavior.

**Acceptance**

- Fuzz/property tests cover parser/domain conversion. *(Met 2026-12-14.)*

**Generated messages (software, 2026-12-14):** byte-level mutation almost always breaks the JSON syntax, so it rarely reached the conversion of Hello facts into domain types. `control_generated_messages.rs` starts from fully populated valid envelopes of all five message types and changes the JSON tree: values replaced by any type, numbers pushed to edges (with zero given its own share), hostile strings, keys removed or added, lists shortened, duplicated or grown with distinct IDs. 16,384 seeded cases (about 2,200 accepted, about 900 of them Hello or HelloAck) plus a sweep of every field against every edge value (about 12,600 cases). Properties: decoding never panics; anything decoded meets the domain rules, checked by an independent copy of them rather than the decoder's own check, and encodes and decodes back to the same message. Sabotage check: disabling any one of 12 decoder rules (link quality, battery, neighbour count, self and duplicate neighbours, ceiling, sequence, challenge, session ID, version length, IPv4 segment, control version) makes the tests fail. A separate hand-picked edge test pins the same rules.

## P14-005 — Verify shell-free privileged path

- [x] audit production code; document the sole fixed-argument `bluetoothd --version` probe in `docs/P14-005-SHELL-FREE-AUDIT.md`.
- [x] keep acceptance subprocess scripts isolated under `scripts/`; they use argument vectors with shell execution disabled and are not used by the privileged daemon path.

**Acceptance**

- Peer/user strings cannot become shell fragments.

## P14-006 — Security review persistence

- [x] permissions/ownership under the packaged systemd state-directory boundary.
- [x] symlink/path handling for final persisted file paths; parent-path protection assumptions are documented.
- [x] atomic writes and first-identity directory-entry durability.
- [x] corruption recovery fails closed without silently resetting identity or trust.

**Software review (2026-10-15):** See [P14-006-PERSISTENCE-REVIEW.md](P14-006-PERSISTENCE-REVIEW.md). Node identity creation now synchronizes its parent directory after syncing the new identity file. Identity and membership stores have explicit symlink regressions that verify the target remains untouched. Linux persistence tests pass; no CI or hardware claim is made for these local changes.

**Acceptance**

- Sensitive state is protected under documented local threat model.

---

# P15 — Packaging and installation

## P15-001 — Define Debian package contents

- [x] define daemon/CLI/TUI/desktop artifact paths and gate the empty TUI/desktop shells from release installation until functional.
- [x] define systemd unit path and ownership.
- [x] define D-Bus policy/service path and ownership.
- [x] define PolicyKit action path and ownership.
- [x] document reserved desktop metadata/icon paths and their P12 implementation dependency.

**COMPLETE (manifest):** [P15-001-PACKAGE-MANIFEST.md](P15-001-PACKAGE-MANIFEST.md) defines package contents, runtime dependencies, persistent state behavior and the reproducibility boundary. The manifest is not a built-package claim.

**Acceptance**

- Manifest documented and reproducible.

## P15-002 — Build Debian package


- [x] automated locked release build in `packaging/debian/build-package.sh`.
- [x] declare and validate runtime dependencies.
- [x] install binaries and service policy into standard Debian locations; verify exact package file list against P15-001.

**Acceptance**


- Package installs on clean supported Debian baseline on more than one compatible computer model when available.

**SOFTWARE BUILD COMPLETE / HARDWARE DEFERRED:** `packaging/debian/build-package.sh` produced `target/debian/blueroute_0.1.0_amd64.deb` and verified the extracted file list and dependency fields. Clean Debian install and multi-model qualification remain outstanding.


## P15-003 — First-install service behavior

- [x] enable/start the system daemon after installation using Debian systemd helpers.
- [x] fresh startup reconciles only persisted membership; an empty first-install state does not create/share a network.
- [ ] GUI detects daemon and capability state.

**TUI and desktop packaged (2026-11-12):** `blueroute` now also installs `/usr/bin/blueroute-tui`, and a separate `blueroute-desktop` package (maintainer decision: keep WebKitGTK off daemon-only machines) installs the app, its validated launcher and icon. It depends on `blueroute (= version)` and on libraries computed by `dpkg-shlibdeps`; the build checks the binary embeds the frontend it just built, and both packages' file lists and root modes. Both packages also had their staging root fixed from 0700 to 0755. The upgrade test still passes. **This box stays open:** the app detects the daemon and capabilities in tests, but nobody has opened the installed app on a real desktop.

**Acceptance**

- Installation alone exposes no Bluetooth network or Internet uplink.

**IN PROGRESS:** package `postinst` enables and starts the service. The daemon creates its local identity and reports capabilities on startup; it does not create a network when no membership exists. Package installation itself has not been exercised on a clean Debian machine, and GUI detection awaits the functional P12 application.

## P15-004 — Upgrade test

- [x] older fixture (a package numbered 0.0.1 built from the same files stands in for an older release, which does not exist yet; the *state* is genuinely older: schema-v2 membership from before host/client roles).
- [x] create state (real formats and file names: `node-id` and a v2 `memberships-v1` with one hosted and one remembered network, owner-only).
- [x] upgrade (a real `dpkg` upgrade in an isolated root; the service is restarted, never stopped; the state files are byte-identical afterwards).
- [x] verify migration/service (the new build's `state_check` example loads the state as the daemon does at startup: same NodeId, the hosted network migrated to `host` and the remembered one to no role, the file rewritten as v3; a second load is a no-op; after remove it still loads; purge deletes it).

**Software complete (2026-11-12):** `packaging/debian/test-package-upgrade.sh` now takes the `state_check` binary and CI builds and passes it. The earlier version wrote placeholder text under a file name the daemon does not use (`membership`), so it never touched real state. **Still open:** an upgrade between two real releases on an installed system with systemd.

**Acceptance**

- Supported upgrade preserves identity/membership.

## P15-005 — Uninstall cleanup test

- [x] stop service on package removal.
- [x] remove/disable package-owned service and policy files through dpkg and the systemd helper.
- [ ] verify no active routes/NAT/firewall state.
- [x] define retained/purged user data: retain `/var/lib/blueroute` on remove; delete it only on explicit purge.

**Acceptance**

- Uninstall leaves no active BlueRoute networking configuration.

**POLICY IMPLEMENTED / ACCEPTANCE OPEN:** `prerm` stops the service and `postrm` masks it on removal (unmasked again by a reinstall; QA-A-01, 2026-11-17). Dpkg removes installed service, D-Bus and PolicyKit files. Ordinary removal retains durable identity/membership; explicit purge deletes `/var/lib/blueroute`. An installed-system check for active owned routes and runtime networking remains. *(2026-12-13, CCF-CLOSEOUT-03: that check also covers the removal helper with a host leave pending, which the follow-up exercised only in an isolated dpkg root; see the [hardware backlog](HARDWARE_ACCEPTANCE_BACKLOG.md#deferred-physical-test-queue).)*

## P15-006 — Define future distribution packaging boundary

- [x] identify Debian-specific packaging vs core runtime assumptions.
- [x] keep package scripts under `packaging/`, outside core crates.
- [x] document what another distribution would need to provide in `docs/P15-006-PACKAGING-BOUNDARY.md`.

**Acceptance**

- Adding another distribution does not require redesigning BlueRoute domain crates.

---

# P16 — Platform and hardware acceptance

**HARDWARE DEFERRED (2026-10-13):** This phase validates product claims across compatible Linux systems. Dell Chromebook 3100 is one test family, not the support definition. Keep required physical checkboxes open until versioned evidence is collected. P16-007 simulated policy checks may be software-qualified independently but do not substitute for device evidence. Track every physical gate in `docs/HARDWARE_ACCEPTANCE_BACKLOG.md`.

## P16-001 — Two-node clean-install acceptance

From clean supported Linux/Debian installs:

- [ ] install packages.
- [ ] create network on node A via GUI.
- [ ] discover/join on node B via GUI.
- [ ] verify TCP/UDP/IP.
- [ ] close GUIs.
- [ ] verify network persists.

**Acceptance**

- No terminal networking commands are needed in normal workflow.

## P16-002 — Multi-client single-star acceptance

- [ ] add clients up to documented capability ceiling.
- [ ] concurrent traffic.
- [ ] leave/rejoin.
- [ ] verify UI state.

**Acceptance**

- Stable at documented **test-platform-specific** count.

## P16-003 — Routed topology acceptance

- [ ] at least two PAN segments.
- [ ] cross-segment traffic.
- [ ] route diagnostics.
- [ ] hop performance.

**Acceptance**

- Multi-hop claim has physical hardware evidence.

## P16-004 — Failure/recovery acceptance

- [ ] range loss.
- [ ] hub shutdown.
- [ ] daemon restart.
- [ ] BlueZ restart.
- [ ] NetworkManager restart.
- [ ] adapter reset.
- [ ] suspend/resume where applicable.

**Acceptance**

- Expected behavior/results recorded; recoverable cases require no manual route/interface cleanup.

## P16-005 — Resource-use acceptance

- [ ] idle/active CPU.
- [ ] memory.
- [ ] scanning impact.
- [ ] sustained transfer impact.

**Acceptance**

- Results are documented per test platform and hotspots tracked.

## P16-006 — Heterogeneous-node acceptance

- [ ] Build a BlueRoute network using at least two different Linux computer/Bluetooth-controller classes.
- [ ] Verify capability exchange.
- [ ] Verify client/hub role selection respects differences.
- [ ] Verify normal traffic.

**Acceptance**

- No Dell/Chromebook-specific assumption is required for interoperability.

## P16-007 — Client-only capability acceptance

- [ ] Simulate or use a node unable/unwilling to act as NAP.
- [ ] Verify it can still join as PANU when supported.
- [ ] Verify topology never assigns prohibited role.

**Acceptance**

- Partial capability is handled as policy, not whole-device rejection when participation is possible.

---

# P17 — Documentation and v1 release readiness

## P17-001 — User guide

- [x] install (current Debian development-package path and release limitations documented).
- [ ] create/join/leave (host create/leave documented; production join and graphical workflow still unavailable).

**Docs pass (2026-11-12):** `USER_GUIDE.md` now describes the full-screen read-only TUI (superseded for create, leave, retry and rename by the 2026-12-11 maintainer decision in [P11-003](#p11-003--implement-networks-screen); admitting or removing a peer key stays a shell command), the desktop app (create, leave, reconnect, rename, diagnose), out-of-band key confirmation on both sides (`peer set-join-host`, `peer enroll`), `network link`/`reconnect`, `node set-name`, leave after a failed restore, and the host's self-repair after service restarts. The join part of this box stays open: joining is disabled in every packaged build.
- [x] device status (available local-only CLI views and interpretation documented).
- [x] common recovery (read-only checks and safe escalation documented).
- [x] explain compatibility requirements without requiring PAN knowledge.

**SOFTWARE PARTIAL (2026-11-01):** [USER_GUIDE.md](USER_GUIDE.md) covers the Debian development-package onboarding path, current CLI create/discovery/host-leave steps, local-only status, recovery, and capability-based compatibility. It explicitly states that production join, independently verified peer-key enrollment and desktop/TUI workflows are not available. Keep the lifecycle checkbox and task open until real authenticated join and the user-facing workflow exist.

**Acceptance**

- Guide does not imply Chromebook-specific product scope.

## P17-002 — Administrator/CLI guide

- [x] commands/JSON (current CLI commands and stable JSON mode are documented in `docs/ADMINISTRATOR.md`).
- [x] logs/diagnostics (systemd journal and available daemon/capability diagnostics are documented; detailed runtime state remains unavailable).
- [ ] topology diagnostics (not exposed yet).

**Docs pass (2026-11-12):** `ADMINISTRATOR.md` now lists every current command (including `peer enroll`, `peer set-join-host`, `network link`/`reconnect`, `node set-name`), the exit codes, the structured log events an administrator will look for, and how a join-capable test rig is built and recognized. Topology diagnostics are still not exposed.
- [x] local capabilities and their evidence sources are documented; remote capability exchange is not integrated.

**Software partial (2026-10-15):** `docs/ADMINISTRATOR.md` documents current commands, JSON, service logs, capability output, and implementation limits. The admin acceptance criterion remains open until live topology and detailed link diagnostics are available.

**Acceptance**

- Admin can diagnose failed/unsupported link without source code.

The acceptance criterion remains open until live topology and detailed link diagnostics are exposed.

## P17-003 — Architecture documentation pass

**Code review (2026-11-13):** CR-F7: current-state summaries reconciled with the code (2026-11-13); see the superseded-summaries note under the status date.

- [x] update `SPEC.md` to distinguish product goals from implemented and incomplete behavior.
- [x] include current implementation and target architecture diagrams.
- [x] add `docs/ADR-INDEX.md`.
- [x] document daemon/API/backend boundaries and current integration limits.

**Drift fix (2026-11-12):** SPEC's "current implementation" section and diagram had drifted materially. They still called the TUI and desktop placeholders and said there was no listener, session runtime, reconnect loop or enrollment interface. They now match the code: host listener with policy ceiling, the closed join path and the `experimental-join` rig build, client reconnection, typed enrollment on both sides, the running host check, and the actual front ends, with every remaining limit stated.

**Acceptance**

- No known material architecture drift.

## P17-004 — Troubleshooting guide

Cover:

- Bluetooth disabled/missing;
- adapter lacks required role/capability;
- pairing failure;
- BlueZ unavailable;
- NetworkManager unavailable;
- permission denied;
- peer unreachable;
- address conflict;
- stale/reconnecting state;
- routed peer unavailable;

- driver/firmware quirks.

**Software partial (2026-10-15):** `docs/TROUBLESHOOTING.md` covers each listed failure class with current diagnostics and recovery boundaries. The CLI now links typed runtime error categories to this guidance, but TUI/desktop integration and authenticated routed-peer states remain unimplemented.

**Typed address-conflict error (2026-11-12, API 1.6):** create and join now fail with `org.blueroute.Error.AddressConflict`. The client classifies it by exact name only, the CLI keeps exit 1 but reports `kind: address_conflict` with specific advice and a link here, and the desktop and TUI explain it in plain words. Along the way: zbus's `DBusError` derive would have sent every wrapped standard error as the generic `org.freedesktop.zbus.Error`, so the daemon's error type implements `DBusError` by hand. The authorization bus test, which only checked error *text* and could not have caught that, now asserts exact error names; a deliberate regression was confirmed to fail it.

**Docs pass (2026-11-12):** `TROUBLESHOOTING.md` now explains the host's self-repair after BlueZ or NetworkManager restarts and the log events to check, what each joined-client link state means and what to do, and why a host refuses a joining computer (no enrolled key, or the client limit reached).

**CLI guidance acceptance slice (2026-11-03):** Human-readable CLI failures now provide category-appropriate next steps and links to troubleshooting or administrator guidance; JSON errors include a help URL and preserve typed exit status on stderr. Direct process tests confirm the no-daemon and invalid-usage JSON contract; typed category mapping and hostile quoted error messages have deterministic unit tests. Source `17484d423c98a56bc1b39c690b2ccd913c4f3e01`; [exact-head CI #41743681295](https://github.com/ekkus93/blueroute/actions/runs/41743681295) **passed**. **P17-004 remains OPEN** until TUI/desktop error navigation and end-to-end authenticated link diagnostics are implemented.

**Acceptance**

- Common UI errors point to useful guidance.

## P17-005 — Define v1 support matrix

- [ ] tested Linux distributions.
- [ ] kernel baselines.
- [ ] BlueZ baselines.
- [ ] network backend/version.
- [ ] tested Bluetooth controllers and representative computer models.
- [ ] observed role/peer limitations.
- [ ] known quirks.
- [ ] distinguish tested from expected-compatible configurations.

**Acceptance**

- Support is described by Linux/runtime/capability requirements, with model names used only as test evidence.

## P17-006 — v1 release gate

**Code review (2026-11-13):** CR-F5: uninstall removes this installation's owned networking or fails visibly (`0b0beab`); installed-system qualification open.

**Final physical gate is not waived:** Prepare software release candidates, docs, package automation and draft support matrix now, but do not mark v1 ready or advertise real multi-hop/heterogeneous support until required P16 testing is complete.

- [ ] CI green.
- [ ] physical acceptance green.
- [ ] heterogeneous-node acceptance green for broad portability claim.
- [ ] security review complete for enabled features.
- [ ] docs/support matrix current.
- [ ] package clean-install/upgrade/uninstall green. *(2026-12-13, CCF-CLOSEOUT-03: includes the
  follow-up's installed older-package downgrade with a host leave on disk, which was simulated but
  not run on an installed system; see the [hardware backlog](HARDWARE_ACCEPTANCE_BACKLOG.md#deferred-physical-test-queue).)*
- [ ] no Internet sharing unless P18 complete.

**Acceptance**

- Release checklist records exact commit/build and tested platform identifiers.

---

# P18 — Future Internet gateway support

**Post-core-product. Do not let this block the initial BlueRoute LAN.**

## P18-001 — Implement external connectivity detector

- [ ] distinguish link from verified Internet reachability.
- [ ] observe uplink changes.
- [ ] do not hard-code Wi-Fi as only uplink type.

**Acceptance**

- Daemon can report external connectivity without offering it to peers.

## P18-002 — Implement gateway opt-in policy

- [ ] share/do-not-share setting.
- [ ] default off.
- [ ] persist explicit preference.
- [ ] clear current state.

**Acceptance**

- Having Internet never automatically enables sharing.

## P18-003 — Extend control plane with gateway advertisement

- [ ] availability.
- [ ] willingness.
- [ ] metric/preference.
- [ ] freshness/withdrawal.

**Acceptance**

- Advertisements are authenticated member messages.

## P18-004 — Implement gateway route selection

- [ ] default-route candidates.
- [ ] path cost/preference.
- [ ] withdrawal/failure.

**Acceptance**

- Core tests cover zero/one/multiple gateways.

## P18-005 — Implement IPv4 forwarding/NAT backend

- [ ] choose NetworkManager shared mode or explicit nftables based on topology evidence.
- [ ] forwarding.
- [ ] NAT/masquerade.
- [ ] scoped firewall rules.
- [ ] cleanup.

**Acceptance**

- Direct client reaches Internet through opted-in gateway.
- Disable removes gateway-owned state.

## P18-006 — Implement DNS behavior

- [ ] DNS source/forwarding.
- [ ] gateway change.
- [ ] stale DNS cleanup.

**Acceptance**

- Client resolves names and uses gateway Internet.

## P18-007 — Prove routed-client Internet access

```text
client -> routing node -> gateway -> Internet
```

- [ ] multi-hop default route.
- [ ] TCP/UDP/DNS.
- [ ] performance measurement.

**Acceptance**

- Client not directly attached to gateway reaches Internet.

## P18-008 — Implement gateway failover

- [ ] two approved gateways.
- [ ] preference.
- [ ] failure detection.
- [ ] withdrawal/re-route.
- [ ] loop prevention.

**Acceptance**

- Physical test demonstrates bounded failover.

## P18-009 — Add desktop Internet Sharing UI

- [ ] simple opt-in.
- [ ] explain shared connection.
- [ ] show provider on clients.
- [ ] unavailable/failover states.
- [ ] low-level details only in advanced view.

**Acceptance**


- Non-technical user can enable/disable and understand state.

## P18-010 — Internet gateway security review

- [ ] firewall exposure.
- [ ] malicious clients/gateways.
- [ ] DNS trust.

- [ ] route injection.
- [ ] accidental uplink exposure.

**Acceptance**


- Threat model updated before production gateway release.

---

# P19 — Optional advanced work

## P19-001 — IPv6/ULA support

- [ ] per-network ULA prefix.
- [ ] per-segment prefixes.
- [ ] routed IPv6.
- [ ] evaluate IPv6 Internet gateway separately.

## P19-002 — Invitation code / QR enrollment

- [ ] secure invitation representation.
- [ ] desktop QR workflow where possible.
- [ ] expiry/revocation.

## P19-003 — Topology visualization

- [ ] advanced GUI graph.
- [ ] direct/routed links.
- [ ] health/path visualization.

## P19-004 — Battery-aware topology policy

- [ ] AC/battery detection where available.
- [ ] prefer powered nodes when useful.
- [ ] anti-flap behavior.

## P19-005 — Implement/evaluate non-NetworkManager Linux backend

- [ ] systemd-networkd or direct netlink option.
- [ ] implement behind P4 backend boundary.
- [ ] run common backend contract tests.

**Acceptance**

- Core/topology/front ends require no changes for alternate backend.

## P19-006 — Additional Linux distribution support

- [ ] define support criteria.
- [ ] packaging/service integration.
- [ ] run capability and network acceptance matrix.

## P19-007 — Remote management API

- [ ] only with concrete use case.
- [ ] independent authentication/security design.
- [ ] never expose local privileged D-Bus directly over network.

## P19-008 — Multiple Bluetooth adapter policy

- [ ] enumerate multiple local adapters.
- [ ] choose/prefer adapter by capability/policy.
- [ ] evaluate whether multiple radios may be used concurrently.

## P19-009 — Hardware capability database/cache

- [ ] Evaluate whether measured local capabilities should be cached.
- [ ] Never substitute model-name lookup for runtime validation where validation is possible.
- [ ] Version/invalidate cached evidence when kernel/firmware/BlueZ changes.

---

# Cross-cutting acceptance checklist

For every networking feature:

- [ ] Is the operation idempotent?
- [ ] Does failure preserve enough state for reconciliation?
- [ ] Does cleanup remove only BlueRoute-owned state?
- [ ] Is behavior testable without hardware where possible?
- [ ] Is physical evidence recorded where hardware behavior matters?
- [ ] Are hardware differences represented as capabilities rather than model-specific branches?
- [ ] Are errors typed and useful in diagnostics?
- [ ] Are secrets absent from logs?
- [ ] Do CLI/TUI/desktop consume the same daemon state?
- [ ] Does the change preserve network-backend abstraction?
- [ ] Does the change preserve future Internet-gateway separation?
- [ ] Does the default GUI avoid unnecessary networking jargon?

# Current dependency-first execution order

**Effective October 13, 2026.** Keep P0–P19 identifiers stable; completed tasks stay completed, and hardware acceptance remains open. Before each task, reconcile exact current `master`, existing PRs/branches and software evidence using Ralph Bridge exclusively; do not use the default GitHub tool. Do not create a branch/PR per task.

1. **Reconcile TODO and evidence:** P6-004 partial, P6-005 complete, P6-006 software changes reconciled to master at `eca4a3b`, P1 and later hardware requirements deferred. Do not redo completed P4/P5/P6 hardware work.
2. **P6-006 software portion:** The acceptance tooling from PR #41 is already on master at `eca4a3b`; its fixtures and runbook match master. PR #41 remains open but is 254 commits behind and conflicts with newer master changes, including the UDP sender-isolation fix. Do not merge the stale branch over master. Physical ping/SSH/TCP/UDP/DNS/cleanup checks remain deferred, not passed.
3. **P7-001 → P7-002 → P7-003 → P7-004:** Choose authenticated control transport, frame/freshness scheme, verified peer/capability handshake and session lifecycle. Unit, integration, malicious-peer and lifecycle tests are mandatory.
4. **P7-005 and early P14-001/P14-003:** Fuzz/property-test control parser; establish the inter-node threat/authorization model before accepting remote route/topology changes.
5. **P6-004:** Complete production PANU, IPv4, authenticated session, durable membership and reverse-order rollback. Mocked and simulated software acceptance now; real two-node join deferred.
6. **P6-008 → P6-009 → P6-010:** Leave, daemon restart reconciliation and link-loss recovery with deterministic fault injection. Defer physical range/adapter restart tests.
7. **P10-001/002/004/005/006, then P10-003:** Build daemon-backed CLI status, diagnostics, trust and stable exits early; finish lifecycle commands when daemon capabilities exist.
8. **P6-007:** Multi-client IP/capacity policy and concurrent simulated peers; physical controller client ceiling deferred.
9. **P8-001..P8-005, P8-008/009, software portions of P8-006/007:** Routed topologies, distribution/reconciliation and two-hop namespace/veth IP traffic; physical Bluetooth multi-hop traffic deferred.
10. **P9-001..P9-006:** Automatic topology planning and simulated failover; real radio hub-loss acceptance deferred.
11. **P11 → P12:** Ratatui TUI and Tauri 2 desktop using common daemon API; add frontend lint/type/e2e tests (also reconcile P0-003/P0-004).
12. **P13 → P14 → P15:** Reliability, security review, package build/install/upgrade/uninstall automation; capture remaining cross-machine hardware needs in backlog.
13. **P17-001..P17-005:** Documentation and provisional support matrix separating historical physical evidence, simulations and untested claims.
14. **Later, when hardware is available:** Revisit P1 characterization, remaining P6/P7/P8/P9/P13/P15 physical acceptance, and **P16-001..P16-007**. Test exact builds on representative systems; fix regressions and requalify.
15. **P17-006:** Release gate *after* the required physical and security evidence passes; no premature v1/general-availability claim.
16. **P18/P19:** Optional enhancements after v1 unless explicitly reprioritized.

**Policy:** After passing relevant software gates, mark the work **SOFTWARE COMPLETE / HARDWARE DEFERRED** when applicable and continue. Never close a task whose stated physical acceptance has not actually been demonstrated.

# Definition of first useful milestone

**Important:** A *software-ready candidate* (all implementation, mocks, network namespaces, CI green) is not the first useful physical milestone. The following still requires actual two-device Bluetooth PAN behavior and remains open until the hardware backlog is qualified.

The first useful milestone is a reliable daemon-managed two-node PAN in which:

- both nodes are compatible Linux systems;
- one can provide NAP and the other PANU according to discovered/tested capability;
- one creates a BlueRoute network;
- the other joins through the daemon API;
- IPv4 is automatic;
- ordinary TCP/UDP works;
- Wi-Fi is not carrying the acceptance traffic;
- no manual `bluetoothctl`, `nmcli`, `ip addr`, or `ip route` command is needed after installation;
- daemon restart reconciles the connection;
- CLI diagnostics explain platform capabilities and resulting state.

Dell Chromebook 3100 systems can satisfy this milestone as the first physical test pair, but the milestone must not introduce Chromebook-specific domain logic.

# Definition of v1 local-network complete

Local-network v1 is complete when:

- single-star workflow is reliable;
- routed interconnected-star networking has physical evidence;
- topology recovery is documented/tested;
- capability-aware role selection works;
- daemon, CLI, TUI, and Tauri use the same API;
- non-technical users can create/join/leave from desktop;
- Debian packaging/service behavior is validated;
- threat model and privilege boundaries are reviewed;
- support matrix describes Linux/runtime/capability requirements rather than one computer model;
- at least one heterogeneous hardware combination has been tested before broad portability claims;
- Internet sharing remains off/absent unless P18 is complete.
