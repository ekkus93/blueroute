# Original task comparison at leaf and acceptance level (CCR-R3-03)

**Date** · 2026-12-13  
**Source compared** · [TODO.md](TODO.md) and the task register of
[TODO_CONSOLIDATED.md](TODO_CONSOLIDATED.md), both unchanged since `b5d7b41`  
**Inventory** · [CCF-ORIGINAL-TASK-INVENTORY.md](CCF-ORIGINAL-TASK-INVENTORY.md) (CCF-BASE-04): the
same rows, line numbers and source states; this document adds the verdicts  
**Owner** · [CCR-R3-03](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3--finish-reconciliation-and-make-the-register-reliable)
· requirement [CF-DOC-03](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_SPEC.md#ccr-r3-registers-comparisons-and-completion-evidence)

*Later (2026-12-13, CCF-CLOSEOUT-01): `TODO.md` has changed since this comparison: the
CCR-R3-05 dated notes and status corrections it led to, and the redaction of host names and
addresses. The line numbers here remain those of `b5d7b41` (`git show b5d7b41:docs/TODO.md`).*

This is the comparison the C-03 reconciliation promised and did not finish: C-03-02 and C-03-07
compared task IDs and coarse status only. Here every original task is compared item by item:
- every checkbox, including nested ones;
- every unboxed bullet;
- every acceptance clause;
- every dated evidence note under an acceptance heading.

Each item keeps its `TODO.md` line, depth and source checkbox state, and gets its own
evidence-based verdict, separate from that state. Each task then gets a derived status in the
consolidated vocabulary, compared with its consolidated row. Counting IDs is supplemental to
this inspection, not a substitute for it.

**Verdicts.**
- **Met**: satisfied for the item's stated scope, with checked evidence.
- **Met (scoped)**: satisfied only within a narrower scope than the text implies, such as one
  adapter pair, software or simulation only, or an installed system without a physical run. The
  limit is named.
- **Open**: not satisfied, or without adequate evidence. The owner is named; normally that is the
  original task.
- **Contradicted**: the source checkbox state, or a status claim, conflicts with the evidence.
- **Out of scope**: excluded by recorded policy, for example internet sharing (P18) off for v1, or
  production join closed until authenticated P7 transport and P6-004's decision.
- **Context**: not a requirement itself, for example a list-introducing bullet or a dated
  evidence note, which is summarized instead.

**What this establishes and what it does not.** This is a documentation and source comparison.
Its evidence is:
- dated notes and records in the repository;
- the presence of the named code and tests, checked by search;
- CI and commit references already recorded.

It does not rerun tests, and it does not repeat or extend any installed or physical observation.
A hardware verdict is scoped to the adapters and machines its record names. Where this
comparison finds a consolidated row or a checkbox out of step with the evidence, it records that
here. It does not change the original checkboxes, which stay with their tasks. The consolidated
register is a summary, and [TODO.md](TODO.md) wins where the two differ. The status changes this
comparison implies for the consolidated summary are made in CCR-R3-05.

**Method.** Six reviewers each took a group of phases with the same written brief. Each item
verdict cites a `TODO.md` line, a record, a test or a source path, and software claims were
spot-checked by search. A local merge step rejected the result unless every inventory line had
exactly one verdict and every task one summary. The coordinating author checked the merged
result, in particular every Contradicted item and every difference from the consolidated
register. It changed two reviewer verdicts:
- `TODO.md:2000` (P7-004) moved from Contradicted to Met (scoped). That is the rule applied to
  every box that is unticked while production join stays closed but has rig evidence from the
  experimental-join build.
- `TODO.md:2228` (P8-004, tree graphs) moved from Met to Open. Its only branching test graph has
  every link failed or disconnected.

It also sampled other verdicts against their lines.

**P6-012**, the 155th task, is compared here with its consolidated row recorded as missing. The
C-03-02 snapshot (154 IDs) predates it. A row is added to the consolidated register in this
change.

## Counts

| Kind | Items | Met | Met (scoped) | Open | Contradicted | Out of scope | Context |
| --- | --- | --- | --- | --- | --- | --- | --- |
| checkbox | 634 | 386 | 69 | 136 | 1 | 41 | 1 |
| unboxed | 27 | 25 | 2 | 0 | 0 | 0 | 0 |
| acceptance | 186 | 73 | 51 | 39 | 0 | 11 | 12 |
| evidence note | 78 | 0 | 0 | 0 | 0 | 0 | 78 |
| All | 925 | 484 | 122 | 175 | 1 | 52 | 91 |

Tasks: 155. Consolidated status agrees for 144 and differs for 11.

## Tasks whose consolidated status differs

| Task | Consolidated | Derived | Why |
| --- | --- | --- | --- |
| [P6-002](#p6-002) | Recheck | Verified | BR-03 boxes ticked; C-01 fixed 3e578b9, CCR-VALIDATE passed on 6151bd1 and repair plus rediscovery repeated on b227d5e 2026-12-13; all items met on recorded adapters |
| [P6-006](#p6-006) | Partial | Verified | Every TODO item and the acceptance is met on one adapter pair 2026-12-11 with PAN-bound traffic; the register's extra isolation/contention/cleanup conditions are not TODO criteria (scope one pair) |
| [P6-012](#p6-012) | missing | Verified | No register row; fix 89c5fb8 with private-bus tests in CI and rig trials on two Intel controllers (scoped) |
| [P11-001](#p11-001) | Recheck | Partial | BR-01 dropped refresh fixed in a803616 with trailing-read tests; only the real text-only console run remains open |
| [P8-004](#p8-004) | Verified | Partial | All boxes met in software, but the acceptance clause on tree graphs has no test routing through a healthy tree (coordinator recheck); the rest is covered |
| [P12-005](#p12-005) | Verified | Partial | Software done, but no recorded GUI create on a live daemon/hardware (TODO.md:2735, HARDWARE_ACCEPTANCE_BACKLOG.md:44); register's 'scoped host observations' were CLI creates |
| [P13-009](#p13-009) | Recheck | Verified | BR-04 overlap defect fixed in 9d499ec with regressions run in the CCR-VALIDATE candidate; software-only per BR-RIG-EVIDENCE-2026-12-12.md:102, so Recheck is stale |
| [P15-001](#p15-001) | Partial | Verified | Register cites stale TUI metadata, but control.in and the manifest already describe the authorized TUI (REMEDIATION_EVIDENCE C-03 item 2); all items met and the file list is checked against the manifest |
| [P15-005](#p15-005) | Recheck | Partial | BR-02 decision accepted (b1ee6a5) and RIG-02 fixed, so no contradicted claim remains; open items are the unticked NAT/firewall check and the unrun third-device case |
| [P16-007](#p16-007) | Open | Partial | Simulated client-only policy is covered by core tests (topology_policy), which TODO.md:3183 allows to be software-qualified; device evidence and PANU-only join remain open |
| [P17-003](#p17-003) | Recheck | Partial | SPEC current-state section now matches code (1d14f2f, bfe24f4); no live contradiction found, only the unfinished ADR/SPEC row comparison and BR-05 boxes |

## Contradicted items

| Task | Line | Source state | Text | Finding |
| --- | --- | --- | --- | --- |
| [P11-002](#p11-002) | `TODO.md:2591` | [x] | device count (on a host, "Connected devices: N" counts authenticated control sessions f... | Ticked text says 'Connected devices: N' from authenticated sessions, 'not reported' otherwise; current pages.rs shows 'N devices' from NetworkSummary.member_count (durable members, single_star.rs list_networks) and 0 when the record is unreadable. *Later (2026-12-13): the guessed zero is fixed: an unreadable record now shows "devices not reported" (`apps/tui/src/pages.rs`, with a regression test). The count is the network's member count, as on the desktop.* |

## Comparison

### P0-001

Define Rust workspace · `TODO.md:200` · status line: none · consolidated row: Verified (line 333)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:333`) · **Derived** · Verified · **Agrees**: Workspace with all crates/apps builds in locked CI; domain types live in core/protocol only

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 202 | checkbox | 0 | [x] | Create root Cargo workspace. | Met | Root Cargo.toml [workspace] lists all crates and apps (resolver 3, edition 2024); cargo check --workspace --locked runs in CI (.github/workflows/ci.yml, Check workspace step) |
| 203 | checkbox | 0 | [x] | Add: | Context | List-introducing bullet for the crate/app members below |
| 204 | unboxed | 1 | — | `crates/blueroute-core` | Met | crates/blueroute-core exists and is a workspace member (Cargo.toml) |
| 205 | unboxed | 1 | — | `crates/blueroute-protocol` | Met | crates/blueroute-protocol exists and is a workspace member (Cargo.toml) |
| 206 | unboxed | 1 | — | `crates/blueroute-linux` | Met | crates/blueroute-linux exists and is a workspace member (Cargo.toml) |
| 207 | unboxed | 1 | — | `crates/blueroute-client` | Met | crates/blueroute-client exists and is a workspace member (Cargo.toml) |
| 208 | unboxed | 1 | — | `apps/daemon` | Met | apps/daemon exists and is a workspace member (Cargo.toml) |
| 209 | unboxed | 1 | — | `apps/cli` | Met | apps/cli exists and is a workspace member (Cargo.toml) |
| 210 | unboxed | 1 | — | `apps/tui` | Met | apps/tui exists and is a workspace member (Cargo.toml) |
| 211 | unboxed | 1 | — | `apps/desktop` | Met | apps/desktop and apps/desktop/src-tauri are workspace members (Cargo.toml) |
| 212 | checkbox | 0 | [x] | Build placeholder crates. | Met | Placeholders long since replaced by real crates; all build under cargo check/clippy/test --workspace --locked in CI |
| 216 | acceptance | 0 | — | `cargo check --workspace` succeeds. | Met | CI step 'Check workspace' runs cargo check --workspace --locked on push to master and PRs (.github/workflows/ci.yml:59) |
| 217 | acceptance | 0 | — | Shared domain types are not duplicated in applications. | Met | IDs and domain types defined once in blueroute-core (id.rs define_id!, capability.rs, topology.rs); every app Cargo.toml depends on blueroute-core/protocol; no NodeId/NetworkId struct defined under apps/ |

### P0-002

Pin development toolchain policy · `TODO.md:219` · status line: none · consolidated row: Partial (line 334)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:334`) · **Derived** · Partial · **Agrees**: Toolchain, Debian and Node pins documented; running the documented checks on a clean Debian machine is still unrecorded

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 221 | checkbox | 0 | [x] | Add `rust-toolchain.toml` or documented minimum stable Rust. | Met | rust-toolchain.toml pins channel 1.95.0 with clippy/rustfmt; workspace rust-version = 1.95 (Cargo.toml); docs/DEVELOPMENT.md:7 |
| 222 | checkbox | 0 | [x] | Document Debian development dependencies. | Met | docs/DEVELOPMENT.md 'Debian packages' section (line 9 on) lists build and runtime packages |
| 223 | checkbox | 0 | [x] | Document Node/package-manager requirements when Tauri frontend work begins. | Met | docs/DEVELOPMENT.md:75-85 pins Node 26.13.0 / npm 11.20.0 (.node-version, engines, engine-strict) and requires npm ci; CI verifies both versions (ci.yml:262-263) |
| 224 | checkbox | 0 | [x] | State clearly that Debian is the initial development baseline, not the only architectur... | Met | docs/DEVELOPMENT.md:5 says Debian 13 is a practical baseline, not a statement that the architecture is Debian-only |
| 228 | acceptance | 0 | — | A clean supported Debian machine can run documented checks. | Open | No record of the documented dev checks (cargo check/clippy/test, npm checks) run on a clean Debian machine; Part A clean VM (CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md) covers package install only. Owner: P0-002 |

### P0-003

Establish formatting and linting · `TODO.md:230` · status line: none · consolidated row: Verified (line 335)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:335`) · **Derived** · Verified · **Agrees**: rustfmt, strict Clippy, Prettier and oxlint all enforced in CI; BNEP unsafe exception is confined by a CI step

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 232 | checkbox | 0 | [x] | Configure rustfmt. | Met | rustfmt.toml (edition 2024, max_width 100); CI 'Check formatting' runs cargo fmt --all -- --check (ci.yml:41) |
| 233 | checkbox | 0 | [x] | Configure clippy policy. | Met | [workspace.lints] clippy all=warn, dbg_macro=deny, unsafe_code=deny (Cargo.toml); CI runs clippy --all-targets --locked -D warnings (ci.yml:62); BNEP unsafe exception confined by CI step (ci.yml 'Confine unsafe code') |
| 234 | checkbox | 0 | [x] | Add frontend formatting/linting when frontend exists. *(Prettier formats; since 2026-11... | Met | apps/desktop/package.json format/format:check (prettier 3.9.10) and lint (oxlint --deny-warnings); apps/desktop/.oxlintrc.json; CI runs format:check and lint (ci.yml:269,272) |
| 238 | acceptance | 0 | — | `cargo fmt --all -- --check` passes. | Met | Enforced by the required CI 'Check formatting' step (ci.yml:41) on every push/PR; CLAUDE.md lists it as a required check |
| 239 | acceptance | 0 | — | `cargo clippy --workspace --all-targets` passes under agreed policy. | Met | CI runs cargo clippy --workspace --all-targets --locked -- -D warnings (ci.yml:62); agreed policy is workspace lints in Cargo.toml |

### P0-004

Establish CI baseline · `TODO.md:241` · status line: none · consolidated row: Verified (line 336)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:336`) · **Derived** · Verified · **Agrees**: Push/PR CI with Rust, frontend and failure probe; note the TODO.md:74 overview row and the 2026-10-23 note still say in progress for frontend, which is stale

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 243 | checkbox | 0 | [x] | Add GitHub Actions for formatting, clippy, tests, and build. | Met | .github/workflows/ci.yml Rust job: fmt check, cargo check, clippy -D warnings, cargo test --workspace --locked, plus package build steps |
| 244 | checkbox | 0 | [x] | Add frontend checks when introduced. *(2026-11-12: the `desktop-frontend` CI job pins N... | Met | ci.yml desktop-frontend job (line 245): pinned Node/npm verified, npm ci, format:check, lint, typecheck, npm test, npm run build |
| 245 | checkbox | 0 | [x] | Cache dependencies without masking lockfile errors. | Met | actions/cache keyed on hashFiles(Cargo.lock) (ci.yml:30-38) while every cargo step uses --locked; frontend uses npm ci against package-lock.json |
| 249 | acceptance | 0 | — | CI runs on pull requests and `master`. | Met | ci.yml 'on: push: branches [master]' and 'pull_request' (ci.yml:3-6) |
| 250 | acceptance | 0 | — | Deliberate formatting/test failures are detected. | Met | Test failure: CI probe step runs deliberate_ci_failure_probe (crates/blueroute-protocol/tests/ci_failure_probe.rs) and asserts FAILED (ci.yml:67-80); formatting: real CI run 39193867441 failed at cargo fmt check (P7-004-HOST-OWNERSHIP-INCIDENT-2026-10-18.md:10) |
| 252 | evidence note | 0 | — | **P0-004 deliberate Rust test-failure CI probe (software-only, 2026-10-23):** Added `cr... | Context | 2026-10-23 software-only: ignored failing probe test plus CI step verified at 0706756c, CI 39920496143; its 'stays IN PROGRESS for frontend' clause is superseded by the 2026-11-12 desktop-frontend job (TODO.md:244) |

### P0-005

Add development documentation · `TODO.md:254` · status line: none · consolidated row: Verified (line 337)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:337`) · **Derived** · Verified · **Agrees**: CONTRIBUTING.md and DEVELOPMENT.md cover quick start, test classes, task IDs and platform terminology

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 256 | checkbox | 0 | [x] | Add contributor quick start. | Met | CONTRIBUTING.md 'Start here' steps plus docs/DEVELOPMENT.md setup and check commands |
| 257 | checkbox | 0 | [x] | Explain deterministic tests vs physical Bluetooth tests. | Met | CONTRIBUTING.md:18-20 'Tests and evidence' separates deterministic tests from physical Bluetooth validation |
| 258 | checkbox | 0 | [x] | Document task-ID convention. | Met | CONTRIBUTING.md:12-14 'Task IDs' section (stable IDs like P4-003, reference in commits/evidence) |
| 259 | checkbox | 0 | [x] | Document platform-support terminology: supported, tested, experimental, unsupported. | Met | CONTRIBUTING.md:26-29 defines Supported, Tested, Experimental, Unsupported |
| 263 | acceptance | 0 | — | Contributors understand that one successful computer model does not establish a univers... | Met | CONTRIBUTING.md:3 and :20 state one computer/controller result is evidence for that combination only; never infer global limits from one adapter |

### P1-001

Inventory initial test systems · `TODO.md:271` · status line: none · consolidated row: Partial (line 343)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:343`) · **Derived** · Partial · **Agrees**: Only the Dell Chromebook 3100 fixture is open; the consolidated summary's 'identify drivers, firmware, services' gap is already recorded except H firmware

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 273 | checkbox | 0 | [x] | Record every available Linux test machine used for early work. (2026-12-11: the two rig... | Met (scoped) | docs/platforms/RIG-2026-12-11.md records the two rig machines H and C; August P4 machines only in their own P4 evidence files. Limit: machines used up to 2026-12-11 |
| 274 | checkbox | 0 | [x] | Record vendor/model only for reproducibility. (2026-12-11, [rig reports]) | Met | RIG-2026-12-11.md 'Platform identity': AZW SER mini PC and Google Kefka Chromebook, recorded for reproducibility only (header) |
| 275 | checkbox | 0 | [x] | Record Bluetooth controller/chipset identifiers. (2026-12-11, [rig reports]) | Met | RIG-2026-12-11.md: Intel AX200 USB 8087:0029 (HCI 11) and Intel USB 8087:0a2a (HCI 8) |
| 276 | checkbox | 0 | [x] | Record kernel driver/module and firmware information where useful. (2026-12-11, [rig re... | Met (scoped) | RIG-2026-12-11.md: btusb 0.8 on both; firmware recorded for C only, H firmware not recorded (needs root), acceptable under 'where useful' |
| 277 | checkbox | 0 | [x] | Record distribution, kernel, BlueZ, NetworkManager, and systemd versions. (2026-12-11,... | Met | RIG-2026-12-11.md: Debian 13, kernels 6.12.118/6.12.69, BlueZ 5.82, NetworkManager 1.52.1, systemd 257.13/257.9 |
| 278 | checkbox | 0 | [x] | Capture relevant `bluetoothctl show`, `btmgmt info`, `lsusb`/`lspci`, and network infor... | Met (scoped) | RIG-2026-12-11.md has btmgmt supported settings, USB IDs, bus/driver and other networking; raw bluetoothctl show output not reproduced and addresses omitted |
| 279 | checkbox | 0 | [ ] | Include Dell Chromebook 3100 units as initial fixtures if available. | Open | No Dell Chromebook 3100 used; RIG report notes C is 'not a Dell Chromebook 3100'. Owner: P1-001 (if units become available) |
| 283 | acceptance | 0 | — | Versioned reports exist under `docs/hardware/` or `docs/platforms/`. | Met | docs/platforms/RIG-2026-12-11.md and docs/platforms/CAPABILITY_MATRIX.md are versioned in git |
| 284 | acceptance | 0 | — | Reports describe capability evidence, not product requirements. | Met | RIG-2026-12-11.md header: describes what the two machines did, not what BlueRoute requires; CAPABILITY_MATRIX.md says model info does not define behavior |

### P1-002

Verify basic Bluetooth stability · `TODO.md:286` · status line: none · consolidated row: Partial (line 344)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:344`) · **Derived** · Partial · **Agrees**: Reboot test open; quirks are already recorded in RIG-2026-12-11.md, so the consolidated 'record quirks' remainder is stale

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 288 | checkbox | 0 | [x] | Confirm adapter power state changes reliably. (2026-12-11: adapter off/on and unplug/re... | Met (scoped) | P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md 'Adapter power-off and unplug (P13-004)' and CR-QUALIFY-B B2; one adapter pair, unplug simulated by btusb unbind (join evidence 'Not run') |
| 289 | checkbox | 0 | [x] | Confirm discovery. (2026-12-11: a join finds the host by scanning, RIG-19 in [join evid... | Met (scoped) | P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md RIG-19: client finds host by its own scan; RIG report discovery=yes measured; one pair only |
| 290 | checkbox | 0 | [x] | Pair two compatible Linux nodes. (2026-12-11, several times; [rig reports]) | Met (scoped) | RIG-2026-12-11.md capabilities: pairing measured several times on H and C; one pair only |
| 291 | checkbox | 0 | [x] | Disconnect/reconnect repeatedly. (2026-12-11: link drops, `bluetoothd` and daemon resta... | Met (scoped) | P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md client restarts/link loss and bluetoothd restart rows (RIG-16, RIG-28), reconnect each time; one pair, losses simulated |
| 292 | checkbox | 0 | [ ] | Test after reboot. | Open | Not run: join evidence 'Not run' lists client or host reboot (rig machine not rebooted). Owner: P1-002 / HARDWARE_ACCEPTANCE_BACKLOG.md |
| 293 | checkbox | 0 | [x] | Record driver/firmware quirks. (2026-12-11, quirks in [rig reports]) | Met (scoped) | RIG-2026-12-11.md 'Quirks' (AX200 stuck after reset, bond lost after replug, NM/udev PAN quirks); observed on these two controllers only |
| 297 | acceptance | 0 | — | Reproducible pairing/reconnection procedures and results exist for the tested combination. | Met (scoped) | Procedures and results in CR-QUALIFY-PROCEDURE.md, CR-QUALIFY-B-EVIDENCE-2026-12-11.md and P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md for the one H/C combination; reboot case missing |

### P1-003

Prove manual PANU/NAP connectivity · `TODO.md:299` · status line: none · consolidated row: Partial (line 345)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:345`) · **Derived** · Partial · **Agrees**: Manual PAN, IPv4, ping, TCP and UDP met on one pair; Wi-Fi-off data-path isolation open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 301 | checkbox | 0 | [x] | Create one NAP and one PANU with existing Linux tooling/APIs. (2026-12-11: BlueZ `Netwo... | Met (scoped) | CR-QUALIFY-B-EVIDENCE-2026-12-11.md B1: BlueZ NetworkServer1 NAP and Network1 PANU between H and C |
| 302 | checkbox | 0 | [x] | Confirm BNEP interface creation. (2026-12-11, B1 in [Part B evidence]) | Met (scoped) | CR-QUALIFY-B-EVIDENCE-2026-12-11.md B1: bnep0 created on the client (line 42) |
| 303 | checkbox | 0 | [x] | Assign working IPv4 configuration. (2026-12-11: by hand in B1, from a NetworkManager pr... | Met (scoped) | B1 manual ip addr add on bnep0 (CR-QUALIFY-B:42); NetworkManager PANU profile with lease address when joining (RIG-05, P1-004 ADR) |
| 304 | checkbox | 0 | [x] | Ping both directions. (2026-12-11, [join evidence]) | Met (scoped) | Ping C to H 100/100 (P6-JOIN evidence:81); ping H to C 5/5 (CR-QUALIFY-B-EVIDENCE-2026-12-11.md:157); one pair |
| 305 | checkbox | 0 | [x] | Run TCP traffic. (2026-12-11: 16 MiB each way with matching hashes, iperf3; [join evide... | Met (scoped) | P6-JOIN evidence:83-88: 16 MiB TCP each way with matching SHA-256, iperf3 1.62/1.64 Mbit/s; one pair |
| 306 | checkbox | 0 | [x] | Run UDP traffic. (2026-12-11, [join evidence]) | Met (scoped) | P6-JOIN evidence:85-86: UDP 256 x 1 KiB paced 0 lost both ways, unpaced bursts lost 1-5; one pair |
| 307 | checkbox | 0 | [ ] | Disable Wi-Fi during acceptance to prove the data path. (Not run 2026-12-11: C's Wi-Fi... | Open | Not run: C's Wi-Fi must stay up (TODO.md:307, rig policy); traffic addressed to PAN IPs only, so the data path is not isolated. Owner: P1-003 / hardware backlog |
| 311 | acceptance | 0 | — | Two compatible Linux nodes exchange ordinary TCP/IP over Bluetooth PAN. | Met (scoped) | TCP/UDP/SSH over PAN between H and C (P6-JOIN evidence 'Traffic'); scoped to one pair with Wi-Fi up |
| 312 | acceptance | 0 | — | Exact hardware/software combination and commands are documented. | Met | RIG-2026-12-11.md platform identity plus commands in CR-QUALIFY-B (ip addr, ping, BlueZ calls) and P6-JOIN evidence (iperf3, sha256 transfers) |

### P1-004

Determine NetworkManager vs direct BlueZ responsibility · `TODO.md:314` · status line: none · consolidated row: Verified (line 346)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:346`) · **Derived** · Verified · **Agrees**: Accepted ADR grounded in rig tests; scoped to the one adapter pair, other stacks unchecked

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 316 | checkbox | 0 | [x] | Prototype PAN setup through NetworkManager. (2026-12-11: RIG-05) | Met (scoped) | RIG-05 in P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md: PANU via NetworkManager Bluetooth profile; rig pair only |
| 317 | checkbox | 0 | [x] | Prototype/inspect BlueZ network APIs where relevant. (`NetworkServer1`, `Network1`, `De... | Met | P1-004-PAN-BOUNDARY-ADR.md decision table uses NetworkServer1, Network1, Device1.Disconnect; also P4-005-PANU.md, P4-006-NAP.md |
| 318 | checkbox | 0 | [x] | Record ownership of NAP registration, PANU connection, IP configuration, and teardown.... | Met | P1-004-PAN-BOUNDARY-ADR.md 'Decision' table: NAP registration, bridge/IPv4, PANU, client IPv4, host/client teardown, package removal owners |
| 319 | checkbox | 0 | [x] | Write an ADR. ([P1-004-PAN-BOUNDARY-ADR.md], 2026-12-11) | Met | docs/P1-004-PAN-BOUNDARY-ADR.md, Status Accepted 2026-12-11 |
| 323 | acceptance | 0 | — | Production boundary is chosen based on reproducible Linux testing, not Chromebook-speci... | Met (scoped) | ADR 'Why' cites rig tests (RIG-05, RIG-02, RIG-06) on a mini PC and a Debian Chromebook; ADR status says not yet checked on other controllers |

### P1-005

Measure single-link baseline · `TODO.md:325` · status line: none · consolidated row: Partial (line 347)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:347`) · **Derived** · Partial · **Agrees**: Throughput, UDP, latency, CPU/memory and 30-min transfer met on one pair; distance/radio conditions open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 327 | checkbox | 0 | [x] | TCP throughput. (2026-12-11, one adapter pair: 1.62/1.64 Mbit/s each way; [join evidenc... | Met (scoped) | RIG-2026-12-11.md Performance and P6-JOIN evidence:87-88: 1.62/1.64 Mbit/s; one adapter pair, desk distance |
| 328 | checkbox | 0 | [x] | UDP behavior. (2026-12-11: paced 256 × 1 KiB lost 0; unpaced bursts lost 1–5) | Met (scoped) | RIG-2026-12-11.md UDP row: paced 0 lost, unpaced bursts lost 1-5; one pair |
| 329 | checkbox | 0 | [x] | latency/loss. (2026-12-11: idle RTT 28–32 ms, 1–3 s under bulk load; ping 100/100) | Met (scoped) | RIG-2026-12-11.md Latency row: idle RTT 28-32 ms, ping 100/100 avg 47.6 ms, 1-3 s under load; one pair |
| 330 | checkbox | 0 | [x] | CPU/memory. (2026-12-11, after RIG-20/23/27/28: daemon CPU 0.07% idle, 0.58% hosting on... | Met (scoped) | RIG-2026-12-11.md Daemon CPU/memory rows (0.07%-1.09% CPU, 7.5-11 MiB RSS); one pair |
| 331 | checkbox | 0 | [x] | sustained transfer. (2026-12-11: 30 min TCP C→H at 1.60 Mbit/s average, 0 retransmits,... | Met (scoped) | RIG-2026-12-11.md Sustained transfer: 30 min TCP C to H, 1.60 Mbit/s, 0 retransmits; one direction only, one pair |
| 332 | checkbox | 0 | [ ] | practical distances/radio conditions. | Open | RIG-2026-12-11.md 'Distance / radio': desk distance only, 2.4 GHz environment not controlled. Owner: P1-005 / hardware backlog |
| 336 | acceptance | 0 | — | Results include complete platform/adapter/version metadata. | Met (scoped) | RIG-2026-12-11.md platform identity is near-complete in CAPABILITY_MATRIX format; H firmware missing |

### P1-006

Measure simultaneous PAN connection limits · `TODO.md:338` · status line: none · consolidated row: Open (line 348)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:348`) · **Derived** · Open · **Agrees**: No multi-client run (needs a third machine); only an unmeasured conservative default ceiling of 4 exists

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 340 | checkbox | 0 | [ ] | Add PANU clients one at a time. | Open | Only one client ever attached (RIG report observed_peer_max=1); needs a third machine. Owner: P1-006 |
| 341 | checkbox | 0 | [ ] | Exercise simultaneous traffic. | Open | No multi-client traffic run (join evidence 'Not run': anything needing a third device). Owner: P1-006 |
| 342 | checkbox | 0 | [ ] | Record stable and unstable counts. | Open | practical_peer_limit unknown on both rig machines (RIG-2026-12-11.md). Owner: P1-006 |
| 343 | checkbox | 0 | [ ] | Record failure modes. | Open | No multi-client failure modes recorded. Owner: P1-006 |
| 344 | checkbox | 0 | [ ] | Repeat on more than one adapter/controller class as hardware becomes available. | Open | No multi-client run on any controller class. Owner: P1-006 / P1-009 |
| 348 | acceptance | 0 | — | BlueRoute has per-platform evidence and a conservative capability-policy approach. | Open | No per-platform capacity evidence; conservative ceiling exists (capability_report.rs CONSERVATIVE_ACTIVE_PEER_CEILING=4, CapabilitySource::ConservativeDefault) but is unmeasured. Owner: P1-006 |
| 349 | acceptance | 0 | — | No global peer-count constant is inferred from one controller. | Met (scoped) | Ceiling 4 is a labelled conservative default (capability_report.rs:22, RIG report 'policy ceiling stays the conservative default'), not inferred from a measurement; still a single global default pending P1-006 data |

### P1-007

Test suspend/resume and range loss · `TODO.md:351` · status line: none · consolidated row: Partial (line 349)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:349`) · **Derived** · Partial · **Agrees**: Recovery requirements documented and simulated losses exercised; real suspend/resume, real range loss and resulting stale state open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 353 | checkbox | 0 | [ ] | Suspend NAP and PANU where platform supports suspend. | Open | Not run: RIG-2026-12-11.md suspend_resume unknown, neither machine may be suspended; SPEC.md:263 'No real suspend has been observed'. Owner: P1-007 |
| 354 | checkbox | 0 | [ ] | Resume and inspect BlueZ/network state. | Open | No real resume observed; only stand-in logind (crates/blueroute-linux sleep_watch test). Owner: P1-007 |
| 355 | checkbox | 0 | [ ] | Move a node out of range and back. | Open | Range loss simulated by blocking/link drop only (RIG report range_recovery 'pass (simulated)', join evidence 'Not run'). Owner: P1-007 |
| 356 | checkbox | 0 | [ ] | Record stale interfaces/profiles/routes. | Open | Stale state recorded only for simulated losses (B1 lingering PANU link, RIG-25/RIG-26), not after suspend or real range loss. Owner: P1-007 |
| 360 | acceptance | 0 | — | Recovery requirements are documented without assuming every Linux node has identical su... | Met (scoped) | Recovery requirements in SPEC.md section 21 (lines 690-712) and SPEC.md:263 (suspend 'where applicable', logind PrepareForSleep handling); written without real suspend/range observations |

### P1-008

Create capability matrix format · `TODO.md:362` · status line: none · consolidated row: Verified (line 350)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:350`) · **Derived** · Verified · **Agrees**: Capability matrix format and code provenance/unknown model in place, two machines recorded in it

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 364 | checkbox | 0 | [x] | Define fields for PANU, NAP, forwarding, practical connection limit, backend, and known... | Met | docs/platforms/CAPABILITY_MATRIX.md 'Core capability fields' (panu, nap, forwarding, practical_peer_limit, backend) and 'Quirks' section |
| 365 | checkbox | 0 | [x] | Distinguish discovered, measured, configured, and conservative-default capabilities. | Met | CAPABILITY_MATRIX.md 'Capability states'; code: CapabilitySource {Discovered, Measured, Configured, ConservativeDefault} (crates/blueroute-core/src/capability.rs) |
| 366 | checkbox | 0 | [x] | Define how unknown capability is represented. | Met | CAPABILITY_MATRIX.md 'unknown' state; NodeCapabilities fields are Option so unknown differs from false (capability.rs) |
| 370 | acceptance | 0 | — | Two different hardware profiles can be represented without code changes. | Met | RIG-2026-12-11.md represents two different machines in the same format; test heterogeneous_nodes_need_no_model_specific_type (capability.rs:91) |

### P1-009

Add second hardware-class validation · `TODO.md:372` · status line: none · consolidated row: Open (line 351)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:351`) · **Derived** · Open · **Agrees**: No materially different hardware class tested or compared (hardware deferred)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 374 | checkbox | 0 | [ ] | Test at least one materially different Linux/Bluetooth system from the initial Chromebo... | Open | Only the H/C rig (both Intel btusb controllers) is recorded; no system class designated and tested as materially different. Owner: P1-009 / P16-006 (HARDWARE_ACCEPTANCE_BACKLOG.md:37) |
| 375 | checkbox | 0 | [ ] | Repeat basic discovery, pairing, PANU/NAP, and traffic tests. | Open | No repeat of discovery/pairing/PAN/traffic on a second hardware class. Owner: P1-009 |
| 376 | checkbox | 0 | [ ] | Compare behavioral differences. | Open | No behavioural comparison recorded. Owner: P1-009 |
| 380 | acceptance | 0 | — | Architecture assumptions that accidentally depend on one controller are identified befo... | Open | Controller-dependent assumptions not yet identified by cross-class testing. Owner: P1-009, before any v1 support claim |

### P2-001

Define stable identifiers · `TODO.md:386` · status line: none · consolidated row: Verified (line 357)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:357`) · **Derived** · Verified · **Agrees**: Typed node/network/link/segment IDs with deterministic serialization and display-name independence tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 388 | checkbox | 0 | [x] | `NodeId`. | Met | define_id!(NodeId) in crates/blueroute-core/src/id.rs |
| 389 | checkbox | 0 | [x] | `NetworkId`. | Met | define_id!(NetworkId) in crates/blueroute-core/src/id.rs |
| 390 | checkbox | 0 | [x] | link/segment identity if needed. | Met | define_id! LinkId and SegmentId in crates/blueroute-core/src/id.rs:117-121 |
| 391 | checkbox | 0 | [x] | Separate human-readable names from authorization identity. | Met | DisplayName is a separate type (id.rs:125); test display_name_is_not_part_of_node_identity |
| 395 | acceptance | 0 | — | IDs serialize deterministically. | Met | Test identifiers_have_deterministic_lowercase_serialization (id.rs:203) |
| 396 | acceptance | 0 | — | Display-name changes do not change identity. | Met | Test display_name_is_not_part_of_node_identity (id.rs:263) |
| 397 | acceptance | 0 | — | Parsing/serialization tests exist. | Met | Tests identifiers_parse_uppercase_and_round_trip_canonically and untrusted_display_names_reject_terminal_and_bidi_control_sequences (id.rs) |

### P2-002

Define node capability model · `TODO.md:403` · status line: none · consolidated row: Verified (line 358)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:358`) · **Derived** · Verified · **Agrees**: Sourced optional capability model with gateway fields and heterogeneity test

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 405 | checkbox | 0 | [x] | Bluetooth adapter usability. | Met | NodeCapabilities.adapter_usable (crates/blueroute-core/src/capability.rs) |
| 406 | checkbox | 0 | [x] | PANU capability. | Met | NodeCapabilities.panu, can_join_pan (capability.rs) |
| 407 | checkbox | 0 | [x] | NAP capability. | Met | NodeCapabilities.nap, can_host_pan (capability.rs) |
| 408 | checkbox | 0 | [x] | routing capability. | Met | NodeCapabilities.routing, can_route (capability.rs) |
| 409 | checkbox | 0 | [x] | network-backend capability. | Met | NodeCapabilities.network_backend with NetworkBackend enum (capability.rs) |
| 410 | checkbox | 0 | [x] | connection policy ceiling. | Met | NodeCapabilities.connection_policy_ceiling (capability.rs) |
| 411 | checkbox | 0 | [x] | optional link-quality/power data. | Met | Optional link_quality (LinkQuality) and power_state (PowerState) fields (capability.rs) |
| 412 | checkbox | 0 | [x] | reserve external-connectivity/gateway fields. | Met | has_internet and willing_to_share_internet reserved fields (capability.rs); sharing stays off per P18 policy |
| 413 | checkbox | 0 | [x] | distinguish `has_internet` from `willing_to_share_internet`. | Met | Separate fields plus test internet_presence_is_distinct_from_willingness_to_share (capability.rs:117) |
| 414 | checkbox | 0 | [x] | track capability source where useful. | Met | Every field is Sourced<T> carrying CapabilitySource (capability.rs) |
| 418 | acceptance | 0 | — | Core can represent heterogeneous Linux nodes without model-specific types. | Met | Test heterogeneous_nodes_need_no_model_specific_type (capability.rs:91); no model-specific types in core |

### P2-003

Define network membership model · `TODO.md:420` · status line: none · consolidated row: Verified (line 359)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:359`) · **Derived** · Verified · **Agrees**: Membership, trust and name/identity separation with legal/illegal transition tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 422 | checkbox | 0 | [x] | local membership state. | Met | MembershipState and NetworkMembership in crates/blueroute-core/src/membership.rs |
| 423 | checkbox | 0 | [x] | trusted/known peers. | Met | PeerMembership with independent trust; tests known_membership_and_trust_are_independent_and_revocable, trusted_peers_are_deterministic (membership.rs) |
| 424 | checkbox | 0 | [x] | network name vs identity. | Met | Test network_name_is_separate_from_network_identity (membership.rs:226) |
| 425 | checkbox | 0 | [x] | join/leave transitions. | Met | Tests legal_join_and_leave_transitions_work and illegal_transition_is_rejected (membership.rs:203,217) |
| 429 | acceptance | 0 | — | Tests cover legal/illegal transitions. | Met | Same tests in membership.rs cover legal and illegal transitions |

### P2-004

Define link and PAN-segment model · `TODO.md:431` · status line: none · consolidated row: Verified (line 360)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:360`) · **Derived** · Verified · **Agrees**: PanLink/PanSegment model with single-star and routed multi-star tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 433 | checkbox | 0 | [x] | Represent PANU/NAP relationship. | Met | PanLink has nap and panu NodeIds; PanSegment keyed by its NAP (crates/blueroute-core/src/topology.rs:39-105) |
| 434 | checkbox | 0 | [x] | Represent link state/health/properties. | Met | LinkState, LinkHealth enums and PanLink state/health/cost (topology.rs) |
| 435 | checkbox | 0 | [x] | Keep a PAN segment separate from the logical BlueRoute network. | Met | PanSegment with SegmentId is distinct from NetworkId/network membership (topology.rs, membership.rs) |
| 439 | acceptance | 0 | — | Single-star and routed multi-star graphs are representable. | Met | Tests single_star_is_representable and routed_multi_star_graph_is_representable (topology.rs:403,426) |

### P2-005

Define topology graph · `TODO.md:441` · status line: none · consolidated row: Verified (line 361)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:361`) · **Derived** · Verified · **Agrees**: Graph operations, reachability, partitions, determinism and CR-F3 regressions tested

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 443 | checkbox | 0 | [x] | Graph operations for nodes/links. | Met | TopologyGraph add/remove node, segment, link (topology.rs:113-260) |
| 444 | checkbox | 0 | [x] | Direct vs routed reachability. | Met | is_directly_reachable, is_routed_reachable, reachability, shortest_path (topology.rs:270-345) |
| 445 | checkbox | 0 | [x] | Failed/unavailable links. | Met | LinkState/LinkHealth; test failed_link_partitions_graph (topology.rs:449) |
| 446 | checkbox | 0 | [x] | Deterministic snapshots. | Met | BTreeMap-backed graph with ordered iterators; test redundant_paths_are_deterministic (topology.rs:467) |
| 450 | acceptance | 0 | — | Tests cover connect/disconnect, partitions, redundant paths, and heterogeneous capabili... | Met | topology.rs tests (failed_link_partitions_graph, redundant_paths_are_deterministic, node_removal_removes_incident_links, CR-F3 regressions at :505); heterogeneous: topology_policy.rs heterogeneous_policy_inputs_validate_without_hardware_models |

### P2-006

Define route model · `TODO.md:452` · status line: none · consolidated row: Verified (line 362)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:362`) · **Derived** · Verified · **Agrees**: Route destinations, next hop, cost, ownership and reserved Internet destination

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 454 | checkbox | 0 | [x] | Prefix/segment destinations. | Met | RouteDestination::{Node, Segment, Prefix(IpPrefix)} (crates/blueroute-core/src/route.rs:34) |
| 455 | checkbox | 0 | [x] | next hop and cost. | Met | Route.next_hop and Route.cost (route.rs:49) |
| 456 | checkbox | 0 | [x] | ownership metadata. | Met | Route.owner: RouteOwner::BlueRouteNetwork(NetworkId) (route.rs:44) |
| 457 | checkbox | 0 | [x] | reserve default/Internet destination semantics. | Met | RouteDestination::Internet reserved; test route_model_reserves_internet_destination (route.rs:70) |
| 461 | acceptance | 0 | — | Model supports local-only v1 and future gateway routing without breaking redesign. | Met | Local destinations plus reserved Internet variant let gateway routes be added without redesign (route.rs); gateway itself out of scope for v1 (P18) |

### P2-007

Define health model · `TODO.md:463` · status line: none · consolidated row: Verified (line 363)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:363`) · **Derived** · Verified · **Agrees**: Separated health components with aggregation tests; client-only classified as Info

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 465 | checkbox | 0 | [x] | healthy/degraded/reconnecting/error concepts. | Met | HealthLevel {Healthy, Degraded, Reconnecting, Error} (crates/blueroute-core/src/health.rs:5) |
| 466 | checkbox | 0 | [x] | separate adapter, runtime prerequisite, membership, link, topology, and gateway health. | Met | NodeHealth fields adapter, runtime_prerequisites, membership, links, topology, gateway (health.rs:47) |
| 467 | checkbox | 0 | [x] | user-facing aggregation rules. | Met | NodeHealth::aggregate with required vs optional components (health.rs:57); tests required_error_wins, optional_feature_error_degrades_instead_of_failing_node |
| 471 | acceptance | 0 | — | A client-only node is not considered unhealthy merely because it lacks NAP capability. | Met | SystemSupportLevel::ClientOnly reported at Info level (crates/blueroute-linux/src/capability_report.rs:328); test classification_distinguishes_supported_modes (:516); topology_policy never assigns client-only as NAP |
| 472 | acceptance | 0 | — | Tests cover representative combinations. | Met | health.rs tests missing_optional_gateway_does_not_hurt_local_network_health, optional_feature_error_degrades_instead_of_failing_node, required_error_wins |

### P2-008

Define typed error taxonomy · `TODO.md:474` · status line: none · consolidated row: Verified (line 364)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:364`) · **Derived** · Verified · **Agrees**: ErrorKind taxonomy with friendly message vs diagnostic context test

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 476 | checkbox | 0 | [x] | unsupported runtime. | Met | ErrorKind::UnsupportedRuntime (crates/blueroute-core/src/error.rs) |
| 477 | checkbox | 0 | [x] | missing/disabled adapter. | Met | ErrorKind::MissingAdapter and AdapterDisabled (error.rs) |
| 478 | checkbox | 0 | [x] | required capability unavailable. | Met | ErrorKind::CapabilityUnavailable (error.rs) |
| 479 | checkbox | 0 | [x] | BlueZ/backend unavailable. | Met | ErrorKind::BluezUnavailable and NetworkBackendUnavailable (error.rs) |
| 480 | checkbox | 0 | [x] | pairing/auth errors. | Met | ErrorKind::PairingFailed and AuthenticationFailed (error.rs) |
| 481 | checkbox | 0 | [x] | PAN/address/route/topology errors. | Met | ErrorKind::PanFailure, AddressConflict, RouteFailure, TopologyFailure (error.rs) |
| 482 | checkbox | 0 | [x] | protocol/state errors. | Met | ErrorKind::ProtocolError and InvalidState (error.rs) |
| 486 | acceptance | 0 | — | UIs can show friendly messages while diagnostics retain low-level context. | Met | CoreError::with_diagnostic; test friendly_message_is_separate_from_diagnostic_context (error.rs:97) |

### P3-001

Define configuration schema · `TODO.md:492` · status line: none · consolidated row: Verified (line 370)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:370`) · **Derived** · Verified · **Agrees**: Versioned validated DaemonConfig with pool, topology, backend and disabled gateway

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 494 | checkbox | 0 | [x] | daemon settings. | Met | DaemonConfig (crates/blueroute-core/src/config.rs:149) with validate() |
| 495 | checkbox | 0 | [x] | display name. | Met | DaemonConfig.display_name: DisplayName (config.rs) |
| 496 | checkbox | 0 | [x] | address-pool policy. | Met | Ipv4AddressPool with validate; tests address_pool_requires_aligned_network, address_pool_requires_segment_prefix_inside_pool (config.rs) |
| 497 | checkbox | 0 | [x] | topology/capability policy overrides. | Met | TopologyPolicy (automatic_role_selection, max_active_links, prefer_ac_powered_hubs); test zero_link_override_is_rejected (config.rs) |
| 498 | checkbox | 0 | [x] | network backend selection field or internal abstraction as appropriate. | Met | BackendPreference {Auto, NetworkManager, SystemdNetworkd, DirectNetlink, Other} (config.rs:115) |
| 499 | checkbox | 0 | [x] | gateway settings reserved and disabled. | Met | GatewayPolicy.sharing_enabled default false and rejected by validate; test internet_sharing_cannot_be_enabled_before_gateway_phase (config.rs:261) |
| 503 | acceptance | 0 | — | Configuration is versioned/validated and contains no hard-coded computer-model policy. | Met | ConfigVersion checked in validate; tests unknown_configuration_version_is_rejected and configuration_has_no_computer_model_policy (config.rs:252,269) |

### P3-002

Implement stable node identity persistence · `TODO.md:505` · status line: none · consolidated row: Verified (line 371)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:371`) · **Derived** · Verified · **Agrees**: Identity generated, owner-only and restart-stable; reboot preservation shown in the Part A VM only

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 507 | checkbox | 0 | [x] | Generate identity first run. | Met | Test first_start_generates_and_persists_identity (crates/blueroute-linux/src/identity.rs:232); wired in apps/daemon/src/main.rs:120 |
| 508 | checkbox | 0 | [x] | Persist securely. | Met | Tests existing_identity_permissions_are_tightened, symlink_identity_path_is_rejected_without_reading_or_replacing_target (identity.rs); StateDirectoryMode=0700 (packaging/systemd/blueroute.service) |
| 509 | checkbox | 0 | [x] | Recover after restart. | Met | Test restart_recovers_existing_identity_instead_of_generating_another (identity.rs:245) |
| 513 | acceptance | 0 | — | Reboot does not create a new logical node. | Met (scoped) | CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md A4 restart and reboot: identity byte-identical after reboot, and A2 reinstall NodeId unchanged; in a disposable Debian 13 VM, not on rig hardware |

### P3-003

Implement network membership persistence · `TODO.md:515` · status line: none · consolidated row: Verified (line 372)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:372`) · **Derived** · Verified · **Agrees**: Durable membership/trust with forget, restart and malformed-state tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 517 | checkbox | 0 | [x] | known networks. | Met | NetworkMembershipStore (crates/blueroute-linux/src/membership_store.rs); test restart_preserves_known_network_and_peer_membership_and_trust (:713) |
| 518 | checkbox | 0 | [x] | peer membership/trust data. | Met | Peer membership/trust records persisted; same test plus roles_round_trip_and_an_unknown_member_role_is_preserved_as_unknown (membership_store.rs) |
| 519 | checkbox | 0 | [x] | cleanup/forget semantics. | Met | Test forget_peer_and_forget_network_survive_restart (membership_store.rs:741) |
| 523 | acceptance | 0 | — | Remembered network state survives intended restarts. | Met | Restart tests in membership_store.rs; CR-QUALIFY-A rerun A4: memberships-v1 byte-identical after upgrade and reboot (VM) |

### P3-004

Add schema migration framework · `TODO.md:525` · status line: none · consolidated row: Verified (line 373)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:373`) · **Derived** · Verified · **Agrees**: v1 to v2 to v3 migrations with synthetic tests; unsupported schemas fail closed

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 527 | checkbox | 0 | [x] | version persistent format. | Met | Versioned header BLUEROUTE_MEMBERSHIP_V3, CURRENT_FORMAT_VERSION=3 (membership_store.rs:13-15); test save_uses_current_membership_schema_version |
| 528 | checkbox | 0 | [x] | migration entry points. | Met | migrate_to_current dispatching migrate_v1_to_v2 and migrate_v2_to_v3 (membership_store.rs:181-258) |
| 529 | checkbox | 0 | [x] | synthetic migration test. | Met | Tests synthetic_v1_state_migrates_to_current_without_losing_membership and v2_state_migrates_members_to_host_and_non_members_to_no_role (membership_store.rs) |
| 533 | acceptance | 0 | — | Schema evolution does not require deleting user identity/state. | Met | Migrations preserve state; unsupported/future schemas fail closed without rewrite (tests missing_legacy_migration_path_is_rejected_without_rewriting_state, future_schema_is_rejected_without_rewriting_state) |

### P3-005

Secure persistent secrets · `TODO.md:535` · status line: none · consolidated row: Verified (line 374)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:374`) · **Derived** · Verified · **Agrees**: Secrets identified, owner-only storage and redaction with tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 537 | checkbox | 0 | [x] | identify secrets. | Met | docs/P14-006-PERSISTENCE-REVIEW.md table names TLS identity/secret bytes and peer-key pins |
| 538 | checkbox | 0 | [x] | restrictive permissions. | Met | SecretFileStore 0700/0600 (P14-006:15); tests secret_round_trip_uses_owner_only_permissions_and_redacted_debug, existing_directory_and_file_permissions_are_tightened (crates/blueroute-linux/src/secret_store.rs) |
| 539 | checkbox | 0 | [x] | log/debug redaction. | Met | Secret<T> redacts Debug/Display; tests debug_and_display_redact_secret_contents (crates/blueroute-core/src/secret.rs:48), persistence_error_formatting_does_not_include_secret_bytes (secret_store.rs:456) |
| 543 | acceptance | 0 | — | Tests cover redaction and permissions where feasible. | Met | Redaction and permission tests above plus symlink_secret_path_is_rejected_without_reading_target (secret_store.rs:439) |

### P4-001

Create adapter trait boundaries · `TODO.md:549` · status line: none · consolidated row: Verified (line 380)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:380`) · **Derived** · Verified · **Agrees**: Bluetooth, network, capability and clock traits in blueroute-linux; core free of D-Bus; generic contract tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 551 | checkbox | 0 | [x] | Bluetooth backend trait(s). | Met | BluetoothBackend trait at crates/blueroute-linux/src/lib.rs:229 (plus PanBackend :283); BluezBackend implements it in crates/blueroute-linux/src/bluez/mod.rs |
| 552 | checkbox | 0 | [x] | IP/network backend trait(s). | Met | NetworkStateBackend, IpNetworkObservationBackend and IpNetworkBackend traits at crates/blueroute-linux/src/lib.rs:339,375,403 |
| 553 | checkbox | 0 | [x] | capability-discovery interfaces. | Met | CapabilityProbe trait at crates/blueroute-linux/src/lib.rs:420; capability_report.rs implements the probe |
| 554 | checkbox | 0 | [x] | clock/event abstractions for deterministic tests. | Met | Clock and EventSink traits at crates/blueroute-linux/src/lib.rs:425,430; fakes in the same file's tests |
| 555 | checkbox | 0 | [x] | keep core free of D-Bus types. | Met | crates/blueroute-core has no zbus/dbus dependency or import (grep of crates/blueroute-core empty) |
| 559 | acceptance | 0 | — | Core tests run with fake adapters. | Met | Fake backends in crates/blueroute-linux/src/lib.rs tests and network_backend_contract.rs fake_backend_passes_reusable_contract; core tests in crates/blueroute-core/tests run without hardware |
| 560 | acceptance | 0 | — | Future non-NetworkManager backend can fit the interface without changing topology types. | Met | assert_network_backend_contract<B> is generic over the traits (crates/blueroute-linux/tests/network_backend_contract.rs:332); core_and_topology_remain_free_of_networkmanager_implementation_types guard |

### P4-002

Implement BlueZ service/adapter discovery · `TODO.md:562` · status line: none · consolidated row: Verified (line 381)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:381`) · **Derived** · Verified · **Agrees**: D-Bus BlueZ adapter discovery, powered state and change subscription with private-bus tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 564 | checkbox | 0 | [x] | Rust system-D-Bus connection. | Met | BluezBackend uses zbus system-bus connection (crates/blueroute-linux/src/bluez/mod.rs); docs/P4-002-BLUEZ.md |
| 565 | checkbox | 0 | [x] | enumerate adapters. | Met | Adapter enumeration in BluetoothBackend/BluezBackend (crates/blueroute-linux/src/lib.rs:229, bluez/mod.rs); docs/P4-002-BLUEZ.md |
| 566 | checkbox | 0 | [x] | observe power state. | Met | Adapter powered state observed via BlueZ properties; docs/P4-002-BLUEZ.md |
| 567 | checkbox | 0 | [x] | subscribe to changes. | Met | AdapterEventSubscription (crates/blueroute-linux/src/lib.rs:171); bus_changes.rs; private-bus test crates/blueroute-linux/tests/bluez_link_changes.rs |
| 571 | acceptance | 0 | — | Probe reports adapter state without `bluetoothctl` parsing. | Met | Probe is D-Bus only; P14-005 audit (docs/P14-005-SHELL-FREE-AUDIT.md:7) finds no bluetoothctl execution; only fixed bluetoothd --version for version |

### P4-003

Implement Bluetooth device discovery adapter · `TODO.md:573` · status line: none · consolidated row: Verified (line 382)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:382`) · **Derived** · Verified · **Agrees**: Bounded discovery implemented; hardware discovery recorded for one pair (the first test machine) on 2026-08-29

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 575 | checkbox | 0 | [x] | start/stop discovery. | Met | start_discovery/stop_discovery at crates/blueroute-linux/src/lib.rs:232-233, implemented in bluez/mod.rs:189,195 |
| 576 | checkbox | 0 | [x] | device add/change/remove. | Met | PeerEventSubscription (lib.rs:224) with device add/change/remove; docs/P4-003-BLUEZ-DISCOVERY.md |
| 577 | checkbox | 0 | [x] | map properties into domain types. | Met | BlueZ properties mapped to domain peer types; docs/P4-003-BLUEZ-DISCOVERY.md |
| 578 | checkbox | 0 | [x] | bound discovery state. | Met | Bounded discovery state described in docs/P4-003-BLUEZ-DISCOVERY.md; consolidated row 382 confirms bounded discovery |
| 582 | acceptance | 0 | — | Nearby compatible Linux test nodes appear through Rust adapter. | Met (scoped) | docs/P4-003-HARDWARE-EVIDENCE-2026-08-29.md: the first test machine appeared through the Rust adapter; one recorded adapter pair only |
| 583 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-003-HARDWARE-EVIDENCE-2026-08-29.md`; the k... | Context | Points to the 2026-08-29 hardware record (the first test machine discovered via Rust adapter); single pair |

### P4-004

Implement pairing/trust adapter · `TODO.md:585` · status line: none · consolidated row: Verified (line 383)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:383`) · **Derived** · Verified · **Agrees**: Agent1 pairing and trust with typed errors; Rust pairing recorded the second test machine/the first test machine 2026-08-30

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 587 | checkbox | 0 | [x] | initiate pairing. | Met | pair() at crates/blueroute-linux/src/lib.rs:244, pair_peer in crates/blueroute-linux/src/bluez/pairing.rs:500 |
| 588 | checkbox | 0 | [x] | handle agent/callback needs. | Met | BlueZ Agent1 pairing agent in bluez/pairing.rs; test pairing_agent_only_authorizes_the_active_peer (:677) |
| 589 | checkbox | 0 | [x] | trust/untrust according to policy. | Met | set_trusted(peer, bool) at lib.rs:245 and bluez/mod.rs:239; docs/P4-004-PAIRING.md |
| 590 | checkbox | 0 | [x] | typed rejection/timeouts. | Met | pairing_timeout_error and pairing_method_error typed mappings in bluez/pairing.rs:545,567 |
| 594 | acceptance | 0 | — | Two test nodes complete pairing through Rust-controlled flow. | Met (scoped) | docs/P4-004-HARDWARE-EVIDENCE-2026-08-30.md: the second test machine paired with the first test machine via Rust flow, paired=true trusted=true; that pair only |
| 595 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-004-HARDWARE-EVIDENCE-2026-08-30.md`; `aris... | Context | Points to the 2026-08-30 pairing hardware record (the second test machine/the first test machine) |

### P4-005

Implement PANU connection adapter · `TODO.md:597` · status line: none · consolidated row: Verified (line 384)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:384`) · **Derived** · Verified · **Agrees**: PANU connect/loss/disconnect implemented; data plane recorded for one pair 2026-08-30

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 599 | checkbox | 0 | [x] | establish PANU connection through selected API. | Met | connect_panu at crates/blueroute-linux/src/pan.rs:67,1083; docs/P4-005-PANU.md |
| 600 | checkbox | 0 | [x] | identify resulting interface. | Met | PanAttachment returns the resulting interface (lib.rs:284); docs/P4-005-PANU.md |
| 601 | checkbox | 0 | [x] | observe loss. | Met | PanuEventSubscription (lib.rs:267) for link loss; bluez_link_changes.rs private-bus test |
| 602 | checkbox | 0 | [x] | idempotent disconnect. | Met | disconnect_panu at pan.rs:71,1174; idempotence documented in docs/P4-005-PANU.md |
| 606 | acceptance | 0 | — | Hardware integration path creates a working PANU data plane on supported test hardware. | Met (scoped) | docs/P4-005-HARDWARE-EVIDENCE-2026-08-30.md PASS: the second test machine->the first test machine PANU, IPv4/ICMP over BNEP 0% loss; one pair |
| 607 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-005-HARDWARE-EVIDENCE-2026-08-30.md`; `aris... | Context | Points to the 2026-08-30 PANU hardware record (one pair, 0% loss) |
| 608 | acceptance | 0 | — | Implementation/design notes and the hardware probe are documented in `docs/P4-005-PANU.... | Met | docs/P4-005-PANU.md exists with design notes and probe |

### P4-006

Implement NAP lifecycle adapter · `TODO.md:610` · status line: none · consolidated row: Verified (line 385)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:385`) · **Derived** · Verified · **Agrees**: NAP lifecycle with typed errors; hardware record 2026-08-31 for one pair

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 612 | checkbox | 0 | [x] | register/start NAP. | Met | start_nap at crates/blueroute-linux/src/pan.rs:98,453; docs/P4-006-NAP.md |
| 613 | checkbox | 0 | [x] | accept PAN clients. | Met | NAP accepts PAN clients (pan.rs start_nap/bridge); hardware record 2026-08-31 shows accepted PANU |
| 614 | checkbox | 0 | [x] | observe attach/detach. | Met | NapEventSubscription at lib.rs:278 for attach/detach |
| 615 | checkbox | 0 | [x] | idempotent stop/cleanup. | Met | stop_nap at pan.rs:141,516; removed-adapter case tested by pan::tests::removed_adapter_bus (CLAUDE.md integration list) |
| 616 | checkbox | 0 | [x] | return capability error cleanly if local stack cannot provide NAP. | Met | Typed capability error path documented in docs/P4-006-NAP.md; consolidated row 385 cites typed failures |
| 620 | acceptance | 0 | — | Rust path replaces manual P1 setup for a supported NAP/PANU pair. | Met (scoped) | docs/P4-006-HARDWARE-EVIDENCE-2026-08-31.md PASS: Rust NAP on the first test machine with Rust PANU from the second test machine; one pair |
| 621 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-006-HARDWARE-EVIDENCE-2026-08-31.md`; the R... | Context | Points to the 2026-08-31 NAP hardware record (attach/detach, 0% loss, repeated teardown; one pair) |
| 622 | acceptance | 0 | — | Implementation/design notes and the hardware probe are documented in `docs/P4-006-NAP.md`. | Met | docs/P4-006-NAP.md exists |

### P4-007

Implement NetworkManager backend · `TODO.md:624` · status line: none · consolidated row: Verified (line 386)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:386`) · **Derived** · Verified · **Agrees**: NM backend with ownership tagging, no nmcli; fake-NM integration and the first test machine live run

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 626 | checkbox | 0 | [x] | enumerate relevant connections/devices. | Met | crates/blueroute-linux/src/networkmanager/inventory.rs; network_connections/network_devices in NetworkStateBackend |
| 627 | checkbox | 0 | [x] | observe changes. | Met | subscribe_network_state; private-bus test crates/blueroute-linux/tests/nm_changes.rs |
| 628 | checkbox | 0 | [x] | apply BlueRoute-owned addressing. | Met | networkmanager/addresses.rs and ownership.rs (user.data tagging); crates/blueroute-linux/tests/networkmanager_backend.rs |
| 629 | checkbox | 0 | [x] | remove only BlueRoute-owned state. | Met | networkmanager/ownership.rs; fake_backend_preserves_other_owner_state_and_refuses_takeover in network_backend_contract.rs |
| 633 | acceptance | 0 | — | No production operation parses `nmcli` output. | Met | docs/P14-005-SHELL-FREE-AUDIT.md: no nmcli execution in production; grep of crates/apps finds no nmcli invocation |
| 634 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-007-HARDWARE-EVIDENCE-2026-09-01.md`; the R... | Context | Points to 2026-09-01 NM hardware record on the first test machine (applied an owned /30 address, 15 foreign profiles preserved); one host |
| 635 | acceptance | 0 | — | Implementation/design notes and the hardware probe are documented in `docs/P4-007-NETWO... | Met | docs/P4-007-NETWORKMANAGER.md exists |

### P4-008

Implement route adapter · `TODO.md:637` · status line: none · consolidated row: Verified (line 387)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:387`) · **Derived** · Verified · **Agrees**: Owned route apply/remove/reconcile with contract tests; live run the first test machine only

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 639 | checkbox | 0 | [x] | inspect routes. | Met | routes() in IpNetworkBackend; networkmanager/routes.rs |
| 640 | checkbox | 0 | [x] | add/update/remove BlueRoute routes. | Met | ensure_route/remove_route (contract test lines 277,307); networkmanager/routes.rs |
| 641 | checkbox | 0 | [x] | ownership identification. | Met | Ownership via NM user.data (networkmanager/ownership.rs); cross-owner rejection in contract tests |
| 642 | checkbox | 0 | [x] | reconcile after backend restart. | Met | crates/blueroute-linux/src/route_reconciliation.rs; hardware record 2026-09-01 reconciled stale metric-177 variant |
| 646 | acceptance | 0 | — | Repeated application is idempotent and foreign routes are preserved. | Met (scoped) | Idempotence/foreign preservation in network_backend_contract.rs and docs/P4-008-HARDWARE-EVIDENCE-2026-09-01.md (the first test machine only) |
| 647 | acceptance | 0 | — | Implementation/design notes and the live route probe are documented in `docs/P4-008-ROU... | Met | docs/P4-008-ROUTES.md exists |
| 648 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-008-HARDWARE-EVIDENCE-2026-09-01.md`; the R... | Context | Points to 2026-09-01 route hardware record on the first test machine (metric 77 route, reconcile, cleanup, default route unchanged) |

### P4-009

Implement forwarding adapter · `TODO.md:650` · status line: none · consolidated row: Verified (line 388)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:388`) · **Derived** · Verified · **Agrees**: Lease-based forwarding without NAT; live run the first test machine plus the second test machine supplementary

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 652 | checkbox | 0 | [x] | per-node forwarding abstraction. | Met | crates/blueroute-linux/src/forwarding.rs ForwardingController/ForwardingLease; forwarding_reconciliation.rs |
| 653 | checkbox | 0 | [x] | enable only when routed topology requires it. | Met | crates/blueroute-core/src/forwarding_policy.rs gates forwarding on routed topology |
| 654 | checkbox | 0 | [x] | keep NAT/firewall separate for gateway phase. | Met | No NAT/firewall in forwarding.rs; docs/P4-009-FORWARDING.md; internet-sharing kept separate (P18 off) |
| 658 | acceptance | 0 | — | Routed implementation can enable forwarding without coupling to Internet NAT. | Met (scoped) | Lease-based forwarding without NAT; docs/P4-009-HARDWARE-EVIDENCE-2026-09-01.md the first test machine 0->1->0 plus the second test machine supplementary |
| 659 | acceptance | 0 | — | Implementation/design notes and the live forwarding probe are documented in `docs/P4-00... | Met | docs/P4-009-FORWARDING.md exists |
| 660 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-009-HARDWARE-EVIDENCE-2026-09-01.md`; `debi... | Context | Points to 2026-09-01 forwarding record (the first test machine lifecycle; the second test machine pre-existing forwarding kept) |

### P4-010

Implement system capability report · `TODO.md:662` · status line: none · consolidated row: Verified (line 389)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:389`) · **Derived** · Verified · **Agrees**: Capability report with explicit unknowns; live classification the first test machine only

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 664 | checkbox | 0 | [x] | BlueZ availability/version. | Met | resolve_bluez_version in crates/blueroute-linux/src/capability_report.rs:425 (documented exception in P14-005 audit) |
| 665 | checkbox | 0 | [x] | network backend/version. | Met | capability_report.rs reports network backend; NetworkBackend enum in crates/blueroute-core/src/capability.rs:30 |
| 666 | checkbox | 0 | [x] | Bluetooth adapters/controllers/drivers. | Met | Adapter/controller/driver observations in capability_report.rs; docs/P4-010-CAPABILITIES.md |
| 667 | checkbox | 0 | [x] | PANU/NAP capability observations where determinable. | Met | PANU/NAP observations with explicit unknowns; docs/P4-010-CAPABILITIES.md |
| 668 | checkbox | 0 | [x] | forwarding capability. | Met | IPV4_FORWARD_PATH read in capability_report.rs (~:415) |
| 669 | checkbox | 0 | [x] | practical/configured peer ceiling. | Met | Peer ceiling field documented in docs/P4-010-CAPABILITIES.md; hardware record lists peer-ceiling observation |
| 670 | checkbox | 0 | [x] | kernel/runtime prerequisites. | Met | Kernel/runtime prerequisites (BNEP etc.) in capability_report.rs; docs/P4-010-CAPABILITIES.md |
| 674 | acceptance | 0 | — | Diagnostics explain why a system is fully supported, client-only, degraded, or unsuppor... | Met (scoped) | Classification logic in capability_report.rs; live classification only for the first test machine (fully supported) per 2026-09-01 record |
| 675 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-010-HARDWARE-EVIDENCE-2026-09-01.md`; `debi... | Context | Points to 2026-09-01 capability record: the first test machine classified fully supported |
| 676 | acceptance | 0 | — | Implementation/design notes and the read-only probe are documented in `docs/P4-010-CAPA... | Met | docs/P4-010-CAPABILITIES.md exists |

### P4-011

Define network-backend abstraction tests · `TODO.md:678` · status line: none · consolidated row: Verified (line 390)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:390`) · **Derived** · Verified · **Agrees**: Reusable contract, NM conformance and core-isolation guard in network_backend_contract.rs

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 680 | checkbox | 0 | [x] | Fake backend contract tests. | Met | fake_backend_passes_reusable_contract and fake_backend_preserves_other_owner_state_and_refuses_takeover in crates/blueroute-linux/tests/network_backend_contract.rs |
| 681 | checkbox | 0 | [x] | NetworkManager implementation conformance tests. | Met | networkmanager_implements_the_same_backend_contract_traits (network_backend_contract.rs:488); tests/networkmanager_backend.rs drives real backend vs fake NM |
| 682 | checkbox | 0 | [x] | Ensure topology/core never imports NetworkManager-specific types. | Met | core_and_topology_remain_free_of_networkmanager_implementation_types (network_backend_contract.rs:499) |
| 686 | acceptance | 0 | — | A future backend can be tested against the same contract. | Met | Generic assert_network_backend_contract<B> (network_backend_contract.rs:332); docs/P4-011-NETWORK-BACKEND-CONTRACTS.md |
| 687 | acceptance | 0 | — | The reusable contract, NetworkManager conformance strategy, and architecture guard are... | Met | docs/P4-011-NETWORK-BACKEND-CONTRACTS.md and the named test file both exist |

### P5-001

Define local API version · `TODO.md:693` · status line: none · consolidated row: Verified (line 396)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:396`) · **Derived** · Verified · **Agrees**: Pinned service names and fail-closed incompatibility check before normal commands

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 695 | checkbox | 0 | [x] | protocol version. | Met | API version constants in crates/blueroute-protocol/src/lib.rs; docs/P5-PROTOCOL.md (API 1.10 recorded on rig) |
| 696 | checkbox | 0 | [x] | compatibility rules. | Met | Compatibility rules in docs/P5-PROTOCOL.md and docs/P5-005-CLIENT.md; client rejects incompatible owners |
| 697 | checkbox | 0 | [x] | D-Bus service/object/interface naming. | Met | DBUS_SERVICE_NAME/OBJECT_PATH/INTERFACE_NAME at crates/blueroute-protocol/src/lib.rs:78,143,145 |
| 701 | acceptance | 0 | — | Client detects incompatibility before normal commands. | Met | client_queries_events_reconnects_and_fails_closed_on_incompatibility (crates/blueroute-client/tests/dbus_client.rs:40) |
| 702 | acceptance | 0 | — | Real-broker incompatibility enforcement is recorded in `docs/P5-005-CLIENT.md`; an inco... | Context | Points to docs/P5-005-CLIENT.md real-broker record: incompatible daemon rejected with zero Request calls (private bus) |

### P5-002

Define command/response types · `TODO.md:704` · status line: none · consolidated row: Verified (line 397)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:397`) · **Derived** · Verified · **Agrees**: Shared typed commands with deterministic round-trip tests; internet sharing reserved

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 706 | checkbox | 0 | [x] | status/capabilities. | Met | Command enum (crates/blueroute-protocol/src/lib.rs:282) has status/capability commands |
| 707 | checkbox | 0 | [x] | network list/create/join/leave. | Met | Network list/create/join/leave commands in Command enum; docs/P5-PROTOCOL.md |
| 708 | checkbox | 0 | [x] | node list/get/name. | Met | ListNodes/GetNode and naming commands (docs/P5-007-AUTHORIZATION.md command classes) |
| 709 | checkbox | 0 | [x] | discovery. | Met | Discovery commands in Command enum; docs/P5-PROTOCOL.md |
| 710 | checkbox | 0 | [x] | trust/forget. | Met | Trust/forget commands in Command enum; docs/P5-PROTOCOL.md |
| 711 | checkbox | 0 | [x] | diagnostics. | Met | GetDiagnostics command (docs/P5-007-AUTHORIZATION.md read-only list) |
| 712 | checkbox | 0 | [x] | reserve Internet-sharing command. | Met | Command::SetInternetSharing reserved (lib.rs:333); org.blueroute.internet-sharing allow_any=no |
| 713 | checkbox | 0 | [x] | deterministic serialization/round-trip tests. | Met | command_codec_is_deterministic_and_round_trips_every_variant (crates/blueroute-protocol/src/lib.rs:579) and response codec test :639 |
| 717 | acceptance | 0 | — | Types live in shared protocol crate and are serialization tested. | Met | Types in blueroute-protocol with round-trip tests (lib.rs:579,639) |
| 718 | acceptance | 0 | — | The stable JSON payload contract, validated identifier/name encoding, round-trip covera... | Met | docs/P5-PROTOCOL.md exists and documents payload contract and reserved gateway |

### P5-003

Define event types · `TODO.md:720` · status line: none · consolidated row: Verified (line 398)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:398`) · **Derived** · Verified · **Agrees**: Event vocabulary with deterministic codec and structural tests; gateway events reserved

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 722 | checkbox | 0 | [x] | network discovery. | Met | Event enum at crates/blueroute-protocol/src/lib.rs:376 |
| 723 | checkbox | 0 | [x] | peer/node changes. | Met | Peer/node events in Event enum; event_codec test lib.rs:736 |
| 724 | checkbox | 0 | [x] | capability changes. | Met | capability_events_are_structurally_deterministic (lib.rs:796) |
| 725 | checkbox | 0 | [x] | membership. | Met | Membership events in Event enum; docs/P5-PROTOCOL.md |
| 726 | checkbox | 0 | [x] | link/topology/route. | Met | route_events_are_structurally_deterministic (lib.rs:813); link/topology variants in Event |
| 727 | checkbox | 0 | [x] | health/authorization. | Met | Health/authorization events in Event enum; docs/P5-PROTOCOL.md |
| 728 | checkbox | 0 | [x] | reserve Internet/gateway events. | Met | Event::GatewayAvailabilityChanged reserved (lib.rs:406) |
| 732 | acceptance | 0 | — | Event snapshots are deterministic enough for UI tests. | Met | event_codec_is_deterministic_and_round_trips_representative_payloads (lib.rs:736) plus structural determinism tests |

### P5-004

Implement daemon D-Bus service skeleton · `TODO.md:734` · status line: none · consolidated row: Verified (line 399)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:399`) · **Derived** · Verified · **Agrees**: Daemon service with private-bus round-trip/event test and malformed-input rejection

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 736 | checkbox | 0 | [x] | own service name. | Met | Daemon owns org.blueroute.Service1; test dbus_service_round_trip_and_event (apps/daemon/tests/dbus_service.rs) |
| 737 | checkbox | 0 | [x] | expose version/status/capabilities. | Met | Version/Status/Capabilities D-Bus methods (docs/P5-004-DBUS-SERVICE.md; docs/P5-007-AUTHORIZATION.md) |
| 738 | checkbox | 0 | [x] | emit test event. | Met | dbus_service_round_trip_and_event receives an event on a private bus |
| 739 | checkbox | 0 | [x] | reject malformed requests safely. | Met | Malformed-request fail-closed behavior in docs/P5-004-DBUS-SERVICE.md and dbus_service.rs |
| 743 | acceptance | 0 | — | Test client queries daemon and receives events. | Met | dbus_service_round_trip_and_event (CI integration list in CLAUDE.md) |
| 744 | acceptance | 0 | — | Service design, fail-closed behavior, and real-broker acceptance are documented in `doc... | Met | docs/P5-004-DBUS-SERVICE.md exists |

### P5-005

Implement `blueroute-client` · `TODO.md:746` · status line: none · consolidated row: Verified (line 400)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:400`) · **Derived** · Verified · **Agrees**: Shared client with negotiation, events and bounded non-replaying reconnect; front-end boundary test

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 748 | checkbox | 0 | [x] | connect. | Met | crates/blueroute-client/src/lib.rs; dbus_client.rs integration test |
| 749 | checkbox | 0 | [x] | version negotiation. | Met | Version negotiation fails closed (dbus_client.rs:40 incompatibility test) |
| 751 | checkbox | 0 | [x] | typed requests. | Met | Typed request API in crates/blueroute-client/src/lib.rs used by CLI/TUI/desktop |
| 753 | checkbox | 0 | [x] | events. | Met | crates/blueroute-client/src/watch.rs; tests watcher.rs, event_owner_race.rs |
| 755 | checkbox | 0 | [x] | reconnect after daemon restart. | Met | Reconnect tests dbus_client.rs:40 and reconnect_deadline.rs; non-replay semantics in docs/P5-005-CLIENT.md |
| 760 | acceptance | 0 | — | CLI/TUI/Tauri share the crate with no duplicate system-D-Bus networking logic. | Met | apps/cli/tests/front_end_boundary.rs guard; front ends go through blueroute-client (CLAUDE.md architecture rule) |
| 761 | acceptance | 0 | — | Client design, non-replay reconnect semantics, and real-broker acceptance are documente... | Met | docs/P5-005-CLIENT.md exists |

