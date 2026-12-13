# Consolidated remediation evidence

Repository-maintained evidence for the [consolidated remediation
backlog](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md). Each section records the source revision,
the commands, the counts and the remaining limits, so the next review does not depend on
temporary files.

## C-03 reconciliation evidence

**Revision** · `af56171` (HEAD when recorded, 2026-12-12). **Scope** · C-03-01, C-03-02, C-03-03,
C-03-04, C-03-06 and the inventory and link-check part of C-03-07. C-03-05 waits for the C-02
design decision and is not reconciled here. The tracked documents listed under C-03-06 are
unchanged; the proposed wording is a request, not an edit.

### C-03-01 role and baseline

[SPEC_CONSOLIDATED.md](SPEC_CONSOLIDATED.md) and [TODO_CONSOLIDATED.md](TODO_CONSOLIDATED.md) now
state their role (review summaries), name [SPEC.md](SPEC.md) and [TODO.md](TODO.md) as the
authoritative sources, give both baselines (review `050cb4a`, reconciled `af56171`), and mark
baseline text as historical unless a line names a later commit or decision. Original IDs and
recorded outcomes are kept.

### C-03-02 original task inventory

Command (a local helper, not kept in the repository): list `^## P<n>-<n>` headings in `docs/TODO.md` and the
`(TODO.md#p<n>-<n>` link targets in `docs/TODO_CONSOLIDATED.md`, then compare with `comm`.

| Measure | Before | After |
| --- | --- | --- |
| Task headings in TODO.md | 154 | 154 |
| Task IDs in the consolidated register | 152 | 154 |
| Missing from the consolidated register | P6-011, P7-006 | none |
| In the consolidated register but not TODO.md | none | none |

P6-011 is recorded as Partial: software fix `93e48cd`, rig acceptance met (C on `93e48cd`, H on
`37f435a`), and the automated end-to-end test box still open. P7-006 is recorded as Verified for
its own scope (complete with rig pass, H and C on `37f435a`), with C-02's adverse transaction
requirements stated as not yet met. Subtask-level acceptance was not re-compared task by task;
that remains with C-03-07's final pass.

### C-03-03 and C-03-04 fix records

Checked with `git show --stat` on each commit (all are descendants of `050cb4a`).

| Item | Commit | Files | Recorded state |
| --- | --- | --- | --- |
| BR-01 | `a803616` | `apps/tui/src/app.rs`, `apps/tui/src/main.rs` | Software fix; candidate rerun open |
| BR-04 | `9d499ec` | `crates/blueroute-protocol/src/support_bundle.rs` | Software fix; candidate qualification open |
| BR-02 recheck | `1363700` | `apps/daemon/src/client_leave.rs`, `single_star.rs` | Bridge re-observed before disconnect |
| BR-02 decision | `b1ee6a5` | `CR-F5-REMOVAL-CLEANUP.md`, `SPEC.md`, `USER_GUIDE.md` | Same-peer whole-device disconnect accepted |
| BR-03 | `13d185b` | `apps/daemon/src/single_star.rs` | Retry landed; C-01 defect at recovery boundary open |
| BR-05 | `1d14f2f` | `P15-001-PACKAGE-MANIFEST.md`, `SPEC.md`, `packaging/debian/control.in` | Partial: TUI wording, Part B status |
| BR-06 strict leave | `7d944a4` | `client_leave.rs`, `join_network.rs`, `lib.rs` | Conclusive observation required |
| BR-06 decision | `d800003` | `client_leave.rs`, `pan.rs`, `P6-004-JOIN-ORCHESTRATION.md`, `SPEC.md` | Missing device or no adapter counts as gone for a client leave |

The consolidated files keep these as distinct open items: C-01's recovery-boundary defect (BR-03),
BR-02's third-device comparison and other unrun physical conditions, BR-06's restart and
partial-state cases, and candidate qualification for BR-01 and BR-04. The same-peer disconnect
text says the peer's other profiles drop and that other devices and third-device links stay
protected. The missing-device/no-adapter text applies to a joined client's leave only; package
removal and host cleanup keep the stricter unresolved-proof rule (FU-04).

