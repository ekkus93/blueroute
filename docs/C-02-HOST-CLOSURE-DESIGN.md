# C-02-01: Transactional host closure design

**Decision (2026-12-12):** the maintainer accepted option A with the recommended answers to
every question below; they are recorded in
[the remediation TODO](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md#maintainer-decisions-2026-12-12).
A later decision the same day settled package removal (D3): removal finishes a pending closure's
cleanup for the network the closing record names ([CR-F5](CR-F5-REMOVAL-CLEANUP.md)).

**Amendment (2026-12-13, CCR-R1):** the role write that A3 relies on (§3.11) was best effort and
came after the commit, so a failed write or a crash between the two left an older daemon able to
restore the host. The [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md) moves that write before
the commit, checks it, adds a preparation record so a failure before the commit can be rolled
back, and defines recovery for every durable state. It is selected; implementation is pending.
The text below is unchanged.

**Later status (2026-12-13, CCR-R3-05):** the CCR-R1 amendment is implemented (CCR-R1-02 to -06),
with the crash and fault matrix and the older-reader runs in CCR-R1-07 and -08. The governing
order is [SPEC.md](SPEC.md) invariant 14, not §3 below.

**Amendment (2026-12-13, CCR-R2):** the notification wording below ("notified count", "nothing
told", "everything told is true") is proposal text. The accepted vocabulary is in
[CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md). The announcement is best effort and a completed
write is not receipt; the protocol has no acknowledgement. No outcome of a leave may be read as
proof that clients were told.

Status: DECIDED 2026-12-12 (option A, above) and implemented (`d1544f6`, `8512c66`, later fixes in
the remediation register). It was written as a proposal for maintainer decision (CLOSE-02); the text
below is kept as proposed. Task: C-02-01 in
[CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md).
Requirements: CLOSE-01 through CLOSE-07 in
[CODE_REVIEW_CONSOLIDATED_REMEDIATION_SPEC.md](CODE_REVIEW_CONSOLIDATED_REMEDIATION_SPEC.md).
Original work: P7-006, P6-008, P6-009 in [TODO.md](TODO.md).

Line numbers refer to the tree at commit af56171 plus untracked docs. Other agents are editing
code, so re-check them before use.

## 1. Confirmed current behaviour

### 1.1 Sequence

`Command::LeaveNetwork` in `apps/daemon/src/lib.rs:473-509`:

1. `lib.rs:476-478` cancels the client reconnector (irrelevant for a host).
2. `lib.rs:481-484` tries `join_network_operations.leave_joined()`. For a host it returns
   `false`, so the host path runs (`lib.rs:485`).
3. `lib.rs:487-488` calls `peers.announce_network_closed(NETWORK_CLOSED_WAIT)`
   (`NETWORK_CLOSED_WAIT` = 3 s, `lib.rs:140`). A timeout only prints a message
   (`lib.rs:489-492`); the leave goes on.
4. `lib.rs:494-497` calls `network_operations()?.leave_network().await` and returns any error to
   the caller with `?`. Nothing is undone: the announcement cannot be recalled.
5. Only on success: `update_current_network(None)` (`lib.rs:499`, `lib.rs:855-862`),
   `reconnector.cleared()`, `Ack`.

`announce_network_closed` (`control_worker.rs:118-133`) returns at once when `hosted()` is empty.
Otherwise it bumps `close_requested` (`control_worker.rs:100-105`) and polls every 20 ms until the
worker sets `close_done`, or withdraws the ticket at the deadline.

The worker (`control_worker.rs:420-430`) checks `pending_close()` at the top of every loop
iteration, calls `send_network_closed` (`control_worker.rs:392-398`, 500 ms write budget per
session, `control_worker.rs:49`), which sends the terminal frame and then `sessions.clear()`. So
every authenticated session is sent `NetworkClosed` and dropped, whatever happens next. The ticket
carries no network, listener generation or session set.

The client side is a one-way latch:

- `outbound_control.rs:600-608` maps the frame to `host_closed_network()`.
- `control_supervisor.rs:142-144` maps that error to `SupervisedState::HostClosed`.
- `client_link.rs:418-429` stops the supervisor, sets
  `NeedsAttention { HOST_CLOSED_NETWORK_REASON }` and returns `None`, which ends the
  reconnect run. Nothing ever redials, except an explicit `RetryClientReconnect` or a daemon
  restart (a restart re-reads durable membership and starts a fresh reconnect run).

The host's durable leave is `SingleStarNetworkOperations::leave_network`
(`single_star.rs:1100-1155`):

1. `TransitionGuard::claim(&self.creating)` (`:1102`; guard at `:1632-1653`).
2. Load registry, find the current network, require `Host` role (`:1103-1115`).
3. Derive `bridge_name` and `local_star_address` (`:1116-1117`).
4. `runtime.stop_host` (`:1119-1121`; Linux impl `:769-820`, partial cleanup `:1549-1600`).
5. Transition membership `Member -> Leaving -> NotMember`, clear role and peer member flags
   (`:1123-1139`).
6. `store.save` (`:1141`). On error it calls `runtime.start_host` to restore hosting
   (`:1142`), returning either the persistence error, or a persistence error with a
   "restoration also failed" diagnostic (`:1144-1151`).

### 1.2 Failure points after the announcement, and where each leaves host and clients

Clients are in the same place in every row: terminal `NeedsAttention` ("the host closed this
network"), no redial, still `Member`. The host column differs.

| # | Failure (file:line) | Host afterwards |
| --- | --- | --- |
| F1 | `network_operations()` is `None` (`lib.rs:676-682`, used at `:494`) | Hosting untouched; membership untouched. |
| F2 | A create or other transition holds `creating` (`single_star.rs:1102`) | Hosting untouched. The announcement already ran, because it sits outside the guard. |
| F3 | Registry load fails, more than one active network, or membership missing (`:1103-1113`) | Hosting untouched. |
| F4 | `require_host_role` refuses (`:1115`, `:1415-1429`), for a client record or unknown role that was not handled by `leave_joined` | Untouched. |
| F5 | `bridge_name` / `local_star_address` fail (`:1116-1117`) | Untouched. |
| F6 | `stop_host` ownership refusal: active runtime belongs to another network or has a mismatched bridge or address (`:784-795`) | Untouched. |
| F7 | `stop_host` runtime teardown fails (`:804`, `cleanup_active_host` `:1549-1600`). The advertisement and NAP may already be stopped; the active slot is kept (`:806-818` is skipped) | Membership still `Host` and `Member`. The run loop's `reconcile_running` (every 15 s, `runtime_health.rs:146`; `single_star.rs` `reconcile_running`) sees a host and calls `reassert_host`, which re-registers the NAP. Hosting is restored automatically, with new clients able to join, while old clients stay latched. |
| F8 | `stop_host` with no active runtime: `remove_owned_network_state` fails (`:799-801`) | Same as F7. |
| F9 | `store.save` fails after a successful teardown (`:1141`) and `start_host` restores (`:1142-1143`) | Host runs again, durable membership says Host. Clients stay latched. This is the primary contradiction in the spec. |
| F10 | `store.save` fails and `start_host` also fails (`:1144-1151`) | Runtime gone, durable membership still `Member` and `Host`, no durable record that a leave was intended. The next restart or `reconcile_running` tries to restore it. Clients latched. Public state is an error return only; there is no durable or visible partial-failure state. |
| F11 | `update_current_network(None)` fails on a poisoned status lock (`lib.rs:499`, `:855-862`) | Durable leave done; error returned; in-memory mirror stale. Rare. |
| F12 | Caller cancellation. The D-Bus request future can be dropped during the 3 s wait. The ticket is only withdrawn on the timeout path (`control_worker.rs:123-127`), not on drop | A pending ticket can then terminate whichever sessions exist when the worker next looks, including a later network's. The worker looks every iteration, so the window is short, but it is not scoped (CLOSE-04). |
| F13 | Daemon killed between announcement and the end of `store.save` | Restart restores hosting from durable membership (`reconcile_on_startup`, `single_star.rs:1159-1180`, `main.rs:218`). Clients latched until the user retries or restarts them. |

Additional gaps seen while tracing:

- Between the announcement and `stop_host` the listener stays up (the worker only drops it when
  durable membership stops matching, `control_worker.rs:476-507`, `:651-660`). A client that
  connects in that window is admitted after the announcement and never told. It is dropped later
  when the NAP stops.
- With many clients, 500 ms per session can exceed the 3 s wait. The ticket is then withdrawn
  while the worker is mid-loop; the worker still finishes and clears all sessions, but the
  caller has already moved on. Clients later in the list may not be reached.
- The durable store cannot represent an intent. `membership_store.rs:21-24` and `:466`, `:495`
  reject `Leaving` ("a restart must recover a stable fact rather than resume an in-flight
  operation"). `current_network` (`single_star.rs:1399-1412`) counts only `Member`.

Confirmed: the review finding C-02 is accurate. F6 to F10, and F13, strand clients while the
host keeps or regains hosting. F2 to F5 are cheap to eliminate. The stranded state never repairs
itself: `ClientReconnector` has no timer or probe in `HostClosed` (`client_link.rs:418-429`).

### 1.3 Existing facts any design can use

- The transition mutex `creating` already serialises create, leave, startup reconcile and
  `reconcile_running` inside `SingleStarNetworkOperations` (`single_star.rs:889-891`, `:1102`,
  `:1159`, `reconcile_running` uses `claim` and backs off).
- `stop_host` already supports retry and also the "no retained runtime" path that removes only
  resources carrying this network's ownership metadata (`:776-801`, P6-008). Repeated `Leave`
  after a failure is already idempotent at that layer.
- `NetworkClosed` already carries the network in its envelope (`ControlEnvelope.network`,
  `control.rs:172`), so a client can scope it.
- v3 membership files: `Member` with role `host`, `client` or `none` (unknown), and
  `not-member` (`membership_store.rs:15`, `:460-500`). A `Member` with unknown role is refused
  by every restore path (`require_host_role`).
- A second durable record already exists as a pattern: `pending-join-v1` (`pending_join.rs`).

## 2. Candidate designs

All three keep the P7-006 delivery property: `NetworkClosed` is sent while the PAN link is up
(CLOSE-02 rules out simply moving the send after teardown).

### Design A: durable closing intent first (commit before announce), roll forward only

Define the commit point as the successful durable write of a closing intent for network N. After
that point the host never goes back.

Sequence, all inside one `creating` transition owned by the network-operations layer (the
announcement moves out of `lib.rs` into a hook injected into `SingleStarNetworkOperations`):

1. Prepare (read only, can fail, host untouched, no announcement): claim the transition; load the
   registry; resolve current network and `Host` role; derive bridge and address; check that the
   retained runtime, if any, matches (the F6 checks, moved out of `stop_host` into a
   `prepare_stop_host`), or, with no retained runtime, observe that the owned NetworkManager
   state can be addressed. Any failure returns a typed error. Clients are untouched and keep
   normal behaviour.
2. Commit: durably write the closing intent (network, host role, epoch). If the write fails,
   return `PersistenceError`; nothing has been announced or torn down.
3. Announce: `request_network_closed(network, epoch)`, bounded at 3 s overall and 500 ms per
   session. The worker stops admitting new handshakes for N once the request is seen. Outcome
   (notified count, missed count) is informational only.
4. Teardown: `stop_host`.
5. Finalise: save membership as `NotMember`, then clear the intent.
6. Failure after step 2 never starts the host again. It leaves the intent in place, returns the
   typed outcome "closing, cleanup incomplete" (section 3.9), and the node finishes cleanup in the
   background (the 15 s maintenance loop and every restart) and on a repeated Leave.

Why the commit goes before the announcement: only a step that cannot be undone may be announced
as final. Teardown cannot be made atomic with notification, so the host first makes the decision
irreversible and recoverable, then tells clients, then does the work.

Where to store the intent (decision D2):

- A1 (recommended): a small sidecar record `closing-host-v1` beside `pending-join-v1`, same
  secret-file store pattern, keyed by NetworkId. No change to the v3 membership schema. Written
  before membership changes, cleared after membership is saved. A crash between the two leaves
  an intent with a still-`Member` record, which startup resolves by finishing the closure.
- A2: membership format v4 with a durable `closing` state. One atomic file, but older daemons
  refuse a future schema (`membership_store.rs:183-188`) so a downgrade stops starting at all, and
  migration plus interrupted-migration tests are needed (CLOSE-03).
- A3: A1 plus, optionally, setting the membership role to unknown (`Member`, role `none`) in the
  same transaction. Every existing restore path already refuses an unknown role, so even an older
  daemon will not restart the host. This costs a second write and a "role none" ambiguity the new
  code resolves by reading the sidecar.

`current_network` must keep returning the network until step 5, because the control worker drops
the listener and all sessions when durable membership stops matching (`control_worker.rs:651-660`)
and that would race the announcement. So closing state is read from the sidecar through one helper
(`closing_network()`), consulted by `reconcile_on_startup`, `reconcile_running`, `create_network`,
listener admission and the status snapshot.

Cost: it changes the meaning of a leave that fails after the commit. It is no longer "failed, host
still up"; it is "closing accepted, cleanup pending". That needs a typed outcome and visible state
(sections 3.9, 3.10). A user who changes their mind after commit cannot cancel; they can only
create or join again after cleanup finishes.

### Design B: reversible closing, clients recover on their own

The host keeps today's order (announce, then teardown). `NetworkClosed` is redefined as
"closing". A client that receives it sets a visible `NeedsAttention` state, but keeps a slow,
bounded probe: for example one dial per 60 s for 30 minutes (the current ordinary budget), then
`GaveUp`. If the host has actually restored hosting, the next probe authenticates and the state
returns to `Established`. No new frame is needed. A variant adds a `NetworkReopened` frame, but
the host cannot send it to a client that has no session, so it adds nothing over probing.

Properties:

- No host persistence change. Host failure cases F1 to F13 all resolve by clients re-finding the
  host, within the probe period.
- Needs a threat model and spec change: T16 and SPEC.md section on the control plane say the
  client "stops reconnecting"; P7-006 rig evidence is "no reconnect attempt".
- A closed network is probed for up to the budget by every client, the old 30 minute behaviour
  that P7-006 was written to avoid. Each probe is a Bluetooth PAN connect attempt (adapter
  load). The visible reason is correct only until the first probe; a restored host still shows
  "closed" for up to one probe interval.
- Does not satisfy CLOSE-01's second sentence for restart cases: a client that rebooted stays
  fine, but a host that crashed after announce and restarts as a host is only found by probing.
- Host durable state remains ambiguous after F10 (no intent, public state is only an error).
  CLOSE-03's "durable intent and public partial-failure state" for a failed restoration is not
  met.
- Mixed versions: old clients treat the frame as an unknown message and end the session, then
  redial under the old policy. New clients with an old host never see the frame. Behaviour is
  consistent but the improvement applies only to new clients.

### Design C: check-first plus an in-memory latch (no durable intent)

Do every check that can fail before announcing (the Design A prepare step), announce, then run
teardown and save with restoration removed: on a post-announce failure keep the in-memory
latch "closing N" which suppresses `reassert_host`, listener admission and create, and retry
teardown and save in the background.

- Eliminates F1 to F6 and F9 (no restore after a failed save).
- Fails CLOSE-03's "prevent a restart from restoring a host whose closure has already been
  committed" because the latch is in memory. After a crash (F13) or a restart after F7/F8/F10 the
  host is restored while its clients are latched. It also gives no durable or restart-visible
  partial state for F10.
- Useful only as a stepping stone or as the cheap half of A (its prepare step is part of A).
  Not recommended on its own.

## 3. How each design covers the required areas

A = durable intent first. B = reversible closing. C = checks first plus latch.

### 3.1 Preparation

- A: explicit read-only prepare phase before commit (section 2). All F1 to F6 failures are
  pre-commit and invisible to clients. Move the F6 ownership and mismatch checks out of
  `stop_host` into a `prepare` method so they run before the intent is written; they run again
  inside `stop_host` as defence in depth.
- B: none needed; failures are tolerated afterwards.
- C: same prepare phase as A.

### 3.2 Durable outcome

- A: the intent record is the committed decision; the final `NotMember` save is the completed
  decision. Clients' terminal state agrees with the intent, never with a restored host.
- B: no durable outcome change; the host may restore.
- C: none.

### 3.3 Notification

- A: after commit, bounded, best effort, inside the transition. Three distinct facts are reported
  separately (CLOSE-05): "closure committed" (durable), "notification attempted for k of n
  sessions" (worker result), "cleanup complete" (membership saved). A timeout, write error or
  vanished peer does not change the committed outcome.
- B: unchanged except the client meaning.
- C: unchanged.

### 3.4 Teardown

- A: `stop_host` as today, no restore. F6 should not fail here any more because it failed in
  prepare; a late ownership refusal means the world changed since prepare and yields "cleanup
  pending" (intent kept; the stricter owned-only path continues later).
- B, C: as today.

### 3.5 Partial failure

- A: a failed `stop_host` or `store.save` leaves the intent. Resources already removed stay
  removed; the retry path (`stop_host` with no retained runtime removes only owned state)
  continues. Never call `start_host` after commit.
- B: restore (today) and clients probe.
- C: latch, retry in memory.

### 3.6 Rollback and continued cleanup

- A: no rollback after commit; continued cleanup is the 15 s maintenance tick
  (`runtime_health.rs:146`) plus every repeated Leave plus every restart. Bounded backoff
  (suggested 15 s to 5 min) and a durable attempt counter or timestamp in the intent for
  diagnostics. Before commit the only state to undo is the claimed transition (released by the
  guard).
- B: rollback as today.
- C: in-memory retries only.

### 3.7 Daemon restart at each phase boundary

For A (the "Leave is cancelled or daemon restarts at a phase boundary" scenario):

| Crash point | Durable state | On restart |
| --- | --- | --- |
| Before the intent write | Member, Host | Host restored, clients unaffected (they were never told). |
| After intent, before announce | Intent, Member, Host | Cleanup finishes; clients get ordinary session-loss reconnects and give up under the existing bounded policy. They can be told only if a session exists, and none does. |
| After announce, before teardown | same | Same as above; clients already saw `NetworkClosed`. |
| Mid teardown | same, runtime partly removed | `stop_host` with no retained runtime removes only owned state. |
| After teardown, before membership save | same | Same. Never restored. |
| After membership save, before intent clear | Intent, NotMember | Startup clears the orphan intent. |

`reconcile_on_startup` and `main.rs:205-230` must check the intent before `joined_client` and
restore decisions. For B and C a crash anywhere after announce restores the host (F13).

### 3.8 Cancellation

- A: before commit, cancellation only drops the guard; nothing was announced. After commit,
  the post-commit phase (announce, teardown, finalise) must not belong to the D-Bus request
  future: run it as a daemon-owned task (or make it resumable through the intent) so a dropped
  request cannot leave it half done. A repeated Leave while it runs returns the current phase
  (idempotent). The caller learns the result from the next status read.
- Separately, give `announce_network_closed` a drop guard that withdraws its ticket (F12).
- B, C: need the same drop guard; cancellation after announce is otherwise unrecoverable.

### 3.9 Concurrent create, leave and reconcile; stale-request scoping (CLOSE-04)

- Run the announcement inside the `creating` transition, so create, startup reconcile and
  `reconcile_running` cannot interleave with it (F2 disappears). While an intent exists,
  `create_network` returns `InvalidState` ("the previous network is still being closed") and
  `reconcile_running` runs the cleanup step instead of `reassert_host`.
- Change the worker request from a bare counter to
  `CloseRequest { ticket, network, listener_generation }`. The worker applies it only if its
  current listener serves `network` and its generation equals the one recorded at request time;
  a worker restarted for a later network has a higher generation and ignores it. Each ticket is
  consumed once. A drop guard and the timeout both mark it withdrawn; the worker never replays
  a withdrawn ticket.
- Make the request report a result (sent count, failed count) through the board rather than only
  a "done" counter, so the caller can log notification outcome without a second query.
- After the worker has processed the request it closes the listener for admission of N (fixes
  the late-client gap in section 1.2).
- Per-session budget stays 500 ms. The overall wait should be derived from the session count, up
  to a hard cap (decision D5), so many sessions are not cut short by a fixed 3 s.

### 3.10 Mixed-version peers (CLOSE-06)

- A: no wire change. `NetworkClosed` stays under control version 1, sent only by the committed
  host. Old clients behave as today (reject the unknown message, end the session, retry about
  30 minutes). Old hosts never send a closure message that disagrees with their own state
  because they are unchanged. The client-side rules in T16 stay: accepted only as a verified frame
  of the pinned session, never changes membership, a client-originated `NetworkClosed` only ends
  that session, retry and leave keep working. New host plus old client and old host plus new
  client are both exactly today's behaviour.
- B: client-policy change; needs the T16 residual text and the SPEC.md control-plane text (line 249)
  updated first. Old clients are unchanged and remain stranded or reconnect under the old policy.
- C: no wire change.

### 3.11 Persistence format impact

- A1: new sidecar `closing-host-v1` (header, network id, node id, epoch, attempts). v3
  membership files read and write unchanged; no migration. Test existing v3 host and client
  records with an intent present and absent, a truncated or oversized intent, an intent for a
  different network than membership, and an interrupted write. Downgrade: an older daemon ignores
  the sidecar and, with membership still `Host`, would restore the host; mitigated by A3.
  (2026-12-13: A3 as implemented was best effort; see the CCR-R1 design.)
- A2: v4 format, migration `3 -> 4` through the existing ordered steps
  (`membership_store.rs:182-210`), interrupted-migration test, a documented downgrade refusal.
- B: none. C: none.

### 3.12 API and typed outcomes

Current: `Response::Ack` or a D-Bus error mapped by `core_error_to_dbus`
(`lib.rs:494-497`). `ErrorKind` has no code for "committed but incomplete".

Needed for A:

- Success: `Ack` as today (closure fully finished).
- Aborted before commit: the existing typed error (`InvalidState`, `PersistenceError`, ...), with
  the explicit guarantee "nothing changed, clients unaffected".
- Committed, cleanup incomplete: a new distinct result, not an error that tells scripts nothing
  changed. Options (decision D4): a new `Response::LeaveOutcome { Closed | CleanupPending }`
  under API 1.11 with the old `Ack` kept for older clients, or a new `ErrorKind::CleanupPending`
  mapped to a distinct CLI exit status and desktop message. Either way a front end must show that
  the network is closing and that repeating leave is safe.
- Status: add a field such as `closing_network: Option<NetworkId>` (and the pending cleanup
  reason) to `DaemonStatus` and diagnostics, and report health `Degraded` while cleanup is
  pending, never `Healthy` fabricated from a stale hosted state. This is an additive API minor
  (API 1.11, PROTOCOL doc), and `current_network` in the status mirror (`lib.rs:855`) stays set
  until finalise.
- `docs/P5-PROTOCOL.md` must record API 1.11. The desktop bridge stays read-only plus
  `leave_network` (CLAUDE.md); no new mutation.

B and C need no API change except a status field for C.

## 4. Test plan mapped to the spec's C-02 scenario table

A single harness serves CLOSE-07: a private broker or `NetworkOperations` fake with injectable
`stop_host` failure (the fake already has `fail_stop`, `single_star.rs:1721-1743`) and injectable
`store.save` failure, the real `AuthenticatedControlPeers` and control worker, and a real pinned
loopback client session feeding a `ClientReconnector`; assertions read durable state, retained
resources, the client's `ClientLinkState` and the status snapshot. Existing worker tests at
`control_worker.rs:1949-1992` stay.

| Scenario (spec) | Design A test |
| --- | --- |
| Ownership or runtime teardown refuses leave | Ownership refusal (F6) fails in prepare: no `NetworkClosed` observed, client stays `Established`, host runtime and membership unchanged, retry succeeds. Runtime teardown failure (F7) after commit: client receives `NetworkClosed`, intent present, no `start_host` call, `reconcile_running` does not reassert, typed "cleanup pending" outcome, repeated Leave finishes and clears the intent. |
| Save fails, hosting restored | Reframed: after commit there is no restoration. Save failure leaves intent, `start_host` is never called (assert zero calls), client latch agrees with intent, cleanup retry later saves. Also: intent write failure (pre-commit) aborts with no announcement and the client stays connected. |
| Save fails and restoration also fails | Same fault pair as today (F10): durable intent and `closing_network` status present, health Degraded, maintenance tick finishes after the fault clears, restart finishes it. |
| Notification succeeds, later phase fails | The client's terminal state matches a durable committed closure in every failure of steps 4 and 5; assert no scenario with a hosting host and a latched client. |
| Notification times out, write fails, peer vanishes | Slow reader, write error and dropped socket: leave returns within the budget, committed outcome unchanged, other clients still notified, ordinary-loss client reconnects normally. |
| Cancelled leave, restart at a phase boundary | Drop the request future before commit (no effect), after commit (post-commit task continues), and kill-and-reopen at each row of section 3.7 using the real store files; then create a new network and assert a delayed or withdrawn ticket closes none of its sessions (generation scoping). |
| Successful host leave with compatible clients | Real session receives `NetworkClosed`, `HostClosed` then `NeedsAttention`, no redial, membership kept, client `leave` completes. Keep the P7-006 tests. |
| No clients, repeat leave, ordinary loss | No clients returns at once; repeat Leave is idempotent in every phase; ordinary loss still redials; revocation and client-originated `NetworkClosed` tests unchanged. |

Add sensitive-failure checks (the code-review requirement that the tests fail on the old code):
notification followed by teardown refusal, and notification followed by save failure, both
expected to fail on the current tree. Add worker tests for generation scoping and the drop guard.
Physical re-run: the P7-006 rig case and a leave with a deliberately failing teardown stay
hardware evidence, recorded separately.

## 5. Recommendation

Adopt Design A with the sidecar intent (A1), and add A3's role-none write only if the maintainer
wants protection against a downgrade restoring a committed-closing host.

Rationale:

- It is the only option that makes the clients' terminal state agree with a host decision that is
  durable. The failure rows F6 to F10 and F13 collapse into two honest outcomes: aborted before
  commit (nothing told), or committed (everything told is true).
- It needs no wire or threat-model change: `NetworkClosed` semantics, T16 and every client rule
  stay as they are, and mixed versions behave as today.
- It reuses existing parts: the `creating` transition, the idempotent owned-only `stop_host`
  retry, the 15 s maintenance loop, and the sidecar pattern from `pending-join-v1`.
- The only cost is an honest new outcome, "closing, cleanup pending", and one additive API
  minor. A reversible Design B cannot provide a durable partial-failure state, and Design C
  cannot survive a restart.

Order of work if accepted: C-02-02 (prepare phase, transition ownership, announce hook, no
restore after commit, typed outcomes), C-02-03 (sidecar, startup and maintenance), C-02-04
(request scoping, drop guard, listener admission), C-02-05 (no wire change; assert existing
client rules), C-02-06 and C-02-07 (harness and cases above).

## 6. Decisions needed from the maintainer

- D1. Is irreversibility after commit acceptable? Once the closing intent is durable the host
  never goes back to hosting, and a user cannot cancel a leave whose teardown failed. (Design A
  requires yes.)
- D2. Where does the intent live: sidecar file (A1, no migration), membership v4 (A2), or sidecar
  plus role-none in v3 (A3, safer on downgrade)? What downgrade behaviour is required?
- D3. When cleanup cannot finish, what is the retry bound and the final state? For example:
  retry with backoff until it succeeds, or stop after N attempts and report a persistent
  `Degraded` "cleanup needs attention" that only a manual leave or package removal clears.
- D4. Public outcome shape for "committed but cleanup pending": new `Response` variant under API
  1.11, or a new error kind and CLI exit status? Which text should CLI, TUI and desktop show?
- D5. Notification budget: keep 3 s overall, or scale with the number of sessions up to a cap
  (and what cap)? Should the leave call wait for notification at all when the intent is already
  durable?
- D6. Should `create_network` and `join` be refused while closing is pending, or allowed once the
  previous network's resources are provably gone?
- D7. Should the late-client gap (clients admitted after the announcement) be closed by refusing
  admission once the request is seen (recommended), or left as a documented best-effort?
- D8. Should any client-side hardening of Design B (one slow probe after `NetworkClosed`) be added
  later as defence against a host that dies after announcing and never finishes? It would change
  T16 and the P7-006 rig result and is not part of A.