### P5-006

Add systemd service · `TODO.md:763` · status line: none · consolidated row: Verified (line 401)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:401`) · **Derived** · Verified · **Agrees**: Unit file with restart, ordering and journald; boot/logout record on the first test machine only

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 765 | checkbox | 0 | [x] | unit file. | Met | packaging/systemd/blueroute.service |
| 766 | checkbox | 0 | [x] | restart policy. | Met | Restart=on-failure, RestartSec=2s, StartLimitBurst=5 in packaging/systemd/blueroute.service |
| 767 | checkbox | 0 | [x] | startup ordering. | Met | After=dbus.service bluetooth.service NetworkManager.service; Type=dbus |
| 768 | checkbox | 0 | [x] | journald logging. | Met | StandardOutput/StandardError=journal, SyslogIdentifier=blueroute |
| 772 | acceptance | 0 | — | Daemon starts at boot on supported Debian baseline and survives GUI logout. | Met (scoped) | docs/P5-006-HARDWARE-EVIDENCE-2026-09-01.md: boot start, logout survival, SIGKILL restart on the first test machine only |
| 773 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P5-006-HARDWARE-EVIDENCE-2026-09-01.md`; the e... | Context | Points to 2026-09-01 systemd record on the first test machine (same PID across logout, restart after SIGKILL) |

