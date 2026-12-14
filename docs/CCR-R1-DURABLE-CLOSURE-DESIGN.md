# CCR-R1 durable host closure: transaction and durable-state design

**Status** · SELECTED 2026-12-13 (CCR-R1-01). CCR-R1-02 implemented 2026-12-13: the preparation
record, step 1 with outcomes R1 and R2, section 5.2 and section 5.4 for P. CCR-R1-03 implemented
2026-12-13: steps 2 and 3 in that order, every result checked, outcome U. CCR-R1-04 implemented
2026-12-13: the additive diagnostics field `unresolved_leave`, health, gates and cancellation.
CCR-R1-05 implemented 2026-12-13: section 5.1 in full and daemon-level tests for section 5.4.
CCR-R1-06 implemented 2026-12-13: section 6. CCR-R1-07 done 2026-12-13: the crash and fault
matrix over the production stores. CCR-R1-08 done 2026-12-13: both older readers and the current
daemon run against every durable combination. Qualified with the candidate `50b5161` (CCF-VALIDATE)
and closed in software 2026-12-13 (CCF-CLOSEOUT-02); the installed downgrade is CCF-CLOSEOUT-03. It
changes no schema and no accepted policy, so the follow-up's rule lets it proceed without a new
maintainer decision  
**Baseline** · `b1dd4f9` (reviewed source `b5d7b41` plus the CCF-BASE reproductions)  
**Owner** · [Follow-up TODO](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r1--make-downgrade-safety-durable) ·
requirements [CF-DOWN-01 to -09](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_SPEC.md#ccr-r1-durable-protection-against-restoration-after-downgrade)  
**Amends** · [C-02 design](C-02-HOST-CLOSURE-DESIGN.md) §3.11 and [SPEC.md](SPEC.md) invariant 14

This document fixes the host-leave transaction before any persistence change. It keeps the
accepted C-02 semantics: a failure before the commit leaves hosting and clients untouched; after
the commit the closure is irreversible and cleanup is retried. What changes is that the record an
older daemon reads (the v3 membership role) is made safe, and checked, before the commit, and that
every write's result is acted on.

## 1. The defect being removed

At `b5d7b41` a host leave writes the closing record (the commit), then tries to set the v3
membership role to unknown and only logs a failure, then announces, tears down, saves `NotMember`
and clears the record. The current daemon honours the record. A pre-C-02 daemon does not read it:
with the role still `host` it restores the network at startup and reasserts it on its tick, while
clients that were told stay closed. A crash between the two writes leaves the same state. The
CCF-BASE reproduction `ccr_r1_reproduction_an_early_role_save_failure_leaves_an_older_daemon_able_to_host`
showed it with the actual `af56171` restore logic (at `b1dd4f9`; retired by CCR-R1-03, whose
ordering makes it fail). The C-02 design already named this risk
("would restore the host; mitigated by A3"); the mitigation was best effort.

## 2. Readers that must stay safe

| Reader | Revisions | What it reads | Restore rule |
| --- | --- | --- | --- |
| Pre-C-02 v3 daemon | `6b2acd9` (v3 and the role, 2026-11-09) up to `8512c66^`; the simulated reader is `af56171` | v3 membership only | Startup restores only `Member` with role `host` (`require_host_role`, all 14 revisions that change `single_star.rs` in that range); the tick, where present (`db41609` on), reasserts only role `host` |
| C-02 daemon | `8512c66` to `b5d7b41`; the simulated reader is `b5d7b41` | v3 membership and `closing-host-v1` | A valid record is finished, never restored; otherwise as above |
| This design | CCR-R1-03 on | v3 membership, `closing-host-v1`, and the new `leave-prepared-v1` | Section 5 |
| Package removal | the same three generations, run by `prerm remove` | as their daemon | Section 6 |

A pre-v3 daemon refuses a v3 file as a future schema and is not a reader of these states. Every
reader in the table refuses to host, leave as host, or remove as host a `Member` whose role is
`none` unless a record it understands proves the host provenance (the pre-C-02 removal before
`0106e3a` cleans such a network as host-only, which is the right cleanup for these states). That
refusal is the older-reader guard this design relies on: it needs no new format.

## 3. Durable records

| Record | File | Format | Readers |
| --- | --- | --- | --- |
| Membership (M) | `memberships-v1`, unchanged v3 | `network <id> member <name> host\|client\|none` | All |
| Commit (C) | `closing-host/closing-host-v1`, unchanged | Header `BLUEROUTE_CLOSING_HOST_V1`, one record: network, commit time, attempts, last error; header alone means none | C-02 daemon, this design, their removal |
| Preparation (P), new | `closing-host/leave-prepared-v1` | Header `BLUEROUTE_LEAVE_PREPARED_V1`, one record: network, the literal prior role `host`, prepare time (Unix ms); header alone means none; at most 512 bytes; owner-only, through `SecretFileStore` like C | This design and its removal only |

C keeps its exact v1 format, so a C-02 daemon can still read and finish a committed closure
written by this design. Nothing is added to C or M: adding a field to C would make a C-02 daemon
fail to load it. P lives in the same owner-only directory as C. Writes to all three use a
temporary file, `fsync`, rename and a directory `fsync`, so each has three outcomes: not
replaced, replaced and durable (`Ok`), or replaced but reported as an error (rename done, then the
directory `fsync` failed). The design never infers the third case is the first.

Before P is first written, the `closing-host` directory is created if absent and the state
directory is `fsync`ed, so a crash cannot lose the directory entry together with P and C.

A record that is present but malformed, oversized, truncated, of an unsupported version or with a
zero network id is **invalid**. An invalid P or C is never deleted or rewritten by the daemon or
removal: it fails closed (section 5.4).

## 4. The leave transaction

Steps 0 to 3 run with the transition guard held and contain no `await` between the first durable
write (step 1) and the commit result (step 3), so a cancelled request cannot stop between them;
only a crash can. The current read-only preparation is step 0.

| Step | Action | On failure |
| --- | --- | --- |
| 0 | Read-only preparation, as today: transition guard; resolve an existing C or P first (section 5); load M; current network N; role must be `host`; bridge and address; `prepare_stop_host` | Refuse. Nothing written, nothing announced |
| 1 | Make the closing directory durable; write P(N) | Refuse. Clear P (checked). If clearing fails, report the refusal with an unresolved preparation (outcome R2) |
| 2 | Guard: save M with N's role `none` (state stays `Member`) | Refuse and roll back: save M with role `host`, then clear P, each checked. If either fails, outcome R2 |
| 3 | Commit: write C(N) | Do not announce. Clear C (checked); if that succeeds, roll back as in step 2 (outcome R1 or R2). If clearing C fails, the outcome is decided later from disk (outcome U) |
| 4 | Committed. `begin` refuses new admissions; best-effort, bounded announcement for this listener generation | Never undoes the commit |
| 5 | Teardown (`stop_host`, owned state only) | Cleanup pending: record attempt and error in C, backoff, `LeaveCleanupPending` |
| 6 | Save M with N `NotMember` (role `none`, peers not members) | Cleanup pending |
| 7 | Clear P (it is normally already gone, see below) | Cleanup pending |
| 8 | Clear C | Cleanup pending |

After step 3 succeeds the leave also clears P at once, best effort: a P left beside a valid C is
ignored (C decides) and step 7 clears it later. Step 7 comes before step 8 so that, in states this
design writes, a P without a C always means an uncommitted preparation.

Outcomes returned by a leave:

| Outcome | Meaning | Typed result |
| --- | --- | --- |
| Done | Committed and cleaned up | `Ok` |
| Pending | Committed; cleanup unfinished (steps 5 to 8) | `LeaveCleanupPending`, CLI exit 6 |
| R1 Refused | Nothing committed, nothing announced; durable state is back to `Member`/`host` with no P | The step's own error, as today |
| R2 Refused, preparation unresolved | Nothing committed or announced; P remains and M may say `none`. The runtime still hosts. The tick and restart roll it back (section 5) | `PersistenceError`, saying the leave did not happen and BlueRoute will undo its preparation |
| U Unconfirmed | The commit write reported an error and C could not be cleared: C may or may not be durable. Nothing announced. Restart or the tick decide from disk: a valid C is finished (clients see an ordinary loss), no C is rolled back | `PersistenceError`, saying the leave could not be confirmed and BlueRoute will finish or undo it |

The announcement (step 4) happens only after step 3 returned `Ok`, so only after C is durable.
A client is therefore never told about a closure that a crash could undo, and the guard (step 2)
is durable before any C exists. `LeaveCleanupPending` keeps its meaning: committed, cleanup
unfinished; it says nothing about which clients received the message (CCR-R2).

## 5. Recovery by the current daemon

Startup, the maintenance tick (with the existing backoff) and a repeated leave apply the same
rules, in this order, holding the transition guard. N is the network a valid record names.

### 5.1 A valid C(N)

| M for N | Action |
| --- | --- |
| `Member`/`host` (only a C-02 daemon writes this: the unsafe legacy state) | Write the guard first (role `none`, checked), then finish (steps 5 to 8). If the guard write fails: cleanup pending with that error; nothing restored |
| `Member`/`none` | Finish (steps 5 to 8) |
| `Member`/`client` | Fail closed: keep C, refuse, Degraded. Never run host teardown on a client network |
| `NotMember` | Clear P if present, then clear C |
| No row for N | Fail closed: keep C, refuse, Degraded. Another network is not restored while the record is unexplained |

A valid C always wins over P and over hosting: nothing starts or reasserts hosting while it
exists, and create and join are refused.

Two rows change today's behaviour on purpose. At `b5d7b41`, `finish_closing` runs host teardown
for any `Member` row the record names, including a `client` one, and clears a record whose network
has no row, after which startup would restore whatever other network is current. Neither state
is written by any version of the leave; both mean the files disagree, so this design keeps the
record and refuses instead of acting on a network the record cannot prove it hosted.

### 5.2 No C, a valid P(N)

| M for N | Action |
| --- | --- |
| `Member`/`host` | Rollback is complete apart from P: clear P, then continue as for ordinary hosting. If clearing fails, hosting continues (M and no C make it an uncommitted host) and the tick retries the clear |
| `Member`/`none` | Roll back: save role `host` (P proves this node hosted N), then clear P, then continue as for ordinary hosting. If a write fails: no restore, keep P, Degraded, retry on the tick |
| `Member`/`client` | Fail closed: keep P, refuse |
| `NotMember` or no row | P is stale (only a C-02 or older daemon, which ignores P, can finish a leave around it). Clear P; it acquires no host authority. Continue with whatever M says is current |

While P is present and unresolved, create and join are refused and health is Degraded.

### 5.3 Neither record

Unchanged: a current `Member`/`host` is restored and reasserted; any other role is refused.

### 5.4 Invalid records

An invalid C or P stops startup restore, the tick's reassert, leave, create and join for every
network, makes health Degraded with the load error in diagnostics, and is kept on disk for the
administrator. This is today's rule for C, extended to P.

## 6. Package maintenance

Removal (`--remove-owned-networking`, run by `prerm remove`) classifies networks as today, with
one new class:

| M | Records | Class | Cleanup |
| --- | --- | --- | --- |
| `Member`/`host` | any | Host | Host cleanup |
| `Member`/`none` | valid C for it | ClosingHost | Host cleanup (unchanged) |
| `Member`/`none` | valid P for it, no C | PreparedHost (new) | Host cleanup: P proves the provenance; the package is going, so finishing is the intent |
| `Member`/`none` | neither | UnknownRole | Untouched, removal fails (unchanged) |
| any | invalid P or C | (no scope) | Nothing removed, removal fails |

Removal never edits P, C or M, so a failed removal keeps all proof, `postinst abort-remove`
restarts the daemon, which resumes from section 5, and a reinstall does the same. Purge stays
gated on a successful removal and then deletes the state directory, records included.

Older removal programs seeing the new states: a C-02 removal treats `Member`/`none` with P only as
UnknownRole and fails without touching anything; a pre-C-02 removal from `0106e3a` on does the
same; one before `0106e3a` treats it as host-only and cleans host-owned state, which is correct.
None reads P, so none can be misled by it.

## 7. Durable-state table at every write boundary

Columns: P, M (role of N), C, then what each reader does if the machine stops at that point.
"Host" means the reader starts or reasserts hosting N.

| # | Boundary | P | M | C | This design | C-02 daemon | Pre-C-02 daemon | Announced? |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| B0 | Before step 1 | – | host | – | Host (nothing happened) | Host | Host | No |
| B1 | P written | P | host | – | Clear P, host | Host (ignores P) | Host | No |
| B1x | P write reported an error | P? | host | – | As B0 or B1 | Host | Host | No |
| B2 | Guard written | P | none | – | Roll back to host, clear P, host | Refuses: unknown role, stuck until upgraded | Refuses, stuck | No |
| B2x | Guard reported an error | P | host or none | – | As B1 or B2 | As B1 or B2 | As B1 or B2 | No |
| B3 | C written (commit) | P | none | C | Finish cleanup, never host | Finishes cleanup, never hosts | Refuses: unknown role, never hosts | Not yet |
| B3x | C reported an error | P | none | C? | As B2 or B3 (outcome U) | As B2 or B3 | Refuses, never hosts | No |
| B3c | After C, P cleared | – | none | C | Finish | Finishes | Refuses | Maybe |
| B4 | Announced; teardown failed | – or P | none | C | Finish on retry | Finishes | Refuses | Yes |
| B5 | `NotMember` saved | – or P | not member | C | Clear P, clear C | Clears C | Nothing to host | Yes |
| B6 | P cleared at step 7 | – | not member | C | Clear C | Clears C | Nothing to host | Yes |
| B7 | C cleared | – | not member | – | Idle | Idle | Idle | Yes |
| R | Rollback: role `host` saved, P not yet cleared | P | host | – | As B1 | Host | Host | No |
| L | Legacy C-02 failure (`b5d7b41`) | – | host | C | Guard, then finish; never host | Finishes | **Hosts** (the CCR-R1 defect) | Yes |

In every row where clients may have been told (B3c onward, and L), no reader of this design or of
the C-02 generation hosts N, and the pre-C-02 reader hosts N only in L, a state only the earlier
C-02 code writes. The new daemon repairs L at its first startup, tick or leave by writing the
guard, after which L becomes B4. Before that repair has happened, a downgrade from L is unsafe;
the daemon's closing diagnostics carry the guard error if the repair fails, so it is never
reported as safe. In B2 and B2x an older daemon cannot recover the interrupted preparation by
itself (it refuses an unknown role), but it does not host, close or remove anything; reinstalling
this version rolls it back.

## 8. Compatibility decision

The protocol keeps the v3 membership schema and the `closing-host-v1` format byte for byte. The
older-reader guard is a value every v3 reader already refuses, written and checked before the
commit; P is new, read only by this design, and ignored by older readers in a way section 7 shows
to be safe. No schema version, migration or compatibility-policy change is needed, and the
accepted downgrade guarantee becomes: **no durable state this design calls committed lets any
supported older daemon host the network**. The remaining older-reader limit is that an
interrupted preparation (B2, B2x) needs this version to roll it back.

## 9. Requirement and test map

| Requirement | Design section | Implementation and tests |
| --- | --- | --- |
| CF-DOWN-01 | 4 (guard before commit, announce after a durable commit), 7 | CCR-R1-03; the CCF-BASE expectation un-ignored |
| CF-DOWN-02 | 3 (write outcomes), 4, 7 | This document; CCR-R1-07 fault injection at every boundary |
| CF-DOWN-03 | 4 (R1, R2), 5.2 | CCR-R1-02: P, rollback, rollback failure, restart rollback |
| CF-DOWN-04 | 4 (steps 4 to 8), 5.1 | CCR-R1-04: startup, tick, repeated leave, gates, status |
| CF-DOWN-05 | 2, 3, 8 | CCR-R1-08 and CCF-INTEGRATION-02: older restore against each row of section 7 |
| CF-DOWN-06 | 5.1, 5.4, row L | CCR-R1-05: legacy repair, invalid and mismatched records |
| CF-DOWN-07 | 6 | CCR-R1-06 and CCF-VALIDATE-03 |
| CF-DOWN-08 | 4, 7 | CCR-R1-07: production stores, real pinned client, faults at P, guard, C, `NotMember`, clearing P and C, and the rename-then-error case |
| CF-DOWN-09 | 2, 7 | CCR-R1-08: `single_star/af56171_restore.rs` and `single_star/b5d7b41_restore.rs` run against every row of section 7 |

The rename-then-error outcome is injected by a test hook in the stores (or a directory whose
`fsync` fails) rather than by guessing; CCR-R1-07 chooses the hook, which stays test-only.

## 10. What stays as it is

The commit point is still the durable C write, and the semantics after it are those of SPEC
invariant 14: irreversible, generation-scoped notification, bounded best-effort announcement,
cleanup retried at once by a repeated leave, by the tick with 15 s to 5 min backoff and at
startup, status correction when it finishes, and package removal of a pending closure. No client
probing, acknowledgement or wire change is introduced. The accepted residuals (same-iteration
admission, no desktop closing line, conflicting repeated leave returning `InvalidState`) are
unchanged.
