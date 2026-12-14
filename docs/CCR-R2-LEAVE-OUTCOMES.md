# CCR-R2 host-leave outcomes: what each one guarantees

**Status** · DEFINED 2026-12-13 (CCR-R2-01). Front-end, guide, comment and log text corrected
2026-12-13 (CCR-R2-02). Regression tests 2026-12-13 (CCR-R2-03). Retained behaviour checked 2026-12-13
(CCR-R2-04); CCR-R2 accepted on software evidence; finding closed 2026-12-13 (CCF-CLOSEOUT-02)  
**Owner** · [Follow-up TODO](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r2--report-committed-closure-without-promising-delivery) ·
requirements [CF-NOTIFY-01 to -04](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_SPEC.md#ccr-r2-accurate-notification-and-cleanup-language)  
**Builds on** · [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md) section 4 (the transaction and
its outcomes) and [SPEC.md](SPEC.md) invariant 14

The host leave changed in CCR-R1, but what its outcomes promise about the computers that were
connected was never written down. Front ends filled the gap with "clients were told". That is
false whenever the announcement found no worker, no listener or no peer, timed out, or failed
to write. This document fixes the vocabulary every interface uses. It changes no behaviour, error
name, exit status or wire message.

## 1. Facts kept apart

| Fact | What establishes it | Observable where |
| --- | --- | --- |
| **Committed** | The closing record (`closing-host-v1`) write returned success, after the guard (CCR-R1 design, step 3) | `closing_network` in diagnostics while cleanup is pending; the outcome below |
| **Notification attempted** | After the commit, the host's control worker selected the authenticated sessions of the current listener generation and tried to send each one `NetworkClosed`, within 500 ms per session and at most 5 s overall | The daemon log only (`CloseOutcome`) |
| **Write completed** | The TLS write of `NetworkClosed` to one session returned success within its budget (`CloseOutcome::notified`) | The daemon log only |
| **Write failed or unknown** | The write failed, the wait timed out, or nothing answered (`CloseOutcome::failed`, `timed_out`, `applied == false`) | The daemon log only |
| **Peer receipt** | Nothing: the protocol has no acknowledgement for `NetworkClosed`. A completed write is not receipt | The client's own state (`NeedsAttention` with the host-closed reason) on the client |
| **Cleanup finished** | Teardown of owned host state, the `NotMember` save, and both records cleared (steps 5 to 8) | `Ok` from the leave; `closing_network` gone |

A completed write is never reported as "told", "received" or "delivered". If a front end ever
shows counts, it labels them as sessions selected, writes completed and writes failed or
unknown (CF-NOTIFY-03). Today none shows counts.

## 2. Outcomes of a host leave

| Outcome | D-Bus result | CLI | Guarantees | Does not guarantee |
| --- | --- | --- | --- | --- |
| **Done** | `Ack` | exit 0 | Committed and cleanup finished. This computer does not host the network again. Notification was attempted, best effort, for the sessions connected at the commit | That any connected computer received the closure |
| **Refused** (R1) | The step's own error with its standard name (for example `InvalidState`, or `Failed` for a store error) | Its usual exit category, typically 1 | Nothing committed, nothing announced; the network is still hosted, membership is back to `Member`/`host` and no preparation remains | — |
| **Refused, preparation unresolved** (R2) | `org.freedesktop.DBus.Error.Failed`, message "the leave did not happen and the network is still hosted; ..." | exit 1, kind `operational` | Nothing committed, nothing announced; the network is still hosted; diagnostics show `unresolved_leave` until the daemon has undone the preparation | When the undo finishes (next check, or next start) |
| **Unconfirmed** (U) | `org.freedesktop.DBus.Error.Failed`, message "the leave could not be confirmed and nobody was told; ..." | exit 1, kind `operational` | Nothing announced. The daemon decides from disk: a closing record on disk is finished, none is rolled back. Until then a record on disk shows as a closing network (Degraded), and no record as an unresolved leave (since CCF-INTEGRATION-01, 2026-12-13) | Which of the two happens. If it is finished, connected computers see an ordinary connection loss, not a closure |
| **Committed, cleanup pending** | `org.blueroute.Error.LeaveCleanupPending` | exit 6, kind `leave_cleanup_pending` | Committed and irreversible: this computer will not host the network again, and create and join are refused until cleanup finishes. Cleanup is retried by a repeated leave, by the daemon with backoff and at the next start. Health is Degraded and `closing_network` names the network and the last error | **Anything about notification.** The closure may have reached every connected computer, some, or none (no worker, no listener, no peer, a timeout, or a failed write), and cleanup may have failed after every write completed |

"Refused" in R1 and R2 includes a refusal before anything was written, for example a client role
or a runtime ownership check. Such a refusal has always kept its standard error.

## 3. On the connected computers

A joined client that receives `NetworkClosed` from its pinned host over its authenticated
session ends it as host-closed: it stops redialing, reports `NeedsAttention` with the fixed
reason `the host closed this network`, and keeps its membership until the user leaves. A client
that does not receive it, for whatever reason, sees an ordinary connection loss: bounded
reconnect attempts, then it gives up. Neither case changes the host's committed closure, and the
host never waits for, probes or asks a client about it (CF-NOTIFY-02).

## 4. Wording

The interfaces keep their own vocabulary for the action (CLI `blueroute network leave`, TUI
"choose Leave again", desktop "Leave"). The meaning is fixed:

- **Committed, cleanup pending** (CF-NOTIFY-01 default): "The leave is committed, but cleanup is
  not finished. Run Leave again to finish it; BlueRoute also retries automatically." The text may
  add that this computer will not host the network again and where diagnostics show the last
  error. It must not say or imply that the other computers were told.
- **Done**: the network was left. Where the closure is mentioned at all, it says the connected
  computers were sent a closing message if they could be reached. Otherwise they see the network
  go away.
- **Refused** and **refused, preparation unresolved**: the leave did not happen and the network is
  still hosted.
- **Unconfirmed**: the leave could not be confirmed, nobody was told, and BlueRoute will finish or
  undo it.

Comments in code and guides follow the same rule. "Clients are told" may describe the intent
of the announcement step, never a guarantee of an outcome.

## 5. Compatibility

No error name, exit status, JSON `kind`, D-Bus method, diagnostics field or control-protocol
message changes. `LeaveCleanupPending` keeps its name and exit status 6, and an older client still
classifies it as an operational failure and shows the daemon's message, which already says only
"committed" and "cleanup is not finished". The correction is text, plus tests that reject the
old claim.

## 6. Text corrected

From the [CCF-BASE inventory](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccf-base-baseline-and-reproductions-2026-12-13);
all corrected in CCR-R2-02 (2026-12-13):

| Location | Problem |
| --- | --- |
| `apps/cli/src/error_guidance.rs` (human and JSON help for `leave_cleanup_pending`) | "clients were told" |
| `apps/tui/src/actions.rs` (pending-cleanup message) | "The other computers were told" |
| `apps/desktop/ui/src/text.ts` (pending-cleanup message) | "The other computers were told" |
| `docs/TROUBLESHOOTING.md`, "Leave cleanup pending" | "the joined computers were told" |
| `docs/USER_GUIDE.md` (leaving a network you host) | "tells every connected computer", "once they have been told, the leave counts as done" |
| `crates/blueroute-core/src/error.rs` (`LeaveCleanupPending` doc comment) | "clients were told" |
| `apps/daemon/src/closing.rs` (module comment) | "clients are told the network closed" |
| `apps/daemon/src/single_star.rs` (leave log line) | "told N client(s)" for completed writes |

SPEC invariant 14 and the C-02 paragraph of `P5-PROTOCOL.md`, which state the API guarantee,
are corrected with this definition.