### P5-007

Define D-Bus/Polkit authorization policy · `TODO.md:775` · status line: none · consolidated row: Partial (line 402)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:402`) · **Derived** · Partial · **Agrees**: Live evidence predates the 2026-12-12 allow_any=auth_admin policy and typed refusals; live local/remote/no-agent behavior still to record

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 777 | checkbox | 0 | [x] | read-only vs mutating operations. | Met | Command classes in docs/P5-007-AUTHORIZATION.md; test authorization_is_read_only_by_default_and_polkit_gates_mutations (apps/daemon/tests/authorization.rs:153) |
| 778 | checkbox | 0 | [x] | authorization behavior. | Met | PolicyKit org.blueroute.modify (packaging/polkit/org.blueroute.policy); typed refusal codes since API 1.10 (docs/P5-007-AUTHORIZATION.md:77) |
| 779 | checkbox | 0 | [x] | no blanket front-end root access. | Met | Front ends run unprivileged; only root owns the bus name (packaging/dbus/org.blueroute.Service1.conf; docs/P5-007-AUTHORIZATION.md) |
| 783 | acceptance | 0 | — | Intended users can inspect status; unauthorized sensitive changes fail safely. | Met (scoped) | Live proof is 2026-09-01 on the first test machine under the earlier policy; revised 2026-12-12 allow_any=auth_admin and no_prompt/dismissed refusals have no live record. Owner P5-007 |
| 784 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P5-007-HARDWARE-EVIDENCE-2026-09-01.md`; the n... | Context | Points to 2026-09-01 authorization record on the first test machine (user reads status; nobody mutation denied); predates 2026-12-12 policy change |

### P6-001

Implement create-network operation · `TODO.md:792` · status line: none · consolidated row: Verified (line 408)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:408`) · **Derived** · Verified · **Agrees**: Capability-gated create, persistence and subnet in code with 2026-09-01 hardware record and later rig hosting

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 794 | checkbox | 0 | [x] | create logical network ID/name. | Met | NetworkId/name created by CreateNetwork; P6-001-HARDWARE-EVIDENCE-2026-09-01.md records network 26ed3f29... created by the production daemon |
| 795 | checkbox | 0 | [x] | persist membership. | Met | Durable membership persisted (membership_store.rs); hardware record shows stable persisted member state |
| 796 | checkbox | 0 | [x] | select local NAP only if capability permits. | Met | apps/daemon/src/single_star.rs ensure_nap_capability gates create on can_host_pan(); returns CapabilityUnavailable when false/unknown |
| 797 | checkbox | 0 | [x] | establish local subnet. | Met | Hardware record: bridge brb-26ed3f29 with its owned /24 address and kernel bridge membership of the client BNEP interface (2026-09-01, one rig) |
| 801 | acceptance | 0 | — | `CreateNetwork` yields stable daemon state on a NAP-capable Linux node. | Met (scoped) | Stable state on the recorded NAP-capable Debian node (P6-001-HARDWARE-EVIDENCE-2026-09-01.md); later rig hosting 2026-12-11/12; limited to recorded adapters |
| 802 | acceptance | 0 | — | Unsupported NAP capability produces a clear error rather than a model-name special case. | Met | ensure_nap_capability (single_star.rs:1968) maps false/unknown to typed CapabilityUnavailable; P6-001 evidence 'Capability and failure-policy coverage' section confirms no model-name branch |
| 803 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P6-001-HARDWARE-EVIDENCE-2026-09-01.md`; the p... | Met (scoped) | docs/P6-001-HARDWARE-EVIDENCE-2026-09-01.md exists and records the run; one host and one client machine only |

### P6-002

Implement discoverable BlueRoute network identity · `TODO.md:805` · status line: none · consolidated row: Recheck (line 409)