### C-03-07 local link check (inventory part)

Command (a local helper, not kept in the repository): extract every non-HTTP markdown
link target from the two consolidated files, check that the file exists and that each `#fragment`
matches a GitHub-style heading slug in the target file. Result at `af56171` after the C-03 edits:
249 local links, 249 files found, 166 fragments checked, 0 broken. The two links to this
record's own anchor were broken until this section existed. External URLs are not checked. Rerun
after any later edit to the two files.

### C-03-06 discrepancies in tracked documents


**Resolved 2026-12-12 (maintainer approval).** Items 1 and 2 were applied as proposed in the C-03-06
commit. `CONTRIBUTING.md` (Architectural discipline) now states the BNEP exception and its CI check.
`CODE_REVIEW_REMEDIATION_SPEC.md:67` now names it, and the local `AGENTS.md` was aligned (it is not
tracked). Each listed TUI read-only line now carries a pointer to the 2026-12-11 P11-003 decision,
leaving the dated text itself unchanged. In `TODO.md` that applies to the lines now at 2543 and 3180;
the trust-actions line stays as written because peer keys are still shell commands. Items 3 and 4 needed
no change here; item 4's full Part A/B row comparison and item 3's installed recheck stay with
CCR-QUALIFY (BR-05).
1. `docs/CODE_REVIEW_REMEDIATION_SPEC.md:67` says "unsafe Rust remains forbidden". The workspace
   denies `unsafe_code` (`Cargo.toml:23`), and CI (`.github/workflows/ci.yml:43-49`) allows exactly
   two `allow(unsafe_code)` sites in `crates/blueroute-linux/src/bnep.rs` (RIG-02). Only
   `CLAUDE.md` states the exception. Proposed: "unsafe Rust is denied workspace-wide, except the
   two BNEP `ioctl` calls in `bnep.rs` (RIG-02), each with `#[allow(unsafe_code)]` and a SAFETY
   comment and checked in CI." The governing source (a tracked policy doc such as `CONTRIBUTING.md`
   or `docs/DEVELOPMENT.md`, neither of which mentions it) needs the decision; the untracked
   `AGENTS.md:32` says "Unsafe Rust is forbidden" and should match whatever is chosen.
2. TUI "read-only" statements that predate the 2026-12-11 authorized create, leave, retry and
   rename decision: `docs/CODE_REVIEW_FOLLOWUP_SPEC.md:36`, `CODE_REVIEW_FOLLOWUP_TODO.md:31`,
   `CODE_REVIEW_QUEUE_RECOVERY_SPEC.md:31`, `CODE_REVIEW_LIFECYCLE_SPEC.md:30`,
   `CODE_REVIEW_REMEDIATION_SPEC.md:45,316`, `CODE_REVIEW_REMEDIATION_TODO.md:17,266`,
   `CODE_REVIEW_REMEDIATION_EVIDENCE.md:366`, and `TODO.md:2541,2557,3178` ("Superseded
   (2026-11-12): the TUI stays read-only"). These are dated historical records. Proposed: leave the
   text, add to each a pointer such as "(superseded for create, leave, retry and rename by the
   2026-12-11 maintainer review in TODO.md P11-003; admitting or removing a peer key stays a shell
   command)". `docs/USER_GUIDE.md:57-59`, `docs/SPEC.md`, `packaging/debian/control.in` and
   `docs/P15-001-PACKAGE-MANIFEST.md` are already consistent.
3. Permissions advice: `docs/P5-007-AUTHORIZATION.md:73-77`, `docs/USER_GUIDE.md:59` and
   `docs/TROUBLESHOOTING.md:60` agree (a remote session is asked every time; with no agent,
   `sudo blueroute ...` or `sudo blueroute-tui`; root is allowed). No discrepancy found. Whether
   the "no agent" and remote cases hold on an installed system was not rechecked; BR-05 keeps that
   as an installed-behavior check.
