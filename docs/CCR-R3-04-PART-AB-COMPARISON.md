# Part A/B qualification comparison (CCR-R3-04)

**Date** · 2026-12-13  
**Owner** · [CCR-R3-04](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3--finish-reconciliation-and-make-the-register-reliable)
· requirement [CF-DOC-04](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_SPEC.md#ccr-r3-registers-comparisons-and-completion-evidence)  
**Procedure** · [CR-QUALIFY-PROCEDURE.md](CR-QUALIFY-PROCEDURE.md), steps A0 to A5, B1 and B2  
**Records compared** · [Part A](CR-QUALIFY-A-EVIDENCE-2026-11-17.md) (failed, superseded),
[Part A rerun](CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md) (`fc93e98`),
[Part B](CR-QUALIFY-B-EVIDENCE-2026-12-11.md),
[rig record](BR-RIG-EVIDENCE-2026-12-12.md) and the
[CCR-QUALIFY-04 installed checks](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#ccr-qualify-04-installed-package-checks-on-the-client-machine-c-2026-12-12)
(`6151bd1`)  
**Summaries compared** · the procedure's status line, the CR-QUALIFY section of
[CODE_REVIEW_REMEDIATION_TODO.md](CODE_REVIEW_REMEDIATION_TODO.md#cr-qualify--validate-active-network-cleanup-in-an-isolated-system),
[HARDWARE_ACCEPTANCE_BACKLOG.md](HARDWARE_ACCEPTANCE_BACKLOG.md) (package removal cleanup), and in
[TODO_CONSOLIDATED.md](TODO_CONSOLIDATED.md) BR-05, "Installed cleanup and recovery" and the
CR-QUALIFY/CR-CLOSEOUT row

This completes the Part A/B comparison that C-03-06 item 4 left open and handed to CCR-QUALIFY
(BR-05), which never recorded it. Each section keeps two things apart:
- **Document agreement**: whether the procedure, the records and the summaries say the same
  thing.
- **Observation**: what an installed system or a physical rig actually showed, on which
  candidate.

This comparison makes no new observation. It cannot turn a document into an installed or
physical result. Every condition no record observes stays open here, with an owner.

## 1. Procedure checks against the records

Layer: **I** means installed system (Part A, a disposable VM with no Bluetooth adapter), **P**
means physical rig (Part B, two Debian 13 machines with Intel `8087:0a2a` and AX200 controllers),
and **C** means the installed checks on the rig's client machine (CCR-QUALIFY-04).

| Check | Layer | Observed | Verdict | What remains, and its owner |
| --- | --- | --- | --- | --- |
| A0 prepare and install | I | Rerun at `fc93e98`: `ii`, service enabled and active, `Health: Error` with no adapter (QA-A-08) | Observed | None for this candidate |
| A1 fixtures (`H`, `F`, foreign state) | I | Rerun: ownership read over D-Bus, `H` in the registry, `F` absent, foreign fixtures present | Observed | None |
| A2 apt succeeds, one cleanup line | I | Rerun: rc 0, one `removal_cleanup` line, `succeeded`, foreign 2, `bluetooth_available` false | Observed | The `bluetooth_available` true variant was not observed (no adapter) |
| A2 `H` removed | I | Rerun: profile, `brb-` device, address and routes gone | Observed | None |
| A2 foreign state unchanged | I | Rerun: `F`, foreign bridge, address, route, default route and `ip_forward` identical | Observed | None |
| A2 state kept, `rc` | I | Rerun: identity, membership, TLS identity and marker kept; dpkg `rc` | Observed | None |
| A2 reinstall | I | First run FAILED (QA-A-01). Rerun PASSED after `8dcf85a` | Observed (rerun) | None |
| A3 service already stopped | I | Rerun: as A2 | Observed | None |
| A3 seeded joined client, no Bluetooth | I | Both runs: removal fails, `unresolved_client_links` 1, proof kept. With `bluetoothd` stopped only | Observed, `bluetoothd` stopped only | The running variant is QA-A-07 (section 3) |
| A3 NetworkManager down, then up | I | Rerun: fails honestly and recovers | Observed | None |
| A3 repeated cleanup | I | Rerun: two runs rc 0, then the start refusal and the marker | Observed | None |
| A3 running daemon | I | Rerun: rc 1 with the "stop blueroute.service first" message (QA-A-02 fixed) | Observed | None |
| A3 remove, then purge | I | Rerun: state directory, link, mask and records gone | Observed | None |
| A3 direct purge | I | Rerun: cleanup line before purge | Observed | None |
| A3 purge after unresolved removal | I | Rerun: rc 100 at `prerm`, proof kept | Observed | None |
| A3 unknown active role | I | Both runs: fails, `unresolved_roles` 1, proof kept. With `bluetoothd` stopped, plus a start attempt systemd skipped | Observed, `bluetoothd` stopped only | The running variant was never observed: QA-A-07 (section 3) |
| A3 unknown role, recovery | I | Rerun: the `ADMINISTRATOR.md` steps, then the helper twice, then removal | Observed | None |
| A3 completed leave, stale record | I | Rerun: removal succeeds, `L` removed | Observed | None |
| A4 upgrade | I, C | Rerun: no cleanup, no unit-changed warning (QA-A-03 fixed). C: upgrades to `d0299ed` and `6151bd1` kept identity and membership | Observed | None |
| A4 restart and reboot | I | Rerun: no cleanup; profiles unchanged and inactive | Observed | None |
| A5 final state | I | Rerun: after A2 and each successful A3 case | Observed | None |
| B1 host removal with a live client attached outside BlueRoute | P | Run 1 at `fc93e98` FAILED (RIG-02). Rerun at `25f9f0f` PASSED: NAP and advertisement gone, client link dropped, owned state gone | Observed (rerun, one adapter pair) | None for this pair |
| B1 pairings and other state unchanged (that half) | P | Rerun: pairings, trust and C's audio device kept | Observed (one pair) | None |
| B1 joined client, `bluetooth.service` stopped | P | Removal failed with `unresolved_client_links` 1; the profile stayed | Observed (experimental-join build, one pair) | None for this pair |
| B1 joined client, started, remove again | P | Succeeded; a live link was disconnected | Observed (experimental-join build, one pair) | None for this pair |
| B1 a PANU link to another device left alone | P | Not run: two machines cannot provide a third device | **Open** | BR-02 and CR-QUALIFY-06/08 (third device), an original hardware gate |
| B1 whether BlueZ dropped the link at daemon stop | P | Recorded: the link is held by NetworkManager (RIG-05) and dropped when `bluetoothd` stopped; not observed during the package's own service stop | Observed in part | Not needed by the design (the procedure says it does not rely on it) |
| B2 adapter recovery without restart | P | Passed on H: `nap` true after 10 s, create succeeded, `NRestarts=0` | Observed (one adapter) | None for this adapter |
| B2 connected desktop and TUI | P | Passed on C: updates within 0.5 s; reconnect about 5 s after start | Observed in part: a release desktop build, not the installed package, on one machine, read from screen captures by the operator | Desktop from the installed package: P15-003 and P12 hardware rows (CCR-R3-03) |

### Later code the installed results do not cover

Part A ran on `fc93e98` (2026-11-17). These removal and teardown changes came later. Each is
covered only as stated, not by a Part A rerun.

| Change | Later evidence |
| --- | --- |
| RIG-02 host disconnects its clients (`25f9f0f`) | Part B rerun, one pair |
| RIG-05 joined client's owned PANU profile (`6df2d84`) | Part B joined-client removal, one pair |
| C-02 transactional host leave and removal of a pending closure (`8512c66`, `9750036`, `6151bd1`) | C: removal with a committed closure, abort on an unreadable record, reinstall finishing it, purge (`6151bd1`) |
| BR-02, BR-06 and RV fixes (`7776625` and the 2026-12-12 decisions) | Rig record (`d800003`), one pair; third device open |
| CCR-R1-06 removal of an interrupted host leave (`301b045`) | Software and the isolated package harness only; no installed run |

The isolated package harness (`test-package-upgrade.sh`, `test-maintainer-lifecycle.sh`) runs in
CI on every change, but its layer is mocked (procedure, "Evidence layers"). It does not stand in for
the installed results above.

Owner for the rest:
- An installed rerun of the affected removal cases on the final combined candidate belongs to
  that candidate's package qualification, CCF-VALIDATE-03.
- Its isolated cases and anything installed beyond them belong to the consolidated
  "requalify the affected lifecycle on a named candidate" item (`TODO_CONSOLIDATED.md`,
  Installed cleanup and recovery).

## 2. CR-QUALIFY tasks against the evidence

| Task | Source state | Evidence | Verdict |
| --- | --- | --- | --- |
| CR-QUALIFY-01 prepare a disposable machine, capture versions | [x] | Both Part A records, environment block | Agrees |
| CR-QUALIFY-02 owned and foreign fixtures, remove while active | [x] | Part A rerun A1 and A2 | Agrees (at `fc93e98`) |
| CR-QUALIFY-03 stopped, no Bluetooth, partial backend, repeated, purge variants | [x] | Part A rerun A3 | Agrees, with the running-`bluetoothd` variants handed to Part B (QA-A-07): see section 3 |
| CR-QUALIFY-04 identity survives, purge after cleanup, upgrade and restart | [x] | Part A rerun A2, A3 and A4; C upgrades | Agrees |
| CR-QUALIFY-05 nothing owned left, foreign and forwarding baseline kept | [x] | Part A rerun A5 | Agrees |
| CR-QUALIFY-06 PAN teardown on a designated rig, foreign state compared | [ ] | Part B B1 except the third-device check | Agrees: stays open for the third device |
| CR-QUALIFY-07 adapter recovery and connected UI | [x] | Part B B2 | Agrees, scoped as in section 1 (one adapter, a release desktop build) |
| CR-QUALIFY-08 versioned evidence linked here and in the tracker | [ ] | Records exist and are linked from both | Agrees: stays open while the third-device case is unrun, as its own text requires |

## 3. Part A findings and handed-on cases

| Finding | Resolution |
| --- | --- |
| QA-A-01 reinstall leaves the service disabled | Fixed `8dcf85a`; the rerun observed it fixed |
| QA-A-02 refusal message not shown | Fixed `d31a7b5`; observed |
| QA-A-03 no systemd reload on upgrade | Fixed `8dcf85a`; observed |
| QA-A-04 `nmcli` cannot show `user.data` | Procedure and `ADMINISTRATOR.md` read it over D-Bus (`fc93e98`) |
| QA-A-05 `dummy` cannot carry the client profile | Procedure uses `ifb` |
| QA-A-06 the fixture leaves two active networks | Documented in the procedure as expected for those cases |
| QA-A-07 the "with `bluetoothd` running" variants need an adapter, handed to Part B | **Resolved here, in part.** The joined-client variant was observed with Bluetooth running in Part B, with a real joined client rather than the fixture. The unknown-role variant with `bluetoothd` running was never run anywhere. It stays **open**, owned by CR-QUALIFY (procedure A3 "Unknown active role"), as an installed-system case for a machine with an adapter. It is not called complete |
| QA-A-08 health is Error, not "degraded", with no adapter | Procedure wording aligned |
| QA-A-09 runbook order | Procedure fixed |
| QA-A-10 an owned profile left when activation fails | Still accurate: a failed join's partial IP setup keeps joins blocked until P6-009 reconciliation (`apps/daemon/src/join_network.rs`), and production join is closed. Owned by P6-009 |

## 4. Summaries against the records (document agreement)

| Summary | Agreement |
| --- | --- |
| Procedure status line: "Part B IN PROGRESS (B1 host teardown PASSED …)" | **Stale.** It predates B1's joined-client half and B2, both passed the same day. A dated note is added in this change; the old text is kept |
| `CODE_REVIEW_REMEDIATION_TODO.md` CR-QUALIFY section | Agrees: Part A rerun, B1 both halves, B2 and the `6151bd1` checks; 06 and 08 open for the third device |
| `HARDWARE_ACCEPTANCE_BACKLOG.md` package removal cleanup | Agrees. Its "tested only with fakes" opening sentence is the dated 2026-11 text, followed by the later runs |
| `TODO_CONSOLIDATED.md` CR-QUALIFY/CR-CLOSEOUT row | Agrees ("Part A and scoped Part B evidence exist; keep CR-QUALIFY-06/08 … open") |
| `TODO_CONSOLIDATED.md` Installed cleanup and recovery items | Agree with the records ("Part A passed on the November VM rerun … third-device … remain open"). They do not mention the C checks at `6151bd1`; CCR-R3-05 adds that |
| `TODO_CONSOLIDATED.md` BR-05 "update the current-status references" item | The references it asks for now exist in the remediation TODO and the tracker. The box is a summary item; its state is reconciled in CCR-R3-05 |

## 5. Package wording

| Text | Says | Agreement |
| --- | --- | --- |
| `packaging/debian/control.in` | The CLI and terminal app run as the invoking user and ask the daemon for every change, which PolicyKit authorizes; the desktop app is separate | Agrees with SPEC, the TUI's four changes and `USER_GUIDE.md` |
| `packaging/debian/control-desktop.in` | Shows status; creates and leaves networks, reconnects, renames, diagnoses; every change authorized by PolicyKit | Agrees with the bridge's mutations in `CLAUDE.md` (support-bundle export is a local file, not a daemon change) |
| `P15-001-PACKAGE-MANIFEST.md` | The TUI makes the desktop app's changes since 2026-12-11 | Agrees |

Observation: the package metadata was built and inspected in CCR-VALIDATE (`5d89b3b`,
`6151bd1`), and `build-package.sh` checks the file list against the manifest. Installing it does
not show the wording to a user, so there is nothing further to observe.

## 6. Local, remote and no-agent authorization guidance

Policy (`P5-007-AUTHORIZATION.md`, 2026-12-12): `allow_any=auth_admin`, `allow_inactive=auth_admin`,
`allow_active=auth_admin_keep`. A remote session is asked every time. With no agent (typically SSH)
the change is refused as "no password prompt could be shown", and the documented route is the same
command with `sudo`. Root is allowed.

| Text | Says | Agreement |
| --- | --- | --- |
| `P5-007-AUTHORIZATION.md` | As above | Source of the policy |
| `TROUBLESHOOTING.md` Permission denied | The three refusal cases; no agent means `sudo blueroute …` or `sudo blueroute-tui`; remote is asked every time | Agrees |
| `USER_GUIDE.md` (terminal app paragraph) | Same, and run the one `sudo blueroute …` command shown | Agrees |
| `USER_GUIDE.md` troubleshooting table, Permission denied | Said "do not substitute `sudo blueroute`" | **Contradicted** the policy, the troubleshooting guide and every front end. **Corrected in this change** to point at the refusal's own advice |
| CLI (`error_guidance.rs`), TUI (`actions.rs`), desktop (`text.ts`) | No prompt: run the same command with `sudo`; dismissed: try again, no `sudo`; not allowed: ask an administrator | Agrees, with tests in each |

What installed systems observed:

| Case | Observed? |
| --- | --- |
| Root over SSH (`sudo blueroute …`) is allowed | Yes: on the rig's client machine, `d800003` ([rig record](BR-RIG-EVIDENCE-2026-12-12.md), tests 3 and host close) |
| A remote desktop session (xrdp) with an agent | Yes, once: on the rig host at `d800003`, `blueroute network leave` run as the desktop user without `sudo`; PolicyKit asked for the administrator password through the session's agent, and the leave completed ([rig record, test 1](BR-RIG-EVIDENCE-2026-12-12.md#test-1--host-leave-with-a-joined-client-br-02-passed)). Whether it asks again for every change was not recorded |
| No agent: refused as "no password prompt could be shown" | Not observed on an installed system; tests only |
| Prompt dismissed | Not observed on an installed system; tests only |
| Local seat, password remembered (`auth_admin_keep`) | The 2026-09-01 [live proof](P5-007-HARDWARE-EVIDENCE-2026-09-01.md) predates the 2026-12-12 policy and the typed refusals |

The open cases are owned by BR-05 (`TODO_CONSOLIDATED.md`, "Confirm the exact installed behavior
before making a new local, remote or SSH authorization claim") and P5-007. No new claim is made
here.

## 7. Prior deferrals, resolved explicitly

| Deferral | Resolution |
| --- | --- |
| C-03-06 item 4: full Part A/B row comparison, handed to CCR-QUALIFY (BR-05) and not recorded | **Completed** as a document comparison by sections 1 to 5. Two summary defects were found and corrected here: the procedure status line and the `USER_GUIDE.md` table row |
| C-03-06 item 3: installed recheck of the no-agent and remote guidance, handed to BR-05 | **Completed in part.** Root over SSH and one prompted change in an xrdp session were observed. The no-agent refusal, the dismissed prompt and "asked every time" remotely were not, and stay **open** with BR-05 and P5-007 (section 6). The documents now agree |
| QA-A-07: the running-`bluetoothd` variants, handed to Part B | Joined client: covered by Part B. Unknown role: **kept open** under CR-QUALIFY (section 3) |
| QA-A-10: join path partial profile | Kept as a documented limitation under P6-009 (section 3) |

Corrected in this change, outside the comparison: three committed documents still named the rig
machines (`CR-QUALIFY-B-EVIDENCE-2026-12-11.md`, `CODE_REVIEW_REMEDIATION_TODO.md` and `TODO.md`).
They now use roles.