**Consolidated** · Recheck (`TODO_CONSOLIDATED.md:409`) · **Derived** · Verified · **Differs**: BR-03 boxes ticked; C-01 fixed 3e578b9, CCR-VALIDATE passed on 6151bd1 and repair plus rediscovery repeated on b227d5e 2026-12-13; all items met on recorded adapters

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 807 | checkbox | 0 | [x] | identify nearby BlueRoute-capable peers/networks. | Met (scoped) | LE advertisement/discovery in network_discovery.rs; P6-002-HARDWARE-EVIDENCE-2026-09-02.md (the second test machine found the first test machine's NetworkId); rediscovery after repair on rig 2026-12-12/13 (BR-RIG-EVIDENCE); one adapter pair |
| 808 | checkbox | 0 | [x] | do not rely on display/Bluetooth name for security. | Met | Discovery yields only an unauthenticated candidate NetworkId; authorization needs pinned SPKI + TLS (docs/P6-002-DISCOVERY.md, P14-001 T01) |
| 809 | checkbox | 0 | [x] | document limitations. | Met | docs/P6-002-DISCOVERY.md '## Known limitations' (line 81) |
| 813 | acceptance | 0 | — | Second compatible Linux node discovers a candidate network without manual MAC entry. | Met (scoped) | Second node discovered NetworkId without MAC entry (P6-002-HARDWARE-EVIDENCE-2026-09-02.md); repeated after adapter repair on b227d5e 2026-12-13 (BR-RIG-EVIDENCE-2026-12-12.md); recorded adapters only |
| 814 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P6-002-HARDWARE-EVIDENCE-2026-09-02.md`; `debi... | Met (scoped) | docs/P6-002-HARDWARE-EVIDENCE-2026-09-02.md exists; the first test machine/the second test machine pair only |

### P6-003

Implement join approval/trust workflow · `TODO.md:816` · status line: none · consolidated row: Partial (line 410)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:410`) · **Derived** · Partial · **Agrees**: Approval, persistence and rejection met; pairing exists only on the approval path, so the normal join still needs manual Bluetooth pairing

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 818 | checkbox | 0 | [x] | pair if needed. | Met (scoped) | Pairing primitive exists (crates/blueroute-linux/src/bluez/pairing.rs pair_peer; apps/daemon/src/peer_trust.rs calls bluez.pair) on the approval path; the normal join workflow still relies on manual Bluetooth pairing first (P6-JOIN evidence, BR-RIG 'BlueRoute does not pair') |
| 819 | checkbox | 0 | [x] | BlueRoute membership approval. | Met | Durable (NetworkId, NodeId, SPKI) approval via peer enroll; P6-003-HARDWARE-EVIDENCE-2026-09-02.md approval of node 4d5f049a... |
| 820 | checkbox | 0 | [x] | persist accepted membership. | Met | Approval persisted and idempotent (durable file hash unchanged on repeat), P6-003 hardware record |
| 821 | checkbox | 0 | [x] | reject unauthorized nodes. | Met | Revocation and unapproved-peer refusal: P6-003 record revocation; rig 2026-12-11 'peer forget' refused reconnect (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md) |
| 825 | acceptance | 0 | — | Joining requires intended trust under initial security model. | Met (scoped) | Join requires pinned host key and enrolled client key (wrong host key refused, P6-JOIN evidence 2026-12-11); only in hardware-test join builds, production join closed |
| 826 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P6-003-HARDWARE-EVIDENCE-2026-09-02.md`; the p... | Met (scoped) | docs/P6-003-HARDWARE-EVIDENCE-2026-09-02.md exists; one node pair; pairing itself reused from P4-004 evidence |

### P6-004

Implement join-network operation · `TODO.md:828` · status line: none · consolidated row: Partial (line 411)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:411`) · **Derived** · Partial · **Agrees**: Feature-build join proven on one adapter pair; production gate closed by 2026-12-11 decision pending reboot/multi-client evidence

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 846 | checkbox | 0 | [x] | implement transaction/rollback and authorization orchestration groundwork. | Met | TransactionalJoinNetworkOperations with guard/rollback tests (apps/daemon/src/join_network.rs); docs/P6-004-JOIN-ORCHESTRATION.md |
| 847 | checkbox | 0 | [x] | establish PANU link. (hardware-test build on the rig, 2026-12-11) | Met (scoped) | PANU link established on rig 2026-12-11 with experimental-join build, Intel 8087:0a2a client to AX200 host only (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md); production gate closed |
| 848 | checkbox | 0 | [x] | obtain/assign IP. (hardware-test build on the rig, 2026-12-11) | Met (scoped) | Client lease on the owned /24 segment on the rig (P6-JOIN evidence; BR-RIG-EVIDENCE-2026-12-12.md Environment); experimental-join build, one adapter pair |
| 849 | checkbox | 0 | [x] | start control session. (hardware-test build on the rig, 2026-12-11) | Met (scoped) | Authenticated control session established on rig (P6-JOIN evidence 'Established in 3.9 s'); experimental-join build, one adapter pair |
| 850 | checkbox | 0 | [x] | mark joined only after required networking succeeds. (wrong-key join refused and cleane... | Met (scoped) | Wrong-key join refused with no profile/address/link left (P6-JOIN evidence); coordinator commits only after PANU+lease+control; experimental build, one pair |
| 854 | acceptance | 0 | — | Compatible node joins without manual Bluetooth/network shell commands. | Met (scoped) | Join via BlueRoute commands only after pairing on one adapter pair (TODO.md:856); production JoinNetwork closed by maintainer decision TODO.md:865, so not met for shipped builds |
| 856 | evidence note | 0 | — | **P6-004 two-machine join proven on one adapter pair (2026-12-11):** with `be9ed69` gat... | Context | 2026-12-11: two-machine feature-build join, wrong-key refusal, leave/rejoin, restarts, link loss, revocation on one Intel adapter pair; eight defects fixed |
| 865 | evidence note | 0 | — | **Maintainer decision (2026-12-11):** keep production join closed for now. Revisit afte... | Context | 2026-12-11 maintainer decision: production join stays closed until a third-machine or reboot run |
| 869 | evidence note | 0 | — | **P6-004 hardware-test join switch (software-only, 2026-11-12):** **Maintainer decision... | Context | 2026-11-12: default-off experimental-join Cargo feature and open_join_gate_for_hardware_testing (apps/daemon/src/join_network.rs) with refusal tests; software only |
| 871 | evidence note | 0 | — | **P6-004 production wiring design PROPOSED (2026-11-07, docs only):** [P6-004-JOIN-ORCH... | Context | 2026-11-07: production wiring design addendum (D1-D5) in P6-004-JOIN-ORCHESTRATION.md, docs only |
| 873 | evidence note | 0 | — | **P6-004 join transaction concurrency guard (software-only, 2026-10-17):** | Context | 2026-10-17: in-process join concurrency guard, CI 39100771543; software only |
| 893 | evidence note | 0 | — | **P6-004 rollback-phase join concurrency regression (software-only, 2026-10-17):** | Context | 2026-10-17: rollback-phase concurrency regression with fake runtime, CI 39101249045; software only |
| 908 | evidence note | 0 | — | **P6-004 ambiguous IPv4 failure safety (software-only, 2026-10-18):** | Context | 2026-10-18: ambiguous IPv4 failure keeps join reservation fail-closed, CI 39105713905; software only |
| 923 | evidence note | 0 | — | **P6-004 zero-network API boundary (software-only, 2026-10-18):** | Context | 2026-10-18: all-zero NetworkId rejected before any mutation, CI 39106148876; software only |
| 937 | evidence note | 0 | — | **P6-004 ambiguous control-session startup failure (software-only, 2026-10-18):** | Context | 2026-10-18: ambiguous control-session start keeps reservation closed, CI 39106611458; software only |
| 958 | evidence note | 0 | — | **P6-004 wrong-network authenticated-session rejection (software only, 2026-10-21 UTC):** | Context | 2026-10-21: wrong-network authenticated session rejected before commit, CI 39534920061; software only |
| 973 | evidence note | 0 | — | **P6-004 foreign IP lease ownership guard (software only, 2026-10-21 UTC):** | Context | 2026-10-21: foreign IP lease owner/interface refused, CI 39535526491; software only |
| 990 | evidence note | 0 | — | **P6-004 private-IPv4 lease validation (software only, 2026-10-21 UTC):** | Context | 2026-10-21: public/loopback/IPv6 lease rejected, CI 39541029380; software only |
| 1009 | evidence note | 0 | — | **P6-004 deterministic PANU IPv4 lease verification (software only, 2026-10-21 UTC):** | Context | 2026-10-21: lease must equal deterministic first_client address/prefix, CI 39541783338; software only |

### P6-005

Implement IPv4 allocation for one star · `TODO.md:1029` · status line: none · consolidated row: Verified (line 412)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:412`) · **Derived** · Verified · **Agrees**: IP allocation scope complete with CI and live NM cycles; multiple client leases belong to P6-007

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1031 | checkbox | 0 | [x] | select private subnet policy. | Met | Private subnet policy in crates/blueroute-core/src/addressing.rs; docs/P6-005-IPV4-ALLOCATION.md |
| 1032 | checkbox | 0 | [x] | detect route conflicts. | Met | Conflict detection test conflict_detection_normalizes_host_prefixes_and_ignores_default_route (addressing.rs); rig AddressConflict on a foreign dummy interface (P6-JOIN evidence) |
| 1033 | checkbox | 0 | [x] | assign addresses. | Met | Deterministic host/first_client assignment; live NM apply/remove in P6-005-HARDWARE-EVIDENCE-2026-09-02.md |
| 1034 | checkbox | 0 | [x] | avoid unnecessary durable transient state. | Met | Transient leases kept separate from durable state per docs/P6-005-IPV4-ALLOCATION.md |
| 1038 | acceptance | 0 | — | Repeated create/join cycles do not accumulate conflicts. | Met (scoped) | Two live NM apply/remove cycles (P6-005 hardware record) and repeated create/join/leave on the rig 2026-12-11..13; one adapter pair, single client |
| 1039 | acceptance | 0 | — | **COMPLETE (scope: IP allocation, not P6-004 authenticated join):** merged at `c2db7810... | Met | COMPLETE note for IP allocation scope: merge c2db7810, CI passed, hardware record exists |

### P6-006

Prove ordinary application traffic · `TODO.md:1041` · status line: none · consolidated row: Partial (line 413)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:413`) · **Derived** · Verified · **Differs**: Every TODO item and the acceptance is met on one adapter pair 2026-12-11 with PAN-bound traffic; the register's extra isolation/contention/cleanup conditions are not TODO criteria (scope one pair)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1045 | checkbox | 0 | [x] | qualify and reconcile existing PR #41 software acceptance tooling onto `master` (PR clo... | Met (scoped) | PR #41 tooling reconciled onto master at eca4a3b, CI 38688388357 (TODO.md:1043); scripts/p6_006_socket_traffic.py exists; PR #41 closure itself still pending |
| 1048 | checkbox | 0 | [x] | ping. (2026-12-11, through a BlueRoute join on one adapter pair: 100/100; [join evidenc... | Met (scoped) | Ping 100/100 over the PAN through a BlueRoute join (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md Traffic); one adapter pair, feature build |
| 1049 | checkbox | 0 | [x] | SSH. (2026-12-11: PASS over the PAN) | Met (scoped) | SSH over the PAN PASS (P6-JOIN evidence Traffic table); one adapter pair |
| 1050 | checkbox | 0 | [x] | TCP bulk transfer. (2026-12-11: 16 MiB both ways, SHA-256 matched) | Met (scoped) | 16 MiB TCP both ways with matching SHA-256 (P6-JOIN evidence); one adapter pair; two-way load can starve uplink (Limitation section) |
| 1051 | checkbox | 0 | [x] | UDP test. (2026-12-11: paced 0 lost; bursts lost 1–5 of 256) | Met (scoped) | UDP 256x1 KiB paced 0 lost, burst lost 1-5 (P6-JOIN evidence); one adapter pair |
| 1052 | checkbox | 0 | [x] | separate raw IP success from name-resolution behavior. (2026-12-11: raw IP passed; name... | Met (scoped) | Raw IP passed; names resolve only via mDNS to the wired address (P6-JOIN evidence 'Name resolution'); one rig |
| 1056 | acceptance | 0 | — | Applications require no BlueRoute-specific library. | Met | Ordinary ping/ssh/TCP/UDP/iperf3 used with no BlueRoute library (P6-JOIN evidence Traffic) |

### P6-007

Add third and subsequent clients · `TODO.md:1058` · status line: none · consolidated row: Partial (line 414)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:414`) · **Derived** · Partial · **Agrees**: Admission policy and diagnostics are software only; no multi-client run, concurrent traffic or measured ceiling

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1060 | checkbox | 0 | [ ] | connect multiple PANU nodes up to conservative local capability/policy ceiling. | Open | Never run: multiple clients need a third machine (P6-JOIN evidence 'Not run'; maintainer decision TODO.md:865); owner P6-007 |
| 1061 | checkbox | 0 | [ ] | concurrent traffic. | Open | No concurrent multi-client traffic recorded; owner P6-007 |
| 1062 | checkbox | 0 | [ ] | expose capacity/capability diagnostics. | Met (scoped) | Policy ceiling and authenticated control-session count exposed (authenticated_control_peers in blueroute-protocol, apps/cli/src/format.rs); observed PANU-link count still missing (TODO.md:1069), box intentionally unticked |
| 1066 | acceptance | 0 | — | Stable multi-client star works at documented count for tested adapter. | Open | No multi-client star run or documented count for any adapter; owner P6-007 |
| 1067 | acceptance | 0 | — | Count is not treated as universal. | Met (scoped) | CLI labels the ceiling 'not a measured controller limit' (TODO.md:1069); no measured count exists yet to generalize |
| 1069 | evidence note | 0 | — | **P6-007 live authenticated-peer diagnostics (software-only, 2026-11-12):** the host co... | Context | 2026-11-12: API 1.4 authenticated_control_peers diagnostics and CLI labels; software only |
| 1071 | evidence note | 0 | — | **P6-007 policy-ceiling admission (software-only, 2026-11-12):** **Maintainer decision... | Context | 2026-11-12: maintainer decision to enforce ceiling by refusing control session; real mutual-TLS worker test with ceiling 1; software only |
| 1073 | evidence note | 0 | — | **P6-007 concurrent reservation model (software-only, 2026-10-17):** A generation-scope... | Context | 2026-10-17: generation-scoped NAP admission ledger, in-process policy only |
| 1075 | evidence note | 0 | — | **P6-007 NAP admission planner (software-only, 2026-10-17):** `blueroute_core::plan_nap... | Context | 2026-10-17: plan_nap_client_admission (crates/blueroute-core/src/nap_admission.rs), CI 39064441580; software only |
| 1077 | evidence note | 0 | — | **P6-007 capacity CLI diagnostics (software-only, 2026-10-17):** `blueroute capability... | Context | 2026-10-17: capability show prints source-labeled ceiling, CI 39064822988; software only |
| 1079 | evidence note | 0 | — | **P6-007 unexpected owner-drop occupancy hardening (software-only, 2026-10-17):** A reg... | Context | 2026-10-17: owner-drop keeps active capacity occupied; software only |
| 1081 | evidence note | 0 | — | **P6-007 generation-scoped detach and failed-activation occupancy (software-only, 2026-... | Context | 2026-10-17: generation-scoped detach and failed-activation occupancy; software only |
| 1083 | evidence note | 0 | — | **P6-007 TLS-loss/active NAP capacity ownership (software-only, 2026-10-17):** `Registe... | Context | 2026-10-17: RegisteredNapControlOwner TLS-loss capacity ownership, CI 39088779662; software only |
| 1085 | evidence note | 0 | — | **P6-007 observed detach callback identity scope (software-only, 2026-10-17):** `Regist... | Context | 2026-10-17: detach callback requires exact NetworkId/NodeId/generation; software only |
| 1087 | evidence note | 0 | — | **P6-007 concurrent retire/reconnect safety (software-only, 2026-10-17):** | Context | 2026-10-17: 48-round retire/reconnect race regression, CI 39094475449; software only, physical criteria open |

### P6-008

Implement leave-network operation · `TODO.md:1100` · status line: none · consolidated row: Recheck (line 415)

**Consolidated** · Recheck (`TODO_CONSOLIDATED.md:415`) · **Derived** · Recheck · **Agrees**: Leaves pass on one pair, but BR-02 (third device, retry after interruption) and BR-06 (restart/corrupt hint) boxes stay open against the leave condition

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1102 | checkbox | 0 | [x] | daemon API/CLI leave request performs idempotent teardown of an actively owned local-ho... | Met (scoped) | Host leave on rig 2026-12-11 and 2026-12-12 (d800003, 6151bd1) with inventory identical to pre-test (BR-RIG-EVIDENCE-2026-12-12.md Test 1); third-device preservation (BR-02) not run |
| 1103 | checkbox | 0 | [ ] | tear down a joined client's PANU link, address and authenticated control session (depen... | Met (scoped) | apps/daemon/src/client_leave.rs; joined-client leaves passed on rig (BR-RIG Test 3, Test 2, 6151bd1 section) on experimental-join builds only; box stays open until production join (TODO.md:1103) |
| 1104 | checkbox | 0 | [ ] | recover leave ownership after daemon restart instead of clearing membership when runtim... | Met (scoped) | remove_owned_network_state (single_star.rs, client_leave.rs) with table test; rig 'Leave after a failed restore' kept foreign interface (P6-JOIN evidence 2026-12-11); BR-06 restart/corrupt-hint cases still open |
| 1122 | acceptance | 0 | — | Leave is idempotent and leaves no stale data-plane state. | Met (scoped) | Repeated leaves left no owned profile/link/address on one adapter pair (BR-RIG, P6-JOIN); BR-02 third-device and BR-06 restart/corrupt-record checks remain open (TODO_CONSOLIDATED.md BR-02, BR-06) |

### P6-009

Implement daemon restart reconciliation · `TODO.md:1124` · status line: none · consolidated row: Partial (line 416)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:416`) · **Derived** · Partial · **Agrees**: Host restore and client restart recovery shown on one pair; reboots, NM restart and production-gate client path open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1126 | checkbox | 0 | [x] | reload durable local-host membership on daemon startup and attempt idempotent NAP, adve... | Met | Startup host restoration implemented; rig 'systemctl restart bluetooth' repaired in 15.5 s and adapter repair 3/3 on b227d5e (P6-JOIN evidence; BR-RIG 2026-12-13) |
| 1127 | checkbox | 0 | [x] | re-observe NetworkManager-owned addresses and active IPv4 prefixes with interface prove... | Met | Interface-provenance re-observation; rig AddressConflict on foreign dummy interface detected (P6-JOIN evidence Single host) |
| 1128 | checkbox | 0 | [x] | keep durable membership intact and report degraded health if restoration fails, so a la... | Met | Failed restore kept membership and reported degraded/error, then leave succeeded (P6-JOIN evidence 2026-12-11) |
| 1129 | checkbox | 0 | [ ] | restore a joined-client PANU/control session (depends on production P6-004 and durable... | Met (scoped) | S1-S5c in docs/P6-009-CLIENT-RECONCILIATION.md; rig client daemon restart re-established in 2.3 s keeping link (P6-JOIN evidence) on feature build only; box held open until production join opens |
| 1130 | checkbox | 0 | [ ] | live acceptance with pre-existing PAN links and recovery after radio/service restart. | Met (scoped) | Rig 2026-12-11: client daemon restart with live link, bluetoothd restart, btusb reload all recovered (P6-JOIN evidence); one pair, feature build; reboots and NM restart not run |
| 1136 | acceptance | 0 | — | Daemon restart requires no reboot/manual cleanup. | Met (scoped) | Daemon/service restarts recovered without manual cleanup on one adapter pair; reboot test not run (P6-JOIN 'Not run', maintainer decision TODO.md:865) |

### P6-010

Implement link-loss reconnect · `TODO.md:1138` · status line: none · consolidated row: Partial (line 417)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:417`) · **Derived** · Partial · **Agrees**: Client reconnect implemented and induced loss recovered on rig; range-loss acceptance and host-side behavior open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1140 | checkbox | 0 | [ ] | detect lost peer. | Met (scoped) | ClientReconnector (apps/daemon/src/client_link.rs); loss seen within 1-2 s on rig (P6-JOIN evidence; TODO.md:1147 6151bd1); client side only, box held open for range loss |
| 1141 | checkbox | 0 | [ ] | degraded/reconnecting state. | Met (scoped) | Reconnecting/gave_up states and health shown on rig (P6-JOIN 'Link blocked past the reconnect budget'); client side, feature build |
| 1142 | checkbox | 0 | [ ] | bounded backoff. | Met (scoped) | 2 s doubling to 60 s, 25 attempts (TODO.md:1145); rig budget exhaustion observed with the earlier 8-attempt budget |
| 1143 | checkbox | 0 | [ ] | restore health when peer returns. | Met (scoped) | Induced disconnect recovered in 10 s to Healthy (TODO.md:1147, BR-RIG 6151bd1); blocked link recovered (P6-JOIN); not range loss |
| 1155 | acceptance | 0 | — | Range-loss/recovery works on physical test hardware without manual commands. | Open | No range-loss run; only induced disconnect and BlueZ block (P6-JOIN 'Not run'); owner P6-010 |

### P6-011

A join refused before any link is made must not block later joins · `TODO.md:1157` · status line: none · consolidated row: Verified (line 418)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:418`) · **Derived** · Verified · **Agrees**: Fix 93e48cd, unit and private-bus tests in CI, rig check passed on one pair

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1165 | checkbox | 0 | [x] | find why `panu_attempt_retired` did not prove the refused attempt left nothing (or move... | Met | Cause found: Network1 InvalidArgs not treated as absent; network_interface_is_absent fixed in crates/blueroute-linux/src/pan.rs (93e48cd) |
| 1168 | checkbox | 0 | [x] | tests: a join refused by the network-service check, then a second join that is admitted. | Met | a_device_without_the_network_interface_has_no_link (pan.rs) and refused_join_bus_tests::a_refused_join_does_not_block_the_next_over_a_private_bus, run in ci.yml:147 |
| 1202 | acceptance | 0 | — | On the rig, a join refused for a missing network service, followed by re-pairing, joins... | Met (scoped) | BR-RIG-EVIDENCE-2026-12-12.md#p6-011-rig-check-of-the-fix: three refusals then join in 4 s without restart; one adapter pair |

### P6-012

A join can miss a host advertisement that is rarely received · `TODO.md:1206` · status line: COMPLETE on one adapter pair (two Intel controllers), each tried as the · consolidated row: missing

**Consolidated** · missing · **Derived** · Verified · **Differs**: No register row; fix 89c5fb8 with private-bus tests in CI and rig trials on two Intel controllers (scoped)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1218 | checkbox | 0 | [x] | find why H's network advertisement reaches C so rarely (advertising interval, the other | Met (scoped) | Controller duplicate filter cause shown with btmon on both Intel controllers (BR-RIG-EVIDENCE P6-012 sections 2026-12-13); other controllers untested |
| 1225 | checkbox | 0 | [x] | decide the fix: a longer or adaptive scan budget, explicit advertising intervals, or a | Met | LE-only filter with RSSI -127 (crates/blueroute-linux/src/bluez/mod.rs NETWORK_DISCOVERY_RSSI_THRESHOLD), refusal says try again (89c5fb8) |
| 1230 | checkbox | 0 | [x] | tests for whatever changes; a rig run where a join made right after the host creates its | Met (scoped) | advertisement_lifecycle scenario_a_network_scan_filters_before_it_starts_and_a_plain_scan_does_not (in ci.yml:138); rig 3/3 joins with no retry each way; one adapter pair |
| 1237 | acceptance | 0 | — | On the rig, joins made right after the host creates its network succeed without a manua... | Met (scoped) | All new-scan trials joined without retry on both scanners (BR-RIG 2026-12-13); two Intel controllers only |

### P7-001

Choose control-plane transport · `TODO.md:1246` · status line: none · consolidated row: Verified (line 424)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:424`) · **Derived** · Verified · **Agrees**: ADR chooses TCP over PAN with pinned mutual TLS 1.3 on port 46071; IP is a locator only

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1248 | checkbox | 0 | [x] | evaluate transport over established IP PAN. | Met | docs/P7-001-CONTROL-TRANSPORT.md ADR evaluates TCP, UDP/QUIC, RFCOMM/GATT over PAN |
| 1249 | checkbox | 0 | [x] | port/address discovery. | Met | Port 46071 on the owned host address (docs/P7-001-CONTROL-TRANSPORT.md:22); planned_target_is_exact_host_port_for_owned_panu_lease (apps/daemon/src/outbound_control.rs:1068) |
| 1250 | checkbox | 0 | [x] | authentication binding to BlueRoute identity. | Met | Pinned mutual TLS 1.3 binding NodeId+SPKI (apps/daemon/src/control_tls/, crates/blueroute-protocol/src/peer_pin.rs) |
| 1251 | checkbox | 0 | [x] | ADR. | Met | docs/P7-001-CONTROL-TRANSPORT.md (ADR) |
| 1257 | acceptance | 0 | — | Source IP is not sole identity proof. | Met | ADR states source address/port are locators not authority (P7-001 doc:22); pinned TLS plus durable approval required (peer_pin.rs) |

### P7-002

Define control protocol envelope · `TODO.md:1259` · status line: none · consolidated row: Verified (line 425)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:425`) · **Derived** · Verified · **Agrees**: Bounded envelope with version, identity, type, replay guard and strict rejection tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1261 | checkbox | 0 | [x] | version. | Met | crates/blueroute-protocol/src/control.rs version field; version-rejection tests (TODO.md:1271 area, P7-005 checkbox 2059) |
| 1262 | checkbox | 0 | [x] | sender/network identity. | Met | Envelope NetworkId/sender NodeId with zero-ID rejection (TODO.md:2023 note) |
| 1263 | checkbox | 0 | [x] | message type. | Met | ControlMessage enum in crates/blueroute-protocol/src/control.rs (:159 NetworkClosed etc.) |
| 1264 | checkbox | 0 | [x] | bounded payload. | Met | Bounded frame size in control.rs/control_stream.rs; oversized-header tests in control_session_fuzz.rs |
| 1265 | checkbox | 0 | [x] | freshness/replay approach. | Met | Sequence/replay guard in session_stream.rs (TODO.md:1998 note); replay tests in control_session_fuzz.rs |
| 1271 | acceptance | 0 | — | Malformed/oversized/unknown-critical data is safely rejected. | Met | Strict decoding and rejection tests (crates/blueroute-protocol/tests/control_session_fuzz.rs, control_io_faults.rs); exact-head CI 38397384422 noted TODO.md:1267 |

### P7-003

Implement peer hello/capability exchange · `TODO.md:1273` · status line: none · consolidated row: Partial (line 426)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:426`) · **Derived** · Partial · **Agrees**: Open: box 1560 (desktop enrollment flow, P12-006); TLS, exporter-bound Hello and CLI enroll are done and rig-exercised in an experimental-join build

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 1554 | checkbox | 0 | [x] | software/protocol version represented in envelope/hello. | Met | Hello carries software/protocol version (crates/blueroute-protocol/src/handshake.rs) |
| 1555 | checkbox | 0 | [x] | stable identity claimed by envelope sender (not authenticated yet). | Met | Envelope sender NodeId claim in control.rs; authentication added separately by pinned TLS |
| 1556 | checkbox | 0 | [x] | node capability facts are typed and validated. | Met | Typed validated capability facts in handshake.rs; strict nested Hello rejection (TODO.md:2064) |
| 1557 | checkbox | 0 | [x] | canonical IPv4 segment and direct-neighbor facts are represented and bounded. | Met | Bounded segment/neighbor facts in handshake.rs; zero NodeId neighbor rejection (TODO.md:2023) |
| 1558 | checkbox | 0 | [x] | implement software key-pin matching against durable network/NodeId approval, with revoc... | Met | crates/blueroute-protocol/src/peer_pin.rs, apps/daemon/src/peer_pin_store.rs, peer_trust.rs; TODO.md:1564 with CI 38448995440 |
| 1559 | checkbox | 0 | [x] | validate bidirectional hello/ack transcript challenge echoes, immutable claimed capabil... | Met | handshake.rs transcript checks; CI 38455747473 at dd51f9c recorded in the checkbox |
| 1560 | checkbox | 0 | [ ] | implement user-verified key enrollment, TLS peer certificate proof, authenticated hello... | Open | TLS proof, exporter-bound Hello and CLI peer enroll are done and used on the rig (TODO.md:1562,1578; BR-RIG-EVIDENCE-2026-12-12.md:44), but TODO.md:1562 keeps the box open for the desktop flow (P12-006); join gate closed |
| 1572 | acceptance | 0 | — | Peers negotiate capability without knowing each other's computer model. | Met (scoped) | Typed capability facts exchanged in Hello with no model field (handshake.rs); exercised in experimental-join rig runs (BR-RIG-EVIDENCE-2026-12-12.md), one adapter pair |
| 1574 | evidence note | 0 | — | **P7-003 process-lock and authorization-concurrency correction (software-only, 2026-10-... | Context | 2026-10-14 software-only: cooperating-daemon process file lock for durable peer approval; CI 38687746163 |
| 1576 | evidence note | 0 | — | **P7-003 fail-closed zero-identity enrollment (software-only, 2026-10-14):** The peer-k... | Context | 2026-10-14 software-only: zero NetworkId/NodeId refused at enrollment, authorization and pin load; CI 38692365152 |
| 1578 | evidence note | 0 | — | **P7-003/P7-004 TLS implementation (commit `84f05a6`, 2026-10-15):** `apps/daemon/src/c... | Context | 2026-10-15 commit 84f05a6: control_tls mutual TLS 1.3, exporter session ID, authenticated Hello; local checks only, no CI claim |
| 1581 | evidence note | 0 | — | **P7-003 first-key enrollment bootstrap groundwork (commit `f88e1f3`, 2026-10-15):** `e... | Context | 2026-10-15 commit f88e1f3: untrusted candidate certificate primitive for first-key enrollment; no ceremony |
| 1583 | evidence note | 0 | — | **P7-003 local public-key comparison display (software-only, 2026-10-16):** `blueroute... | Context | 2026-10-16 software-only: blueroute peer local-key display for out-of-band comparison; CI 38929324205 |
| 1585 | evidence note | 0 | — | **P7-003/P14-004 strict certificate DER and bounded key parsing (software-only, 2026-10... | Context | 2026-10-18 software-only: strict certificate DER remainder and key-size bounds; CI 39113195327/39113555971/39113806090 |
| 1610 | evidence note | 0 | — | **P7-003 hostile candidate-certificate preface qualification (software-only, 2026-10-18... | Context | 2026-10-18 software-only: five hostile preface cases in apps/daemon/tests/control_certificate_preface_adversarial.rs; CI 39116378364 |

### P7-004

Implement control-session lifecycle · `TODO.md:1624` · status line: none · consolidated row: Partial (line 427)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:427`) · **Derived** · Partial · **Agrees**: Open: leak-free repeated PAN reconnect (2021) and bounded reconnect cleanup (2005); box 2000 is unticked although implemented and rig-exercised (Contradicted)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2000 | checkbox | 0 | [ ] | establish authenticated TLS after data-plane availability. | Met (scoped) | Box unticked. Implemented: outbound_control.rs dials the pinned TLS host only after a live owned PANU lease (outbound_lease_requires_live_address_on_the_exact_owned_interface); ran in experimental-join rig joins (BR-RIG-EVIDENCE-2026-12-12.md). Production join closed; one adapter pair |
| 2001 | checkbox | 0 | [x] | model logical session loss and stale event isolation (software model). | Met | crates/blueroute-protocol/src/session.rs stale-session isolation; registry_loss_replacement.rs |
| 2002 | checkbox | 0 | [x] | model reconnect/replacement and session capacity (software model). | Met | session.rs reconnect/replacement and capacity; crates/blueroute-protocol/tests/registry_loss_replacement.rs |
| 2003 | checkbox | 0 | [x] | reject duplicate concurrently active logical-peer sessions (software model). | Met | crates/blueroute-protocol/tests/duplicate_control_claims.rs |
| 2004 | checkbox | 0 | [x] | reject reused session IDs across retained peers and after loss/reconnect; enforce order... | Met | session.rs nonce uniqueness and stage deadlines; CI 38458952233 at f4bb6906 recorded in the checkbox |
| 2005 | checkbox | 0 | [ ] | implement real TLS peer-key binding, runtime transport and bounded loss/reconnect cleanup. | Open | Pinned TLS binding and runtime transport exist (control_worker.rs, outbound_control.rs, client_reconnect.rs) but bounded cleanup across repeated loss/reconnect is not shown leak-free; owner P7-004 |
| 2021 | acceptance | 0 | — | Repeated PAN reconnects do not leak sessions/tasks. | Open | No record of repeated physical PAN reconnects checked for session/task leaks; rig shows single reconnects only (BR-RIG-EVIDENCE-2026-12-12.md:182). Owner P7-004 |
| 2023 | evidence note | 0 | — | **P7/P14 wire-identity hardening (software-only, 2026-10-14):** The common control-fram... | Context | 2026-10-14 software-only: control frames and replay context reject zero NetworkId/NodeId; CI 38687746163 |
| 2025 | evidence note | 0 | — | **Additional P7-003/P7-004 exporter preflight hardening (software only, 2026-10-14):**... | Context | 2026-10-14 software-only: exporter context and claim-only Hello reject zero identities before sending; CI 38690485129 |
| 2027 | evidence note | 0 | — | **P7-004 watchdog clock-regression teardown (software-only, 2026-10-16):** The pending-... | Context | 2026-10-16 software-only: watchdog closes pending socket on regressed clock; CI 38878330621; docs/P7-004-WATCHDOG-CLOCK-REGRESSION-EVIDENCE-2026-10-16.md |
| 2029 | evidence note | 0 | — | **P7-004 running-worker authenticated Goodbye/reconnect (software only, 2026-11-02 UTC)... | Context | 2026-11-02 software-only: running worker acknowledges authenticated Goodbye and same NodeId reconnects; CI 41411842546 |

### P7-005

Fuzz/property-test parser · `TODO.md:2031` · status line: none · consolidated row: Partial (line 428)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:428`) · **Derived** · Partial · **Agrees**: Inbound host worker hostile-frame tests done; joined client's outbound drain lacks an equivalent hostile-input suite

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2057 | checkbox | 0 | [x] | deterministic malformed/truncated/oversized/unknown-field input tests for control parser. | Met | crates/blueroute-protocol/tests/control_session_fuzz.rs and control_io_faults.rs; parser CI 38399834487 (TODO.md:2064) |
| 2058 | checkbox | 0 | [x] | per-message round-trip and frame-mutation tests. | Met | control_session_fuzz.rs fragmentation widths and 2,048 mutations; session_activity_faults.rs (CI 38649890223, 38680491093) |
| 2059 | checkbox | 0 | [x] | control-version rejection/compatibility tests. | Met | Unsupported control version rejected; running-worker version case (TODO.md wire-grammar note, CI 41423320382) |
| 2060 | checkbox | 0 | [x] | connect the strict parser to the running daemon's authenticated **inbound** TLS transpo... | Met | running_worker_rejects_one_authenticated_malformed_peer_without_dropping_other and fragmented variant (apps/daemon/src/control_worker.rs:1819,1829); malformed_authenticated_frame_retires_registered_owner_without_dispatch |
| 2068 | acceptance | 0 | — | Tested invalid peer data cannot panic daemon. | Met (scoped) | Host inbound worker covered by 15 post-Hello hostile cases; the joined client's outbound drain (apps/daemon/src/outbound_control.rs) has no equivalent hostile-frame suite. Owner P7-005 |

### P7-006

Tell joined clients when the host closes the network · `TODO.md:2070` · status line: none · consolidated row: Verified (line 429)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:429`) · **Derived** · Verified · **Agrees**: NetworkClosed implemented and tested; rig pass for one pair on 37f435a, 8512c66 and 6151bd1

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2076 | checkbox | 0 | [x] | add a terminal `NetworkClosed` control message, sent only by a host, under control vers... | Met | ControlMessage::NetworkClosed terminal (crates/blueroute-protocol/src/control.rs:159,165); session_writer.rs:214 test |
| 2078 | checkbox | 0 | [x] | host leave asks the control worker to send `NetworkClosed` to every authenticated client | Met | announce_network_closed and send_network_closed_until (apps/daemon/src/registered_transport.rs:202, control_tls/session.rs:112); closure_tests.rs |
| 2081 | checkbox | 0 | [x] | a joined client that receives `NetworkClosed` from its pinned, authenticated host stops | Met | host_closed_network (apps/daemon/src/control_supervisor.rs:56); network_closed_from_the_host_ends_the_session_as_closed_not_lost (outbound_control.rs:1405); HOST_CLOSED_NETWORK_REASON in CLI/TUI/desktop |
| 2085 | checkbox | 0 | [x] | a client never accepts `NetworkClosed` outside an authenticated session; a host that | Met | a_client_originated_network_closed_ends_only_its_own_session (apps/daemon/src/closure_tests.rs:1093) |
| 2087 | checkbox | 0 | [x] | tests: protocol encoding and terminal semantics, the host worker sending it before tear... | Met | Tests in session_stream.rs:263, session_writer.rs:214, outbound_control.rs:1405, closure_tests.rs (TODO.md:2089 software note) |
| 2102 | acceptance | 0 | — | On the rig, a host leave makes the joined client stop reconnecting at once and say the... | Met (scoped) | Rig pass on 37f435a, re-checked on 8512c66 and 6151bd1 (BR-RIG-EVIDENCE-2026-12-12.md:120-126,187,257-276); one adapter pair, experimental-join build |

### P8-001

Build neighbor observation model · `TODO.md:2168` · status line: none · consolidated row: Verified (line 435)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:435`) · **Derived** · Verified · **Agrees**: Bounded candidate model separate from active graph in neighbor.rs with tests; integration belongs to P8-005/P7

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2170 | checkbox | 0 | [x] | direct PAN links derived from verified active topology graph, not peer advertisements. | Met | crates/blueroute-core/src/neighbor.rs active_direct_peers() derives peers from TopologyGraph; test discovery_never_implies_a_working_pan_link; model only, unwired to daemon (TODO.md:2175) |
| 2171 | checkbox | 0 | [x] | candidate discovery observations represented separately from active links. | Met | neighbor.rs CandidateObservation/NeighborObservations kept separate from TopologyGraph; test discovery_never_implies_a_working_pan_link |
| 2172 | checkbox | 0 | [x] | locally measured monotonic timestamps, 120s expiry and older-observation suppression. | Met | neighbor.rs CANDIDATE_LIFETIME_MS=120_000, expire(); test expired_and_out_of_order_candidates_are_ignored |
| 2173 | checkbox | 0 | [x] | bounded per-candidate capability annotations (256 candidates; untrusted until verified). | Met | neighbor.rs MAX_CANDIDATES=256; test candidate_ids_timestamps_and_retained_count_are_bounded; annotations untrusted per module docs |
| 2179 | acceptance | 0 | — | Physical/candidate graph is distinct from active routed graph. | Met | Candidate graph (NeighborObservations) distinct from active TopologyGraph in neighbor.rs; software model scope as stated, CI 38469158021 at 56208e3 (TODO.md:2175) |

### P8-002

Implement distinct subnet allocation per PAN segment · `TODO.md:2181` · status line: none · consolidated row: Partial (line 436)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:436`) · **Derived** · Partial · **Agrees**: Allocator model done; Linux backend wiring and restart teardown (2186) open, multi-star coexistence only in the model

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2183 | checkbox | 0 | [x] | deterministic non-overlapping prefix reservations per SegmentId, preserving P6-005 boot... | Met | crates/blueroute-core/src/segment_allocator.rs; test bootstrap_and_new_routed_segments_never_share_subnets; CI 38470193934 (TODO.md:2188) |
| 2184 | checkbox | 0 | [x] | detect configured RFC1918 pool and local active host-route/address conflicts; bound can... | Met | segment_allocator.rs tests overlapping_host_routes_are_skipped_without_modification, unavailable_pool_and_noncanonical_prefixes_fail_closed, reused_reservations_fail_closed_on_new_host_conflicts |
| 2185 | checkbox | 0 | [x] | idempotent owner-scoped *reservation* reclamation with independent segment allocations... | Met | segment_allocator.rs test release_is_owner_scoped_and_idempotent; tests/segment_allocator_failure_atomicity.rs |
| 2186 | checkbox | 0 | [ ] | wire reservations to the privileged Linux backend and prove ownership-safe address/rout... | Open | Unticked; segment_allocator is not referenced in apps/ or blueroute-linux (grep), no privileged backend wiring or restart teardown proof. Owner P8-002 (runtime depends on deferred P8-005) |
| 2192 | acceptance | 0 | — | Multiple PAN stars coexist without address overlap. | Met (scoped) | Non-overlap proven only in the pure allocator model (bootstrap_and_new_routed_segments_never_share_subnets); no runtime multi-star coexistence; physical multi-star is P8-007 HARDWARE DEFERRED (TODO.md:2188) |

### P8-003

Implement forwarding on routing nodes · `TODO.md:2194` · status line: none · consolidated row: Partial (line 437)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:437`) · **Derived** · Partial · **Agrees**: Policy and file-backed forwarding seam exist; daemon apply/release, host-policy preservation, namespace qualification and forwarding acceptance open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2196 | checkbox | 0 | [x] | compute desired IPv4 forwarding only for explicitly routing-capable nodes with live lin... | Met | crates/blueroute-core/src/forwarding_policy.rs; tests single_star_never_enables_ip_forwarding, two_active_segments_require_explicit_router_capability; CI 38478135480 (TODO.md:2201) |
| 2197 | checkbox | 0 | [ ] | apply/release forwarding through the existing privileged Linux ownership lease only whe... | Open | Unticked; blueroute-linux forwarding_reconciliation.rs and forwarding.rs lease are a callable seam (file-backed tests, TODO.md:2203,2207) but no daemon caller (grep apps/). Owner P8-003, blocked on P8-005 runtime |
| 2198 | checkbox | 0 | [ ] | preserve host security policy and unrelated forwarding ownership during reconciliation. | Open | Unticked; foreign baseline preserved in seam tests (forwarding.rs topology_reconciliation_preserves_foreign_forwarding_baseline) but no live reconciliation or host firewall policy check. Owner P8-003 |
| 2199 | checkbox | 0 | [ ] | cleanup when unnecessary; qualify simulated topology loss/recovery and Linux namespaces... | Open | Unticked; simulated loss/restart covered in file-backed tests only (TODO.md:2203); no Linux namespace qualification or runtime cleanup. Owner P8-003 |
| 2212 | acceptance | 0 | — | Routing node forwards BlueRoute traffic between test PAN segments. | Open | No routing node has forwarded traffic between PAN segments; no namespace or hardware evidence (HARDWARE_ACCEPTANCE_BACKLOG.md:42). Owner P8-003/P8-007 |

### P8-004

Implement route computation v1 · `TODO.md:2215` · status line: none · consolidated row: Verified (line 438)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:438`) · **Derived** · Partial · **Differs**: All boxes met in software, but the acceptance clause on tree graphs has no test routing through a healthy tree (coordinator recheck); the rest is covered

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2218 | checkbox | 0 | [x] | compute paths over observed active PAN link graph with nonzero link metrics. | Met | crates/blueroute-core/src/route_planner.rs desired_node_routes over active links; test failed_and_disconnected_links_never_supply_routes; CI 38471055209 at 32d4954 (TODO.md:2224) |
| 2219 | checkbox | 0 | [x] | deterministic desired node-route set owned by the explicit BlueRoute NetworkId. | Met | route_planner.rs desired_node_routes(graph, local, network) scoped to NetworkId; test equivalent_route_ties_are_deterministic |
| 2220 | checkbox | 0 | [x] | stable-path preference using degraded-link penalty, hop-count and first-hop tie-break. | Met | route_planner.rs tests degraded_links_lose_to_stable_healthy_alternative and equivalent_route_ties_are_deterministic |
| 2221 | checkbox | 0 | [x] | unreachable/failed/disconnected detection without inventing default Internet routes. | Met | route_planner.rs tests failed_and_disconnected_links_never_supply_routes, unknown_source_or_partition_and_client_only_nodes_fail_closed; no default route emitted |
| 2222 | checkbox | 0 | [x] | require affirmative routing capability on transit nodes (unknown is not approval). | Met | route_planner.rs test line_route_requires_explicit_transit_capability (None/false transit blocked) |
| 2228 | acceptance | 0 | — | Unit tests cover line/tree/redundant/partitioned and heterogeneous-capability graphs. | Open | Line (line_route_requires_explicit_transit_capability), redundant (degraded_links_lose_to_stable_healthy_alternative), partitioned and heterogeneous are tested; the only branching graph has every link failed or disconnected, so no test routes through a healthy tree. Owner: P8-004 |

### P8-005

Implement route distribution/application · `TODO.md:2230` · status line: none · consolidated row: Partial (line 439)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:439`) · **Derived** · Partial · **Agrees**: All four subtasks open; implementation deferred by maintainer 2026-11-12 pending hardware join; only software projection/reconciliation helpers exist

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2234 | checkbox | 0 | [ ] | distribute desired routes. | Open | Unticked; design ACCEPTED as direction, implementation DEFERRED by maintainer 2026-11-12 until first two-node join passes on hardware (TODO.md:2232, docs/P8-005-TOPOLOGY-DISTRIBUTION.md:3); wire carries no topology. Owner P8-005 |
| 2235 | checkbox | 0 | [ ] | apply through Linux backend. | Open | Unticked; LinuxOwnedRouteOperator/execute_linux_route_reconciliation (blueroute-linux/src/route_executor.rs) is a fake-kernel contract, no privileged kernel implementation or daemon caller (TODO.md:2259). Owner P8-005 |
| 2236 | checkbox | 0 | [ ] | remove stale routes. | Open | Unticked; stale-removal planning exists in software (plan_linux_route_reconciliation, route_reconciliation.rs) but not applied to a kernel/runtime. Owner P8-005 |
| 2237 | checkbox | 0 | [ ] | reject foreign/non-member routes. | Open | Unticked; foreign-route rejection exists in planners, but non-member rejection needs authenticated link-state distribution not yet built (P8-005 design, P14-003). Owner P8-005 |
| 2241 | acceptance | 0 | — | Route table matches expected topology after changes. | Open | No runtime route table exists to match topology; routes: None in daemon diagnostics (apps/daemon/src/lib.rs:869). Owner P8-005 |
| 2243 | evidence note | 0 | — | **SOFTWARE PARTIAL (2026-10-17):** `crates/blueroute-core/src/route_reconciliation.rs`... | Context | 2026-10-17 software-only: route_reconciliation.rs desired/observed diff per NetworkId, CI 39017388224; explicitly no distribution or kernel application |
| 2245 | evidence note | 0 | — | **P8-005 observed route executor (software-only, 2026-10-17):** `OwnedRouteOperator` an... | Context | 2026-10-17 software-only: OwnedRouteOperator/execute_route_reconciliation (core route_executor.rs) fake-backend tests, CI 39021539274 |
| 2247 | evidence note | 0 | — | **P8-005 canonical route-prefix guard (2026-10-17):** Desired IPv4 and IPv6 prefix dest... | Context | 2026-10-17: canonical prefix guard rejects host-bit prefixes, CI 39022369709; software only |
| 2249 | evidence note | 0 | — | **P8-005 Linux IPv4 projection (software-only, 2026-10-17):** `project_ipv4_route_inten... | Context | 2026-10-17 software-only: project_ipv4_route_intents (blueroute-linux/src/route_projection.rs), CI 39049814583; no kernel mutation |
| 2251 | evidence note | 0 | — | **P8-005 Linux desired/observed route planning (software-only, 2026-10-17):** `plan_lin... | Context | 2026-10-17 software-only: plan_linux_route_reconciliation (blueroute-linux/src/route_reconciliation.rs), CI 39051662010; planner only |
| 2253 | evidence note | 0 | — | **P8-005 stale-route removal foreign-alias safeguard (software-only, 2026-10-17):** Bef... | Context | 2026-10-17 software-only: foreign-alias check before stale removal, CI 39052205507 |
| 2255 | evidence note | 0 | — | **P8-005 direct-host next-hop identity gate (software-only, 2026-10-17):** The IPv4 pro... | Context | 2026-10-17 software-only: on-link /32 next-hop NodeId identity gate, CI 39053134616 |
| 2257 | evidence note | 0 | — | **P8-005 adversarial Linux route-removal regressions (software-only, 2026-10-22 UTC):**... | Context | 2026-10-22 software-only: three adversarial fake-kernel removal tests, CI 39807088727; operator remains a fake-kernel contract |
| 2259 | evidence note | 0 | — | **P8-005 Linux route executor (software-only, 2026-10-17):** `LinuxOwnedRouteOperator`... | Context | 2026-10-17 software-only: LinuxOwnedRouteOperator executor contract, CI 39055021582; explicitly not a privileged kernel implementation |
| 2261 | evidence note | 0 | — | **P8-005 unique IPv4 binding policy (software-only, 2026-10-17):** The Linux route proj... | Context | 2026-10-17 software-only: unique IPv4 binding policy in projection, CI 39055838456 |
| 2263 | evidence note | 0 | — | **P8-005 cross-peer IPv4 alias regression (software-only, 2026-10-17):** The route proj... | Context | 2026-10-17 software-only: cross-peer IPv4 alias regression (tests/route_projection_permutations.rs), CI 39060062626 |