4. ADR summaries (`docs/ADR-INDEX.md`) and Part A/B summaries: no stale claim found in the
   checked rows (P6-004, P7-001). A full row-by-row comparison with `docs/SPEC.md:264` and the
   Part A/B evidence files was not completed and stays open under C-03-06.

### C-03-05 closure vocabulary (after C-02)

**Revision** · `fc324c3` plus the doc edits of the C-03-05 commit (2026-12-12). Compared:
`SPEC.md` (line 249 and invariant 14), `P5-PROTOCOL.md`, `P14-001-THREAT-MODEL.md` T16,
`ADMINISTRATOR.md` exit codes, `TROUBLESHOOTING.md`, `USER_GUIDE.md`, CLI (`format.rs`,
`error_guidance.rs`, `failure.rs`), TUI (`diagnostics.rs`, `actions.rs`) and desktop (`daemon.ts`,
`text.ts`) text.

| Term | Agreed meaning | Where |
| --- | --- | --- |
| `NetworkClosed` | Terminal control message, host to client, sent only after the durable closing intent; best effort | SPEC 249/inv. 14, P5-PROTOCOL, T16 |
| Committed leave | Never undone; failure is `LeaveCleanupPending`, exit 6, `closing_network`, Degraded | SPEC inv. 14, P5-PROTOCOL, ADMINISTRATOR, TROUBLESHOOTING, USER_GUIDE, CLI/TUI/desktop |
| Refused leave | Before the commit; standard error, nothing changed, nobody told | SPEC inv. 14, P5-PROTOCOL, USER_GUIDE |
| Client state | `NeedsAttention` "the host closed this network"; stops redialing; leave or retry is the user's | P5-PROTOCOL, T16, TROUBLESHOOTING, CLI/TUI/desktop |
| Local membership | A peer message never changes local membership; the client keeps `Member` | SPEC 249, T16, TODO P7-006 |
| Mixed versions | Older peer cannot decode `NetworkClosed` and sees an ordinary loss; older API client sees an operational failure for the new error name and ignores `closing_network` | P5-PROTOCOL, TODO P7-006 |

Found and fixed in tracked docs: `USER_GUIDE.md` still described a failed host leave as "you stay
in the network", without the commit; `TROUBLESHOOTING.md` told every `needs_attention` reader to
reconnect, including after a host closed the network; `P5-PROTOCOL.md` did not state the older-
peer and missed-message behaviour (only `TODO.md` did). The consolidated pair now describe C-01
and C-02 at their fix revisions.

### C-03-07 final pass (2026-12-12, at `fc324c3` plus the C-03-05 doc edits)

- Links (local helper: every non-HTTP markdown link must name an existing file, and every `#fragment` a GitHub heading slug in it): the two consolidated files, the three
  remediation docs, `BR-RIG-EVIDENCE-2026-12-12.md`, `USER_GUIDE.md`, `TROUBLESHOOTING.md` and
  `P5-PROTOCOL.md`. 299 local links, 299 files found, 171 fragments checked, 0 broken.
- Task inventory (local helper: `## P<n>-<n>` headings in `TODO.md` against `TODO.md#p<n>-<n>` links in the consolidated register, compared with `comm`): 154 task headings in `TODO.md`, 154 in the
  consolidated register, none missing, none extra.
- Completion claims (local helper): each consolidated row's status was compared with
  its `TODO.md` section's boxes and COMPLETE marker. Four flags. P10-004 and P15-003 were listed
  as Verified while `TODO.md` keeps a box open (enrollment/approval UX; packaged GUI detection);
  both are corrected to Partial. P14-002 ("SOFTWARE COMPLETE", installed flows open) and P15-001
  ("COMPLETE (manifest)", BR-05 metadata) are consistent as Partial. Subtask wording was not
  re-read row by row beyond these checks.
- Evidence for C-01 and C-02 is in the tracked [rig record](BR-RIG-EVIDENCE-2026-12-12.md), the
  tests named in the [remediation register](CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md), and the
  commit messages. The mutation outputs are summarised under
  [Regression-sensitivity outputs](#regression-sensitivity-outputs).

## CCR-INTEGRATION-03 retained regressions

Each guarantee and the tests that hold it. All run in the CCR-VALIDATE candidate run.

| Guarantee | Tests |
| --- | --- |
| BR-01 TUI trailing reads (`a803616`) | `apps/tui/src/app.rs`: `a_signal_during_a_read_causes_one_trailing_read`, `a_burst_of_signals_coalesces_into_one_trailing_read`, `a_finished_request_during_a_read_also_gets_a_trailing_read` |
| BR-04 complete-token redaction (`9d499ec`) | `support_bundle.rs`: `a_name_that_is_an_identifier_prefix_cannot_leave_a_suffix_visible`, `names_that_match_key_or_mac_prefixes_cannot_leave_a_suffix_visible`, `a_name_inside_ordinary_text_is_still_replaced_beside_identifiers` |
| BR-02 bridge re-observation (`1363700`) | `client_leave.rs`: `a_replaced_foreign_bridge_gets_no_client_disconnect` |
| BR-06 strict client leave and the missing-device/no-adapter decision | `client_leave.rs`: the `br_06_*` tests and `with_no_host_record_and_no_adapter_at_all_leave_completes` |
| Owner-bound commands (CR-F8) | `blueroute-client` private-bus suites `owner_race`, `event_owner_race`, `ownership_period`, `owner_watch` |
| Watcher progress (CR-F1, FU-01, FU-05) | `state_events` (`cr_f1_*`), `publisher_progress` (`fu_01_*`, `fu_05_*`), desktop `watch_integration`/`watch_handover`, TUI `tui_watcher_*` |
| Pin and channel binding | `control_tls_allowlist_regressions` (`cross_network_pin_and_self_identity_fail_closed`); `approved_transport.rs` (`derived_inbound_pins_refuse_trust_only_and_wrong_network_before_tls`, `corrupted_durable_peer_pins_fail_closed_before_tls_in_both_directions`); protocol `wrong_peer_network_exporter_and_handshake_replay_fail_closed`, `mismatched_network_node_or_exporter_prevents_either_side_from_joining`; `session.rs` `authenticated_hello_runs_inside_the_verified_tls_channel` |
| Revocation | `pinned_ingress.rs` (`revocation_blocks_next_frame_and_reapproval_cannot_revive_old_session` and two more), `approved_transport.rs` (`revoked_registered_peer_closes_socket_*`, `stale_revoked_pin_cannot_deny_a_different_approved_tls_peer`), `enrollment_transport.rs` (two), `attempt_socket.rs`, `outbound_control.rs` (two), `peer_trust.rs` |
| A fault in one peer or network does not reach another generation | `registered_generation`, `registered_terminal_teardown` (`stale_cancel_does_not_close_replacement_tls_generation`), `generation_guard.rs`, `nap_control_admission.rs` (two), `approved_transport.rs` (`obsolete_registered_owner_cannot_deliver_frames_after_generation_replacement`), `attempt_socket.rs` (two); for C-02, `control_worker` `a_request_is_scoped_to_its_network_and_dropping_the_waiter_withdraws_it` and `closure_tests` `a_network_created_after_a_finished_closure_starts_clean` |

## CCR-INTEGRATION-04 private-broker tests in CI

Every source file with `#[ignore]` tests (26) is run by a CI step in `.github/workflows/ci.yml`,
each under its own `dbus-run-session` (a private session bus). Tests that need the system bus
re-run their own binary with `DBUS_SYSTEM_BUS_ADDRESS` set to that private bus, and a guard stops
them outside that child. Stand-ins replace BlueZ, NetworkManager, logind and PolicyKit; stores are
temporary directories; control sessions use mutual TLS on loopback. Failure injection: BlueZ
registration rejection and service loss (C-01), runtime stop/start failures, an unwritable
membership directory, a zero write budget and cancelled waits (C-02), and owner replacement,
queue saturation and emission failure (client and watcher suites). The C-01 and C-02 steps were
added in `33a99d3` and `fc324c3`. `deliberate_ci_failure_probe` runs only in the expected-failure
gate, which checks that the test runner reports failures. The command for each suite is in
`CLAUDE.md`.

## CCR-VALIDATE candidate `5d89b3b`

Run 2026-12-12 on a clean tracked tree at `5d89b3b`, Rust 1.95.0, Cargo 1.95.0, Node v26.13.0,
npm 11.20.0, Debian amd64. Each step stopped the run on failure; none failed.

| Step | Outcome |
| --- | --- |
| `cargo fmt --all -- --check`, `cargo check --workspace --locked` | pass |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | pass |
| `cargo test --workspace --locked` | 1090 passed, 0 failed (1212 across every step, private-bus included) |
| `cargo clippy -p blueroute-daemon --all-targets --features experimental-join --locked -- -D warnings` | pass |
| `cargo test -p blueroute-daemon --features experimental-join --locked` | 472 passed, 0 failed |
| Default join gate | `experimental-join = []` is not a default feature; no default build enables it |
| All 25 `dbus-run-session` steps from `ci.yml` (see CCR-INTEGRATION-04) | pass |
| `python3 -m unittest discover -s scripts -p 'test_p6_006_*.py'` | 7 passed |
| `apps/desktop`: `npm ci`, `format:check`, `lint`, `typecheck`, `test`, `build` | pass |
| `test-maintainer-lifecycle.sh`, `test-systemd-enablement.sh` (source and extracted scripts) | pass |
| `build-package.sh`, field and content inspection, `blueroute --version` from the package | pass (`blueroute 0.1.0`) |
| Embedded frontend: each of the 17 files in `apps/desktop/ui/dist/assets` named in the packaged `blueroute-desktop` binary | 17 of 17 |
| `test-package-upgrade.sh` (isolated dpkg root: upgrade 0.0.1 to 0.1.0 with v2 to v3 migration, failed cleanup aborts removal and restarts the service, remove, purge) | pass |
| CI on the same SHA | run `49071194211`, success |

SHA-256:

```text
e3da3b0c82ef359a13f4d15f8128aacefbf0c61f39ac412be0d2f9dc81d7a800  blueroute_0.1.0_amd64.deb
41b984df6dda45e3d982a22e1df8bf4ab2cf7ac324f46b08d0d81c4c45631903  blueroute-desktop_0.1.0_amd64.deb
bca880d052880c7e95fac09795a02977164ab3ca9ec7518dba054a75e3f8cf36  blueroute-daemon
a3b777c95ce4c9f308d0cfdbe8a80bb7aff2518c646dcdc6b1c342050dd1f5f8  blueroute
0890412c98d3aa3ccfa9fd09fe5b95d536d9957c2e7d42908c5d8efd68a06d95  blueroute-tui
```

The packages are not reproducible builds; these hashes identify this build, which CCR-QUALIFY
installs.

**Closure and package removal.** At `5d89b3b` a committed host leave whose cleanup never
finished left the membership as `Member` with no role. Removal classed that as `UnknownRole` and
refused, so `prerm` failed and the package could not be removed until the closure finished. The
maintainer decided (2026-12-12) that removal finishes that one network's leave cleanup. Removal
now reads the closing record. A `Member` with no role that the record names is `ClosingHost` and
gets host-only cleanup, as for `Host`. Any other network with no role stays unresolved. A client
record gives it no host hint, and an unreadable record fails cleanup before anything is removed
(`removal.rs`: `removal_finishes_a_pending_host_closure`,
`a_closing_intent_resolves_only_the_network_it_names`,
`a_closing_intent_never_overrides_a_known_role_or_takes_a_client_hint`,
`an_unreadable_closing_record_fails_cleanup_and_touches_nothing`). Disabling the new
classification fails the first three (37 passed, 3 failed). The record is kept on remove: a
reinstalled daemon finishes the closure (owned state already gone), saves `NotMember` and clears
it, and purge deletes it with the rest of the state. This change postdates the `5d89b3b` package
hashes above, so CCR-QUALIFY installs the later build recorded with it.

## CCR-QUALIFY-04 installed package checks on the client machine (C), 2026-12-12

Debian 13.3, kernel 6.12.69, package `blueroute_0.1.0_amd64.deb` from `d0299ed` (SHA-256
`4f65445b0d83e35170ae84c8c6c8f2aac0a1a878fabf113670c1cc95740b43a1`, daemon binary
`4819f7d3…4b42`, both matching the CCR-VALIDATE build). Before the run, C's state directory was
archived (root-only) and the NetworkManager connection list and interface list were recorded as
the baseline. The wired control link and Wi-Fi stayed up throughout. NetworkManager and BlueZ were
never restarted, and C's pairing with H was not touched.

| Step | Result |
| --- | --- |
| Upgrade over the earlier `0.1.0` build (`dpkg -i`) | Unpacked over 0.1.0. The service restarted onto the `d0299ed` binary. `node-id`, `memberships-v1` and the peer key were unchanged (checksums). Status Healthy. |
| Pending host closure, then `dpkg -r` | A real network was created (its owned bridge profile and bridge up), the daemon stopped, and the state a crash just after the commit leaves was written: membership `member`/`none` and a closing record naming the network. Removal succeeded: `networks 29, failed 0, unresolved_roles 0, remaining_owned_resources 0`. The NetworkManager connections and interfaces matched the baseline exactly. State, including the closing record, was kept. |
| Reinstall (`dpkg -i`) | The daemon finished the closure at startup: membership `not-member`, closing record empty, removal marker gone, NetworkManager unchanged. **Defect found:** status still reported the finished network as current (see below). |
| Unreadable closing record, then `dpkg -r` | A second network was created, the same pending state written with an invalid record. Removal failed (`PersistenceError`, "invalid closing network identity"), dpkg kept the package installed, `postinst abort-remove` restarted the service and cleared the marker, and nothing was touched. The daemon ran Degraded with `startup_reconciliation` failed. After the record was made valid and only `blueroute.service` restarted, the closure finished and NetworkManager and the interfaces were back at the baseline (status showed the same defect). |
| Purge (`dpkg -P`) | Removal succeeded (`networks 30`, nothing left), the package and its files were removed and `/var/lib/blueroute` deleted. NetworkManager unchanged, wired and Wi-Fi connected. |
| Restore | The archived state put back, then `d0299ed` installed: the original NodeId, the peer key, idle, Healthy, NetworkManager and interfaces at the baseline. |

**Defect: status after a closure finished at startup.** `main.rs` read the current network from the
store before `reconcile_on_startup`. Startup finished the closure, but status kept naming the
network, because `sync_closure` clears only a closure it saw pending. Fixed by
`reconcile_startup` (single_star.rs), which runs the startup reconciliation and then reads the
current network again. Tests: `a_restart_that_finishes_a_closure_no_longer_reports_that_network`
and `startup_keeps_an_unfinished_closure_or_a_restored_host_current`. Without the re-read, the
first test fails with the network still current (`left: Some(...)`, `right: None`), as on C.
The removal and reinstall steps are repeated on the fixed build.

**Rerun on `6151bd1`** (package SHA-256
`69144e6f371e273999a8c37cc871c74312c8fbfd3b35729ddecbbcfbaec4fc47`, daemon `f94a0373…4254`, the
CCR-VALIDATE build below). After an upgrade from `d0299ed`, the state checksums were unchanged. A
new network was created and the crash-after-commit state written. `dpkg -r` succeeded
(`networks 29, failed 0, unresolved_roles 0, remaining_owned_resources 0`), with NetworkManager
and interfaces at the baseline. After reinstalling, the daemon finished the closure at startup
(`not-member`, record empty) and status reported `current_network: null`, Healthy. The original
state was then restored, so C runs `6151bd1`, idle, with its own NodeId and peer key.

The maintainer designated C as the package test machine for CCR-QUALIFY-04 (2026-12-12). The
installed package cases are not repeated on H, whose upgrade to `6151bd1` is part of the
CCR-QUALIFY-03 rig session.

### CCR-VALIDATE on `6151bd1` (the rig candidate)

Same steps as for `5d89b3b`, clean tree, all passed (CI run `49075100586` green on the same SHA): 1096 workspace tests, 478 experimental-join
tests, all 26 private-bus steps (P6-011 included), P6-006 tooling, frontend, both packages (17
assets embedded), extracted scripts, and the isolated upgrade/remove/purge.

```text
69144e6f371e273999a8c37cc871c74312c8fbfd3b35729ddecbbcfbaec4fc47  blueroute_0.1.0_amd64.deb
43740a5899e5e7a04b1349b2a6db15c5d792b704cc4612e7c1d191284f2ecb65  blueroute-desktop_0.1.0_amd64.deb
f94a03735e98c439f0472c3e8f3e458022e42dad58129eec6ee6af23cfd44254  blueroute-daemon
a3b777c95ce4c9f308d0cfdbe8a80bb7aff2518c646dcdc6b1c342050dd1f5f8  blueroute
0890412c98d3aa3ccfa9fd09fe5b95d536d9957c2e7d42908c5d8efd68a06d95  blueroute-tui
```

## CCR-CLOSEOUT-01 independent review (2026-12-12, at `0af93b9`)

An agent that had not worked on the fixes reviewed C-01 and C-02 against the spec's finding
register, SAFE-01..05, ADV-01..04 and CLOSE-01..07. It was given the spec, the design and the code,
not the evidence or status claims. It ran `cargo test -p blueroute-daemon --lib -- closure_tests
single_star` (55 passed, 3 ignored private-bus tests).

| Requirement | Verdict |
| --- | --- |
| ADV-01 | Met: only zbus `InterfaceNotFound` (checked against zbus 5.19 `remove_named`) and BlueZ `DoesNotExist` count as finished cleanup; a rejected registration removes its own object; "advertised" is kept apart from the NAP. |
| ADV-02 | Met, except an adapter that changes path (item 3 below): any other error stays an error and keeps the repair pending, and an owner change keeps the old owner until the NAP registers on the new one. |
| ADV-03 | Met: partial state is written back, a NAP without an advertisement stays an error (Degraded), and the NAP is not redone. |
| ADV-04 | Partial (test gap): the private-bus tests drive `reassert_bluetooth` with the real `BluezBackend`, not `LinuxStarHostRuntime::reassert_host`; the first rejection is set up by hand because a test cannot create a real bridge; health at that boundary is checked with `ScriptedHost`. |
| CLOSE-01, -02, -04 to -07 | Met. No path found that restores hosting after the commit, or tells a client `NetworkClosed` while the host keeps hosting. Only the pinned host's verified frames close a client; a peer message never changes membership. |
| CLOSE-03 | Partial: item 1 below. |
| SAFE-01, -02, -05 | Met (removal resolves only the network the closing record names; an unreadable record fails closed). SAFE-03/04 not affected. |

Findings and their outcomes:

1. **Status after a closure the tick finishes (defect, fixed).** When startup could not finish a
   committed closure and a later tick did, `sync_closure` never cleared the network from status:
   the service started with no record of the pending closure, and the tick runs
   `reconcile_running` before `sync_closure`. Fixed in the CCR-CLOSEOUT commit. The service now
   records a pending closure when it is built (`pending_closure`, lib.rs). Test:
   `a_closure_the_tick_finishes_after_startup_failed_no_longer_reports_that_network`, which fails
   without the fix (`left: Some(...)`, `right: None`). `6151bd1` had fixed only the case where
   startup itself finishes the closure.
2. **A repeated leave during another transition (nit, accepted).** It returns the plain
   "conflicting transition" `InvalidState`, not `LeaveCleanupPending`, although the closure is
   committed. The same happens for an unreadable closing record. A retry works.
3. **An adapter whose object path disappears (pre-existing limit, filed).** For example hci0
   replaced by hci1. The repair stops at `stop_advertisement` (`UnknownObject`) or
   `nap_service_listed` before choosing an adapter, and repeats that every pass, so the host never
   moves to the new adapter. Adapter return on the same path (RIG-26, the C-01 rig check) works.
   Filed under P13-004 ("capability refresh if active adapter changes"), and fixed in software on
   2026-12-13 (see P13-004 in TODO.md); the physical check with a second adapter is still open.
4. **Membership write at the commit (nit, existing pattern).** The registry loaded before
   `prepare_stop_host` is saved after the commit, so a peer-trust write in between can be lost. The
   store has no compare-and-swap. The impact is limited, because that network becomes `NotMember`
   and its ID is not hosted again.
5. **Health for one tick while a guard is held (nit).** When a create or leave holds the transition
   guard, `reconcile_running` reports nothing to repair, so an incomplete host can read Healthy for
   that tick. After the commit, `sync_closure` covers a leave.
6. **An intent for a different network (nit, needs corrupt state).** Startup clears it without
   restoring the current host; the next tick restores it about 15 s later.
7. **Test gap:** as ADV-04.

## Regression-sensitivity outputs

Each check below restored a reviewed defect or removed a guarded behaviour, ran the named tests,
then put the code back (`git checkout` of the one file). The lines are the tests' own summaries.

### C-02 before the fix (announce-first order, at `d1544f6`)

Three VERIFY-01 regressions in `closure_tests` failed 3 of 3: `announced_then_ownership_refusal_*`,
`announced_then_save_failure_with_restored_hosting_*` and `announced_then_save_and_restore_failure_*`.
Each failed on a client left in the terminal closed state while the host kept or restored hosting.

### CCR-INTEGRATION-02 (announce-first order restored in `single_star.rs`, at `33a99d3`)

- Private-bus test `failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them`:
  FAILED in `assert_client_unaffected`; after a refused leave the client read
  `NeedsAttention { reason: "the host closed this network" }`.
- `closure_tests` unit run: 11 passed, 2 failed (`announced_then_ownership_refusal_*`,
  `a_cancelled_leave_after_the_commit_is_finished_by_the_tick_and_never_restored`).

### CCR-INTEGRATION-01 (`local_object_absent` forced to `false`, at `bfd3800`)

`advertisement_lifecycle.rs`: 2 passed, 3 failed. The failures were
`scenario_rejected_registration_then_repair_registers_again`,
`scenario_repeated_stop_after_cleanup_is_idempotent` and
`scenario_several_rejections_stay_retryable_without_duplicates`, each with
`Internal: failed to remove the BlueRoute network advertisement object` / `Interface not found`.
The real-error and unchanged-sample scenarios passed.

### C-01-03 and C-01-05 (stop failure ignored in `reassert_bluetooth`; host check always ok)

3 of 3 failed: `a_real_cleanup_failure_keeps_the_repair_pending_until_it_succeeds`,
`a_cleanup_failure_after_an_owner_change_keeps_the_change_pending`,
`an_incomplete_host_reads_degraded_until_a_running_check_repairs_it`.

### C-01-04 (`local_object_absent` forced to `false`, at `fc324c3`)

`single_star::repair_bus_tests`: FAILED at the repair entry point with
`the repair must register again: Err(Internal: failed to remove the BlueRoute network advertisement object / Interface not found)`.

### C-02-04 (handshake cut-off removed; transition guard removed from `reconcile_running`)

2 of 2 failed: `a_handshake_in_progress_at_the_commit_is_cut_off_and_admission_resumes_after`,
`a_running_check_during_a_leave_leaves_the_host_alone`.