### P8-006

Prove two-hop TCP/IP · `TODO.md:2265` · status line: none · consolidated row: Open (line 440)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:440`) · **Derived** · Open · **Agrees**: No two-hop ping/TCP/UDP or performance evidence; needs P8-003/P8-005 runtime and a three-node rig

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2271 | checkbox | 0 | [ ] | ping. | Open | No A-B-C two-hop evidence; rig has two nodes only (HARDWARE_ACCEPTANCE_BACKLOG.md:42); depends on P8-003/P8-005 runtime. Owner P8-006 |
| 2272 | checkbox | 0 | [ ] | TCP. | Open | No two-hop TCP evidence. Owner P8-006 (hardware) |
| 2273 | checkbox | 0 | [ ] | UDP. | Open | No two-hop UDP evidence. Owner P8-006 (hardware) |
| 2274 | checkbox | 0 | [ ] | record performance vs direct link. | Open | No two-hop performance record; only direct single-link baseline exists (P1-005). Owner P8-006 |
| 2278 | acceptance | 0 | — | A and C exchange normal IP traffic without a direct PAN link. | Open | Not demonstrated; HARDWARE DEFERRED per HARDWARE_ACCEPTANCE_BACKLOG.md:42. Owner P8-006 |

### P8-007

Prove interconnected stars · `TODO.md:2280` · status line: none · consolidated row: Open (line 441)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:441`) · **Derived** · Open · **Agrees**: No two-segment routed traffic; depends on P8-002/P8-005 runtime and hardware

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2286 | checkbox | 0 | [ ] | two PAN segments. | Open | No two-segment deployment; segment allocator unwired (P8-002). Owner P8-007 (hardware) |
| 2287 | checkbox | 0 | [ ] | route across hubs. | Open | No route application across hubs (P8-005 deferred). Owner P8-007 |
| 2288 | checkbox | 0 | [ ] | bidirectional traffic. | Open | No cross-star traffic evidence. Owner P8-007 (hardware) |
| 2292 | acceptance | 0 | — | Cross-star traffic works without giant layer-2 bridging. | Open | Not demonstrated; HARDWARE_ACCEPTANCE_BACKLOG.md:42. Owner P8-007 |

### P8-008

Implement route recovery after node loss · `TODO.md:2294` · status line: none · consolidated row: Partial (line 442)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:442`) · **Derived** · Partial · **Agrees**: Failover only simulated in route_recovery.rs; live events, route application and physical redundant topology open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2296 | checkbox | 0 | [ ] | remove failed next hop. | Open | Unticked; simulated in core route_recovery.rs test primary_loss_falls_back_then_partition_removes_and_restore_recovers, but reconcile_observed_topology_routes has no daemon caller. Owner P8-008 (needs P8-005) |
| 2297 | checkbox | 0 | [ ] | alternate route when available. | Open | Unticked; backup next-hop selection simulated only (route_recovery.rs). Owner P8-008 |
| 2298 | checkbox | 0 | [ ] | unreachable state otherwise. | Open | Unticked; partition withdrawal simulated only (route_recovery.rs). Owner P8-008 |
| 2299 | checkbox | 0 | [ ] | restore on return. | Open | Unticked; restoration simulated only (route_recovery.rs). Owner P8-008 |
| 2303 | acceptance | 0 | — | Redundant physical topology survives router removal where alternate links exist. | Open | No redundant physical topology tested; HARDWARE_ACCEPTANCE_BACKLOG.md:42. Owner P8-008 |
| 2305 | evidence note | 0 | — | **P8-008 simulated routing failover (software-only, 2026-10-17):** `reconcile_observed_... | Context | 2026-10-17 software-only: reconcile_observed_topology_routes failover/partition/restore simulation, CI 39021827816; live daemon/PAN open |

### P8-009

Evaluate dynamic routing protocol option · `TODO.md:2307` · status line: none · consolidated row: Verified (line 443)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:443`) · **Derived** · Verified · **Agrees**: ADR accepted 2026-10-17; evidence is RFC/design analysis, no measured Babel trial (revisit condition recorded)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2309 | checkbox | 0 | [x] | compare BlueRoute orchestration with Babel or other mature option. | Met | docs/P8-009-DYNAMIC-ROUTING-ADR.md compares BlueRoute orchestration with Babel (RFC 8966/8967/8968) and alternatives |
| 2310 | checkbox | 0 | [x] | evaluate convergence, security, observability, complexity, portability. | Met | P8-009 ADR criterion table (line 14) covers convergence, security, observability, complexity, portability |
| 2311 | checkbox | 0 | [x] | ADR adopt/reject. | Met | P8-009 ADR Status Accepted 2026-10-17: retain BlueRoute-owned planning, defer Babel |
| 2315 | acceptance | 0 | — | Decision is evidence-based. | Met (scoped) | Decision rests on RFC/design analysis; ADR line 10 says no Babel implementation was exercised and revisit needs measured evidence (line 36). Evidence-based as a design decision only |
| 2317 | evidence note | 0 | — | **DESIGN COMPLETE (2026-10-17):** [P8-009 dynamic-routing ADR] compares daemon-owned ro... | Context | 2026-10-17 design complete: ADR accepted; explicitly does not implement P8-005/P8-008 |

### P9-001

Define topology policy inputs · `TODO.md:2325` · status line: none · consolidated row: Verified (line 449)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:449`) · **Derived** · Verified · **Agrees**: Explicit validated policy inputs in topology_policy.rs without model names

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2327 | checkbox | 0 | [x] | connection capacity/capabilities. | Met | crates/blueroute-core/src/topology_policy.rs capacity/capability inputs; test heterogeneous_policy_inputs_validate_without_hardware_models |
| 2328 | checkbox | 0 | [x] | direct-neighbor availability. | Met | topology_policy.rs neighbor/link inputs; test capacity_unknown_and_one_sided_links_fail_closed |
| 2329 | checkbox | 0 | [x] | link quality/stability where portable. | Met | topology_policy.rs quality/stability inputs; tests stable_client_preference_requires_reciprocal_observation, client_quality_requires_reciprocal_observation_at_capacity |
| 2330 | checkbox | 0 | [x] | hop/path cost. | Met | topology_policy.rs path cost input; test client_cost_uses_worse_endpoint_observation |
| 2331 | checkbox | 0 | [x] | topology stability. | Met | topology_policy.rs stability input plus topology_stability.rs; test heterogeneous_policy_inputs_validate_without_hardware_models |
| 2332 | checkbox | 0 | [x] | battery/power placeholder. | Met | topology_policy.rs power placeholder input (TODO.md:2339) |
| 2333 | checkbox | 0 | [x] | future gateway preference. | Met | topology_policy.rs gateway preference placeholder (TODO.md:2339); gateway stays off (P18) |
| 2337 | acceptance | 0 | — | Inputs are explicit/testable and do not include hard-coded product models. | Met | Test heterogeneous_policy_inputs_validate_without_hardware_models; inputs explicit and validated with no model names (TODO.md:2339) |
| 2339 | evidence note | 0 | — | **SOFTWARE COMPLETE (2026-10-16):** `crates/blueroute-core/src/topology_policy.rs` defi... | Context | 2026-10-16 software complete: topology_policy.rs inputs; untrusted until daemon authenticates origin |

### P9-002

Implement NAP role selection v1 · `TODO.md:2341` · status line: none · consolidated row: Verified (line 450)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:450`) · **Derived** · Verified · **Agrees**: select_nap_hubs deterministic, capacity-bounded, client-only aware; live orchestration is P9-004

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2343 | checkbox | 0 | [x] | choose capable hub nodes automatically. | Met | select_nap_hubs (topology_policy.rs); test selection_prefers_one_capable_hub_and_never_assigns_client_only_as_nap |
| 2344 | checkbox | 0 | [x] | respect per-node capacity. | Met | topology_policy.rs test capacity_unknown_and_one_sided_links_fail_closed |
| 2345 | checkbox | 0 | [x] | avoid unnecessary hubs. | Met | topology_policy.rs test selection_prefers_one_capable_hub_and_never_assigns_client_only_as_nap |
| 2346 | checkbox | 0 | [x] | permit client-only nodes. | Met | Same test: client-only nodes never assigned NAP but are served |
| 2350 | acceptance | 0 | — | Deterministic tests produce expected assignments across heterogeneous capabilities. | Met | Deterministic topology_policy.rs tests over heterogeneous capabilities; software-only, not live BlueZ role assignment (TODO.md:2352) |
| 2352 | evidence note | 0 | — | **SOFTWARE COMPLETE (2026-10-16):** `select_nap_hubs` produces deterministic capacity-b... | Context | 2026-10-16 software complete: select_nap_hubs deterministic and capacity-bounded; not live NAP assignment |

### P9-003

Implement topology plan diff · `TODO.md:2354` · status line: none · consolidated row: Verified (line 451)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:451`) · **Derived** · Verified · **Agrees**: diff_nap_topology make-before-break and no-op metric changes tested

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2356 | checkbox | 0 | [x] | desired vs active topology. | Met | diff_nap_topology in crates/blueroute-core/src/topology_plan.rs; CI 38998276234 (TODO.md:2364) |
| 2357 | checkbox | 0 | [x] | minimal ordered changes. | Met | topology_plan.rs tests full_hub_releases_only_obsolete_slot_before_connecting, rejects_overcapacity_unknown_and_duplicate_desired_assignments |
| 2358 | checkbox | 0 | [x] | keep working path until replacement exists where possible. | Met | topology_plan.rs test independent_replacement_is_connected_before_obsolete_link_is_removed; moving_client_is_break_before_make_and_explicitly_reported |
| 2362 | acceptance | 0 | — | Small metric changes do not rebuild whole network. | Met | topology_plan.rs test stable_plan_and_metric_only_changes_have_no_operations; topology_stability.rs small_metric_changes_preserve_known_good_topology |
| 2364 | evidence note | 0 | — | **SOFTWARE COMPLETE (2026-10-16):** `diff_nap_topology` preserves unchanged links, plan... | Context | 2026-10-16 software complete: diff_nap_topology make-before-break, five regressions, CI 38998276234; no live change |

### P9-004

Implement topology executor · `TODO.md:2366` · status line: none · consolidated row: Partial (line 452)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:452`) · **Derived** · Partial · **Agrees**: Fake-backend executor only; all four subtasks and daemon-recovery acceptance open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2368 | checkbox | 0 | [ ] | create links. | Open | Unticked; execute_nap_plan/NapTopologyOperator (core topology_executor.rs) tested with fakes only, no daemon/BlueZ caller (grep apps/). Owner P9-004 |
| 2369 | checkbox | 0 | [ ] | remove obsolete links. | Open | Unticked; obsolete-link removal only in fake executor (tests/topology_executor.rs). Owner P9-004 |
| 2370 | checkbox | 0 | [ ] | coordinate routing. | Open | Unticked; route coordination in executor is software only and real routes depend on deferred P8-005. Owner P9-004 |
| 2371 | checkbox | 0 | [ ] | reconcile partial failures. | Open | Unticked; failure-stop/replan in fake executor only. Owner P9-004 |
| 2375 | acceptance | 0 | — | Injected failure leaves daemon able to recover to valid state. | Open | Recovery shown for the fake executor, not the daemon (TODO.md:2377). Owner P9-004 |
| 2377 | evidence note | 0 | — | **SOFTWARE PARTIAL (2026-10-16):** `NapTopologyOperator` and `execute_nap_plan` define... | Context | 2026-10-16 software partial: backend-neutral executor with fakes, CI 38998619932; production BlueZ/routes/daemon open |

### P9-005

Implement hub-loss reformation · `TODO.md:2379` · status line: none · consolidated row: Partial (line 453)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:453`) · **Derived** · Partial · **Agrees**: Loss detection, replacement and retry modelled in software; daemon wiring and physical hub-loss test open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2381 | checkbox | 0 | [ ] | detect loss. | Open | Unticked; topology_loss.rs confirmed-loss tracker (test requires_positive_baseline_and_two_separated_absent_samples) not wired to daemon. Owner P9-005 |
| 2382 | checkbox | 0 | [ ] | select capable replacement/path. | Open | Unticked; topology_recovery.rs test alternate_capable_hub_restores_two_disconnected_clients is software only. Owner P9-005 |
| 2383 | checkbox | 0 | [ ] | reconnect. | Open | Unticked; reconnect only via fake operator (topology_recovery_flow.rs debounced_loss_reconnects_only_after_confirmation_and_repairs_routes). Owner P9-005 |
| 2384 | checkbox | 0 | [ ] | recompute routes. | Open | Unticked; route recompute simulated only, real routes need P8-005. Owner P9-005 |
| 2388 | acceptance | 0 | — | Physical test recovers where radio/capability graph permits. | Open | No physical hub-loss test; HARDWARE_ACCEPTANCE_BACKLOG.md:43 HARDWARE DEFERRED. Owner P9-005 |
| 2390 | evidence note | 0 | — | **P9-005/P9-006 confirmed hub-loss retry integration (software only, 2026-10-17):** `Hu... | Context | 2026-10-17 software-only: HubRecoveryRetryState and execute_confirmed_hub_loss_recovery_with_backoff, CI 39013976520; not live integration |

### P9-006

Add topology anti-flap policy · `TODO.md:2392` · status line: none · consolidated row: Partial (line 454)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:454`) · **Derived** · Partial · **Agrees**: Hysteresis, backoff and known-good preference modelled in software but unwired; boxes correctly unticked pending integration and churn qualification

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2394 | checkbox | 0 | [ ] | hysteresis/stability thresholds. | Open | Unticked; hysteresis/dwell modelled in topology_stability.rs (small_metric_changes_preserve_known_good_topology) but no caller outside core. Owner P9-006 (daemon integration) |
| 2395 | checkbox | 0 | [ ] | failure backoff. | Open | Unticked; backoff modelled (topology_stability.rs, topology_recovery_flow.rs repeated_hub_recovery_failures_exponentially_back_off_and_cap) software only. Owner P9-006 |
| 2396 | checkbox | 0 | [ ] | prefer known-good links. | Open | Unticked; known-good preference modelled (topology_policy.rs known_good_hub_wins_equal_coverage_but_unusable_host_fails_over) software only. Owner P9-006 |
| 2400 | acceptance | 0 | — | Noisy metrics do not trigger continuous rebuild. | Open | Shown only in simulation; no live topology churn qualification (TODO.md:2410). Owner P9-006 |
| 2402 | evidence note | 0 | — | **P9-006 known-good hub continuity regression (software-only, 2026-10-22 UTC):** `selec... | Context | 2026-10-22 software-only: known-good hub continuity regression, CI 39808573904 |
| 2404 | evidence note | 0 | — | **P9-006 reciprocal link-stability regression (software-only, 2026-10-22 UTC):** NAP se... | Context | 2026-10-22 software-only: reciprocal link-stability regression, CI 39812270924 |
| 2406 | evidence note | 0 | — | **P9-006 reciprocal path metrics (software only, 2026-10-22 UTC):** `select_nap_hubs` n... | Context | 2026-10-22 software-only: reciprocal path cost/quality metrics in select_nap_hubs, CI 39855148721 |
| 2408 | evidence note | 0 | — | **P9-006 reciprocal quality tie-break across hubs (software only, 2026-10-22 UTC):** Wh... | Context | 2026-10-22 software-only: reciprocal quality tie-break across hubs with incumbent retained, CI 39855148721 |
| 2410 | evidence note | 0 | — | **SOFTWARE PARTIAL (2026-10-16):** `topology_stability.rs` provides deterministic cost-... | Context | 2026-10-16 software partial: topology_stability.rs hysteresis, dwell, backoff, clock checks, CI 38999358388; daemon integration open |

### P10-001

Create CLI skeleton with clap · `TODO.md:2418` · status line: none · consolidated row: Verified (line 460)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:460`) · **Derived** · Verified · **Agrees**: Clap parser, shared client, version display, exit taxonomy and front-end boundary test in place

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2420 | checkbox | 0 | [x] | complete clap-based global options/parser for implemented operations, including global... | Met | apps/cli/src/args.rs Clap tree with global --json/help/version; apps/cli/tests/behavior_matrix.rs every_cli_command_matches_its_recorded_behavior_without_a_daemon (01-help, 02-version cases) |
| 2423 | checkbox | 0 | [x] | daemon handling via version-gated shared system D-Bus client for read-only commands. | Met | CLI uses blueroute-client (apps/cli/src/run.rs); version gate tested by client_queries_events_reconnects_and_fails_closed_on_incompatibility (CLAUDE.md integration list) |
| 2424 | checkbox | 0 | [x] | version display. | Met | apps/cli/tests/behavior/02-version.txt and 02-version-json.txt recorded cases |
| 2425 | checkbox | 0 | [x] | consistent full error/exit taxonomy (usage `2`, daemon unavailable/incompatible `3`, au... | Met | apps/cli/tests/cli_exit_contract.rs cli_exit_statuses_propagate_typed_broker_failures covers 1/3/4/5; usage 2 by subprocess tests (TODO.md:2562) |
| 2433 | acceptance | 0 | — | CLI contains no direct BlueZ/NetworkManager networking code. | Met | apps/cli/tests/front_end_boundary.rs front_ends_never_reach_bluetooth_or_networking_directly and the_cli_links_dbus_only_through_the_shared_client (TODO.md:2429) |

### P10-002

Implement status commands · `TODO.md:2435` · status line: none · consolidated row: Partial (line 461)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:461`) · **Derived** · Partial · **Agrees**: Status/capability/network list done; node list/show partial (no peer names or member views beyond authenticated sessions)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2437 | checkbox | 0 | [x] | `blueroute status` (typed D-Bus status; human/JSON). | Met | run.rs Operation::Status via client.status(); behavior cases 04-status(.txt/-json.txt) |
| 2438 | checkbox | 0 | [x] | `blueroute capability show` (typed capability summary; human/JSON). | Met | run.rs Operation::Capabilities; behavior cases 05-capability-show; exit 5 case in cli_exit_contract |
| 2439 | checkbox | 0 | [-] | `blueroute node list/show` (CLI human/JSON and daemon D-Bus local-node-only behavior qu... | Met (scoped) | Box [-] matches: local node plus authenticated-session peers (apps/daemon/src/lib.rs:1284 'Device <8 hex>' label, TODO.md:2441); no peer display names or joined-client member views (P8-005), no hardware |
| 2442 | checkbox | 0 | [x] | `blueroute network list` (read-only typed D-Bus, human/JSON; software-qualified under C... | Met | run.rs network list; format.rs test network_listing_is_stable_in_human_and_json_modes; behavior 08-network-list |
| 2448 | acceptance | 0 | — | Human output is useful and JSON is stable/tested. | Met | Recorded human/JSON outputs for all status commands in apps/cli/tests/behavior/; format.rs tests (read_only_node_inspection_renders_exact_daemon_supplied_data, network_listing_is_stable...) |
| 2450 | evidence note | 0 | — | **Additional P10-002 software evidence (2026-10-14):** CLI node list/show read-only com... | Context | 2026-10-14 software: node list/show local-only plus real-broker restart tests, CI 38603399314 and 38607313157; superseded in part by 2026-11-12 authenticated-peer listing |

### P10-003

Implement network lifecycle commands · `TODO.md:2452` · status line: none · consolidated row: Partial (line 462)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:462`) · **Derived** · Partial · **Agrees**: Create, host leave and discovery done; production join closed by policy, so single-star end-to-end acceptance waits on P6-004

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2454 | checkbox | 0 | [x] | create (`blueroute network create <name>`; typed daemon/PolicyKit command, validated di... | Met | run.rs Operation::CreateNetwork; behavior cases 09/10-network-create; success case in cli_exit_contract; CI 38466994092 (TODO.md:2459) |
| 2455 | checkbox | 0 | [ ] | join (production `JoinNetwork` must remain fail-closed until P7 TLS authentication). | Out of scope | CLI command exists (run.rs:218 JoinNetwork, exit 5 in cli_exit_contract) but production JoinNetwork stays fail-closed until authenticated P7 transport and the P6-004 decision (CLAUDE.md fail-closed model) |
| 2456 | checkbox | 0 | [x] | leave (`blueroute network leave` delegates to the PolicyKit-gated daemon `LeaveNetwork`... | Met (scoped) | run.rs Operation::LeaveNetwork to PolicyKit-gated daemon; local-host leave only, joined-client leave pending P6-004 (TODO.md:2456, 2461) |
| 2457 | checkbox | 0 | [x] | discover start/stop (typed daemon/PolicyKit commands). | Met | run.rs StartDiscovery/StopDiscovery; behavior cases 28/29-discover-start/stop |
| 2465 | acceptance | 0 | — | Single-star network can be managed end-to-end through daemon. | Open | Host create/leave/discover go through daemon, but single-star end-to-end needs join, which is closed in production builds. Owner P6-004 production gate |

### P10-004

Implement trust commands · `TODO.md:2467` · status line: none · consolidated row: Partial (line 463)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:463`) · **Derived** · Partial · **Agrees**: Trust/forget done and fail closed; pending-requests command and final authorization/UX checks open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2469 | checkbox | 0 | [ ] | pending requests where applicable (key enrollment/approval UX still incomplete). | Open | Unticked; no pending-request listing command in CLI (behavior cases list no such command); enrollment/approval UX incomplete. Owner P10-004 |
| 2470 | checkbox | 0 | [x] | approve/trust (`blueroute peer trust <node-id>`, explicit full identifier; PolicyKit-ga... | Met | run.rs Operation::TrustPeer; behavior case 23-peer-trust; exit 4 on denied in cli_exit_contract; CI 38466585585 (TODO.md:2473) |
| 2471 | checkbox | 0 | [x] | forget/revoke (`blueroute peer forget <node-id>`, PolicyKit-gated; daemon revokes durab... | Met | run.rs Operation::ForgetPeer; behavior case 25-peer-forget; cli_exit_contract covers peer forget failure |
| 2477 | acceptance | 0 | — | Unauthorized join is never silently approved by defaults. | Met (scoped) | Fail-closed in software: crates/blueroute-protocol/src/peer_pin.rs unapproved_node_id_only_trust_fails_closed; trust is explicit full NodeId; final authorization/UX checks still pending (TODO.md:2473) |

### P10-005

Implement diagnostics command · `TODO.md:2479` · status line: none · consolidated row: Partial (line 464)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:464`) · **Derived** · Partial · **Agrees**: Summary/detail/JSON/redaction/platform done; daemon reports no routes or topology (lib.rs:869-870)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2481 | checkbox | 0 | [x] | concise and detailed output (`blueroute diagnostics show --summary` gives a short summa... | Met | run.rs Diagnostics summary flag; format_diagnostics_summary (format.rs:228) and tests; behavior 06/07 diagnostics cases |
| 2482 | checkbox | 0 | [x] | JSON (versioned daemon `DiagnosticSnapshot`, through `blueroute diagnostics show --json`). | Met | diagnostics show --json emits DiagnosticSnapshot; behavior 06-diagnostics-show-json |
| 2483 | checkbox | 0 | [x] | redact secrets (2026-11-12 review: the snapshot holds no secrets; the only key material... | Met | crates/blueroute-protocol/tests/diagnostics_redaction_contract.rs diagnostics_drop_unrecognized_sensitive_fields_on_typed_round_trip; 2026-11-12 review (TODO.md:2483) |
| 2484 | checkbox | 0 | [x] | show platform/capabilities/backend (typed daemon/kernel/BlueZ/NetworkManager versions,... | Met | Daemon snapshot carries versions, adapters, owned interface addresses (TODO.md:2509 note, CI 39095752322); format.rs system_diagnostics_escape_terminal_and_direction_controls |
| 2491 | acceptance | 0 | — | Diagnostics expose enough system/PAN/route/capability state to troubleshoot heterogeneo... | Open | Daemon still returns routes: None and topology: None (apps/daemon/src/lib.rs:869-870); no PAN/route/topology state. Owner P10-005 (route data depends on P8-005) |
| 2493 | evidence note | 0 | — | **P10-005 sourced human-readable diagnostics expansion (software-only, 2026-10-17):** | Context | 2026-10-17 software-only: human formatter renders adapters/peers/interfaces/routes/topology when supplied, CI 39095206735 |
| 2509 | evidence note | 0 | — | **P10-005 production local interface observation (software-only, 2026-10-17):** | Context | 2026-10-17 software-only: daemon projects NetworkId-owned local interface addresses into diagnostics, CI 39095752322 |
| 2528 | evidence note | 0 | — | **P10-005 diagnostic data minimization and bounded CLI rendering (software-only, 2026-1... | Context | 2026-10-18 software-only: redaction round-trip tests and 256-char bounded rendering, CI 39156383544 and 39156780711 |

### P10-006

Define exit-code contract · `TODO.md:2547` · status line: none · consolidated row: Verified (line 465)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:465`) · **Derived** · Verified · **Agrees**: Every documented exit status has a subprocess or private-broker script test

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2549 | checkbox | 0 | [x] | success (0). | Met | cli_exit_contract.rs success cases (network create, network link) plus help/version 0 subprocess tests (TODO.md:2558) |
| 2550 | checkbox | 0 | [x] | usage/config (2; preliminary parser). | Met | Subprocess tests malformed/duplicate options exit 2 (TODO.md:2558, CI 38693385185); behavior 30-no-such-command |
| 2551 | checkbox | 0 | [x] | daemon unavailable or incompatible (3). | Met | Unusable DBUS_SYSTEM_BUS_ADDRESS exits 3 (TODO.md:2558); client incompatibility fail-closed test |
| 2552 | checkbox | 0 | [x] | unsupported capability (typed daemon D-Bus error exits `5`, qualified against isolated... | Met | cli_exit_statuses_propagate_typed_broker_failures: diagnostics/capability/leave/join exit 5 over private broker (TODO.md:2562) |
| 2553 | checkbox | 0 | [x] | authorization (PolicyKit-gated CLI mutations preserve typed denied-access errors as exi... | Met | Same test: peer trust and network reconnect AccessDenied exit 4; client test error_names_are_exact_and_never_classify_untrusted_message_text |
| 2554 | checkbox | 0 | [x] | general operational failure (1). | Met | Same test: failed status, spoofed text, wrong response kind and missing node exit 1 |
| 2564 | acceptance | 0 | — | Script tests verify representative exits. | Met | apps/cli/tests/cli_exit_contract.rs covers every documented status; required integration test in CLAUDE.md and CI (TODO.md:2562) |

### P11-001

Create Ratatui application shell · `TODO.md:2570` · status line: none · consolidated row: Recheck (line 471)

**Consolidated** · Recheck (`TODO_CONSOLIDATED.md:471`) · **Derived** · Partial · **Differs**: BR-01 dropped refresh fixed in a803616 with trailing-read tests; only the real text-only console run remains open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2574 | checkbox | 0 | [x] | event loop. | Met | Ratatui event loop with loader thread (apps/tui/src/main.rs, app.rs); TestBackend tests |
| 2575 | checkbox | 0 | [x] | daemon subscription. | Met | Watcher thread subscription (apps/tui/src/watch.rs); tui_watcher private-bus test in ci.yml:119; BR-01 trailing read fixed a803616 with a_signal_during_a_read_causes_one_trailing_read |
| 2576 | checkbox | 0 | [x] | resize. | Met | Resize-aware layout and too-small notice with TestBackend tests (TODO.md:2579) |
| 2577 | checkbox | 0 | [x] | daemon disconnect/reconnect. | Met | Watcher reconnects with backoff and lost-contact banner (app.rs LOST); tested in app.rs and tui_watcher |
| 2583 | acceptance | 0 | — | TUI starts in text-only supported Linux session and renders status. | Open | No recorded run in a real text-only Linux console against a live daemon (grep of evidence docs finds none); owner P11-001 |
| 2585 | evidence note | 0 | — | **Software partial (2026-11-03, P11):** The existing line-oriented terminal shell now q... | Context | 2026-11-03: line-oriented shell using real client, CI 41760734245; superseded by the 2026-11-12 Ratatui shell |

### P11-002

Implement overview/status screen · `TODO.md:2587` · status line: none · consolidated row: Partial (line 472)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:472`) · **Derived** · Partial · **Agrees**: Device count item contradicted: TUI shows durable member_count as 'N devices', not authenticated sessions or 'not reported'

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2589 | checkbox | 0 | [x] | node/network (version-gated local daemon status). | Met | Network page shows network name and status from version-checked client (apps/tui/src/pages.rs network_page) |
| 2590 | checkbox | 0 | [x] | overall health (explicitly labeled local-only). | Met | Coloured health badge; 'has not reported its health yet' fallback (pages.rs:154) |
| 2591 | checkbox | 0 | [x] | device count (on a host, "Connected devices: N" counts authenticated control sessions f... | Contradicted | Ticked text says 'Connected devices: N' from authenticated sessions, 'not reported' otherwise; current pages.rs shows 'N devices' from NetworkSummary.member_count (durable members, single_star.rs list_networks) and 0 when the record is unreadable. *Later (2026-12-13): the guessed zero is fixed: an unreadable record now shows "devices not reported" (`apps/tui/src/pages.rs`, with a regression test). The count is the network's member count, as on the desktop.* |
| 2592 | checkbox | 0 | [x] | concise capability warnings (local adapter/host/client reported/unknown). | Met | Readiness list from shared platform_check and capability sources in pages.rs/diagnostics.rs |
| 2593 | checkbox | 0 | [x] | Internet placeholder hidden until implemented (the overview no longer mentions Internet... | Met | No Internet sharing text; asserted in apps/tui/src/diagnostics.rs:294 |
| 2597 | acceptance | 0 | — | Friendly default wording. | Met | Plain wording matching desktop (TODO.md:2606); renderer tests; maintainer-driven rewrite 2026-12-11 |

### P11-003

Implement networks screen · `TODO.md:2599` · status line: none · consolidated row: Partial (line 473)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:473`) · **Derived** · Partial · **Agrees**: Create/leave/retry in TUI; nearby discovery and join missing

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2601 | checkbox | 0 | [ ] | nearby/known networks. | Open | Remembered networks shown; no nearby-network discovery in the TUI (no discover use in apps/tui/src); owner P11-003 |
| 2602 | checkbox | 0 | [ ] | create/join/leave. | Met (scoped) | Create, leave and retry in TUI (app.rs shortcuts l/c/t, TODO.md:2608); join unavailable because production join is closed (CLAUDE.md security model) |
| 2614 | acceptance | 0 | — | Normal single-star workflow works without CLI. | Open | Join and trust enrollment still need the CLI, so the full single-star workflow is not CLI-free; owner P11-003 / P6-004 gate |

### P11-004

Implement devices screen · `TODO.md:2616` · status line: none · consolidated row: Partial (line 474)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:474`) · **Derived** · Partial · **Agrees**: State, reachability and details done; trust actions remain shell commands

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2618 | checkbox | 0 | [x] | direct/routed indication. (2026-12-11: every reachability shown in plain words; routed is | Met (scoped) | Reachability in plain words (pages.rs reachability_text); routed rendered but never reported until multi-hop exists |
| 2620 | checkbox | 0 | [x] | connection state. (2026-12-11: a filled dot for a reachable device, an open one for an | Met | Filled/open dot per reachability and host link on Network page (pages.rs) |
| 2622 | checkbox | 0 | [ ] | details/trust actions. (2026-12-11: details done: arrow keys select a device and Enter... | Open | Details window done; trust actions (enroll/forget) remain shell commands (TODO.md:2622); owner P11-004 |
| 2630 | acceptance | 0 | — | PAN role terminology is not required for normal understanding. | Met | 'Connected directly'/'Not reachable right now' wording, no PAN role terms (TODO.md:2624, pages.rs) |

### P11-005

Implement diagnostics screen · `TODO.md:2632` · status line: none · consolidated row: Partial (line 475)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:475`) · **Derived** · Partial · **Agrees**: Capabilities and errors render; live topology, routes and link transitions missing

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2634 | checkbox | 0 | [ ] | topology (typed observations rendered when supplied; daemon does not yet expose live to... | Open | Topology rendered only when supplied; daemon does not expose live topology (diagnostics.rs:208 'unavailable'); owner P11-005 |
| 2635 | checkbox | 0 | [x] | capabilities (local values, unknowns, and provenance displayed via shared snapshot). | Met | Capabilities with provenance rendered (diagnostics.rs, test 'Network backend: NetworkManager (Discovered)') |
| 2636 | checkbox | 0 | [ ] | interfaces/routes (typed details rendered if supplied; live observation provider still... | Open | Routes/interfaces rendered only if supplied; live route provider pending; owner P11-005 |
| 2637 | checkbox | 0 | [ ] | errors/transitions (bounded API failures displayed; link transitions still unavailable). | Open | API failures shown; link transitions still unavailable; owner P11-005 |
| 2641 | acceptance | 0 | — | Advanced detail is available without cluttering primary UI. | Met | Diagnose page with folded technical details (TODO.md:2606) |
| 2643 | evidence note | 0 | — | **Software partial (2026-11-04, P11-005):** The terminal diagnostics view now renders t... | Context | 2026-11-04: diagnostics view renders DiagnosticSnapshot with escaping and caps, CI 41805165769; software only |

### P11-006

TUI usability review · `TODO.md:2645` · status line: none · consolidated row: Partial (line 476)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:476`) · **Derived** · Partial · **Agrees**: Keys, quit paths and keyboard-only met; discoverability acceptance awaits maintainer review of the new TUI

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2647 | checkbox | 0 | [x] | on-screen key hints (1–4, r, h, q in current line-oriented shell). | Met | Footer key hints (app.rs footer_keys: Tab, Enter, arrows/1-4, r, ?, q); text's line-oriented wording is stale but hints exist |
| 2648 | checkbox | 0 | [x] | predictable back/quit (full-screen shell: Esc always closes the help overlay and never... | Met | app.rs on_key/on_overlay_key: Esc closes overlays never quits, q quits from help, Ctrl-C always; test help_explains_the_page_and_keys_and_esc_or_q_close_or_quit; views now change with arrows/1-4, Tab moves focus |
| 2649 | checkbox | 0 | [x] | no mouse requirement (line-oriented keyboard navigation). | Met | Keyboard-only navigation; no mouse handling in apps/tui/src |
| 2655 | acceptance | 0 | — | Primary actions are discoverable. | Open | Maintainer review 2026-12-11 found actions undiscoverable; acceptance open until maintainer tries new version (TODO.md:2651); owner P11-006 |

### P12-001

Bootstrap Tauri desktop app · `TODO.md:2662` · status line: none · consolidated row: Verified (line 482)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:482`) · **Derived** · Verified · **Agrees**: Tauri 2 + React/TS/Vite with pinned toolchain, CI frontend checks and a Debian desktop package build

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2664 | checkbox | 0 | [x] | Tauri 2 (`apps/desktop/src-tauri`, `tauri` 2.12.5 / `tauri-build` 2.7.4, no plugins or... | Met | apps/desktop/src-tauri/Cargo.toml pins tauri =2.12.5, tauri-build =2.7.4; no plugins. Text 'no commands registered' is stale (P12-002 later added ten, each granted in capabilities/default.json) |
| 2665 | checkbox | 0 | [x] | TypeScript frontend. | Met | TypeScript frontend in apps/desktop/ui/src (*.ts/*.tsx); npm run typecheck in ci.yml desktop-frontend job |
| 2667 | checkbox | 0 | [x] | React preferred unless ADR changes it (React 19, Vite). | Met | apps/desktop/package.json: react 19.3.1, vite 8.3.6 |
| 2668 | checkbox | 0 | [x] | formatting/type-check/tests (prettier, `tsc`, vitest; Node 26.13.0 / npm 11.20.0 pinned). | Met | package.json scripts format:check (prettier), typecheck, test (vitest); .node-version 26.13.0; ci.yml:260-281 verifies pinned Node/npm and runs all checks |
| 2673 | acceptance | 0 | — | App builds on initial supported Debian baseline. | Met | packaging/debian/build-package.sh builds blueroute-desktop release; CCR-VALIDATE on Debian amd64 built blueroute-desktop_0.1.0_amd64.deb (CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md:183,207) |
| 2675 | evidence note | 0 | — | **Software complete (2026-11-07):** `apps/desktop/src-tauri` (Tauri 2.12.5, no plugins/... | Context | 2026-11-07 software-complete note: Tauri shell + React/TS frontend, CI #42408573995, local debug build on Debian 13; packaged/visible window not shown then (later covered) |

### P12-002

Implement Tauri-to-daemon bridge · `TODO.md:2677` · status line: none · consolidated row: Verified (line 483)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:483`) · **Derived** · Verified · **Agrees**: Narrow granted command surface, payload-free watcher, and live rendering observed on one machine (CR-QUALIFY-B B2)

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2681 | checkbox | 0 | [x] | Rust backend uses `blueroute-client` (typed read-only bridge foundation, not yet a Taur... | Met | apps/desktop/src/lib.rs DesktopBridge built on blueroute-client BlueRouteClient (e.g. lib.rs:242 GetDiagnostics request) |
| 2682 | checkbox | 0 | [x] | narrow Tauri commands (`platform_check`, `overview`, `networks`, `devices` registered;... | Met | build.rs COMMANDS lists ten commands, each individually granted in src-tauri/capabilities/default.json; text's 'four commands' is stale but the narrow-grant requirement holds |
| 2683 | checkbox | 0 | [x] | safe event forwarding (payload-free `daemon-signal` connected/changed/disconnected only... | Met | apps/desktop/src/watch.rs payload-free daemon-signal; capability grants only core:event:allow-listen/unlisten; watch_integration and watch_handover private-bus tests in ci.yml:117-118 |
| 2684 | checkbox | 0 | [x] | no arbitrary command execution (2026-11-07 audit: no Tauri plugins, no `std::process`/s... | Met | grep finds no std::process/Command::new/plugins in apps/desktop/src or src-tauri/src; no core:default; restrictive CSP in tauri.conf.json:23. Command count now ten, not four |
| 2688 | acceptance | 0 | — | Frontend renders live daemon state without direct system D-Bus access. | Met (scoped) | CR-QUALIFY-B-EVIDENCE-2026-12-11.md B2: release desktop app on C (X11) tracked create/leave/daemon stop/start against a live daemon; one machine, experimental-join daemon |
| 2690 | evidence note | 0 | — | **Software partial (2026-11-07, signals and read-only UI):** `apps/desktop/src/watch.rs... | Context | 2026-11-07: payload-free signals and read-only UI; acceptance not claimed then (later met by CR-QUALIFY-B B2, 2026-12-11) |
| 2692 | evidence note | 0 | — | **Software partial (2026-11-07):** The Tauri 2 shell registers exactly four read-only c... | Context | 2026-11-07: four read-only commands registered and granted, typed invoke wrapper; superseded by later notes |
| 2694 | evidence note | 0 | — | **Software partial (2026-11-04):** `apps/desktop/src/lib.rs` now contains a compiled, t... | Context | 2026-11-04: typed read-only bridge foundation in apps/desktop/src/lib.rs, CI e22a5b0; superseded |

### P12-003

Design visual/component system · `TODO.md:2696` · status line: none · consolidated row: Verified (line 484)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:484`) · **Derived** · Verified · **Agrees**: Material 3 component system used by every screen; unit-tested and checked in the real window

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2698 | checkbox | 0 | [x] | typography/layout (CSS tokens for type scale, spacing, radius; one card per workflow se... | Met | apps/desktop/ui/src/theme/app.css and colors.css tokens; Card component (components.tsx:20); Material 3 redesign note TODO.md:2706 |
| 2699 | checkbox | 0 | [x] | status indicators (`StatusBadge`: icon plus text for health and the client link; tone n... | Met | StatusBadge in apps/desktop/ui/src/components.tsx:55 (icon plus text); components.test.tsx |
| 2700 | checkbox | 0 | [x] | controls/dialogs (`Button` primary/secondary/danger, default `type="button"`; a bordere... | Met | Button (components.tsx:105) and Dialog (components.tsx:184); leave/create/rename dialogs in screens/actions.tsx |
| 2701 | checkbox | 0 | [x] | error/empty/loading states (`Notice` with `alert` for errors and `status` otherwise, `E... | Met | Notice (components.tsx:77), EmptyState (:287), Loading (:310); covered in components.test.tsx |
| 2702 | checkbox | 0 | [x] | accessibility basics (decorative icons hidden from screen readers, labelled regions, vi... | Met | focus-visible rules (theme/app.css:162,573), labelled cards, light/dark tokens; TODO.md:2706 records WCAG AA min 4.90:1 light, 5.17:1 dark |
| 2710 | acceptance | 0 | — | Main workflows use consistent components. | Met | All screens (screens/*.tsx) use components.tsx; TODO.md:2706 (2026-12-11) records a check in the real WebKitGTK window and 45 component/app tests |

### P12-004

Implement first-run/platform-check screen · `TODO.md:2712` · status line: none · consolidated row: Verified (line 485)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:485`) · **Derived** · Verified · **Agrees**: Readiness screen gates create and keeps join disabled while the production gate is closed

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2714 | checkbox | 0 | [x] | explain BlueRoute plainly ("Get started" now says what BlueRoute does in one plain para... | Met | NetworkScreen.tsx:80-88 'Get started' plain paragraph |
| 2715 | checkbox | 0 | [x] | detect missing/disabled Bluetooth (`adapter_missing_or_disabled` versus `adapter_unveri... | Met | crates/blueroute-protocol/src/platform_check.rs AdapterMissingOrDisabled (line 22) with tests (line 208) |
| 2716 | checkbox | 0 | [x] | detect unsupported required capabilities/runtime (PANU/NAP roles, network backend, daem... | Met | platform_check.rs models PANU/NAP, backend and health with unknown treated as unsupported; tests in that module |
| 2717 | checkbox | 0 | [x] | offer appropriate create/join actions only when available (create is enabled only when... | Met | Create enabled only when hosting prerequisites observed (create_network wired, main.rs:34); join shown disabled (App.test.tsx:167 test) |
| 2721 | acceptance | 0 | — | User sees actionable capability explanation, never “unsupported Chromebook” logic. | Met (scoped) | Actionable PlatformIssue wording; no model-specific logic (grep 'chromebook' hits only an icon name). Software/jsdom plus real-window check; no varied-hardware acceptance |
| 2723 | evidence note | 0 | — | **Software partial UI (2026-11-07):** The \"Get started\" section renders `platform_che... | Context | 2026-11-07: Get started renders platform_check in plain language, jsdom tests at 799d012; create/join not wired then |
| 2725 | evidence note | 0 | — | **Software partial (2026-11-04):** The typed desktop daemon bridge now exposes `platfor... | Context | 2026-11-04: pure PlatformCheck model with deterministic tests, CI 2b5d607; read-only model only |

### P12-005

Implement create-network workflow · `TODO.md:2727` · status line: none · consolidated row: Verified (line 486)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:486`) · **Derived** · Partial · **Differs**: Software done, but no recorded GUI create on a live daemon/hardware (TODO.md:2735, HARDWARE_ACCEPTANCE_BACKLOG.md:44); register's 'scoped host observations' were CLI creates

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2729 | checkbox | 0 | [x] | name/create/progress/success/error (form with trimmed, locally validated name; \"Creati... | Met | create dialog in screens/actions.tsx; DesktopBridge::create_network (lib.rs:153) validates name; bridge_end_to_end test checks trimmed name reaches daemon |
| 2733 | acceptance | 0 | — | Non-technical user creates working network on a capable Linux node without terminal com... | Open | No record of a GUI create against a live daemon with a PolicyKit prompt or on hardware: TODO.md:2735 says acceptance deferred; HARDWARE_ACCEPTANCE_BACKLOG.md:44 still lists GUI create. B2 used CLI create. Owner P12-005/P16-001 |
| 2735 | evidence note | 0 | — | **Software complete / acceptance OPEN (2026-11-07):** `create_network` is the single mu... | Context | 2026-11-07: software complete, acceptance (live daemon, hardware) DEFERRED; CI #42414350989 |

### P12-006

Implement nearby-network join workflow · `TODO.md:2737` · status line: none · consolidated row: Open (line 487)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:487`) · **Derived** · Open · **Agrees**: Nothing implemented; blocked on the production join gate

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2739 | checkbox | 0 | [ ] | discovery list. | Open | Not started; blocked by closed production join gate (CLAUDE.md fail-closed model, TODO.md:2748). Owner P12-006 after P7/P6-004 |
| 2740 | checkbox | 0 | [ ] | identity presentation. | Open | Not started; would present unauthenticated identities until join gate opens (TODO.md:2748). Owner P12-006 |
| 2741 | checkbox | 0 | [ ] | pairing/trust prompt. | Open | Not started; blocked by join gate (TODO.md:2748). Owner P12-006 |
| 2742 | checkbox | 0 | [ ] | progress/actionable errors. | Open | Not started; blocked by join gate (TODO.md:2748). Owner P12-006 |
| 2746 | acceptance | 0 | — | Compatible Linux node joins entirely through GUI. | Open | No GUI join; Join button disabled (App.test.tsx:167). Owner P12-006 after production JoinNetwork |
| 2748 | evidence note | 0 | — | **BLOCKED (2026-11-07):** Not started. A GUI join needs a production `JoinNetwork`, whi... | Context | 2026-11-07 BLOCKED note: GUI join needs production JoinNetwork, kept fail-closed until authenticated P6-004/P7 transport |

### P12-007

Implement connected-network dashboard · `TODO.md:2750` · status line: none · consolidated row: Partial (line 488)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:488`) · **Derived** · Partial · **Agrees**: Single-star dashboard verified; routed topology changes and path details remain open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2752 | checkbox | 0 | [x] | friendly health (plain-language status, now a labelled badge). | Met | StatusBadge health in NetworkScreen; App.test.tsx plain-language state test |
| 2753 | checkbox | 0 | [x] | device list/count (devices card; per-network device count). | Met | DevicesScreen.tsx device list; per-network count shown ('UI Check - 1 device' in CR-QUALIFY-B B2) |
| 2754 | checkbox | 0 | [x] | “connected through another device” wording (routed reachability text). | Met | apps/desktop/ui/src/text.ts:129 'Connected through another device'; asserted App.test.tsx:171 |
| 2755 | checkbox | 0 | [x] | leave (confirmed, PolicyKit-gated `leave_network`; refusal keeps the network shown). | Met | leave_network command (src-tauri/src/main.rs:40, lib.rs:168) with confirm dialog; B2 recorded leave updating the app |
| 2761 | acceptance | 0 | — | Dashboard tracks topology changes accurately. | Met (scoped) | CR-QUALIFY-B B2 (2026-12-11): app tracked create/leave/daemon loss within ~0.2 s on one single-star machine; routed/multi-hop topology changes never exercised (no routed graph) |
| 2763 | evidence note | 0 | — | **Software partial (2026-11-07):** The dashboard now has \"Leave this network\" with a... | Context | 2026-11-07: leave added with confirmation, CI #42431795156; live leave and topology accuracy unshown then |

### P12-008

Implement device/details UI · `TODO.md:2765` · status line: none · consolidated row: Verified (line 489)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:489`) · **Derived** · Verified · **Agrees**: Device details present names, reachability, attributed peer facts and folded technical identifiers

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2767 | checkbox | 0 | [x] | display name. (Each device's name as the daemon reports it; this computer's can be | Met | DevicesScreen.tsx shows daemon-reported names; rename in SettingsScreen.tsx (RenameDialog) |
| 2769 | checkbox | 0 | [x] | online/offline/path. (2026-12-11: selecting a device opens its details: Online or Offline | Met | DevicesScreen.tsx details show online/offline and reachability text (text.ts); offline history not in protocol (stated scope) |
| 2772 | checkbox | 0 | [x] | advanced capability/technical details. (2026-12-11: "Technical details" folds the device | Met | DevicesScreen.tsx:99-128 Technical details with Device ID and Key fingerprint copy buttons and 'Reported by this device' |
| 2782 | acceptance | 0 | — | Friendly and diagnostic data are visually separated. | Met | Identifiers folded under 'Technical details' (DevicesScreen.tsx:2,99) separate from friendly fields |

### P12-009

Implement settings UI · `TODO.md:2784` · status line: none · consolidated row: Partial (line 490)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:490`) · **Derived** · Partial · **Agrees**: Discovery/preferences remain open, waiting on join

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2786 | checkbox | 0 | [x] | device name (2026-11-12: the daemon implements `SetDeviceName` with an owner-only `devi... | Met | apps/daemon/src/device_name.rs (device-name-v1); SetDeviceName in lib.rs:597; test renaming_persists_changes_only_the_label_and_survives_a_new_service |
| 2787 | checkbox | 0 | [x] | remembered networks (Settings lists every remembered network, read-only; "Your network"... | Met | SettingsScreen.tsx:99-103 'Remembered networks' read-only list |
| 2788 | checkbox | 0 | [ ] | discovery/preferences (deferred: starting discovery has no visible effect until the app... | Open | Deferred until nearby networks can be listed, which waits on join (TODO.md:2788). Owner P12-009/P12-006 |
| 2789 | checkbox | 0 | [x] | advanced policy area (2026-11-12: a collapsed, read-only "Advanced" part of Settings sh... | Met | SettingsScreen.tsx:80 Advanced read-only 'how many computers can connect at once' with source |
| 2790 | checkbox | 0 | [x] | future Internet Sharing section hidden/disabled (absent: no Internet Sharing UI exists,... | Met | No Internet Sharing UI; App.test.tsx:167 asserts it is never offered |
| 2796 | acceptance | 0 | — | Display-name change does not alter identity. | Met | renaming_persists_changes_only_the_label_and_survives_a_new_service (apps/daemon/src/lib.rs) asserts same NodeId after rename (software) |

### P12-010

Implement friendly diagnostics UI · `TODO.md:2798` · status line: none · consolidated row: Partial (line 491)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:491`) · **Derived** · Partial · **Agrees**: Routed-peer and driver/firmware detection remain open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2800 | checkbox | 0 | [x] | “Diagnose a Problem” (the desktop section; findings only for conditions the daemon repo... | Met | apps/desktop/ui/src/diagnose.ts and screens/DiagnoseScreen.tsx; findings only from reported state |
| 2801 | checkbox | 0 | [x] | Bluetooth off/missing (`adapter_missing_or_disabled`). | Met | diagnose.ts id bluetooth_off (line 78) |
| 2802 | checkbox | 0 | [x] | required PAN capability unavailable (PANU or NAP unsupported). | Met | diagnose.ts id pan_unavailable (line 85) |
| 2803 | checkbox | 0 | [x] | daemon/backend unavailable (service unavailable, version mismatch and an unsupported ne... | Met | diagnose.ts service_unavailable, version_mismatch, backend_unsupported (lines 35,45,92) |
| 2804 | checkbox | 0 | [x] | permission denied (PolicyKit denial). | Met | diagnose.ts permission_denied (line 40) |
| 2805 | checkbox | 0 | [x] | peer unreachable (devices reported unreachable are named). | Met | diagnose.ts peer_unreachable (line 145) |
| 2806 | checkbox | 0 | [x] | address conflict (2026-11-12: the daemon returns the typed `org.blueroute.Error.Address... | Met | org.blueroute.Error.AddressConflict (blueroute-protocol lib.rs:83); diagnose.ts address_conflict (line 17) |
| 2807 | checkbox | 0 | [x] | stale/reconnecting state (reconnecting health and a lost service link; since 2026-11-12... | Met | diagnose.ts stale_reconnecting, service_reconnecting, client_gave_up, client_needs_attention |
| 2808 | checkbox | 0 | [ ] | routed peer unavailable. | Open | Only a general tip (diagnose.ts:22 routed_peer); no daemon signal for routed-peer loss. Owner P12-010 after P8 routing |
| 2809 | checkbox | 0 | [ ] | driver/firmware quirks. | Open | Only a general tip (diagnose.ts:27 driver_quirks); no observation provider. Owner P12-010 |
| 2815 | acceptance | 0 | — | Common UI errors point to useful guidance. | Met (scoped) | Typed errors map to guidance (diagnose.ts, App tests); software only, routed/driver cases are tips |
| 2817 | evidence note | 0 | — | **Software partial (2026-11-07):** A \"Diagnose a problem\" section (`ui/src/diagnose.t... | Context | 2026-11-07: Diagnose section added, CI #42431172553; address conflict later wired (2026-11-12) |

### P12-011

Desktop accessibility pass · `TODO.md:2819` · status line: none · consolidated row: Partial (line 492)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:492`) · **Derived** · Partial · **Agrees**: Live keyboard/screen-reader pass and join workflow remain open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2821 | checkbox | 0 | [x] | keyboard navigation (only native buttons, inputs and forms in document order; no custom... | Met (scoped) | Keyboard tests App.test.tsx:281,405. Text 'only native buttons...no custom widgets' is stale since 2026-12-11 Material redesign (@material/web elements); no live keyboard pass recorded *Later (2026-12-13): the item was reworded to describe the Material 3 components.* |
| 2822 | checkbox | 0 | [x] | focus states (`:focus-visible` outline on a dedicated focus token in both themes). | Met | :focus-visible rules in apps/desktop/ui/src/theme/app.css:162,573 |
| 2823 | checkbox | 0 | [x] | semantic labels (labelled card regions, labelled forms and lists, alerts versus polite... | Met | Labelled cards/lists (e.g. SettingsScreen.tsx:103 aria-label), Notice alert vs status (components.tsx:77) |
| 2824 | checkbox | 0 | [x] | contrast (2026-11-12: every text/background token pair computed at WCAG AA or better in... | Met (scoped) | Computed pairs recorded at AA (TODO.md:2706: min 4.90 light, 5.17 dark after redesign); no automated contrast check in the repo |
| 2825 | checkbox | 0 | [x] | reduced motion where relevant (no animation; `prefers-reduced-motion` disables any). | Met | theme/app.css:803 prefers-reduced-motion block |
| 2831 | acceptance | 0 | — | Primary create/join/leave workflow is keyboard operable. | Open | Join absent; no real-window keyboard or screen-reader pass recorded (TODO.md:2827). Owner P12-011 (join part after P12-006) |
| 2833 | evidence note | 0 | — | **Software partial (2026-11-07):** Create is a labelled native form that submits from t... | Context | 2026-11-07: create form keyboard-tested, focus outlines, reduced motion; CI #42431172553 |

### P12-012

Desktop end-to-end tests · `TODO.md:2835` · status line: none · consolidated row: Partial (line 493)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:493`) · **Derived** · Partial · **Agrees**: Join end to end and a real-window test remain open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2837 | checkbox | 0 | [x] | fake/test daemon (2026-11-12: `apps/desktop/tests/bridge_end_to_end.rs` runs the real `... | Met | apps/desktop/tests/bridge_end_to_end.rs desktop_bridge_end_to_end_over_a_private_bus; run in ci.yml:155-156 |
| 2838 | checkbox | 0 | [ ] | create/join (create covered end to end: the trimmed name reaches the daemon and invalid... | Open | Create covered end to end; join waits on the join gate (TODO.md:2838). Owner P12-012/P12-006 |
| 2839 | checkbox | 0 | [x] | capability-limited states (adapter off: the adapter issue is reported, create is blocke... | Met | bridge_end_to_end.rs covers adapter-off state per TODO.md:2839; test exists and runs in CI |
| 2840 | checkbox | 0 | [x] | reconnect/error states (typed PolicyKit denial, unsupported and operational refusals ma... | Met | bridge_end_to_end.rs typed denial/unavailable mapping; useDaemon.test.tsx reconnect banner |
| 2846 | acceptance | 0 | — | UI regressions are testable without physical Bluetooth for every run. | Met (scoped) | vitest (npm test) and the bridge private-bus test run on every CI run without Bluetooth (ci.yml:155,278); no test drives the real Tauri window |

### P13-001

Central desired-vs-observed reconciliation loop · `TODO.md:2852` · status line: none · consolidated row: Partial (line 499)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:499`) · **Derived** · Partial · **Agrees**: Long-running loop lacks route reconciliation

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2854 | checkbox | 0 | [x] | startup reconciliation re-enumerates powered BlueZ adapters before restoring hosted NAP... | Met | apps/daemon/src/single_star.rs reconcile_startup (line 1907); startup_reconciliation_restores_host_from_durable_membership (2741) |
| 2855 | checkbox | 0 | [x] | startup reconciliation re-queries NetworkManager devices, owned addresses and active in... | Met | reconcile_startup re-observes NetworkManager state (P6-009); startup tests in single_star.rs and closure_tests.rs |
| 2856 | checkbox | 0 | [x] | compare durable local-host membership with observed backend state before restoring. | Met | startup_reconciliation_keeps_membership_when_runtime_restore_fails, startup_never_restores_a_joined_client_or_an_unknown_role_as_a_host (single_star.rs) |
| 2857 | checkbox | 0 | [x] | bound startup corrective work to the deterministic host bridge/address/NAP/advertisemen... | Met | Bounded deterministic host plan with rollback; address_conflict_retries_with_a_fresh_network_identity_before_commit, MAX_ADDRESS_CONFLICT_RETRIES=16 |
| 2858 | checkbox | 0 | [ ] | keep one long-running desired-vs-observed loop for BlueZ, NetworkManager, interface/add... | Open | Host loop exists (watch_host_changes runtime_health.rs:39, 15 s reconcile_running; rig TODO.md:2860) but routes not covered (single star applies none). Owner P13-001 with P8 |
| 2879 | acceptance | 0 | — | Recovery does not depend on remembered success of prior calls. | Met (scoped) | host_repairs_after_restart (single_star.rs:214) re-observes owners/address; rig on H 2026-12-11/12 (TODO.md:2860,2870). Host side, one adapter pair |

### P13-002

Handle BlueZ restart · `TODO.md:2881` · status line: none · consolidated row: Partial (line 500)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:500`) · **Derived** · Partial · **Agrees**: Host-side rig pass; second-device rediscovery and partial-registration failures remain

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2883 | checkbox | 0 | [x] | detect disappearance (the runtime worker sees no BlueZ owner; the host check fails and... | Met | reconcile_running owner check (single_star.rs:79,214); rig: BlueZ restart detected (TODO.md:2860) |
| 2884 | checkbox | 0 | [x] | health transition (Degraded while BlueZ is gone or re-registration fails; back to Healt... | Met | Health follows latest check (TODO.md:2862); rig Degraded->Healthy (TODO.md:2860) |
| 2885 | checkbox | 0 | [x] | re-enumerate/reconcile (on a new BlueZ owner: a powered adapter is selected again and t... | Met | host_repairs_after_restart and reconcile_running tests; rig repaired 0.9 s after BlueZ returned (TODO.md:2860) |
| 2891 | acceptance | 0 | — | BlueZ restart does not require BlueRoute restart. | Met (scoped) | Rig H hosting 2026-12-11 (TODO.md:2860): repaired without daemon restart. Host side only; rediscovery after restart and client side not recorded. TODO.md:2887 'not run' line is stale |

### P13-003

Handle NetworkManager restart · `TODO.md:2893` · status line: none · consolidated row: Partial (line 501)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:501`) · **Derived** · Partial · **Agrees**: Software only; real NetworkManager restart with host and client not run

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2895 | checkbox | 0 | [x] | detect disappearance (no NetworkManager owner: the host check fails and health degrades). | Met | reconcile_running fails host check when NM owner gone (TODO.md:2862); host_changes private-bus test watches NM owner |
| 2896 | checkbox | 0 | [x] | preserve desired state (durable membership and the active runtime record are never clea... | Met | Check never clears membership/runtime record (TODO.md:2862); closure_tests startup_keeps_an_unfinished_closure_or_a_restored_host_current |
| 2897 | checkbox | 0 | [x] | reconcile after return (a new NetworkManager owner, or a missing owned address, re-ensu... | Met | New NM owner or missing address re-ensures owned bridge/address idempotently (single_star.rs host_repairs_after_restart) |
| 2903 | acceptance | 0 | — | No duplicate/stale route accumulation. | Open | No real NetworkManager restart run (TODO.md:2899; P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md:186). Single star applies no routes. Owner P13-003/HARDWARE_ACCEPTANCE_BACKLOG.md:41 |

### P13-004

Handle Bluetooth adapter reset/change · `TODO.md:2905` · status line: none · consolidated row: Partial (line 502)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:502`) · **Derived** · Partial · **Agrees**: Multi-adapter and capability refresh on a real second adapter remain open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2907 | checkbox | 0 | [x] | power off/on. (2026-12-11, one adapter pair: a client waits for a powered adapter and | Met (scoped) | P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md; one adapter pair (rig) |
| 2910 | checkbox | 0 | [x] | adapter disappearance/reappearance. (2026-12-11, simulated by unbinding the USB driver:... | Met (scoped) | USB unbind/rebind, RIG-26; repeated on b227d5e (BR-RIG-EVIDENCE-2026-12-12.md adapter repair section). Same adapter path, simulated removal |
| 2912 | checkbox | 0 | [ ] | multiple adapters if present. | Open | No multi-adapter run. Owner P13-004 / P19-008 |
| 2913 | checkbox | 0 | [ ] | capability refresh if active adapter changes. | Open | 2026-12-13 software fix for a replaced adapter path (a_replaced_adapter_moves_the_host_to_the_new_one, single_star.rs:3985); real second-adapter change and the capability refresh itself open (TODO.md:2913+) |
| 2940 | acceptance | 0 | — | UI reports degradation/recovery correctly. | Met (scoped) | Health Degraded->Healthy within ~1.2 s on adapter power cycle (TODO.md:2860); CR-QUALIFY-B B2 adapter recovery. H/one adapter; desktop display during reset not recorded |

### P13-005

Handle suspend/resume · `TODO.md:2942` · status line: none · consolidated row: Partial (line 503)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:503`) · **Derived** · Partial · **Agrees**: Physical suspend/resume not run

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2944 | checkbox | 0 | [x] | detect sleep/resume if needed. (2026-12-11: logind's `PrepareForSleep(false)`, matched to | Met | crates/blueroute-linux/src/sleep_watch.rs PrepareForSleep; test a_resume_from_logind_is_reported_and_other_notices_are_not (tests/sleep_watch.rs:29) |
| 2946 | checkbox | 0 | [x] | avoid retry storms. (A resume runs one host check and restarts only a client reconnect | Met | Resume runs one host check and restarts only a given-up reconnect with bounded backoff (client_reconnect.rs max_delay 60 s) |
| 2948 | checkbox | 0 | [ ] | reconcile on resume. (Software done: the host check runs at once and a given-up client | Open | Software done; no real suspend/resume observed, rig cannot suspend (TODO.md:2948). Owner P13-005 |
| 2954 | acceptance | 0 | — | Tested suspend-capable platforms return to recoverable state. | Open | No suspend-capable platform tested. Owner P13-005 / HARDWARE_ACCEPTANCE_BACKLOG.md:41 |

### P13-006

Add bounded retry/backoff · `TODO.md:2956` · status line: none · consolidated row: Verified (line 504)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:504`) · **Derived** · Verified · **Agrees**: Bounded typed retry in place; socket-teardown primitive is tested but not yet wired to a runtime

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2958 | checkbox | 0 | [x] | classify transient transport errors separately from permanent authentication/protocol/c... | Met | ErrorKind::is_retryable_transport_failure (crates/blueroute-core/src/error.rs:34) |
| 2959 | checkbox | 0 | [x] | bounded per-peer exponential backoff with retry exhaustion and no parallel attempts. | Met | ReconnectScheduler in blueroute-protocol session.rs; client_reconnect.rs bounded doubling to 60 s with attempt budget |
| 2960 | checkbox | 0 | [x] | reset only after authenticated success or explicit cancellation; close pending sockets... | Met (scoped) | PendingHandshakeSockets (apps/daemon/src/attempt_socket.rs) tested but #[allow(dead_code)], not wired (lib.rs:6); production reconnect is client_reconnect.rs |
| 2967 | acceptance | 0 | — | Unreachable/unsupported peers do not busy-loop CPU/logs. | Met (scoped) | Client reconnect waits with growing delays then gave_up (HARDWARE_ACCEPTANCE_BACKLOG.md:102, one pair); idle CPU measured TODO.md:2860. Only in experimental-join builds |

### P13-007

Add structured journald logging · `TODO.md:2969` · status line: none · consolidated row: Verified (line 505)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:505`) · **Derived** · Verified · **Agrees**: Structured, correlated, payload-free request logging to journald

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2971 | checkbox | 0 | [x] | emit one-line JSON request records with stable component/event/operation/outcome/failur... | Met | format_api_log (apps/daemon/src/lib.rs:1216) one-line JSON to stderr; blueroute.service StandardError=journal |
| 2972 | checkbox | 0 | [x] | use a process-local opaque request correlation ID and omit peer-controlled labels, addr... | Met | Opaque request_id; test api_log_is_structured_correlatable_and_excludes_request_payloads (lib.rs:1729) |
| 2973 | checkbox | 0 | [x] | log success/failure outcomes for every decoded daemon API request, including authorizat... | Met | Every decoded request logged including authorization failure path (lib.rs:985-1010 dispatch) |
| 2974 | checkbox | 0 | [x] | cover malformed payload logging and ensure request payloads are absent from structured... | Met | Malformed payload logged as invalid_request/invalid_argument without payload (lib.rs:985-998); same test |
| 2980 | acceptance | 0 | — | Failed join can be diagnosed without leaking secrets. | Met (scoped) | Coarse failure classes without payloads; join exists only in experimental-join builds, diagnosed on the rig (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md) |

### P13-008

Add diagnostic snapshot model · `TODO.md:2982` · status line: none · consolidated row: Partial (line 506)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:506`) · **Derived** · Partial · **Agrees**: Routes and topology observations remain unavailable

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2984 | checkbox | 0 | [x] | daemon/kernel and BlueZ/NetworkManager versions plus adapter inventory and capability f... | Met | DiagnosticSnapshot.system SystemDiagnosticMetadata kernel_release/bluez_version (blueroute-protocol lib.rs:193-238) |
| 2985 | checkbox | 0 | [ ] | authenticated peers, interfaces/addresses, routes and topology (model fields are presen... | Open | authenticated_control_peers and interfaces now filled (daemon lib.rs:515,871); routes and topology still None. Owner P13-008 with P8 |
| 2986 | checkbox | 0 | [x] | bounded recent API failures with timestamp, operation and coarse failure class. | Met | recent_errors capped at 16 with timestamp/operation/class (apps/daemon/src/lib.rs:888-898) |
| 2992 | acceptance | 0 | — | CLI/TUI/GUI consume one representation. | Met (scoped) | CLI (apps/cli/src/format.rs) and TUI (apps/tui/src/diagnostics.rs) render DiagnosticSnapshot; desktop reads it only for fingerprint and support bundle (apps/desktop/src/lib.rs:242) |

### P13-009

Add support bundle export · `TODO.md:2994` · status line: none · consolidated row: Recheck (line 507)

**Consolidated** · Recheck (`TODO_CONSOLIDATED.md:507`) · **Derived** · Verified · **Differs**: BR-04 overlap defect fixed in 9d499ec with regressions run in the CCR-VALIDATE candidate; software-only per BR-RIG-EVIDENCE-2026-12-12.md:102, so Recheck is stale

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 2996 | checkbox | 0 | [x] | optional post-v1 if needed. (2026-12-11: `blueroute diagnostics export [PATH]`, and in the | Met | blueroute_client::support_bundle used by CLI (apps/cli/src/run.rs:76), TUI (apps/tui/src/actions.rs:12) and desktop export_support_bundle (main.rs:74) |
| 2999 | checkbox | 0 | [x] | redact secrets. (The daemon API returns no private keys or secret-store contents; IDs and | Met | crates/blueroute-protocol/src/support_bundle.rs redact; BR-04 overlap fix 9d499ec with a_name_that_is_an_identifier_prefix_cannot_leave_a_suffix_visible and two siblings |
| 3003 | checkbox | 0 | [x] | user review/warning. (The CLI, and the desktop app's "?" next to Support bundle, say what | Met | create_new(true) and mode 0o600 (blueroute-client support_bundle.rs:95-96) with permission test; CLI/desktop warning text |
| 3009 | acceptance | 0 | — | Redaction tests cover all known secret fields. | Met | every_known_identifying_field_is_replaced plus BR-04 overlap tests (support_bundle.rs:315,431,455,498); retained in CCR-INTEGRATION-03 and run in CCR-VALIDATE at 5d89b3b (contains 9d499ec) |

### P14-001

Write formal threat model · `TODO.md:3015` · status line: none · consolidated row: Verified (line 513)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:513`) · **Derived** · Verified · **Agrees**: Threat model covers all listed attacker classes with mitigations and residual risk

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3021 | unboxed | 0 | — | untrusted nearby Bluetooth devices; | Met | Attacker A nearby unauthenticated device, T01/T02 in docs/P14-001-THREAT-MODEL.md |
| 3022 | unboxed | 0 | — | paired-but-not-member devices; | Met | Attacker B paired/BlueZ-trusted non-member, T01-T03 (P14-001-THREAT-MODEL.md:31) |
| 3023 | unboxed | 0 | — | malicious member; | Met | Attacker C hostile member, T05/T06/T13 (P14-001-THREAT-MODEL.md) |
| 3024 | unboxed | 0 | — | spoofed/replayed/malformed control messages; | Met | T03 replay and T04 malformed messages (P14-001-THREAT-MODEL.md section 3) |
| 3025 | unboxed | 0 | — | privilege escalation through daemon APIs; | Met | T07 daemon mutation without PolicyKit (P14-001-THREAT-MODEL.md) |
| 3026 | unboxed | 0 | — | hostile metadata/display names; | Met | T10 hostile display names/diagnostic text (P14-001-THREAT-MODEL.md) |
| 3027 | unboxed | 0 | — | route injection; | Met | T06 inject/replace routes (P14-001-THREAT-MODEL.md) |
| 3028 | unboxed | 0 | — | future malicious gateway. | Met | T14 later gateway advertising bogus Internet (P14-001-THREAT-MODEL.md) |
| 3032 | acceptance | 0 | — | Threats, assumptions, mitigations, residual risk documented. | Met | Threats T01-T16, mitigations, residual-risk column and section 6 assumptions in docs/P14-001-THREAT-MODEL.md |

### P14-002

Harden local D-Bus authorization · `TODO.md:3034` · status line: none · consolidated row: Partial (line 514)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:514`) · **Derived** · Partial · **Agrees**: Policy and broker tests met; installed remote/no-agent flow under revised policy not recorded

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3036 | checkbox | 0 | [x] | allowed callers: root alone may own the system-bus service name; local callers may send... | Met | packaging/dbus/org.blueroute.Service1.conf: own only for root, default may send |
| 3037 | checkbox | 0 | [x] | read/write policy: read-only commands bypass PolicyKit, every mutation has an exhaustiv... | Met | packaging/polkit/org.blueroute.policy; authorization test authorization_is_read_only_by_default_and_polkit_gates_mutations (apps/daemon/tests/authorization.rs) |
| 3038 | checkbox | 0 | [x] | denied-access tests confirm unauthorized create/join/leave/trust do not dispatch; missi... | Met | Same authorization test covers denied mutations and missing PolicyKit; runs in ci.yml:89 |
| 3039 | checkbox | 0 | [x] | normal-user D-Bus client tests run under an isolated session bus. | Met | dbus_service, dbus_client and cli_exit_contract tests under dbus-run-session in CI |
| 3045 | acceptance | 0 | — | Arbitrary local process cannot perform unprotected privileged changes. | Met (scoped) | Broker tests plus shipped policy (auth_admin) prompting the desktop user on the rig 2026-12-12 (BR-RIG Test 1); remote/no-agent installed flow not recorded |

### P14-003

Harden inter-node authentication · `TODO.md:3047` · status line: none · consolidated row: Partial (line 515)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:515`) · **Derived** · Partial · **Agrees**: Authentication primitives met; outbound session wiring only in experimental-join builds until production join opens

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3049 | checkbox | 0 | [x] | TLS peer identity, NodeId, NetworkId, certificate fingerprint and exporter-bound Hello/... | Met | TLS 1.3 mutual pinning, NodeId/NetworkId binding and exporter-bound Hello in tested primitives (TODO.md:3054); used on rig joins 2026-12-11 |
| 3050 | checkbox | 0 | [x] | activation and inbound session processing require durable same-network peer approval an... | Met | Durable approval and key pin required; rig 'peer forget' refused reconnect (P6-JOIN evidence) |
| 3051 | checkbox | 0 | [x] | current wire protocol accepts no route/topology/membership mutations; forged extensions... | Met | Strict decoding rejects unknown/route messages; control.rs known_frames_with_mutated_prefixes_and_versions_fail_closed |
| 3052 | checkbox | 0 | [ ] | wire verified sessions into the live daemon/PAN transport and complete the independent... | Met (scoped) | Inbound worker live in daemon; outbound PANU session and peer enroll/set-join-host ceremony used on rig only in experimental-join builds (BR-RIG Environment); production outbound stays closed |
| 3058 | acceptance | 0 | — | Non-member cannot inject accepted routing/topology updates. | Met | Wire protocol has no route/topology mutation messages (deny by absence, TODO.md:3054); forged extensions fail decoding |

### P14-004

Validate peer-controlled fields · `TODO.md:3060` · status line: none · consolidated row: Partial (line 516)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:516`) · **Derived** · Partial · **Agrees**: Field validation met; unsupported-message handling on integrated outbound path open and no true fuzz/property harness

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3062 | checkbox | 0 | [x] | complete lengths/characters/ranges/bounds review for the current Hello/control envelope... | Met | Hello/envelope bound checks and regressions (TODO.md:3068); duplicate-field rejection TODO.md:141 |
| 3063 | checkbox | 0 | [x] | prevent C0/C1 control sequences, terminal ESC and common Unicode bidirectional-override... | Met | untrusted_display_names_reject_terminal_and_bidi_control_sequences (crates/blueroute-core/src/id.rs:228) |
| 3064 | checkbox | 0 | [ ] | unsupported-message behavior across fully integrated authenticated daemon transport. | Open | Inbound worker covered (TODO.md:3070); outbound has only malformed_authenticated_frame_retires_registered_owner_without_dispatch (approved_transport.rs) and runs behind the closed gate; owner P14-004/P7-005 |
| 3072 | acceptance | 0 | — | Fuzz/property tests cover parser/domain conversion. | Met (scoped) | Deterministic mutation/truncation tests (control.rs frame_mutations_and_all_truncated_valid_prefixes_never_panic); no proptest or fuzzer in the workspace |

### P14-005

Verify shell-free privileged path · `TODO.md:3074` · status line: none · consolidated row: Verified (line 517)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:517`) · **Derived** · Verified · **Agrees**: Only a fixed bluetoothd --version probe; scripts use argument vectors

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3076 | checkbox | 0 | [x] | audit production code; document the sole fixed-argument `bluetoothd --version` probe in... | Met | Only production Command::new is the fixed bluetoothd --version probe (crates/blueroute-linux/src/capability_report.rs:433); docs/P14-005-SHELL-FREE-AUDIT.md |
| 3077 | checkbox | 0 | [x] | keep acceptance subprocess scripts isolated under `scripts/`; they use argument vectors... | Met | scripts/test_p6_006_loopback.py uses Popen arg vector, no shell=True; audit line 11 |
| 3081 | acceptance | 0 | — | Peer/user strings cannot become shell fragments. | Met | No shell construction in production paths (grep finds only the fixed probe and test-only re-exec of current_exe) |

### P14-006

Security review persistence · `TODO.md:3083` · status line: none · consolidated row: Verified (line 518)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:518`) · **Derived** · Verified · **Agrees**: State dir 0700, symlink rejection, atomic durable writes and fail-closed corruption tests

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3085 | checkbox | 0 | [x] | permissions/ownership under the packaged systemd state-directory boundary. | Met | packaging/systemd/blueroute.service StateDirectory=blueroute, StateDirectoryMode=0700; docs/P14-006-PERSISTENCE-REVIEW.md |
| 3086 | checkbox | 0 | [x] | symlink/path handling for final persisted file paths; parent-path protection assumption... | Met | symlink_*_is_rejected tests in identity.rs, membership_store.rs, secret_store.rs, forwarding.rs |
| 3087 | checkbox | 0 | [x] | atomic writes and first-identity directory-entry durability. | Met | sync_all of file and parent directory in identity.rs:83/175 and secret_store.rs |
| 3088 | checkbox | 0 | [x] | corruption recovery fails closed without silently resetting identity or trust. | Met | malformed_identity_is_rejected_without_rotation (identity.rs) and malformed_state_is_rejected_without_quiet_reset (membership_store.rs) |
| 3094 | acceptance | 0 | — | Sensitive state is protected under documented local threat model. | Met | P14-006-PERSISTENCE-REVIEW.md documents the boundary; checks above implement it |

### P15-001

Define Debian package contents · `TODO.md:3100` · status line: none · consolidated row: Partial (line 524)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:524`) · **Derived** · Verified · **Differs**: Register cites stale TUI metadata, but control.in and the manifest already describe the authorized TUI (REMEDIATION_EVIDENCE C-03 item 2); all items met and the file list is checked against the manifest

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3102 | checkbox | 0 | [x] | define daemon/CLI/TUI/desktop artifact paths and gate the empty TUI/desktop shells from... | Met | P15-001-PACKAGE-MANIFEST.md runtime table defines daemon/CLI/TUI and separate desktop package paths; TUI and desktop now shipped as functional (TODO.md:3135, 2026-11-12), so the gate is superseded by inclusion |
| 3103 | checkbox | 0 | [x] | define systemd unit path and ownership. | Met | Manifest row /usr/lib/systemd/system/blueroute.service root:root 0644; installed by packaging/debian/build-package.sh |
| 3104 | checkbox | 0 | [x] | define D-Bus policy/service path and ownership. | Met | Manifest row /usr/share/dbus-1/system.d/org.blueroute.Service1.conf root:root 0644; source packaging/dbus/org.blueroute.Service1.conf |
| 3105 | checkbox | 0 | [x] | define PolicyKit action path and ownership. | Met | Manifest row /usr/share/polkit-1/actions/org.blueroute.policy root:root 0644; source packaging/polkit/org.blueroute.policy |
| 3106 | checkbox | 0 | [x] | document reserved desktop metadata/icon paths and their P12 implementation dependency. | Met | Desktop metadata/icon paths now concrete in manifest section blueroute-desktop package (2026-11-12): org.blueroute.desktop launcher and hicolor 128x128 icon; P12 dependency resolved by the shipped app |
| 3112 | acceptance | 0 | — | Manifest documented and reproducible. | Met | Manifest documented; build-package.sh regenerates both packages' file lists from a --locked release build and fails on any difference from the P15-001 list (expected_paths, desktop_expected); run in CI (ci.yml:188) |

### P15-002

Build Debian package · `TODO.md:3114` · status line: none · consolidated row: Partial (line 525)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:525`) · **Derived** · Partial · **Agrees**: Locked build and file-list checks done; clean install seen only on one no-Bluetooth VM, multi-model clean install open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3117 | checkbox | 0 | [x] | automated locked release build in `packaging/debian/build-package.sh`. | Met | packaging/debian/build-package.sh runs cargo build --release --locked and dpkg-deb; CI step ci.yml:188; CCR-VALIDATE on 6151bd1 built both packages (REMEDIATION_EVIDENCE CCR-VALIDATE section) |
| 3118 | checkbox | 0 | [x] | declare and validate runtime dependencies. | Met | control.in Depends: dbus, bluez, network-manager, polkitd, systemd; build-package.sh checks Depends fields (lines 85, 139) and desktop deps via dpkg-shlibdeps |
| 3119 | checkbox | 0 | [x] | install binaries and service policy into standard Debian locations; verify exact packag... | Met | build-package.sh installs to /usr/bin, /usr/libexec/blueroute, systemd, dbus-1 and polkit-1 paths and compares extracted file list with the P15-001 manifest (lines 55-81, 129-137) |
| 3124 | acceptance | 0 | — | Package installs on clean supported Debian baseline on more than one compatible compute... | Open | Clean install observed only on one fresh Debian 13.7 VM without Bluetooth (CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md A0); rig machines (Intel 8087:0a2a, AX200) had packages installed but were not clean installs; multi-model clean install open (P15-002, HARDWARE_ACCEPTANCE_BACKLOG) |
| 3126 | evidence note | 0 | — | **SOFTWARE BUILD COMPLETE / HARDWARE DEFERRED:** `packaging/debian/build-package.sh` pr... | Context | Undated status note: locked build produced blueroute_0.1.0_amd64.deb with verified file list and Depends; clean Debian install and multi-model qualification outstanding. Partly superseded by the 2026-11-17 VM install |

### P15-003

First-install service behavior · `TODO.md:3129` · status line: none · consolidated row: Partial (line 526)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:526`) · **Derived** · Partial · **Agrees**: Service enablement and no-network first start shown on a VM; packaged GUI detection on a real desktop still open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3131 | checkbox | 0 | [x] | enable/start the system daemon after installation using Debian systemd helpers. | Met | packaging/debian/postinst uses deb-systemd-helper enable and deb-systemd-invoke start; test-systemd-enablement.sh in CI (ci.yml:179); VM A0 install showed service enabled and active (CR-QUALIFY-A rerun) |
| 3132 | checkbox | 0 | [x] | fresh startup reconciles only persisted membership; an empty first-install state does n... | Met (scoped) | VM first install (Part A rerun A0) started with no network created and Health Error (no adapter); P15-001 manifest forbids install-time network creation. Scope: one no-adapter VM; no unit test named for empty-state startup found |
| 3133 | checkbox | 0 | [ ] | GUI detects daemon and capability state. | Open | Unticked. GUI detection seen on rig with a release build of blueroute-desktop-app, not the installed package (CR-QUALIFY-B-EVIDENCE-2026-12-11.md B2); TODO.md:3135 awaits opening the installed app on a real desktop. Owner P15-003 |
| 3139 | acceptance | 0 | — | Installation alone exposes no Bluetooth network or Internet uplink. | Met (scoped) | Postinst only enables/starts the service; VM install created no network or uplink (Part A rerun A0); no NAT/forwarding code exists (no masquerade/nftables in crates/apps). Scope: one Debian 13 VM, no Bluetooth adapter |
| 3141 | evidence note | 0 | — | **IN PROGRESS:** package `postinst` enables and starts the service. The daemon creates... | Context | Undated IN PROGRESS note: postinst starts service, daemon creates identity only, no clean-machine install yet; the clean-install part is superseded by the 2026-11-17 VM run, GUI detection still open |

### P15-004

Upgrade test · `TODO.md:3143` · status line: none · consolidated row: Verified (line 527)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:527`) · **Derived** · Verified · **Agrees**: Isolated, VM and rig-client upgrades preserve identity and migrate v2 roles; real release-to-release upgrade still to repeat on the candidate

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3145 | checkbox | 0 | [x] | older fixture (a package numbered 0.0.1 built from the same files stands in for an olde... | Met | packaging/debian/test-package-upgrade.sh builds a 0.0.1 fixture from the same files with genuinely older schema-v2 state; run in CI (ci.yml:209) |
| 3146 | checkbox | 0 | [x] | create state (real formats and file names: `node-id` and a v2 `memberships-v1` with one... | Met | test-package-upgrade.sh writes real node-id and v2 memberships-v1 (one hosted, one remembered, owner-only); TODO.md:3150 dated 2026-11-12 note |
| 3147 | checkbox | 0 | [x] | upgrade (a real `dpkg` upgrade in an isolated root; the service is restarted, never sto... | Met | Real dpkg upgrade in isolated root, service restarted, files byte-identical (test-package-upgrade.sh); also VM A4 upgrade 0.1.0 to locally bumped 0.1.1 (CR-QUALIFY-A rerun) and installed upgrade on rig client C 2026-12-12 (CCR-QUALIFY-04) |
| 3148 | checkbox | 0 | [x] | verify migration/service (the new build's `state_check` example loads the state as the... | Met | crates/blueroute-linux/examples/state_check.rs exists and is built and passed to the upgrade test in CI (ci.yml:208-209); checks NodeId, v2 to v3 role migration, idempotence, remove and purge |
| 3154 | acceptance | 0 | — | Supported upgrade preserves identity/membership. | Met (scoped) | Identity/membership preserved in isolated dpkg, VM (A4) and rig client (CCR-QUALIFY-04, 2026-12-12); no upgrade between two real released versions yet (TODO.md:3150 still open item) |

### P15-005

Uninstall cleanup test · `TODO.md:3156` · status line: none · consolidated row: Recheck (line 528)

**Consolidated** · Recheck (`TODO_CONSOLIDATED.md:528`) · **Derived** · Partial · **Differs**: BR-02 decision accepted (b1ee6a5) and RIG-02 fixed, so no contradicted claim remains; open items are the unticked NAT/firewall check and the unrun third-device case

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3158 | checkbox | 0 | [x] | stop service on package removal. | Met | packaging/debian/prerm stops the service (deb-systemd-invoke stop) then runs --remove-owned-networking; VM A2 and rig B1 removals (CR-QUALIFY-A rerun, CR-QUALIFY-B 2026-12-11) |
| 3159 | checkbox | 0 | [x] | remove/disable package-owned service and policy files through dpkg and the systemd helper. | Met | postrm masks on remove, purges deb-systemd-helper state and reloads systemd; dpkg removes unit, D-Bus and PolicyKit files; test-maintainer-lifecycle.sh in CI (ci.yml:176); VM A3 remove/purge pass |
| 3160 | checkbox | 0 | [ ] | verify no active routes/NAT/firewall state. | Open | Unticked. Owned profiles, bridges, addresses and routes observed gone after removal (VM A2, rig B1, CCR-QUALIFY-04) but no NAT/firewall check is recorded and the third-device PANU preservation case is unrun (BR-02). Owner P15-005/BR-02 |
| 3161 | checkbox | 0 | [x] | define retained/purged user data: retain `/var/lib/blueroute` on remove; delete it only... | Met | postrm keeps /var/lib/blueroute on remove and rm -rf only on purge; VM A2 state kept and A3 purge deleted it (CR-QUALIFY-A rerun) |
| 3165 | acceptance | 0 | — | Uninstall leaves no active BlueRoute networking configuration. | Met (scoped) | Removal left no owned networking in a fixture-seeded Debian 13 VM (A2/A3) and on one Intel 8087:0a2a/AX200 rig pair (B1, CCR-QUALIFY-04); NAT/firewall state not checked; other adapters and third-device case not run |
| 3167 | evidence note | 0 | — | **POLICY IMPLEMENTED / ACCEPTANCE OPEN:** `prerm` stops the service and `postrm` masks... | Context | Undated note (references QA-A-01, 2026-11-17): prerm stop, postrm mask, dpkg removes policy files, purge deletes state; installed check of active owned routes still open at writing, since partly run in VM and rig |

### P15-006

Define future distribution packaging boundary · `TODO.md:3169` · status line: none · consolidated row: Verified (line 529)

**Consolidated** · Verified (`TODO_CONSOLIDATED.md:529`) · **Derived** · Verified · **Agrees**: Boundary doc and packaging layout keep distro specifics out of domain crates

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3171 | checkbox | 0 | [x] | identify Debian-specific packaging vs core runtime assumptions. | Met | docs/P15-006-PACKAGING-BOUNDARY.md section Debian-specific integration separates Debian packaging from the runtime state contract |
| 3172 | checkbox | 0 | [x] | keep package scripts under `packaging/`, outside core crates. | Met | All package scripts under packaging/debian; only crates match for debian/dpkg is examples/state_check.rs test tooling; daemon must not inspect dpkg state (P15-006 doc line 9) |
| 3173 | checkbox | 0 | [x] | document what another distribution would need to provide in `docs/P15-006-PACKAGING-BOU... | Met | docs/P15-006-PACKAGING-BOUNDARY.md section Requirements for another distribution |
| 3177 | acceptance | 0 | — | Adding another distribution does not require redesigning BlueRoute domain crates. | Met | Boundary doc places distro metadata, enablement and paths in packaging layer; domain crates hold no Debian-specific logic (grep crates for dpkg/debian finds only a test example) |

### P16-001

Two-node clean-install acceptance · `TODO.md:3185` · status line: none · consolidated row: Partial (line 535)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:535`) · **Derived** · Partial · **Agrees**: Only CLI feature-on traffic on one Intel pair; clean installs, GUI create/join, GUI close and persistence open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3189 | checkbox | 0 | [ ] | install packages. | Open | Packages installed on one VM and on the rig pair, but not a clean two-node install with the release build; rig used experimental-join daemons (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md). Owner P16-001 |
| 3190 | checkbox | 0 | [ ] | create network on node A via GUI. | Open | No physical GUI-driven create recorded; B2 rig check had a root script run network create while the desktop only displayed it (CR-QUALIFY-B-EVIDENCE-2026-12-11.md B2). Owner P16-001 |
| 3191 | checkbox | 0 | [ ] | discover/join on node B via GUI. | Open | Desktop Join stays disabled until join passes hardware acceptance and the default gate opens (SPEC.md:258-259, CLAUDE.md fail-closed model, P6-004). Owner P16-001 after the P6-004 gate decision |
| 3192 | checkbox | 0 | [ ] | verify TCP/UDP/IP. | Met (scoped) | CLI join on one Intel AX200/8087:0a2a pair with experimental-join builds: ping, 16 MiB TCP both ways, UDP paced 0 loss (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md lines 83-88); not from clean installs or via GUI |
| 3193 | checkbox | 0 | [ ] | close GUIs. | Open | No record of closing GUIs during a two-node run. Owner P16-001 |
| 3194 | checkbox | 0 | [ ] | verify network persists. | Open | No record of network persistence after GUIs close in a two-node run (B2 checked only UI refresh across daemon restart). Owner P16-001 |
| 3198 | acceptance | 0 | — | No terminal networking commands are needed in normal workflow. | Open | Every recorded two-node run used CLI commands and rig setup outside BlueRoute (pairing probes); GUI join disabled. Owner P16-001 |

### P16-002

Multi-client single-star acceptance · `TODO.md:3200` · status line: none · consolidated row: Open (line 536)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:536`) · **Derived** · Open · **Agrees**: No third device; multi-client capacity, traffic, leave/rejoin and UI state not run

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3202 | checkbox | 0 | [ ] | add clients up to documented capability ceiling. | Open | No multi-client run: rig has two machines; anything needing a third device not run (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md Not run). Owner P16-002 |
| 3203 | checkbox | 0 | [ ] | concurrent traffic. | Open | No concurrent multi-client traffic recorded. Owner P16-002 |
| 3204 | checkbox | 0 | [ ] | leave/rejoin. | Open | Single-client leave/rejoin only (P6-JOIN 2026-12-11); multi-client leave/rejoin not run. Owner P16-002 |
| 3205 | checkbox | 0 | [ ] | verify UI state. | Open | No multi-client UI state check recorded. Owner P16-002 |
| 3209 | acceptance | 0 | — | Stable at documented **test-platform-specific** count. | Open | No documented test-platform-specific client count; support matrix draft lists peer count as Not qualified (P17-005-SUPPORT-MATRIX-DRAFT.md:28). Owner P16-002 |

### P16-003

Routed topology acceptance · `TODO.md:3211` · status line: none · consolidated row: Open (line 537)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:537`) · **Derived** · Open · **Agrees**: Routed topology not built; no physical multi-hop evidence

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3213 | checkbox | 0 | [ ] | at least two PAN segments. | Open | Topology distribution is designed, not built (SPEC.md:260); no two-segment physical setup recorded. Owner P16-003 after P8/P9 |
| 3214 | checkbox | 0 | [ ] | cross-segment traffic. | Open | No cross-segment traffic evidence. Owner P16-003 |
| 3215 | checkbox | 0 | [ ] | route diagnostics. | Open | Daemon reports no routes or topology graph (ADMINISTRATOR.md:170). Owner P16-003/P17-002 |
| 3216 | checkbox | 0 | [ ] | hop performance. | Open | No hop performance measurement. Owner P16-003 |
| 3220 | acceptance | 0 | — | Multi-hop claim has physical hardware evidence. | Open | No multi-hop physical evidence; support matrix draft line 29 Not qualified. Owner P16-003 |

### P16-004

Failure/recovery acceptance · `TODO.md:3222` · status line: none · consolidated row: Partial (line 538)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:538`) · **Derived** · Partial · **Agrees**: Daemon/BlueZ restart and adapter reset on one pair; range loss, real hub shutdown, NM restart and suspend open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3224 | checkbox | 0 | [ ] | range loss. | Open | Range loss only simulated by blocking in BlueZ; walking out of range not run (HARDWARE_ACCEPTANCE_BACKLOG.md P6-010 box unticked; P6-JOIN 2026-12-11 Not run). Owner P16-004 |
| 3225 | checkbox | 0 | [ ] | hub shutdown. | Open | Host power-off simulated by blocking (host gone too long, host absent at start) and host daemon stop passed on one pair (P6-JOIN 2026-12-11); no real hub shutdown or host reboot. Owner P16-004 |
| 3226 | checkbox | 0 | [ ] | daemon restart. | Met (scoped) | Client daemon restart with live PANU re-established in 2.3 s; host restart repair (RIG-03 fixed) on one Intel AX200/8087:0a2a pair (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md; CR-QUALIFY-B 2026-12-11) |
| 3227 | checkbox | 0 | [ ] | BlueZ restart. | Met (scoped) | bluetoothd restart without daemon restart passed after RIG-16 on the client; host repaired in 15.5 s but re-advertisement not scanned from a second computer (HARDWARE_ACCEPTANCE_BACKLOG.md P13 box). One pair only |
| 3228 | checkbox | 0 | [ ] | NetworkManager restart. | Open | NetworkManager restart not run on either machine (would drop wired/Wi-Fi; P6-JOIN 2026-12-11 Not run). Owner P16-004 |
| 3229 | checkbox | 0 | [ ] | adapter reset. | Met (scoped) | Adapter power off/on and USB driver unbind passed on client and host after RIG-25/26; B2 adapter recovery without restart (CR-QUALIFY-B 2026-12-11). Physical unplug not done; one pair |
| 3230 | checkbox | 0 | [ ] | suspend/resume where applicable. | Open | No real suspend observed; rig cannot be suspended (TODO.md:2949-2950, SPEC.md:263). Owner P16-004/P13-005 |
| 3234 | acceptance | 0 | — | Expected behavior/results recorded; recoverable cases require no manual route/interface... | Open | Results recorded for restart/adapter cases on one pair; range loss, real hub shutdown, NetworkManager restart and suspend unrecorded. Owner P16-004 |

### P16-005

Resource-use acceptance · `TODO.md:3236` · status line: none · consolidated row: Partial (line 539)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:539`) · **Derived** · Partial · **Agrees**: CPU samples on one machine only; memory, scanning and sustained-transfer impact unmeasured

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3238 | checkbox | 0 | [ ] | idle/active CPU. | Met (scoped) | CPU measured on rig machine C: idle host 7.8% to 1.0% (RIG-20), joined client to 0.85-0.98% (RIG-28), about 9% with live session before fixes (P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md lines 54-62, 178). One machine only |
| 3239 | checkbox | 0 | [ ] | memory. | Open | No memory measurement recorded in rig evidence. Owner P16-005 |
| 3240 | checkbox | 0 | [ ] | scanning impact. | Open | Scan timing studied for P6-012 (BR-RIG-EVIDENCE-2026-12-12.md P6-012 section) but no CPU/power impact of scanning measured. Owner P16-005 |
| 3241 | checkbox | 0 | [ ] | sustained transfer impact. | Open | iperf3 throughput (1.62/1.64 Mbit/s) recorded but not CPU/memory impact during sustained transfer. Owner P16-005 |
| 3245 | acceptance | 0 | — | Results are documented per test platform and hotspots tracked. | Open | Only partial CPU samples for one machine; no per-platform resource record. Owner P16-005 |

### P16-006

Heterogeneous-node acceptance · `TODO.md:3247` · status line: none · consolidated row: Partial (line 540)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:540`) · **Derived** · Partial · **Agrees**: Two different Intel controllers carried traffic; capability exchange, role selection and broader classes open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3249 | checkbox | 0 | [ ] | Build a BlueRoute network using at least two different Linux computer/Bluetooth-control... | Met (scoped) | Network built on two machines with different Intel controllers (8087:0a2a and AX200 8087:0029), both Debian 13 x86 (P6-JOIN 2026-12-11); same vendor and distro, so class diversity is narrow |
| 3250 | checkbox | 0 | [ ] | Verify capability exchange. | Open | Remote capability exchange is not integrated (TODO.md:3295); no exchange observed on the rig. Owner P16-006 |
| 3251 | checkbox | 0 | [ ] | Verify client/hub role selection respects differences. | Open | Roles were set by the operator (create vs join); automatic role selection (topology_policy) is not wired into the daemon. Owner P16-006 |
| 3252 | checkbox | 0 | [ ] | Verify normal traffic. | Met (scoped) | Ping/TCP/UDP/iperf3 traffic between the two Intel adapters, roles swapped across Part B and P6-JOIN runs (2026-12-11); this pair only |
| 3256 | acceptance | 0 | — | No Dell/Chromebook-specific assumption is required for interoperability. | Open | Only one Intel-Intel Debian pair tested; interoperability claim across classes not established. Owner P16-006 |

### P16-007

Client-only capability acceptance · `TODO.md:3258` · status line: none · consolidated row: Open (line 541)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:541`) · **Derived** · Partial · **Differs**: Simulated client-only policy is covered by core tests (topology_policy), which TODO.md:3183 allows to be software-qualified; device evidence and PANU-only join remain open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3260 | checkbox | 0 | [ ] | Simulate or use a node unable/unwilling to act as NAP. | Met (scoped) | Simulated only: blueroute-core topology_policy test selection_prefers_one_capable_hub_and_never_assigns_client_only_as_nap; phase note TODO.md:3183 allows software qualification of simulated checks; no device used |
| 3261 | checkbox | 0 | [ ] | Verify it can still join as PANU when supported. | Open | No PANU-only node has joined; join also closed by default (SPEC.md:258). Owner P16-007 |
| 3262 | checkbox | 0 | [ ] | Verify topology never assigns prohibited role. | Met (scoped) | Core policy and route_planner tests (unknown_source_or_partition_and_client_only_nodes_fail_closed) never assign NAP to client-only nodes; policy not wired into the running daemon, no physical check |
| 3266 | acceptance | 0 | — | Partial capability is handled as policy, not whole-device rejection when participation... | Open | No device evidence; support matrix draft line 27 lists client-only controllers as Software simulated / not qualified. Owner P16-007 |

### P17-001

User guide · `TODO.md:3272` · status line: none · consolidated row: Partial (line 547)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:547`) · **Derived** · Partial · **Agrees**: Install, status, recovery and compatibility documented; join workflow unavailable so lifecycle box stays open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3274 | checkbox | 0 | [x] | install (current Debian development-package path and release limitations documented). | Met | USER_GUIDE.md section Controlled Debian development-package installation (line 15) with release limitations |
| 3275 | checkbox | 0 | [ ] | create/join/leave (host create/leave documented; production join and graphical workflow... | Open | Create/leave documented (USER_GUIDE.md:65,109); joining not available end-to-end (USER_GUIDE.md:87); join disabled in packaged builds. Owner P17-001 after P6-004 gate |
| 3278 | checkbox | 0 | [x] | device status (available local-only CLI views and interpretation documented). | Met | USER_GUIDE.md section Read device status (line 128) and Check capabilities and local status (line 41) |
| 3279 | checkbox | 0 | [x] | common recovery (read-only checks and safe escalation documented). | Met | USER_GUIDE.md section Common problems and safe recovery (line 138) |
| 3280 | checkbox | 0 | [x] | explain compatibility requirements without requiring PAN knowledge. | Met | USER_GUIDE.md:9 explains compatibility by controller, driver, kernel and services, not laptop brand |
| 3286 | acceptance | 0 | — | Guide does not imply Chromebook-specific product scope. | Met | USER_GUIDE.md:9 states Dell Chromebook 3100 systems are development fixtures, not the hardware requirement |

### P17-002

Administrator/CLI guide · `TODO.md:3288` · status line: none · consolidated row: Partial (line 548)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:548`) · **Derived** · Partial · **Agrees**: Commands, JSON, logs and local capabilities documented; topology and per-link diagnostics not exposed

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3290 | checkbox | 0 | [x] | commands/JSON (current CLI commands and stable JSON mode are documented in `docs/ADMINI... | Met | ADMINISTRATOR.md section Commands (line 5) with JSON mode and exit codes |
| 3291 | checkbox | 0 | [x] | logs/diagnostics (systemd journal and available daemon/capability diagnostics are docum... | Met | ADMINISTRATOR.md sections Capability and network diagnosis (41) and Service logs (62) |
| 3292 | checkbox | 0 | [ ] | topology diagnostics (not exposed yet). | Open | Topology not exposed: daemon reports no routes or topology graph (ADMINISTRATOR.md:170). Owner P17-002 after P8/P9 diagnostics |
| 3295 | checkbox | 0 | [x] | local capabilities and their evidence sources are documented; remote capability exchang... | Met | ADMINISTRATOR.md capability diagnosis section documents local capabilities and evidence; states limits (line 168 Current observability limits) |
| 3301 | acceptance | 0 | — | Admin can diagnose failed/unsupported link without source code. | Open | No per-peer PANU link, route or topology reporting (ADMINISTRATOR.md:170; SPEC.md:261 diagnostics partial). Owner P17-002 |
| 3303 | acceptance | 0 | — | The acceptance criterion remains open until live topology and detailed link diagnostics... | Context | Status statement under Acceptance: criterion stays open until live topology and link diagnostics are exposed; consistent with 3301 Open |

### P17-003

Architecture documentation pass · `TODO.md:3305` · status line: none · consolidated row: Recheck (line 549)

**Consolidated** · Recheck (`TODO_CONSOLIDATED.md:549`) · **Derived** · Partial · **Differs**: SPEC current-state section now matches code (1d14f2f, bfe24f4); no live contradiction found, only the unfinished ADR/SPEC row comparison and BR-05 boxes

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3309 | checkbox | 0 | [x] | update `SPEC.md` to distinguish product goals from implemented and incomplete behavior. | Met | SPEC.md section Current implementation status and boundaries (line 235) with Implemented and Incomplete subsections |
| 3310 | checkbox | 0 | [x] | include current implementation and target architecture diagrams. | Met | SPEC.md current-implementation mermaid diagram (line 267) plus target architecture text diagram (line 191) |
| 3311 | checkbox | 0 | [x] | add `docs/ADR-INDEX.md`. | Met | docs/ADR-INDEX.md exists (tracked) with Accepted design records |
| 3312 | checkbox | 0 | [x] | document daemon/API/backend boundaries and current integration limits. | Met | SPEC.md:239-265 lists daemon/client/backend boundaries and incomplete behavior (join closed, topology not built, diagnostics partial) |
| 3318 | acceptance | 0 | — | No known material architecture drift. | Open | SPEC current-state reconciled (1d14f2f; BNEP exception now in CONTRIBUTING.md via bfe24f4), but the ADR/SPEC row-by-row comparison was not completed (C-03-06, REMEDIATION_EVIDENCE C-03 item 4) and BR-05 boxes stay open. Owner BR-05 |

### P17-004

Troubleshooting guide · `TODO.md:3320` · status line: none · consolidated row: Partial (line 550)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:550`) · **Derived** · Partial · **Agrees**: All failure classes covered in TROUBLESHOOTING.md; desktop/TUI errors do not link to guidance, driver quirks and routed peers thin

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3324 | unboxed | 0 | — | Bluetooth disabled/missing; | Met | TROUBLESHOOTING.md section Bluetooth is disabled or no adapter is present (line 19) |
| 3325 | unboxed | 0 | — | adapter lacks required role/capability; | Met | TROUBLESHOOTING.md section The adapter cannot host a network (line 23) |
| 3326 | unboxed | 0 | — | pairing failure; | Met | TROUBLESHOOTING.md section Pairing fails (line 39) |
| 3327 | unboxed | 0 | — | BlueZ unavailable; | Met | TROUBLESHOOTING.md section BlueZ or NetworkManager is unavailable (line 29) |
| 3328 | unboxed | 0 | — | NetworkManager unavailable; | Met | TROUBLESHOOTING.md section BlueZ or NetworkManager is unavailable (line 29) |
| 3329 | unboxed | 0 | — | permission denied; | Met | TROUBLESHOOTING.md section Permission denied (line 55) |
| 3330 | unboxed | 0 | — | peer unreachable; | Met | TROUBLESHOOTING.md section Peer is unreachable or the link is stale (line 69) |
| 3331 | unboxed | 0 | — | address conflict; | Met | TROUBLESHOOTING.md section Address conflict (line 89); typed AddressConflict error (TODO.md:3339 dated 2026-11-12) |
| 3332 | unboxed | 0 | — | stale/reconnecting state; | Met | TROUBLESHOOTING.md section Peer is unreachable or the link is stale (line 69), plus link-state guidance (TODO.md:3341 docs pass) |
| 3333 | unboxed | 0 | — | routed peer unavailable; | Met (scoped) | TROUBLESHOOTING.md:93 says routed topology is not enabled and warns against workarounds; real routed-peer diagnosis waits for P8/P9 |
| 3335 | unboxed | 0 | — | driver/firmware quirks. | Met (scoped) | TROUBLESHOOTING.md:97 gives a recording procedure and capability matrix pointer; no concrete driver/firmware quirks documented yet |
| 3347 | acceptance | 0 | — | Common UI errors point to useful guidance. | Open | CLI errors link guidance (apps/cli/src/error_guidance.rs; TODO.md:3343, CI 41743681295), but desktop and TUI sources contain no troubleshooting links; TODO.md:3343 keeps P17-004 open for TUI/desktop navigation. Owner P17-004 |

### P17-005

Define v1 support matrix · `TODO.md:3349` · status line: none · consolidated row: Partial (line 551)

**Consolidated** · Partial (`TODO_CONSOLIDATED.md:551`) · **Derived** · Partial · **Agrees**: Evidence-gated draft exists but every box is open and it omits the December rig

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3351 | checkbox | 0 | [ ] | tested Linux distributions. | Open | Draft only: Debian 13 observed, other distributions Not qualified (P17-005-SUPPORT-MATRIX-DRAFT.md:18-19); draft not updated with December rig. Owner P17-005 |
| 3352 | checkbox | 0 | [ ] | kernel baselines. | Open | Draft says no kernel minimum established (draft line 20); rig kernels recorded in evidence files but not in matrix. Owner P17-005 |
| 3353 | checkbox | 0 | [ ] | BlueZ baselines. | Open | Draft line 21 asks for exact BlueZ versions per rig; BlueZ 5.82 on rig not yet in matrix. Owner P17-005 |
| 3354 | checkbox | 0 | [ ] | network backend/version. | Open | Draft line 22: NetworkManager versions to record; not done in matrix. Owner P17-005 |
| 3355 | checkbox | 0 | [ ] | tested Bluetooth controllers and representative computer models. | Open | Draft line 24 names only the Chromebook fixture; December Intel 8087:0a2a/AX200 rig (docs/platforms/RIG-2026-12-11.md) not in matrix. Owner P17-005 |
| 3356 | checkbox | 0 | [ ] | observed role/peer limitations. | Open | Draft line 28 peer count Not qualified; observed bulk-load uplink starvation (P6-JOIN 2026-12-11) not in matrix. Owner P17-005 |
| 3357 | checkbox | 0 | [ ] | known quirks. | Open | No known-quirks list in the draft (e.g. Pairable=false bond loss, LE duplicate filter P6-012 are only in evidence files). Owner P17-005 |
| 3358 | checkbox | 0 | [ ] | distinguish tested from expected-compatible configurations. | Open | Draft defines classifications (lines 7-12) but no final tested vs expected-compatible matrix. Owner P17-005 |
| 3362 | acceptance | 0 | — | Support is described by Linux/runtime/capability requirements, with model names used on... | Open | Draft follows the principle (model names as fixtures, draft line 24) but no published v1 matrix exists. Owner P17-005 |

### P17-006

v1 release gate · `TODO.md:3364` · status line: none · consolidated row: Open (line 552)

**Consolidated** · Open (`TODO_CONSOLIDATED.md:552`) · **Derived** · Open · **Agrees**: No release candidate or checklist; physical, security, support matrix and clean-install gates open

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3370 | checkbox | 0 | [ ] | CI green. | Open | No release candidate designated; CI green on individual heads (e.g. CI 49075100586 on 6151bd1) is not a release-gate record. Owner P17-006 |
| 3371 | checkbox | 0 | [ ] | physical acceptance green. | Open | P16 physical acceptance largely open (P16-001..007 above). Owner P17-006/P16 |
| 3372 | checkbox | 0 | [ ] | heterogeneous-node acceptance green for broad portability claim. | Open | P16-006 open; only one Intel-Intel pair. Owner P17-006/P16-006 |
| 3373 | checkbox | 0 | [ ] | security review complete for enabled features. | Open | Threat model lists outstanding critical controls (P14-001-THREAT-MODEL.md:82); no release security sign-off recorded. Owner P17-006 |
| 3374 | checkbox | 0 | [ ] | docs/support matrix current. | Open | Support matrix still a stale draft (P17-005). Owner P17-006 |
| 3375 | checkbox | 0 | [ ] | package clean-install/upgrade/uninstall green. | Open | Upgrade/uninstall green on VM and rig client but clean multi-model install (P15-002) and P15-005 NAT/firewall/third-device checks open. Owner P17-006 |
| 3376 | checkbox | 0 | [ ] | no Internet sharing unless P18 complete. | Met (scoped) | True at current head: no Internet sharing code (no NAT/masquerade/nftables in crates/apps), SPEC.md:265 and invariant 11 (SPEC.md:1024); must be re-verified on the release candidate |
| 3380 | acceptance | 0 | — | Release checklist records exact commit/build and tested platform identifiers. | Open | No release checklist exists in docs. Owner P17-006 |

### P18-001

Implement external connectivity detector · `TODO.md:3388` · status line: none · consolidated row: Deferred (line 558)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:558`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3390 | checkbox | 0 | [ ] | distinguish link from verified Internet reachability. | Out of scope | Internet sharing (P18) stays off for v1 (CLAUDE.md architecture rules; SPEC.md:1024 invariant 11; TODO.md P18 heading post-core-product) |
| 3391 | checkbox | 0 | [ ] | observe uplink changes. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:714); no uplink observer implemented |
| 3392 | checkbox | 0 | [ ] | do not hard-code Wi-Fi as only uplink type. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3396 | acceptance | 0 | — | Daemon can report external connectivity without offering it to peers. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024); no connectivity detector exists |

### P18-002

Implement gateway opt-in policy · `TODO.md:3398` · status line: none · consolidated row: Deferred (line 559)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:559`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3400 | checkbox | 0 | [ ] | share/do-not-share setting. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024); desktop hides internet sharing (CLAUDE.md fail-closed model) |
| 3401 | checkbox | 0 | [ ] | default off. | Out of scope | P18 off for v1; sharing absent so effectively off (SPEC.md:265) |
| 3402 | checkbox | 0 | [ ] | persist explicit preference. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3403 | checkbox | 0 | [ ] | clear current state. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3407 | acceptance | 0 | — | Having Internet never automatically enables sharing. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:714 disabled by default) |

### P18-003

Extend control plane with gateway advertisement · `TODO.md:3409` · status line: none · consolidated row: Deferred (line 560)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:560`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3411 | checkbox | 0 | [ ] | availability. | Out of scope | P18 off for v1; control wire carries no route/topology/gateway messages (SPEC.md:260) |
| 3412 | checkbox | 0 | [ ] | willingness. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3413 | checkbox | 0 | [ ] | metric/preference. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3414 | checkbox | 0 | [ ] | freshness/withdrawal. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3418 | acceptance | 0 | — | Advertisements are authenticated member messages. | Out of scope | P18 off for v1; threat model T14 records the future requirement (P14-001-THREAT-MODEL.md:50) |

### P18-004

Implement gateway route selection · `TODO.md:3420` · status line: none · consolidated row: Deferred (line 561)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:561`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3422 | checkbox | 0 | [ ] | default-route candidates. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3423 | checkbox | 0 | [ ] | path cost/preference. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3424 | checkbox | 0 | [ ] | withdrawal/failure. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3428 | acceptance | 0 | — | Core tests cover zero/one/multiple gateways. | Out of scope | P18 off for v1; no gateway selection tests exist (CLAUDE.md; SPEC.md:1024) |

### P18-005

Implement IPv4 forwarding/NAT backend · `TODO.md:3430` · status line: none · consolidated row: Deferred (line 562)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:562`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3432 | checkbox | 0 | [ ] | choose NetworkManager shared mode or explicit nftables based on topology evidence. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3433 | checkbox | 0 | [ ] | forwarding. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3434 | checkbox | 0 | [ ] | NAT/masquerade. | Out of scope | P18 off for v1; no NAT/masquerade code in crates/apps (CLAUDE.md; SPEC.md:1024) |
| 3435 | checkbox | 0 | [ ] | scoped firewall rules. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3436 | checkbox | 0 | [ ] | cleanup. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3440 | acceptance | 0 | — | Direct client reaches Internet through opted-in gateway. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3441 | acceptance | 0 | — | Disable removes gateway-owned state. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |

### P18-006

Implement DNS behavior · `TODO.md:3443` · status line: none · consolidated row: Deferred (line 563)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:563`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3445 | checkbox | 0 | [ ] | DNS source/forwarding. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3446 | checkbox | 0 | [ ] | gateway change. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3447 | checkbox | 0 | [ ] | stale DNS cleanup. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3451 | acceptance | 0 | — | Client resolves names and uses gateway Internet. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |

### P18-007

Prove routed-client Internet access · `TODO.md:3453` · status line: none · consolidated row: Deferred (line 564)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:564`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3459 | checkbox | 0 | [ ] | multi-hop default route. | Out of scope | P18 off for v1; also depends on unbuilt routed topology (SPEC.md:260) |
| 3460 | checkbox | 0 | [ ] | TCP/UDP/DNS. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3461 | checkbox | 0 | [ ] | performance measurement. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3465 | acceptance | 0 | — | Client not directly attached to gateway reaches Internet. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |

### P18-008

Implement gateway failover · `TODO.md:3467` · status line: none · consolidated row: Deferred (line 565)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:565`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3469 | checkbox | 0 | [ ] | two approved gateways. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3470 | checkbox | 0 | [ ] | preference. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3471 | checkbox | 0 | [ ] | failure detection. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3472 | checkbox | 0 | [ ] | withdrawal/re-route. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3473 | checkbox | 0 | [ ] | loop prevention. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3477 | acceptance | 0 | — | Physical test demonstrates bounded failover. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |

### P18-009

Add desktop Internet Sharing UI · `TODO.md:3479` · status line: none · consolidated row: Deferred (line 566)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:566`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3481 | checkbox | 0 | [ ] | simple opt-in. | Out of scope | P18 off for v1; desktop bridge hides internet sharing (CLAUDE.md fail-closed model); no internet UI in apps/desktop/src |
| 3482 | checkbox | 0 | [ ] | explain shared connection. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3483 | checkbox | 0 | [ ] | show provider on clients. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3484 | checkbox | 0 | [ ] | unavailable/failover states. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3485 | checkbox | 0 | [ ] | low-level details only in advanced view. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3490 | acceptance | 0 | — | Non-technical user can enable/disable and understand state. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |

### P18-010

Internet gateway security review · `TODO.md:3492` · status line: none · consolidated row: Deferred (line 567)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:567`) · **Derived** · Deferred · **Agrees**: P18 off for v1 by policy

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3494 | checkbox | 0 | [ ] | firewall exposure. | Out of scope | P18 off for v1; gateway threats only sketched (P14-001-THREAT-MODEL.md:29,50) |
| 3495 | checkbox | 0 | [ ] | malicious clients/gateways. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3496 | checkbox | 0 | [ ] | DNS trust. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3498 | checkbox | 0 | [ ] | route injection. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3499 | checkbox | 0 | [ ] | accidental uplink exposure. | Out of scope | P18 off for v1 (CLAUDE.md; SPEC.md:1024) |
| 3504 | acceptance | 0 | — | Threat model updated before production gateway release. | Out of scope | P18 off for v1; required before any production gateway release (CLAUDE.md; SPEC.md:1024) |

### P19-001

IPv6/ULA support · `TODO.md:3510` · status line: none · consolidated row: Deferred (line 573)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:573`) · **Derived** · Deferred · **Agrees**: Nothing started; optional post-v1 work

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3512 | checkbox | 0 | [ ] | per-network ULA prefix. | Open | Not implemented (no IPv6/ULA code). Deferred as P19 optional advanced work (TODO.md:3507, TODO_CONSOLIDATED.md:25) |
| 3513 | checkbox | 0 | [ ] | per-segment prefixes. | Open | Not implemented. Deferred P19 work |
| 3514 | checkbox | 0 | [ ] | routed IPv6. | Open | Not implemented. Deferred P19 work |
| 3515 | checkbox | 0 | [ ] | evaluate IPv6 Internet gateway separately. | Open | Not evaluated; Internet gateway also off for v1 (P18). Deferred P19 work |

### P19-002

Invitation code / QR enrollment · `TODO.md:3517` · status line: none · consolidated row: Deferred (line 574)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:574`) · **Derived** · Deferred · **Agrees**: Nothing started

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3519 | checkbox | 0 | [ ] | secure invitation representation. | Open | No invitation code/QR implementation. Deferred P19 work |
| 3520 | checkbox | 0 | [ ] | desktop QR workflow where possible. | Open | No QR workflow in the desktop. Deferred P19 work |
| 3521 | checkbox | 0 | [ ] | expiry/revocation. | Open | Not implemented. Deferred P19 work |

### P19-003

Topology visualization · `TODO.md:3523` · status line: none · consolidated row: Deferred (line 575)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:575`) · **Derived** · Deferred · **Agrees**: Nothing started

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3525 | checkbox | 0 | [ ] | advanced GUI graph. | Open | No graph UI. Deferred P19 work |
| 3526 | checkbox | 0 | [ ] | direct/routed links. | Open | Not implemented; no routed links exist yet. Deferred P19 work |
| 3527 | checkbox | 0 | [ ] | health/path visualization. | Open | Not implemented. Deferred P19 work |

### P19-004

Battery-aware topology policy · `TODO.md:3529` · status line: none · consolidated row: Deferred (line 576)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:576`) · **Derived** · Deferred · **Agrees**: Only a core model hook exists

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3531 | checkbox | 0 | [ ] | AC/battery detection where available. | Open | PowerState type exists (blueroute-core capability.rs:52) but nothing detects AC/battery on Linux. Deferred P19 work |
| 3532 | checkbox | 0 | [ ] | prefer powered nodes when useful. | Open | Core topology_policy.rs:176-190 ranks AC-powered candidates, but no live input or multi-node selection in use. Deferred P19 work |
| 3533 | checkbox | 0 | [ ] | anti-flap behavior. | Open | No anti-flap policy for power-based changes. Deferred P19 work |

### P19-005

Implement/evaluate non-NetworkManager Linux backend · `TODO.md:3535` · status line: none · consolidated row: Deferred (line 577)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:577`) · **Derived** · Deferred · **Agrees**: Nothing started beyond the existing backend boundary

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3537 | checkbox | 0 | [ ] | systemd-networkd or direct netlink option. | Open | Only NetworkManager backend exists. Deferred P19 work |
| 3538 | checkbox | 0 | [ ] | implement behind P4 backend boundary. | Open | No alternate backend; boundary exists (crates/blueroute-linux backend traits). Deferred P19 work |
| 3539 | checkbox | 0 | [ ] | run common backend contract tests. | Open | Contract test exists for NM (crates/blueroute-linux/tests/network_backend_contract.rs) but no alternate backend to run it on. Deferred |
| 3543 | acceptance | 0 | — | Core/topology/front ends require no changes for alternate backend. | Open | Not demonstrable without an alternate backend. Deferred P19 work |

### P19-006

Additional Linux distribution support · `TODO.md:3545` · status line: none · consolidated row: Deferred (line 578)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:578`) · **Derived** · Deferred · **Agrees**: Debian only

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3547 | checkbox | 0 | [ ] | define support criteria. | Open | Only generic platform terms in CONTRIBUTING.md; no per-distribution support criteria. Deferred P19 work |
| 3548 | checkbox | 0 | [ ] | packaging/service integration. | Open | Only Debian packaging (packaging/debian). Deferred P19 work |
| 3549 | checkbox | 0 | [ ] | run capability and network acceptance matrix. | Open | Not run for another distribution. Deferred P19 work |

### P19-007

Remote management API · `TODO.md:3551` · status line: none · consolidated row: Deferred (line 579)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:579`) · **Derived** · Deferred · **Agrees**: No remote API; local-only rule holds

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3553 | checkbox | 0 | [ ] | only with concrete use case. | Open | No remote API and no concrete use case recorded. Deferred P19 work |
| 3554 | checkbox | 0 | [ ] | independent authentication/security design. | Open | No design. Deferred P19 work |
| 3555 | checkbox | 0 | [ ] | never expose local privileged D-Bus directly over network. | Met (scoped) | Constraint holds today: the API is org.blueroute.Service1 on the local system bus only (CLAUDE.md, SPEC.md); box is a rule for future work and stays unticked |

### P19-008

Multiple Bluetooth adapter policy · `TODO.md:3557` · status line: none · consolidated row: Deferred (line 580)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:580`) · **Derived** · Deferred · **Agrees**: Enumeration exists; policy and concurrency not started

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3559 | checkbox | 0 | [ ] | enumerate multiple local adapters. | Met (scoped) | bluez/mod.rs enumerate_adapters (355) lists every BlueZ adapter, used for diagnostics inventory; software only, box unticked, no multi-adapter hardware run |
| 3560 | checkbox | 0 | [ ] | choose/prefer adapter by capability/policy. | Open | Selection picks a powered adapter; no capability/policy preference among several. Deferred P19 work |
| 3561 | checkbox | 0 | [ ] | evaluate whether multiple radios may be used concurrently. | Open | Not evaluated. Deferred P19 work |

### P19-009

Hardware capability database/cache · `TODO.md:3563` · status line: none · consolidated row: Deferred (line 581)

**Consolidated** · Deferred (`TODO_CONSOLIDATED.md:581`) · **Derived** · Deferred · **Agrees**: No cache; live validation continues

| Line | Kind | Depth | Source state | Text | Verdict | Evidence or gap |
| --- | --- | --- | --- | --- | --- | --- |
| 3565 | checkbox | 0 | [ ] | Evaluate whether measured local capabilities should be cached. | Open | Not evaluated; capabilities are probed live every 15 s (TODO.md P13-001 2026-11-03 note). Deferred P19 work |
| 3566 | checkbox | 0 | [ ] | Never substitute model-name lookup for runtime validation where validation is possible. | Met (scoped) | Rule holds: capabilities come from runtime probes, no model-name lookup in code; rule for any future cache, box stays unticked |
| 3567 | checkbox | 0 | [ ] | Version/invalidate cached evidence when kernel/firmware/BlueZ changes. | Open | No cache to version. Deferred P19 work |
