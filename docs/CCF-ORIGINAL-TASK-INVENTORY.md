# Original task inventory for the consolidated comparison (CCF-BASE-04)

**Generated from** · `b5d7b4101d54f78d333fb6d905caa8ebedddd42a`  
**Sources** · [TODO.md](TODO.md) and the task register of
[TODO_CONSOLIDATED.md](TODO_CONSOLIDATED.md)  
**Owner** · [CCR-R3-03](CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md#ccr-r3--finish-reconciliation-and-make-the-register-reliable)

This is the inventory, not the comparison. It lists every original task with its source
location and status line, its consolidated row, and each checkbox, unboxed bullet and
acceptance clause under it with its source line and checkbox state. A dated paragraph under
an Acceptance heading is listed once, as an evidence note, at its first line. Item text is
shortened to 90 characters and link targets are dropped; the source line is authoritative. The
verdict column stays "Pending" until CCR-R3-03 records an evidence-based verdict for the
item. Unboxed prose paragraphs that are not bullets are not itemised; CCR-R3-03 reads them
from the task section the row points to.

*Later (2026-12-13, CCF-CLOSEOUT-01): the verdicts are recorded in the
[CCR-R3-03 comparison](CCR-R3-03-ORIGINAL-TASK-COMPARISON.md), row for row. This inventory
keeps its "Pending" column as generated. Its line numbers are those of `TODO.md` at `b5d7b41`
(`git show b5d7b41:docs/TODO.md`); later dated notes and the 2026-12-13 redaction of host
names and addresses have since moved lines in the current file.*

## Counts

| Measure | Count |
| --- | --- |
| Task headings in TODO.md | 155 |
| Tasks in the consolidated register | 154 |
| In TODO.md, missing from the register | P6-012 |
| In the register, not in TODO.md | none |
| Checkboxes | 634 (202 open) |
| Unboxed bullets outside acceptance | 27 |
| Acceptance clauses | 186 |
| Dated evidence paragraphs under Acceptance | 78 |

The C-03-02 snapshot (154 IDs, 2026-12-12) predates P6-012, added later that day; it is
not retrospectively wrong, and P6-012 is a current gap in the register.

## Inventory

### P0-001

Define Rust workspace · `TODO.md:200` · status line: none · consolidated row: Verified (line 333)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 202 | checkbox | 0 | [x] | Create root Cargo workspace. | Pending |
| 203 | checkbox | 0 | [x] | Add: | Pending |
| 204 | unboxed | 1 | — | `crates/blueroute-core` | Pending |
| 205 | unboxed | 1 | — | `crates/blueroute-protocol` | Pending |
| 206 | unboxed | 1 | — | `crates/blueroute-linux` | Pending |
| 207 | unboxed | 1 | — | `crates/blueroute-client` | Pending |
| 208 | unboxed | 1 | — | `apps/daemon` | Pending |
| 209 | unboxed | 1 | — | `apps/cli` | Pending |
| 210 | unboxed | 1 | — | `apps/tui` | Pending |
| 211 | unboxed | 1 | — | `apps/desktop` | Pending |
| 212 | checkbox | 0 | [x] | Build placeholder crates. | Pending |
| 216 | acceptance | 0 | — | `cargo check --workspace` succeeds. | Pending |
| 217 | acceptance | 0 | — | Shared domain types are not duplicated in applications. | Pending |

### P0-002

Pin development toolchain policy · `TODO.md:219` · status line: none · consolidated row: Partial (line 334)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 221 | checkbox | 0 | [x] | Add `rust-toolchain.toml` or documented minimum stable Rust. | Pending |
| 222 | checkbox | 0 | [x] | Document Debian development dependencies. | Pending |
| 223 | checkbox | 0 | [x] | Document Node/package-manager requirements when Tauri frontend work begins. | Pending |
| 224 | checkbox | 0 | [x] | State clearly that Debian is the initial development baseline, not the only architectur... | Pending |
| 228 | acceptance | 0 | — | A clean supported Debian machine can run documented checks. | Pending |

### P0-003

Establish formatting and linting · `TODO.md:230` · status line: none · consolidated row: Verified (line 335)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 232 | checkbox | 0 | [x] | Configure rustfmt. | Pending |
| 233 | checkbox | 0 | [x] | Configure clippy policy. | Pending |
| 234 | checkbox | 0 | [x] | Add frontend formatting/linting when frontend exists. *(Prettier formats; since 2026-11... | Pending |
| 238 | acceptance | 0 | — | `cargo fmt --all -- --check` passes. | Pending |
| 239 | acceptance | 0 | — | `cargo clippy --workspace --all-targets` passes under agreed policy. | Pending |

### P0-004

Establish CI baseline · `TODO.md:241` · status line: none · consolidated row: Verified (line 336)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 243 | checkbox | 0 | [x] | Add GitHub Actions for formatting, clippy, tests, and build. | Pending |
| 244 | checkbox | 0 | [x] | Add frontend checks when introduced. *(2026-11-12: the `desktop-frontend` CI job pins N... | Pending |
| 245 | checkbox | 0 | [x] | Cache dependencies without masking lockfile errors. | Pending |
| 249 | acceptance | 0 | — | CI runs on pull requests and `master`. | Pending |
| 250 | acceptance | 0 | — | Deliberate formatting/test failures are detected. | Pending |
| 252 | evidence note | 0 | — | **P0-004 deliberate Rust test-failure CI probe (software-only, 2026-10-23):** Added `cr... | Pending |

### P0-005

Add development documentation · `TODO.md:254` · status line: none · consolidated row: Verified (line 337)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 256 | checkbox | 0 | [x] | Add contributor quick start. | Pending |
| 257 | checkbox | 0 | [x] | Explain deterministic tests vs physical Bluetooth tests. | Pending |
| 258 | checkbox | 0 | [x] | Document task-ID convention. | Pending |
| 259 | checkbox | 0 | [x] | Document platform-support terminology: supported, tested, experimental, unsupported. | Pending |
| 263 | acceptance | 0 | — | Contributors understand that one successful computer model does not establish a univers... | Pending |

### P1-001

Inventory initial test systems · `TODO.md:271` · status line: none · consolidated row: Partial (line 343)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 273 | checkbox | 0 | [x] | Record every available Linux test machine used for early work. (2026-12-11: the two rig... | Pending |
| 274 | checkbox | 0 | [x] | Record vendor/model only for reproducibility. (2026-12-11, [rig reports]) | Pending |
| 275 | checkbox | 0 | [x] | Record Bluetooth controller/chipset identifiers. (2026-12-11, [rig reports]) | Pending |
| 276 | checkbox | 0 | [x] | Record kernel driver/module and firmware information where useful. (2026-12-11, [rig re... | Pending |
| 277 | checkbox | 0 | [x] | Record distribution, kernel, BlueZ, NetworkManager, and systemd versions. (2026-12-11,... | Pending |
| 278 | checkbox | 0 | [x] | Capture relevant `bluetoothctl show`, `btmgmt info`, `lsusb`/`lspci`, and network infor... | Pending |
| 279 | checkbox | 0 | [ ] | Include Dell Chromebook 3100 units as initial fixtures if available. | Pending |
| 283 | acceptance | 0 | — | Versioned reports exist under `docs/hardware/` or `docs/platforms/`. | Pending |
| 284 | acceptance | 0 | — | Reports describe capability evidence, not product requirements. | Pending |

### P1-002

Verify basic Bluetooth stability · `TODO.md:286` · status line: none · consolidated row: Partial (line 344)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 288 | checkbox | 0 | [x] | Confirm adapter power state changes reliably. (2026-12-11: adapter off/on and unplug/re... | Pending |
| 289 | checkbox | 0 | [x] | Confirm discovery. (2026-12-11: a join finds the host by scanning, RIG-19 in [join evid... | Pending |
| 290 | checkbox | 0 | [x] | Pair two compatible Linux nodes. (2026-12-11, several times; [rig reports]) | Pending |
| 291 | checkbox | 0 | [x] | Disconnect/reconnect repeatedly. (2026-12-11: link drops, `bluetoothd` and daemon resta... | Pending |
| 292 | checkbox | 0 | [ ] | Test after reboot. | Pending |
| 293 | checkbox | 0 | [x] | Record driver/firmware quirks. (2026-12-11, quirks in [rig reports]) | Pending |
| 297 | acceptance | 0 | — | Reproducible pairing/reconnection procedures and results exist for the tested combination. | Pending |

### P1-003

Prove manual PANU/NAP connectivity · `TODO.md:299` · status line: none · consolidated row: Partial (line 345)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 301 | checkbox | 0 | [x] | Create one NAP and one PANU with existing Linux tooling/APIs. (2026-12-11: BlueZ `Netwo... | Pending |
| 302 | checkbox | 0 | [x] | Confirm BNEP interface creation. (2026-12-11, B1 in [Part B evidence]) | Pending |
| 303 | checkbox | 0 | [x] | Assign working IPv4 configuration. (2026-12-11: by hand in B1, from a NetworkManager pr... | Pending |
| 304 | checkbox | 0 | [x] | Ping both directions. (2026-12-11, [join evidence]) | Pending |
| 305 | checkbox | 0 | [x] | Run TCP traffic. (2026-12-11: 16 MiB each way with matching hashes, iperf3; [join evide... | Pending |
| 306 | checkbox | 0 | [x] | Run UDP traffic. (2026-12-11, [join evidence]) | Pending |
| 307 | checkbox | 0 | [ ] | Disable Wi-Fi during acceptance to prove the data path. (Not run 2026-12-11: C's Wi-Fi... | Pending |
| 311 | acceptance | 0 | — | Two compatible Linux nodes exchange ordinary TCP/IP over Bluetooth PAN. | Pending |
| 312 | acceptance | 0 | — | Exact hardware/software combination and commands are documented. | Pending |

### P1-004

Determine NetworkManager vs direct BlueZ responsibility · `TODO.md:314` · status line: none · consolidated row: Verified (line 346)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 316 | checkbox | 0 | [x] | Prototype PAN setup through NetworkManager. (2026-12-11: RIG-05) | Pending |
| 317 | checkbox | 0 | [x] | Prototype/inspect BlueZ network APIs where relevant. (`NetworkServer1`, `Network1`, `De... | Pending |
| 318 | checkbox | 0 | [x] | Record ownership of NAP registration, PANU connection, IP configuration, and teardown.... | Pending |
| 319 | checkbox | 0 | [x] | Write an ADR. ([P1-004-PAN-BOUNDARY-ADR.md], 2026-12-11) | Pending |
| 323 | acceptance | 0 | — | Production boundary is chosen based on reproducible Linux testing, not Chromebook-speci... | Pending |

### P1-005

Measure single-link baseline · `TODO.md:325` · status line: none · consolidated row: Partial (line 347)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 327 | checkbox | 0 | [x] | TCP throughput. (2026-12-11, one adapter pair: 1.62/1.64 Mbit/s each way; [join evidenc... | Pending |
| 328 | checkbox | 0 | [x] | UDP behavior. (2026-12-11: paced 256 × 1 KiB lost 0; unpaced bursts lost 1–5) | Pending |
| 329 | checkbox | 0 | [x] | latency/loss. (2026-12-11: idle RTT 28–32 ms, 1–3 s under bulk load; ping 100/100) | Pending |
| 330 | checkbox | 0 | [x] | CPU/memory. (2026-12-11, after RIG-20/23/27/28: daemon CPU 0.07% idle, 0.58% hosting on... | Pending |
| 331 | checkbox | 0 | [x] | sustained transfer. (2026-12-11: 30 min TCP C→H at 1.60 Mbit/s average, 0 retransmits,... | Pending |
| 332 | checkbox | 0 | [ ] | practical distances/radio conditions. | Pending |
| 336 | acceptance | 0 | — | Results include complete platform/adapter/version metadata. | Pending |

### P1-006

Measure simultaneous PAN connection limits · `TODO.md:338` · status line: none · consolidated row: Open (line 348)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 340 | checkbox | 0 | [ ] | Add PANU clients one at a time. | Pending |
| 341 | checkbox | 0 | [ ] | Exercise simultaneous traffic. | Pending |
| 342 | checkbox | 0 | [ ] | Record stable and unstable counts. | Pending |
| 343 | checkbox | 0 | [ ] | Record failure modes. | Pending |
| 344 | checkbox | 0 | [ ] | Repeat on more than one adapter/controller class as hardware becomes available. | Pending |
| 348 | acceptance | 0 | — | BlueRoute has per-platform evidence and a conservative capability-policy approach. | Pending |
| 349 | acceptance | 0 | — | No global peer-count constant is inferred from one controller. | Pending |

### P1-007

Test suspend/resume and range loss · `TODO.md:351` · status line: none · consolidated row: Partial (line 349)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 353 | checkbox | 0 | [ ] | Suspend NAP and PANU where platform supports suspend. | Pending |
| 354 | checkbox | 0 | [ ] | Resume and inspect BlueZ/network state. | Pending |
| 355 | checkbox | 0 | [ ] | Move a node out of range and back. | Pending |
| 356 | checkbox | 0 | [ ] | Record stale interfaces/profiles/routes. | Pending |
| 360 | acceptance | 0 | — | Recovery requirements are documented without assuming every Linux node has identical su... | Pending |

### P1-008

Create capability matrix format · `TODO.md:362` · status line: none · consolidated row: Verified (line 350)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 364 | checkbox | 0 | [x] | Define fields for PANU, NAP, forwarding, practical connection limit, backend, and known... | Pending |
| 365 | checkbox | 0 | [x] | Distinguish discovered, measured, configured, and conservative-default capabilities. | Pending |
| 366 | checkbox | 0 | [x] | Define how unknown capability is represented. | Pending |
| 370 | acceptance | 0 | — | Two different hardware profiles can be represented without code changes. | Pending |

### P1-009

Add second hardware-class validation · `TODO.md:372` · status line: none · consolidated row: Open (line 351)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 374 | checkbox | 0 | [ ] | Test at least one materially different Linux/Bluetooth system from the initial Chromebo... | Pending |
| 375 | checkbox | 0 | [ ] | Repeat basic discovery, pairing, PANU/NAP, and traffic tests. | Pending |
| 376 | checkbox | 0 | [ ] | Compare behavioral differences. | Pending |
| 380 | acceptance | 0 | — | Architecture assumptions that accidentally depend on one controller are identified befo... | Pending |

### P2-001

Define stable identifiers · `TODO.md:386` · status line: none · consolidated row: Verified (line 357)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 388 | checkbox | 0 | [x] | `NodeId`. | Pending |
| 389 | checkbox | 0 | [x] | `NetworkId`. | Pending |
| 390 | checkbox | 0 | [x] | link/segment identity if needed. | Pending |
| 391 | checkbox | 0 | [x] | Separate human-readable names from authorization identity. | Pending |
| 395 | acceptance | 0 | — | IDs serialize deterministically. | Pending |
| 396 | acceptance | 0 | — | Display-name changes do not change identity. | Pending |
| 397 | acceptance | 0 | — | Parsing/serialization tests exist. | Pending |

### P2-002

Define node capability model · `TODO.md:403` · status line: none · consolidated row: Verified (line 358)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 405 | checkbox | 0 | [x] | Bluetooth adapter usability. | Pending |
| 406 | checkbox | 0 | [x] | PANU capability. | Pending |
| 407 | checkbox | 0 | [x] | NAP capability. | Pending |
| 408 | checkbox | 0 | [x] | routing capability. | Pending |
| 409 | checkbox | 0 | [x] | network-backend capability. | Pending |
| 410 | checkbox | 0 | [x] | connection policy ceiling. | Pending |
| 411 | checkbox | 0 | [x] | optional link-quality/power data. | Pending |
| 412 | checkbox | 0 | [x] | reserve external-connectivity/gateway fields. | Pending |
| 413 | checkbox | 0 | [x] | distinguish `has_internet` from `willing_to_share_internet`. | Pending |
| 414 | checkbox | 0 | [x] | track capability source where useful. | Pending |
| 418 | acceptance | 0 | — | Core can represent heterogeneous Linux nodes without model-specific types. | Pending |

### P2-003

Define network membership model · `TODO.md:420` · status line: none · consolidated row: Verified (line 359)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 422 | checkbox | 0 | [x] | local membership state. | Pending |
| 423 | checkbox | 0 | [x] | trusted/known peers. | Pending |
| 424 | checkbox | 0 | [x] | network name vs identity. | Pending |
| 425 | checkbox | 0 | [x] | join/leave transitions. | Pending |
| 429 | acceptance | 0 | — | Tests cover legal/illegal transitions. | Pending |

### P2-004

Define link and PAN-segment model · `TODO.md:431` · status line: none · consolidated row: Verified (line 360)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 433 | checkbox | 0 | [x] | Represent PANU/NAP relationship. | Pending |
| 434 | checkbox | 0 | [x] | Represent link state/health/properties. | Pending |
| 435 | checkbox | 0 | [x] | Keep a PAN segment separate from the logical BlueRoute network. | Pending |
| 439 | acceptance | 0 | — | Single-star and routed multi-star graphs are representable. | Pending |

### P2-005

Define topology graph · `TODO.md:441` · status line: none · consolidated row: Verified (line 361)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 443 | checkbox | 0 | [x] | Graph operations for nodes/links. | Pending |
| 444 | checkbox | 0 | [x] | Direct vs routed reachability. | Pending |
| 445 | checkbox | 0 | [x] | Failed/unavailable links. | Pending |
| 446 | checkbox | 0 | [x] | Deterministic snapshots. | Pending |
| 450 | acceptance | 0 | — | Tests cover connect/disconnect, partitions, redundant paths, and heterogeneous capabili... | Pending |

### P2-006

Define route model · `TODO.md:452` · status line: none · consolidated row: Verified (line 362)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 454 | checkbox | 0 | [x] | Prefix/segment destinations. | Pending |
| 455 | checkbox | 0 | [x] | next hop and cost. | Pending |
| 456 | checkbox | 0 | [x] | ownership metadata. | Pending |
| 457 | checkbox | 0 | [x] | reserve default/Internet destination semantics. | Pending |
| 461 | acceptance | 0 | — | Model supports local-only v1 and future gateway routing without breaking redesign. | Pending |

### P2-007

Define health model · `TODO.md:463` · status line: none · consolidated row: Verified (line 363)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 465 | checkbox | 0 | [x] | healthy/degraded/reconnecting/error concepts. | Pending |
| 466 | checkbox | 0 | [x] | separate adapter, runtime prerequisite, membership, link, topology, and gateway health. | Pending |
| 467 | checkbox | 0 | [x] | user-facing aggregation rules. | Pending |
| 471 | acceptance | 0 | — | A client-only node is not considered unhealthy merely because it lacks NAP capability. | Pending |
| 472 | acceptance | 0 | — | Tests cover representative combinations. | Pending |

### P2-008

Define typed error taxonomy · `TODO.md:474` · status line: none · consolidated row: Verified (line 364)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 476 | checkbox | 0 | [x] | unsupported runtime. | Pending |
| 477 | checkbox | 0 | [x] | missing/disabled adapter. | Pending |
| 478 | checkbox | 0 | [x] | required capability unavailable. | Pending |
| 479 | checkbox | 0 | [x] | BlueZ/backend unavailable. | Pending |
| 480 | checkbox | 0 | [x] | pairing/auth errors. | Pending |
| 481 | checkbox | 0 | [x] | PAN/address/route/topology errors. | Pending |
| 482 | checkbox | 0 | [x] | protocol/state errors. | Pending |
| 486 | acceptance | 0 | — | UIs can show friendly messages while diagnostics retain low-level context. | Pending |

### P3-001

Define configuration schema · `TODO.md:492` · status line: none · consolidated row: Verified (line 370)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 494 | checkbox | 0 | [x] | daemon settings. | Pending |
| 495 | checkbox | 0 | [x] | display name. | Pending |
| 496 | checkbox | 0 | [x] | address-pool policy. | Pending |
| 497 | checkbox | 0 | [x] | topology/capability policy overrides. | Pending |
| 498 | checkbox | 0 | [x] | network backend selection field or internal abstraction as appropriate. | Pending |
| 499 | checkbox | 0 | [x] | gateway settings reserved and disabled. | Pending |
| 503 | acceptance | 0 | — | Configuration is versioned/validated and contains no hard-coded computer-model policy. | Pending |

### P3-002

Implement stable node identity persistence · `TODO.md:505` · status line: none · consolidated row: Verified (line 371)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 507 | checkbox | 0 | [x] | Generate identity first run. | Pending |
| 508 | checkbox | 0 | [x] | Persist securely. | Pending |
| 509 | checkbox | 0 | [x] | Recover after restart. | Pending |
| 513 | acceptance | 0 | — | Reboot does not create a new logical node. | Pending |

### P3-003

Implement network membership persistence · `TODO.md:515` · status line: none · consolidated row: Verified (line 372)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 517 | checkbox | 0 | [x] | known networks. | Pending |
| 518 | checkbox | 0 | [x] | peer membership/trust data. | Pending |
| 519 | checkbox | 0 | [x] | cleanup/forget semantics. | Pending |
| 523 | acceptance | 0 | — | Remembered network state survives intended restarts. | Pending |

### P3-004

Add schema migration framework · `TODO.md:525` · status line: none · consolidated row: Verified (line 373)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 527 | checkbox | 0 | [x] | version persistent format. | Pending |
| 528 | checkbox | 0 | [x] | migration entry points. | Pending |
| 529 | checkbox | 0 | [x] | synthetic migration test. | Pending |
| 533 | acceptance | 0 | — | Schema evolution does not require deleting user identity/state. | Pending |

### P3-005

Secure persistent secrets · `TODO.md:535` · status line: none · consolidated row: Verified (line 374)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 537 | checkbox | 0 | [x] | identify secrets. | Pending |
| 538 | checkbox | 0 | [x] | restrictive permissions. | Pending |
| 539 | checkbox | 0 | [x] | log/debug redaction. | Pending |
| 543 | acceptance | 0 | — | Tests cover redaction and permissions where feasible. | Pending |

### P4-001

Create adapter trait boundaries · `TODO.md:549` · status line: none · consolidated row: Verified (line 380)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 551 | checkbox | 0 | [x] | Bluetooth backend trait(s). | Pending |
| 552 | checkbox | 0 | [x] | IP/network backend trait(s). | Pending |
| 553 | checkbox | 0 | [x] | capability-discovery interfaces. | Pending |
| 554 | checkbox | 0 | [x] | clock/event abstractions for deterministic tests. | Pending |
| 555 | checkbox | 0 | [x] | keep core free of D-Bus types. | Pending |
| 559 | acceptance | 0 | — | Core tests run with fake adapters. | Pending |
| 560 | acceptance | 0 | — | Future non-NetworkManager backend can fit the interface without changing topology types. | Pending |

### P4-002

Implement BlueZ service/adapter discovery · `TODO.md:562` · status line: none · consolidated row: Verified (line 381)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 564 | checkbox | 0 | [x] | Rust system-D-Bus connection. | Pending |
| 565 | checkbox | 0 | [x] | enumerate adapters. | Pending |
| 566 | checkbox | 0 | [x] | observe power state. | Pending |
| 567 | checkbox | 0 | [x] | subscribe to changes. | Pending |
| 571 | acceptance | 0 | — | Probe reports adapter state without `bluetoothctl` parsing. | Pending |

### P4-003

Implement Bluetooth device discovery adapter · `TODO.md:573` · status line: none · consolidated row: Verified (line 382)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 575 | checkbox | 0 | [x] | start/stop discovery. | Pending |
| 576 | checkbox | 0 | [x] | device add/change/remove. | Pending |
| 577 | checkbox | 0 | [x] | map properties into domain types. | Pending |
| 578 | checkbox | 0 | [x] | bound discovery state. | Pending |
| 582 | acceptance | 0 | — | Nearby compatible Linux test nodes appear through Rust adapter. | Pending |
| 583 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-003-HARDWARE-EVIDENCE-2026-08-29.md`; the k... | Pending |

### P4-004

Implement pairing/trust adapter · `TODO.md:585` · status line: none · consolidated row: Verified (line 383)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 587 | checkbox | 0 | [x] | initiate pairing. | Pending |
| 588 | checkbox | 0 | [x] | handle agent/callback needs. | Pending |
| 589 | checkbox | 0 | [x] | trust/untrust according to policy. | Pending |
| 590 | checkbox | 0 | [x] | typed rejection/timeouts. | Pending |
| 594 | acceptance | 0 | — | Two test nodes complete pairing through Rust-controlled flow. | Pending |
| 595 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-004-HARDWARE-EVIDENCE-2026-08-30.md`; `aris... | Pending |

### P4-005

Implement PANU connection adapter · `TODO.md:597` · status line: none · consolidated row: Verified (line 384)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 599 | checkbox | 0 | [x] | establish PANU connection through selected API. | Pending |
| 600 | checkbox | 0 | [x] | identify resulting interface. | Pending |
| 601 | checkbox | 0 | [x] | observe loss. | Pending |
| 602 | checkbox | 0 | [x] | idempotent disconnect. | Pending |
| 606 | acceptance | 0 | — | Hardware integration path creates a working PANU data plane on supported test hardware. | Pending |
| 607 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-005-HARDWARE-EVIDENCE-2026-08-30.md`; `aris... | Pending |
| 608 | acceptance | 0 | — | Implementation/design notes and the hardware probe are documented in `docs/P4-005-PANU.... | Pending |

### P4-006

Implement NAP lifecycle adapter · `TODO.md:610` · status line: none · consolidated row: Verified (line 385)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 612 | checkbox | 0 | [x] | register/start NAP. | Pending |
| 613 | checkbox | 0 | [x] | accept PAN clients. | Pending |
| 614 | checkbox | 0 | [x] | observe attach/detach. | Pending |
| 615 | checkbox | 0 | [x] | idempotent stop/cleanup. | Pending |
| 616 | checkbox | 0 | [x] | return capability error cleanly if local stack cannot provide NAP. | Pending |
| 620 | acceptance | 0 | — | Rust path replaces manual P1 setup for a supported NAP/PANU pair. | Pending |
| 621 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-006-HARDWARE-EVIDENCE-2026-08-31.md`; the R... | Pending |
| 622 | acceptance | 0 | — | Implementation/design notes and the hardware probe are documented in `docs/P4-006-NAP.md`. | Pending |

### P4-007

Implement NetworkManager backend · `TODO.md:624` · status line: none · consolidated row: Verified (line 386)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 626 | checkbox | 0 | [x] | enumerate relevant connections/devices. | Pending |
| 627 | checkbox | 0 | [x] | observe changes. | Pending |
| 628 | checkbox | 0 | [x] | apply BlueRoute-owned addressing. | Pending |
| 629 | checkbox | 0 | [x] | remove only BlueRoute-owned state. | Pending |
| 633 | acceptance | 0 | — | No production operation parses `nmcli` output. | Pending |
| 634 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-007-HARDWARE-EVIDENCE-2026-09-01.md`; the R... | Pending |
| 635 | acceptance | 0 | — | Implementation/design notes and the hardware probe are documented in `docs/P4-007-NETWO... | Pending |

### P4-008

Implement route adapter · `TODO.md:637` · status line: none · consolidated row: Verified (line 387)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 639 | checkbox | 0 | [x] | inspect routes. | Pending |
| 640 | checkbox | 0 | [x] | add/update/remove BlueRoute routes. | Pending |
| 641 | checkbox | 0 | [x] | ownership identification. | Pending |
| 642 | checkbox | 0 | [x] | reconcile after backend restart. | Pending |
| 646 | acceptance | 0 | — | Repeated application is idempotent and foreign routes are preserved. | Pending |
| 647 | acceptance | 0 | — | Implementation/design notes and the live route probe are documented in `docs/P4-008-ROU... | Pending |
| 648 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-008-HARDWARE-EVIDENCE-2026-09-01.md`; the R... | Pending |

### P4-009

Implement forwarding adapter · `TODO.md:650` · status line: none · consolidated row: Verified (line 388)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 652 | checkbox | 0 | [x] | per-node forwarding abstraction. | Pending |
| 653 | checkbox | 0 | [x] | enable only when routed topology requires it. | Pending |
| 654 | checkbox | 0 | [x] | keep NAT/firewall separate for gateway phase. | Pending |
| 658 | acceptance | 0 | — | Routed implementation can enable forwarding without coupling to Internet NAT. | Pending |
| 659 | acceptance | 0 | — | Implementation/design notes and the live forwarding probe are documented in `docs/P4-00... | Pending |
| 660 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-009-HARDWARE-EVIDENCE-2026-09-01.md`; `debi... | Pending |

### P4-010

Implement system capability report · `TODO.md:662` · status line: none · consolidated row: Verified (line 389)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 664 | checkbox | 0 | [x] | BlueZ availability/version. | Pending |
| 665 | checkbox | 0 | [x] | network backend/version. | Pending |
| 666 | checkbox | 0 | [x] | Bluetooth adapters/controllers/drivers. | Pending |
| 667 | checkbox | 0 | [x] | PANU/NAP capability observations where determinable. | Pending |
| 668 | checkbox | 0 | [x] | forwarding capability. | Pending |
| 669 | checkbox | 0 | [x] | practical/configured peer ceiling. | Pending |
| 670 | checkbox | 0 | [x] | kernel/runtime prerequisites. | Pending |
| 674 | acceptance | 0 | — | Diagnostics explain why a system is fully supported, client-only, degraded, or unsuppor... | Pending |
| 675 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P4-010-HARDWARE-EVIDENCE-2026-09-01.md`; `debi... | Pending |
| 676 | acceptance | 0 | — | Implementation/design notes and the read-only probe are documented in `docs/P4-010-CAPA... | Pending |

### P4-011

Define network-backend abstraction tests · `TODO.md:678` · status line: none · consolidated row: Verified (line 390)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 680 | checkbox | 0 | [x] | Fake backend contract tests. | Pending |
| 681 | checkbox | 0 | [x] | NetworkManager implementation conformance tests. | Pending |
| 682 | checkbox | 0 | [x] | Ensure topology/core never imports NetworkManager-specific types. | Pending |
| 686 | acceptance | 0 | — | A future backend can be tested against the same contract. | Pending |
| 687 | acceptance | 0 | — | The reusable contract, NetworkManager conformance strategy, and architecture guard are... | Pending |

### P5-001

Define local API version · `TODO.md:693` · status line: none · consolidated row: Verified (line 396)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 695 | checkbox | 0 | [x] | protocol version. | Pending |
| 696 | checkbox | 0 | [x] | compatibility rules. | Pending |
| 697 | checkbox | 0 | [x] | D-Bus service/object/interface naming. | Pending |
| 701 | acceptance | 0 | — | Client detects incompatibility before normal commands. | Pending |
| 702 | acceptance | 0 | — | Real-broker incompatibility enforcement is recorded in `docs/P5-005-CLIENT.md`; an inco... | Pending |

### P5-002

Define command/response types · `TODO.md:704` · status line: none · consolidated row: Verified (line 397)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 706 | checkbox | 0 | [x] | status/capabilities. | Pending |
| 707 | checkbox | 0 | [x] | network list/create/join/leave. | Pending |
| 708 | checkbox | 0 | [x] | node list/get/name. | Pending |
| 709 | checkbox | 0 | [x] | discovery. | Pending |
| 710 | checkbox | 0 | [x] | trust/forget. | Pending |
| 711 | checkbox | 0 | [x] | diagnostics. | Pending |
| 712 | checkbox | 0 | [x] | reserve Internet-sharing command. | Pending |
| 713 | checkbox | 0 | [x] | deterministic serialization/round-trip tests. | Pending |
| 717 | acceptance | 0 | — | Types live in shared protocol crate and are serialization tested. | Pending |
| 718 | acceptance | 0 | — | The stable JSON payload contract, validated identifier/name encoding, round-trip covera... | Pending |

### P5-003

Define event types · `TODO.md:720` · status line: none · consolidated row: Verified (line 398)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 722 | checkbox | 0 | [x] | network discovery. | Pending |
| 723 | checkbox | 0 | [x] | peer/node changes. | Pending |
| 724 | checkbox | 0 | [x] | capability changes. | Pending |
| 725 | checkbox | 0 | [x] | membership. | Pending |
| 726 | checkbox | 0 | [x] | link/topology/route. | Pending |
| 727 | checkbox | 0 | [x] | health/authorization. | Pending |
| 728 | checkbox | 0 | [x] | reserve Internet/gateway events. | Pending |
| 732 | acceptance | 0 | — | Event snapshots are deterministic enough for UI tests. | Pending |

### P5-004

Implement daemon D-Bus service skeleton · `TODO.md:734` · status line: none · consolidated row: Verified (line 399)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 736 | checkbox | 0 | [x] | own service name. | Pending |
| 737 | checkbox | 0 | [x] | expose version/status/capabilities. | Pending |
| 738 | checkbox | 0 | [x] | emit test event. | Pending |
| 739 | checkbox | 0 | [x] | reject malformed requests safely. | Pending |
| 743 | acceptance | 0 | — | Test client queries daemon and receives events. | Pending |
| 744 | acceptance | 0 | — | Service design, fail-closed behavior, and real-broker acceptance are documented in `doc... | Pending |

### P5-005

Implement `blueroute-client` · `TODO.md:746` · status line: none · consolidated row: Verified (line 400)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 748 | checkbox | 0 | [x] | connect. | Pending |
| 749 | checkbox | 0 | [x] | version negotiation. | Pending |
| 751 | checkbox | 0 | [x] | typed requests. | Pending |
| 753 | checkbox | 0 | [x] | events. | Pending |
| 755 | checkbox | 0 | [x] | reconnect after daemon restart. | Pending |
| 760 | acceptance | 0 | — | CLI/TUI/Tauri share the crate with no duplicate system-D-Bus networking logic. | Pending |
| 761 | acceptance | 0 | — | Client design, non-replay reconnect semantics, and real-broker acceptance are documente... | Pending |

### P5-006

Add systemd service · `TODO.md:763` · status line: none · consolidated row: Verified (line 401)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 765 | checkbox | 0 | [x] | unit file. | Pending |
| 766 | checkbox | 0 | [x] | restart policy. | Pending |
| 767 | checkbox | 0 | [x] | startup ordering. | Pending |
| 768 | checkbox | 0 | [x] | journald logging. | Pending |
| 772 | acceptance | 0 | — | Daemon starts at boot on supported Debian baseline and survives GUI logout. | Pending |
| 773 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P5-006-HARDWARE-EVIDENCE-2026-09-01.md`; the e... | Pending |

### P5-007

Define D-Bus/Polkit authorization policy · `TODO.md:775` · status line: none · consolidated row: Partial (line 402)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 777 | checkbox | 0 | [x] | read-only vs mutating operations. | Pending |
| 778 | checkbox | 0 | [x] | authorization behavior. | Pending |
| 779 | checkbox | 0 | [x] | no blanket front-end root access. | Pending |
| 783 | acceptance | 0 | — | Intended users can inspect status; unauthorized sensitive changes fail safely. | Pending |
| 784 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P5-007-HARDWARE-EVIDENCE-2026-09-01.md`; the n... | Pending |

### P6-001

Implement create-network operation · `TODO.md:792` · status line: none · consolidated row: Verified (line 408)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 794 | checkbox | 0 | [x] | create logical network ID/name. | Pending |
| 795 | checkbox | 0 | [x] | persist membership. | Pending |
| 796 | checkbox | 0 | [x] | select local NAP only if capability permits. | Pending |
| 797 | checkbox | 0 | [x] | establish local subnet. | Pending |
| 801 | acceptance | 0 | — | `CreateNetwork` yields stable daemon state on a NAP-capable Linux node. | Pending |
| 802 | acceptance | 0 | — | Unsupported NAP capability produces a clear error rather than a model-name special case. | Pending |
| 803 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P6-001-HARDWARE-EVIDENCE-2026-09-01.md`; the p... | Pending |

### P6-002

Implement discoverable BlueRoute network identity · `TODO.md:805` · status line: none · consolidated row: Recheck (line 409)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 807 | checkbox | 0 | [x] | identify nearby BlueRoute-capable peers/networks. | Pending |
| 808 | checkbox | 0 | [x] | do not rely on display/Bluetooth name for security. | Pending |
| 809 | checkbox | 0 | [x] | document limitations. | Pending |
| 813 | acceptance | 0 | — | Second compatible Linux node discovers a candidate network without manual MAC entry. | Pending |
| 814 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P6-002-HARDWARE-EVIDENCE-2026-09-02.md`; `debi... | Pending |

### P6-003

Implement join approval/trust workflow · `TODO.md:816` · status line: none · consolidated row: Partial (line 410)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 818 | checkbox | 0 | [x] | pair if needed. | Pending |
| 819 | checkbox | 0 | [x] | BlueRoute membership approval. | Pending |
| 820 | checkbox | 0 | [x] | persist accepted membership. | Pending |
| 821 | checkbox | 0 | [x] | reject unauthorized nodes. | Pending |
| 825 | acceptance | 0 | — | Joining requires intended trust under initial security model. | Pending |
| 826 | acceptance | 0 | — | Hardware acceptance is recorded in `docs/P6-003-HARDWARE-EVIDENCE-2026-09-02.md`; the p... | Pending |

### P6-004

Implement join-network operation · `TODO.md:828` · status line: none · consolidated row: Partial (line 411)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 846 | checkbox | 0 | [x] | implement transaction/rollback and authorization orchestration groundwork. | Pending |
| 847 | checkbox | 0 | [x] | establish PANU link. (hardware-test build on the rig, 2026-12-11) | Pending |
| 848 | checkbox | 0 | [x] | obtain/assign IP. (hardware-test build on the rig, 2026-12-11) | Pending |
| 849 | checkbox | 0 | [x] | start control session. (hardware-test build on the rig, 2026-12-11) | Pending |
| 850 | checkbox | 0 | [x] | mark joined only after required networking succeeds. (wrong-key join refused and cleane... | Pending |
| 854 | acceptance | 0 | — | Compatible node joins without manual Bluetooth/network shell commands. | Pending |
| 856 | evidence note | 0 | — | **P6-004 two-machine join proven on one adapter pair (2026-12-11):** with `be9ed69` gat... | Pending |
| 865 | evidence note | 0 | — | **Maintainer decision (2026-12-11):** keep production join closed for now. Revisit afte... | Pending |
| 869 | evidence note | 0 | — | **P6-004 hardware-test join switch (software-only, 2026-11-12):** **Maintainer decision... | Pending |
| 871 | evidence note | 0 | — | **P6-004 production wiring design PROPOSED (2026-11-07, docs only):** [P6-004-JOIN-ORCH... | Pending |
| 873 | evidence note | 0 | — | **P6-004 join transaction concurrency guard (software-only, 2026-10-17):** | Pending |
| 893 | evidence note | 0 | — | **P6-004 rollback-phase join concurrency regression (software-only, 2026-10-17):** | Pending |
| 908 | evidence note | 0 | — | **P6-004 ambiguous IPv4 failure safety (software-only, 2026-10-18):** | Pending |
| 923 | evidence note | 0 | — | **P6-004 zero-network API boundary (software-only, 2026-10-18):** | Pending |
| 937 | evidence note | 0 | — | **P6-004 ambiguous control-session startup failure (software-only, 2026-10-18):** | Pending |
| 958 | evidence note | 0 | — | **P6-004 wrong-network authenticated-session rejection (software only, 2026-10-21 UTC):** | Pending |
| 973 | evidence note | 0 | — | **P6-004 foreign IP lease ownership guard (software only, 2026-10-21 UTC):** | Pending |
| 990 | evidence note | 0 | — | **P6-004 private-IPv4 lease validation (software only, 2026-10-21 UTC):** | Pending |
| 1009 | evidence note | 0 | — | **P6-004 deterministic PANU IPv4 lease verification (software only, 2026-10-21 UTC):** | Pending |

### P6-005

Implement IPv4 allocation for one star · `TODO.md:1029` · status line: none · consolidated row: Verified (line 412)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1031 | checkbox | 0 | [x] | select private subnet policy. | Pending |
| 1032 | checkbox | 0 | [x] | detect route conflicts. | Pending |
| 1033 | checkbox | 0 | [x] | assign addresses. | Pending |
| 1034 | checkbox | 0 | [x] | avoid unnecessary durable transient state. | Pending |
| 1038 | acceptance | 0 | — | Repeated create/join cycles do not accumulate conflicts. | Pending |
| 1039 | acceptance | 0 | — | **COMPLETE (scope: IP allocation, not P6-004 authenticated join):** merged at `c2db7810... | Pending |

### P6-006

Prove ordinary application traffic · `TODO.md:1041` · status line: none · consolidated row: Partial (line 413)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1045 | checkbox | 0 | [x] | qualify and reconcile existing PR #41 software acceptance tooling onto `master` (PR clo... | Pending |
| 1048 | checkbox | 0 | [x] | ping. (2026-12-11, through a BlueRoute join on one adapter pair: 100/100; [join evidenc... | Pending |
| 1049 | checkbox | 0 | [x] | SSH. (2026-12-11: PASS over the PAN) | Pending |
| 1050 | checkbox | 0 | [x] | TCP bulk transfer. (2026-12-11: 16 MiB both ways, SHA-256 matched) | Pending |
| 1051 | checkbox | 0 | [x] | UDP test. (2026-12-11: paced 0 lost; bursts lost 1–5 of 256) | Pending |
| 1052 | checkbox | 0 | [x] | separate raw IP success from name-resolution behavior. (2026-12-11: raw IP passed; name... | Pending |
| 1056 | acceptance | 0 | — | Applications require no BlueRoute-specific library. | Pending |

### P6-007

Add third and subsequent clients · `TODO.md:1058` · status line: none · consolidated row: Partial (line 414)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1060 | checkbox | 0 | [ ] | connect multiple PANU nodes up to conservative local capability/policy ceiling. | Pending |
| 1061 | checkbox | 0 | [ ] | concurrent traffic. | Pending |
| 1062 | checkbox | 0 | [ ] | expose capacity/capability diagnostics. | Pending |
| 1066 | acceptance | 0 | — | Stable multi-client star works at documented count for tested adapter. | Pending |
| 1067 | acceptance | 0 | — | Count is not treated as universal. | Pending |
| 1069 | evidence note | 0 | — | **P6-007 live authenticated-peer diagnostics (software-only, 2026-11-12):** the host co... | Pending |
| 1071 | evidence note | 0 | — | **P6-007 policy-ceiling admission (software-only, 2026-11-12):** **Maintainer decision... | Pending |
| 1073 | evidence note | 0 | — | **P6-007 concurrent reservation model (software-only, 2026-10-17):** A generation-scope... | Pending |
| 1075 | evidence note | 0 | — | **P6-007 NAP admission planner (software-only, 2026-10-17):** `blueroute_core::plan_nap... | Pending |
| 1077 | evidence note | 0 | — | **P6-007 capacity CLI diagnostics (software-only, 2026-10-17):** `blueroute capability... | Pending |
| 1079 | evidence note | 0 | — | **P6-007 unexpected owner-drop occupancy hardening (software-only, 2026-10-17):** A reg... | Pending |
| 1081 | evidence note | 0 | — | **P6-007 generation-scoped detach and failed-activation occupancy (software-only, 2026-... | Pending |
| 1083 | evidence note | 0 | — | **P6-007 TLS-loss/active NAP capacity ownership (software-only, 2026-10-17):** `Registe... | Pending |
| 1085 | evidence note | 0 | — | **P6-007 observed detach callback identity scope (software-only, 2026-10-17):** `Regist... | Pending |
| 1087 | evidence note | 0 | — | **P6-007 concurrent retire/reconnect safety (software-only, 2026-10-17):** | Pending |

### P6-008

Implement leave-network operation · `TODO.md:1100` · status line: none · consolidated row: Recheck (line 415)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1102 | checkbox | 0 | [x] | daemon API/CLI leave request performs idempotent teardown of an actively owned local-ho... | Pending |
| 1103 | checkbox | 0 | [ ] | tear down a joined client's PANU link, address and authenticated control session (depen... | Pending |
| 1104 | checkbox | 0 | [ ] | recover leave ownership after daemon restart instead of clearing membership when runtim... | Pending |
| 1122 | acceptance | 0 | — | Leave is idempotent and leaves no stale data-plane state. | Pending |

### P6-009

Implement daemon restart reconciliation · `TODO.md:1124` · status line: none · consolidated row: Partial (line 416)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1126 | checkbox | 0 | [x] | reload durable local-host membership on daemon startup and attempt idempotent NAP, adve... | Pending |
| 1127 | checkbox | 0 | [x] | re-observe NetworkManager-owned addresses and active IPv4 prefixes with interface prove... | Pending |
| 1128 | checkbox | 0 | [x] | keep durable membership intact and report degraded health if restoration fails, so a la... | Pending |
| 1129 | checkbox | 0 | [ ] | restore a joined-client PANU/control session (depends on production P6-004 and durable... | Pending |
| 1130 | checkbox | 0 | [ ] | live acceptance with pre-existing PAN links and recovery after radio/service restart. | Pending |
| 1136 | acceptance | 0 | — | Daemon restart requires no reboot/manual cleanup. | Pending |

### P6-010

Implement link-loss reconnect · `TODO.md:1138` · status line: none · consolidated row: Partial (line 417)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1140 | checkbox | 0 | [ ] | detect lost peer. | Pending |
| 1141 | checkbox | 0 | [ ] | degraded/reconnecting state. | Pending |
| 1142 | checkbox | 0 | [ ] | bounded backoff. | Pending |
| 1143 | checkbox | 0 | [ ] | restore health when peer returns. | Pending |
| 1155 | acceptance | 0 | — | Range-loss/recovery works on physical test hardware without manual commands. | Pending |

### P6-011

A join refused before any link is made must not block later joins · `TODO.md:1157` · status line: none · consolidated row: Verified (line 418)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1165 | checkbox | 0 | [x] | find why `panu_attempt_retired` did not prove the refused attempt left nothing (or move... | Pending |
| 1168 | checkbox | 0 | [x] | tests: a join refused by the network-service check, then a second join that is admitted. | Pending |
| 1202 | acceptance | 0 | — | On the rig, a join refused for a missing network service, followed by re-pairing, joins... | Pending |

### P6-012

A join can miss a host advertisement that is rarely received · `TODO.md:1206` · status line: COMPLETE on one adapter pair (two Intel controllers), each tried as the · consolidated row: missing

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1218 | checkbox | 0 | [x] | find why H's network advertisement reaches C so rarely (advertising interval, the other | Pending |
| 1225 | checkbox | 0 | [x] | decide the fix: a longer or adaptive scan budget, explicit advertising intervals, or a | Pending |
| 1230 | checkbox | 0 | [x] | tests for whatever changes; a rig run where a join made right after the host creates its | Pending |
| 1237 | acceptance | 0 | — | On the rig, joins made right after the host creates its network succeed without a manua... | Pending |

### P7-001

Choose control-plane transport · `TODO.md:1246` · status line: none · consolidated row: Verified (line 424)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1248 | checkbox | 0 | [x] | evaluate transport over established IP PAN. | Pending |
| 1249 | checkbox | 0 | [x] | port/address discovery. | Pending |
| 1250 | checkbox | 0 | [x] | authentication binding to BlueRoute identity. | Pending |
| 1251 | checkbox | 0 | [x] | ADR. | Pending |
| 1257 | acceptance | 0 | — | Source IP is not sole identity proof. | Pending |

### P7-002

Define control protocol envelope · `TODO.md:1259` · status line: none · consolidated row: Verified (line 425)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1261 | checkbox | 0 | [x] | version. | Pending |
| 1262 | checkbox | 0 | [x] | sender/network identity. | Pending |
| 1263 | checkbox | 0 | [x] | message type. | Pending |
| 1264 | checkbox | 0 | [x] | bounded payload. | Pending |
| 1265 | checkbox | 0 | [x] | freshness/replay approach. | Pending |
| 1271 | acceptance | 0 | — | Malformed/oversized/unknown-critical data is safely rejected. | Pending |

### P7-003

Implement peer hello/capability exchange · `TODO.md:1273` · status line: none · consolidated row: Partial (line 426)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1554 | checkbox | 0 | [x] | software/protocol version represented in envelope/hello. | Pending |
| 1555 | checkbox | 0 | [x] | stable identity claimed by envelope sender (not authenticated yet). | Pending |
| 1556 | checkbox | 0 | [x] | node capability facts are typed and validated. | Pending |
| 1557 | checkbox | 0 | [x] | canonical IPv4 segment and direct-neighbor facts are represented and bounded. | Pending |
| 1558 | checkbox | 0 | [x] | implement software key-pin matching against durable network/NodeId approval, with revoc... | Pending |
| 1559 | checkbox | 0 | [x] | validate bidirectional hello/ack transcript challenge echoes, immutable claimed capabil... | Pending |
| 1560 | checkbox | 0 | [ ] | implement user-verified key enrollment, TLS peer certificate proof, authenticated hello... | Pending |
| 1572 | acceptance | 0 | — | Peers negotiate capability without knowing each other's computer model. | Pending |
| 1574 | evidence note | 0 | — | **P7-003 process-lock and authorization-concurrency correction (software-only, 2026-10-... | Pending |
| 1576 | evidence note | 0 | — | **P7-003 fail-closed zero-identity enrollment (software-only, 2026-10-14):** The peer-k... | Pending |
| 1578 | evidence note | 0 | — | **P7-003/P7-004 TLS implementation (commit `84f05a6`, 2026-10-15):** `apps/daemon/src/c... | Pending |
| 1581 | evidence note | 0 | — | **P7-003 first-key enrollment bootstrap groundwork (commit `f88e1f3`, 2026-10-15):** `e... | Pending |
| 1583 | evidence note | 0 | — | **P7-003 local public-key comparison display (software-only, 2026-10-16):** `blueroute... | Pending |
| 1585 | evidence note | 0 | — | **P7-003/P14-004 strict certificate DER and bounded key parsing (software-only, 2026-10... | Pending |
| 1610 | evidence note | 0 | — | **P7-003 hostile candidate-certificate preface qualification (software-only, 2026-10-18... | Pending |

### P7-004

Implement control-session lifecycle · `TODO.md:1624` · status line: none · consolidated row: Partial (line 427)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2000 | checkbox | 0 | [ ] | establish authenticated TLS after data-plane availability. | Pending |
| 2001 | checkbox | 0 | [x] | model logical session loss and stale event isolation (software model). | Pending |
| 2002 | checkbox | 0 | [x] | model reconnect/replacement and session capacity (software model). | Pending |
| 2003 | checkbox | 0 | [x] | reject duplicate concurrently active logical-peer sessions (software model). | Pending |
| 2004 | checkbox | 0 | [x] | reject reused session IDs across retained peers and after loss/reconnect; enforce order... | Pending |
| 2005 | checkbox | 0 | [ ] | implement real TLS peer-key binding, runtime transport and bounded loss/reconnect cleanup. | Pending |
| 2021 | acceptance | 0 | — | Repeated PAN reconnects do not leak sessions/tasks. | Pending |
| 2023 | evidence note | 0 | — | **P7/P14 wire-identity hardening (software-only, 2026-10-14):** The common control-fram... | Pending |
| 2025 | evidence note | 0 | — | **Additional P7-003/P7-004 exporter preflight hardening (software only, 2026-10-14):**... | Pending |
| 2027 | evidence note | 0 | — | **P7-004 watchdog clock-regression teardown (software-only, 2026-10-16):** The pending-... | Pending |
| 2029 | evidence note | 0 | — | **P7-004 running-worker authenticated Goodbye/reconnect (software only, 2026-11-02 UTC)... | Pending |

### P7-005

Fuzz/property-test parser · `TODO.md:2031` · status line: none · consolidated row: Partial (line 428)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2057 | checkbox | 0 | [x] | deterministic malformed/truncated/oversized/unknown-field input tests for control parser. | Pending |
| 2058 | checkbox | 0 | [x] | per-message round-trip and frame-mutation tests. | Pending |
| 2059 | checkbox | 0 | [x] | control-version rejection/compatibility tests. | Pending |
| 2060 | checkbox | 0 | [x] | connect the strict parser to the running daemon's authenticated **inbound** TLS transpo... | Pending |
| 2068 | acceptance | 0 | — | Tested invalid peer data cannot panic daemon. | Pending |

### P7-006

Tell joined clients when the host closes the network · `TODO.md:2070` · status line: none · consolidated row: Verified (line 429)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2076 | checkbox | 0 | [x] | add a terminal `NetworkClosed` control message, sent only by a host, under control vers... | Pending |
| 2078 | checkbox | 0 | [x] | host leave asks the control worker to send `NetworkClosed` to every authenticated client | Pending |
| 2081 | checkbox | 0 | [x] | a joined client that receives `NetworkClosed` from its pinned, authenticated host stops | Pending |
| 2085 | checkbox | 0 | [x] | a client never accepts `NetworkClosed` outside an authenticated session; a host that | Pending |
| 2087 | checkbox | 0 | [x] | tests: protocol encoding and terminal semantics, the host worker sending it before tear... | Pending |
| 2102 | acceptance | 0 | — | On the rig, a host leave makes the joined client stop reconnecting at once and say the... | Pending |

### P8-001

Build neighbor observation model · `TODO.md:2168` · status line: none · consolidated row: Verified (line 435)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2170 | checkbox | 0 | [x] | direct PAN links derived from verified active topology graph, not peer advertisements. | Pending |
| 2171 | checkbox | 0 | [x] | candidate discovery observations represented separately from active links. | Pending |
| 2172 | checkbox | 0 | [x] | locally measured monotonic timestamps, 120s expiry and older-observation suppression. | Pending |
| 2173 | checkbox | 0 | [x] | bounded per-candidate capability annotations (256 candidates; untrusted until verified). | Pending |
| 2179 | acceptance | 0 | — | Physical/candidate graph is distinct from active routed graph. | Pending |

### P8-002

Implement distinct subnet allocation per PAN segment · `TODO.md:2181` · status line: none · consolidated row: Partial (line 436)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2183 | checkbox | 0 | [x] | deterministic non-overlapping prefix reservations per SegmentId, preserving P6-005 boot... | Pending |
| 2184 | checkbox | 0 | [x] | detect configured RFC1918 pool and local active host-route/address conflicts; bound can... | Pending |
| 2185 | checkbox | 0 | [x] | idempotent owner-scoped *reservation* reclamation with independent segment allocations... | Pending |
| 2186 | checkbox | 0 | [ ] | wire reservations to the privileged Linux backend and prove ownership-safe address/rout... | Pending |
| 2192 | acceptance | 0 | — | Multiple PAN stars coexist without address overlap. | Pending |

### P8-003

Implement forwarding on routing nodes · `TODO.md:2194` · status line: none · consolidated row: Partial (line 437)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2196 | checkbox | 0 | [x] | compute desired IPv4 forwarding only for explicitly routing-capable nodes with live lin... | Pending |
| 2197 | checkbox | 0 | [ ] | apply/release forwarding through the existing privileged Linux ownership lease only whe... | Pending |
| 2198 | checkbox | 0 | [ ] | preserve host security policy and unrelated forwarding ownership during reconciliation. | Pending |
| 2199 | checkbox | 0 | [ ] | cleanup when unnecessary; qualify simulated topology loss/recovery and Linux namespaces... | Pending |
| 2212 | acceptance | 0 | — | Routing node forwards BlueRoute traffic between test PAN segments. | Pending |

### P8-004

Implement route computation v1 · `TODO.md:2215` · status line: none · consolidated row: Verified (line 438)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2218 | checkbox | 0 | [x] | compute paths over observed active PAN link graph with nonzero link metrics. | Pending |
| 2219 | checkbox | 0 | [x] | deterministic desired node-route set owned by the explicit BlueRoute NetworkId. | Pending |
| 2220 | checkbox | 0 | [x] | stable-path preference using degraded-link penalty, hop-count and first-hop tie-break. | Pending |
| 2221 | checkbox | 0 | [x] | unreachable/failed/disconnected detection without inventing default Internet routes. | Pending |
| 2222 | checkbox | 0 | [x] | require affirmative routing capability on transit nodes (unknown is not approval). | Pending |
| 2228 | acceptance | 0 | — | Unit tests cover line/tree/redundant/partitioned and heterogeneous-capability graphs. | Pending |

### P8-005

Implement route distribution/application · `TODO.md:2230` · status line: none · consolidated row: Partial (line 439)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2234 | checkbox | 0 | [ ] | distribute desired routes. | Pending |
| 2235 | checkbox | 0 | [ ] | apply through Linux backend. | Pending |
| 2236 | checkbox | 0 | [ ] | remove stale routes. | Pending |
| 2237 | checkbox | 0 | [ ] | reject foreign/non-member routes. | Pending |
| 2241 | acceptance | 0 | — | Route table matches expected topology after changes. | Pending |
| 2243 | evidence note | 0 | — | **SOFTWARE PARTIAL (2026-10-17):** `crates/blueroute-core/src/route_reconciliation.rs`... | Pending |
| 2245 | evidence note | 0 | — | **P8-005 observed route executor (software-only, 2026-10-17):** `OwnedRouteOperator` an... | Pending |
| 2247 | evidence note | 0 | — | **P8-005 canonical route-prefix guard (2026-10-17):** Desired IPv4 and IPv6 prefix dest... | Pending |
| 2249 | evidence note | 0 | — | **P8-005 Linux IPv4 projection (software-only, 2026-10-17):** `project_ipv4_route_inten... | Pending |
| 2251 | evidence note | 0 | — | **P8-005 Linux desired/observed route planning (software-only, 2026-10-17):** `plan_lin... | Pending |
| 2253 | evidence note | 0 | — | **P8-005 stale-route removal foreign-alias safeguard (software-only, 2026-10-17):** Bef... | Pending |
| 2255 | evidence note | 0 | — | **P8-005 direct-host next-hop identity gate (software-only, 2026-10-17):** The IPv4 pro... | Pending |
| 2257 | evidence note | 0 | — | **P8-005 adversarial Linux route-removal regressions (software-only, 2026-10-22 UTC):**... | Pending |
| 2259 | evidence note | 0 | — | **P8-005 Linux route executor (software-only, 2026-10-17):** `LinuxOwnedRouteOperator`... | Pending |
| 2261 | evidence note | 0 | — | **P8-005 unique IPv4 binding policy (software-only, 2026-10-17):** The Linux route proj... | Pending |
| 2263 | evidence note | 0 | — | **P8-005 cross-peer IPv4 alias regression (software-only, 2026-10-17):** The route proj... | Pending |

### P8-006

Prove two-hop TCP/IP · `TODO.md:2265` · status line: none · consolidated row: Open (line 440)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2271 | checkbox | 0 | [ ] | ping. | Pending |
| 2272 | checkbox | 0 | [ ] | TCP. | Pending |
| 2273 | checkbox | 0 | [ ] | UDP. | Pending |
| 2274 | checkbox | 0 | [ ] | record performance vs direct link. | Pending |
| 2278 | acceptance | 0 | — | A and C exchange normal IP traffic without a direct PAN link. | Pending |

### P8-007

Prove interconnected stars · `TODO.md:2280` · status line: none · consolidated row: Open (line 441)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2286 | checkbox | 0 | [ ] | two PAN segments. | Pending |
| 2287 | checkbox | 0 | [ ] | route across hubs. | Pending |
| 2288 | checkbox | 0 | [ ] | bidirectional traffic. | Pending |
| 2292 | acceptance | 0 | — | Cross-star traffic works without giant layer-2 bridging. | Pending |

### P8-008

Implement route recovery after node loss · `TODO.md:2294` · status line: none · consolidated row: Partial (line 442)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2296 | checkbox | 0 | [ ] | remove failed next hop. | Pending |
| 2297 | checkbox | 0 | [ ] | alternate route when available. | Pending |
| 2298 | checkbox | 0 | [ ] | unreachable state otherwise. | Pending |
| 2299 | checkbox | 0 | [ ] | restore on return. | Pending |
| 2303 | acceptance | 0 | — | Redundant physical topology survives router removal where alternate links exist. | Pending |
| 2305 | evidence note | 0 | — | **P8-008 simulated routing failover (software-only, 2026-10-17):** `reconcile_observed_... | Pending |

### P8-009

Evaluate dynamic routing protocol option · `TODO.md:2307` · status line: none · consolidated row: Verified (line 443)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2309 | checkbox | 0 | [x] | compare BlueRoute orchestration with Babel or other mature option. | Pending |
| 2310 | checkbox | 0 | [x] | evaluate convergence, security, observability, complexity, portability. | Pending |
| 2311 | checkbox | 0 | [x] | ADR adopt/reject. | Pending |
| 2315 | acceptance | 0 | — | Decision is evidence-based. | Pending |
| 2317 | evidence note | 0 | — | **DESIGN COMPLETE (2026-10-17):** [P8-009 dynamic-routing ADR] compares daemon-owned ro... | Pending |

### P9-001

Define topology policy inputs · `TODO.md:2325` · status line: none · consolidated row: Verified (line 449)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2327 | checkbox | 0 | [x] | connection capacity/capabilities. | Pending |
| 2328 | checkbox | 0 | [x] | direct-neighbor availability. | Pending |
| 2329 | checkbox | 0 | [x] | link quality/stability where portable. | Pending |
| 2330 | checkbox | 0 | [x] | hop/path cost. | Pending |
| 2331 | checkbox | 0 | [x] | topology stability. | Pending |
| 2332 | checkbox | 0 | [x] | battery/power placeholder. | Pending |
| 2333 | checkbox | 0 | [x] | future gateway preference. | Pending |
| 2337 | acceptance | 0 | — | Inputs are explicit/testable and do not include hard-coded product models. | Pending |
| 2339 | evidence note | 0 | — | **SOFTWARE COMPLETE (2026-10-16):** `crates/blueroute-core/src/topology_policy.rs` defi... | Pending |

### P9-002

Implement NAP role selection v1 · `TODO.md:2341` · status line: none · consolidated row: Verified (line 450)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2343 | checkbox | 0 | [x] | choose capable hub nodes automatically. | Pending |
| 2344 | checkbox | 0 | [x] | respect per-node capacity. | Pending |
| 2345 | checkbox | 0 | [x] | avoid unnecessary hubs. | Pending |
| 2346 | checkbox | 0 | [x] | permit client-only nodes. | Pending |
| 2350 | acceptance | 0 | — | Deterministic tests produce expected assignments across heterogeneous capabilities. | Pending |
| 2352 | evidence note | 0 | — | **SOFTWARE COMPLETE (2026-10-16):** `select_nap_hubs` produces deterministic capacity-b... | Pending |

### P9-003

Implement topology plan diff · `TODO.md:2354` · status line: none · consolidated row: Verified (line 451)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2356 | checkbox | 0 | [x] | desired vs active topology. | Pending |
| 2357 | checkbox | 0 | [x] | minimal ordered changes. | Pending |
| 2358 | checkbox | 0 | [x] | keep working path until replacement exists where possible. | Pending |
| 2362 | acceptance | 0 | — | Small metric changes do not rebuild whole network. | Pending |
| 2364 | evidence note | 0 | — | **SOFTWARE COMPLETE (2026-10-16):** `diff_nap_topology` preserves unchanged links, plan... | Pending |

### P9-004

Implement topology executor · `TODO.md:2366` · status line: none · consolidated row: Partial (line 452)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2368 | checkbox | 0 | [ ] | create links. | Pending |
| 2369 | checkbox | 0 | [ ] | remove obsolete links. | Pending |
| 2370 | checkbox | 0 | [ ] | coordinate routing. | Pending |
| 2371 | checkbox | 0 | [ ] | reconcile partial failures. | Pending |
| 2375 | acceptance | 0 | — | Injected failure leaves daemon able to recover to valid state. | Pending |
| 2377 | evidence note | 0 | — | **SOFTWARE PARTIAL (2026-10-16):** `NapTopologyOperator` and `execute_nap_plan` define... | Pending |

### P9-005

Implement hub-loss reformation · `TODO.md:2379` · status line: none · consolidated row: Partial (line 453)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2381 | checkbox | 0 | [ ] | detect loss. | Pending |
| 2382 | checkbox | 0 | [ ] | select capable replacement/path. | Pending |
| 2383 | checkbox | 0 | [ ] | reconnect. | Pending |
| 2384 | checkbox | 0 | [ ] | recompute routes. | Pending |
| 2388 | acceptance | 0 | — | Physical test recovers where radio/capability graph permits. | Pending |
| 2390 | evidence note | 0 | — | **P9-005/P9-006 confirmed hub-loss retry integration (software only, 2026-10-17):** `Hu... | Pending |

### P9-006

Add topology anti-flap policy · `TODO.md:2392` · status line: none · consolidated row: Partial (line 454)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2394 | checkbox | 0 | [ ] | hysteresis/stability thresholds. | Pending |
| 2395 | checkbox | 0 | [ ] | failure backoff. | Pending |
| 2396 | checkbox | 0 | [ ] | prefer known-good links. | Pending |
| 2400 | acceptance | 0 | — | Noisy metrics do not trigger continuous rebuild. | Pending |
| 2402 | evidence note | 0 | — | **P9-006 known-good hub continuity regression (software-only, 2026-10-22 UTC):** `selec... | Pending |
| 2404 | evidence note | 0 | — | **P9-006 reciprocal link-stability regression (software-only, 2026-10-22 UTC):** NAP se... | Pending |
| 2406 | evidence note | 0 | — | **P9-006 reciprocal path metrics (software only, 2026-10-22 UTC):** `select_nap_hubs` n... | Pending |
| 2408 | evidence note | 0 | — | **P9-006 reciprocal quality tie-break across hubs (software only, 2026-10-22 UTC):** Wh... | Pending |
| 2410 | evidence note | 0 | — | **SOFTWARE PARTIAL (2026-10-16):** `topology_stability.rs` provides deterministic cost-... | Pending |

### P10-001

Create CLI skeleton with clap · `TODO.md:2418` · status line: none · consolidated row: Verified (line 460)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2420 | checkbox | 0 | [x] | complete clap-based global options/parser for implemented operations, including global... | Pending |
| 2423 | checkbox | 0 | [x] | daemon handling via version-gated shared system D-Bus client for read-only commands. | Pending |
| 2424 | checkbox | 0 | [x] | version display. | Pending |
| 2425 | checkbox | 0 | [x] | consistent full error/exit taxonomy (usage `2`, daemon unavailable/incompatible `3`, au... | Pending |
| 2433 | acceptance | 0 | — | CLI contains no direct BlueZ/NetworkManager networking code. | Pending |

### P10-002

Implement status commands · `TODO.md:2435` · status line: none · consolidated row: Partial (line 461)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2437 | checkbox | 0 | [x] | `blueroute status` (typed D-Bus status; human/JSON). | Pending |
| 2438 | checkbox | 0 | [x] | `blueroute capability show` (typed capability summary; human/JSON). | Pending |
| 2439 | checkbox | 0 | [-] | `blueroute node list/show` (CLI human/JSON and daemon D-Bus local-node-only behavior qu... | Pending |
| 2442 | checkbox | 0 | [x] | `blueroute network list` (read-only typed D-Bus, human/JSON; software-qualified under C... | Pending |
| 2448 | acceptance | 0 | — | Human output is useful and JSON is stable/tested. | Pending |
| 2450 | evidence note | 0 | — | **Additional P10-002 software evidence (2026-10-14):** CLI node list/show read-only com... | Pending |

### P10-003

Implement network lifecycle commands · `TODO.md:2452` · status line: none · consolidated row: Partial (line 462)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2454 | checkbox | 0 | [x] | create (`blueroute network create <name>`; typed daemon/PolicyKit command, validated di... | Pending |
| 2455 | checkbox | 0 | [ ] | join (production `JoinNetwork` must remain fail-closed until P7 TLS authentication). | Pending |
| 2456 | checkbox | 0 | [x] | leave (`blueroute network leave` delegates to the PolicyKit-gated daemon `LeaveNetwork`... | Pending |
| 2457 | checkbox | 0 | [x] | discover start/stop (typed daemon/PolicyKit commands). | Pending |
| 2465 | acceptance | 0 | — | Single-star network can be managed end-to-end through daemon. | Pending |

### P10-004

Implement trust commands · `TODO.md:2467` · status line: none · consolidated row: Partial (line 463)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2469 | checkbox | 0 | [ ] | pending requests where applicable (key enrollment/approval UX still incomplete). | Pending |
| 2470 | checkbox | 0 | [x] | approve/trust (`blueroute peer trust <node-id>`, explicit full identifier; PolicyKit-ga... | Pending |
| 2471 | checkbox | 0 | [x] | forget/revoke (`blueroute peer forget <node-id>`, PolicyKit-gated; daemon revokes durab... | Pending |
| 2477 | acceptance | 0 | — | Unauthorized join is never silently approved by defaults. | Pending |

### P10-005

Implement diagnostics command · `TODO.md:2479` · status line: none · consolidated row: Partial (line 464)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2481 | checkbox | 0 | [x] | concise and detailed output (`blueroute diagnostics show --summary` gives a short summa... | Pending |
| 2482 | checkbox | 0 | [x] | JSON (versioned daemon `DiagnosticSnapshot`, through `blueroute diagnostics show --json`). | Pending |
| 2483 | checkbox | 0 | [x] | redact secrets (2026-11-12 review: the snapshot holds no secrets; the only key material... | Pending |
| 2484 | checkbox | 0 | [x] | show platform/capabilities/backend (typed daemon/kernel/BlueZ/NetworkManager versions,... | Pending |
| 2491 | acceptance | 0 | — | Diagnostics expose enough system/PAN/route/capability state to troubleshoot heterogeneo... | Pending |
| 2493 | evidence note | 0 | — | **P10-005 sourced human-readable diagnostics expansion (software-only, 2026-10-17):** | Pending |
| 2509 | evidence note | 0 | — | **P10-005 production local interface observation (software-only, 2026-10-17):** | Pending |
| 2528 | evidence note | 0 | — | **P10-005 diagnostic data minimization and bounded CLI rendering (software-only, 2026-1... | Pending |

### P10-006

Define exit-code contract · `TODO.md:2547` · status line: none · consolidated row: Verified (line 465)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2549 | checkbox | 0 | [x] | success (0). | Pending |
| 2550 | checkbox | 0 | [x] | usage/config (2; preliminary parser). | Pending |
| 2551 | checkbox | 0 | [x] | daemon unavailable or incompatible (3). | Pending |
| 2552 | checkbox | 0 | [x] | unsupported capability (typed daemon D-Bus error exits `5`, qualified against isolated... | Pending |
| 2553 | checkbox | 0 | [x] | authorization (PolicyKit-gated CLI mutations preserve typed denied-access errors as exi... | Pending |
| 2554 | checkbox | 0 | [x] | general operational failure (1). | Pending |
| 2564 | acceptance | 0 | — | Script tests verify representative exits. | Pending |

### P11-001

Create Ratatui application shell · `TODO.md:2570` · status line: none · consolidated row: Recheck (line 471)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2574 | checkbox | 0 | [x] | event loop. | Pending |
| 2575 | checkbox | 0 | [x] | daemon subscription. | Pending |
| 2576 | checkbox | 0 | [x] | resize. | Pending |
| 2577 | checkbox | 0 | [x] | daemon disconnect/reconnect. | Pending |
| 2583 | acceptance | 0 | — | TUI starts in text-only supported Linux session and renders status. | Pending |
| 2585 | evidence note | 0 | — | **Software partial (2026-11-03, P11):** The existing line-oriented terminal shell now q... | Pending |

### P11-002

Implement overview/status screen · `TODO.md:2587` · status line: none · consolidated row: Partial (line 472)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2589 | checkbox | 0 | [x] | node/network (version-gated local daemon status). | Pending |
| 2590 | checkbox | 0 | [x] | overall health (explicitly labeled local-only). | Pending |
| 2591 | checkbox | 0 | [x] | device count (on a host, "Connected devices: N" counts authenticated control sessions f... | Pending |
| 2592 | checkbox | 0 | [x] | concise capability warnings (local adapter/host/client reported/unknown). | Pending |
| 2593 | checkbox | 0 | [x] | Internet placeholder hidden until implemented (the overview no longer mentions Internet... | Pending |
| 2597 | acceptance | 0 | — | Friendly default wording. | Pending |

### P11-003

Implement networks screen · `TODO.md:2599` · status line: none · consolidated row: Partial (line 473)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2601 | checkbox | 0 | [ ] | nearby/known networks. | Pending |
| 2602 | checkbox | 0 | [ ] | create/join/leave. | Pending |
| 2614 | acceptance | 0 | — | Normal single-star workflow works without CLI. | Pending |

### P11-004

Implement devices screen · `TODO.md:2616` · status line: none · consolidated row: Partial (line 474)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2618 | checkbox | 0 | [x] | direct/routed indication. (2026-12-11: every reachability shown in plain words; routed is | Pending |
| 2620 | checkbox | 0 | [x] | connection state. (2026-12-11: a filled dot for a reachable device, an open one for an | Pending |
| 2622 | checkbox | 0 | [ ] | details/trust actions. (2026-12-11: details done: arrow keys select a device and Enter... | Pending |
| 2630 | acceptance | 0 | — | PAN role terminology is not required for normal understanding. | Pending |

### P11-005

Implement diagnostics screen · `TODO.md:2632` · status line: none · consolidated row: Partial (line 475)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2634 | checkbox | 0 | [ ] | topology (typed observations rendered when supplied; daemon does not yet expose live to... | Pending |
| 2635 | checkbox | 0 | [x] | capabilities (local values, unknowns, and provenance displayed via shared snapshot). | Pending |
| 2636 | checkbox | 0 | [ ] | interfaces/routes (typed details rendered if supplied; live observation provider still... | Pending |
| 2637 | checkbox | 0 | [ ] | errors/transitions (bounded API failures displayed; link transitions still unavailable). | Pending |
| 2641 | acceptance | 0 | — | Advanced detail is available without cluttering primary UI. | Pending |
| 2643 | evidence note | 0 | — | **Software partial (2026-11-04, P11-005):** The terminal diagnostics view now renders t... | Pending |

### P11-006

TUI usability review · `TODO.md:2645` · status line: none · consolidated row: Partial (line 476)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2647 | checkbox | 0 | [x] | on-screen key hints (1–4, r, h, q in current line-oriented shell). | Pending |
| 2648 | checkbox | 0 | [x] | predictable back/quit (full-screen shell: Esc always closes the help overlay and never... | Pending |
| 2649 | checkbox | 0 | [x] | no mouse requirement (line-oriented keyboard navigation). | Pending |
| 2655 | acceptance | 0 | — | Primary actions are discoverable. | Pending |

### P12-001

Bootstrap Tauri desktop app · `TODO.md:2662` · status line: none · consolidated row: Verified (line 482)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2664 | checkbox | 0 | [x] | Tauri 2 (`apps/desktop/src-tauri`, `tauri` 2.12.5 / `tauri-build` 2.7.4, no plugins or... | Pending |
| 2665 | checkbox | 0 | [x] | TypeScript frontend. | Pending |
| 2667 | checkbox | 0 | [x] | React preferred unless ADR changes it (React 19, Vite). | Pending |
| 2668 | checkbox | 0 | [x] | formatting/type-check/tests (prettier, `tsc`, vitest; Node 26.13.0 / npm 11.20.0 pinned). | Pending |
| 2673 | acceptance | 0 | — | App builds on initial supported Debian baseline. | Pending |
| 2675 | evidence note | 0 | — | **Software complete (2026-11-07):** `apps/desktop/src-tauri` (Tauri 2.12.5, no plugins/... | Pending |

### P12-002

Implement Tauri-to-daemon bridge · `TODO.md:2677` · status line: none · consolidated row: Verified (line 483)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2681 | checkbox | 0 | [x] | Rust backend uses `blueroute-client` (typed read-only bridge foundation, not yet a Taur... | Pending |
| 2682 | checkbox | 0 | [x] | narrow Tauri commands (`platform_check`, `overview`, `networks`, `devices` registered;... | Pending |
| 2683 | checkbox | 0 | [x] | safe event forwarding (payload-free `daemon-signal` connected/changed/disconnected only... | Pending |
| 2684 | checkbox | 0 | [x] | no arbitrary command execution (2026-11-07 audit: no Tauri plugins, no `std::process`/s... | Pending |
| 2688 | acceptance | 0 | — | Frontend renders live daemon state without direct system D-Bus access. | Pending |
| 2690 | evidence note | 0 | — | **Software partial (2026-11-07, signals and read-only UI):** `apps/desktop/src/watch.rs... | Pending |
| 2692 | evidence note | 0 | — | **Software partial (2026-11-07):** The Tauri 2 shell registers exactly four read-only c... | Pending |
| 2694 | evidence note | 0 | — | **Software partial (2026-11-04):** `apps/desktop/src/lib.rs` now contains a compiled, t... | Pending |

### P12-003

Design visual/component system · `TODO.md:2696` · status line: none · consolidated row: Verified (line 484)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2698 | checkbox | 0 | [x] | typography/layout (CSS tokens for type scale, spacing, radius; one card per workflow se... | Pending |
| 2699 | checkbox | 0 | [x] | status indicators (`StatusBadge`: icon plus text for health and the client link; tone n... | Pending |
| 2700 | checkbox | 0 | [x] | controls/dialogs (`Button` primary/secondary/danger, default `type="button"`; a bordere... | Pending |
| 2701 | checkbox | 0 | [x] | error/empty/loading states (`Notice` with `alert` for errors and `status` otherwise, `E... | Pending |
| 2702 | checkbox | 0 | [x] | accessibility basics (decorative icons hidden from screen readers, labelled regions, vi... | Pending |
| 2710 | acceptance | 0 | — | Main workflows use consistent components. | Pending |

### P12-004

Implement first-run/platform-check screen · `TODO.md:2712` · status line: none · consolidated row: Verified (line 485)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2714 | checkbox | 0 | [x] | explain BlueRoute plainly ("Get started" now says what BlueRoute does in one plain para... | Pending |
| 2715 | checkbox | 0 | [x] | detect missing/disabled Bluetooth (`adapter_missing_or_disabled` versus `adapter_unveri... | Pending |
| 2716 | checkbox | 0 | [x] | detect unsupported required capabilities/runtime (PANU/NAP roles, network backend, daem... | Pending |
| 2717 | checkbox | 0 | [x] | offer appropriate create/join actions only when available (create is enabled only when... | Pending |
| 2721 | acceptance | 0 | — | User sees actionable capability explanation, never “unsupported Chromebook” logic. | Pending |
| 2723 | evidence note | 0 | — | **Software partial UI (2026-11-07):** The \"Get started\" section renders `platform_che... | Pending |
| 2725 | evidence note | 0 | — | **Software partial (2026-11-04):** The typed desktop daemon bridge now exposes `platfor... | Pending |

### P12-005

Implement create-network workflow · `TODO.md:2727` · status line: none · consolidated row: Verified (line 486)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2729 | checkbox | 0 | [x] | name/create/progress/success/error (form with trimmed, locally validated name; \"Creati... | Pending |
| 2733 | acceptance | 0 | — | Non-technical user creates working network on a capable Linux node without terminal com... | Pending |
| 2735 | evidence note | 0 | — | **Software complete / acceptance OPEN (2026-11-07):** `create_network` is the single mu... | Pending |

### P12-006

Implement nearby-network join workflow · `TODO.md:2737` · status line: none · consolidated row: Open (line 487)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2739 | checkbox | 0 | [ ] | discovery list. | Pending |
| 2740 | checkbox | 0 | [ ] | identity presentation. | Pending |
| 2741 | checkbox | 0 | [ ] | pairing/trust prompt. | Pending |
| 2742 | checkbox | 0 | [ ] | progress/actionable errors. | Pending |
| 2746 | acceptance | 0 | — | Compatible Linux node joins entirely through GUI. | Pending |
| 2748 | evidence note | 0 | — | **BLOCKED (2026-11-07):** Not started. A GUI join needs a production `JoinNetwork`, whi... | Pending |

### P12-007

Implement connected-network dashboard · `TODO.md:2750` · status line: none · consolidated row: Partial (line 488)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2752 | checkbox | 0 | [x] | friendly health (plain-language status, now a labelled badge). | Pending |
| 2753 | checkbox | 0 | [x] | device list/count (devices card; per-network device count). | Pending |
| 2754 | checkbox | 0 | [x] | “connected through another device” wording (routed reachability text). | Pending |
| 2755 | checkbox | 0 | [x] | leave (confirmed, PolicyKit-gated `leave_network`; refusal keeps the network shown). | Pending |
| 2761 | acceptance | 0 | — | Dashboard tracks topology changes accurately. | Pending |
| 2763 | evidence note | 0 | — | **Software partial (2026-11-07):** The dashboard now has \"Leave this network\" with a... | Pending |

### P12-008

Implement device/details UI · `TODO.md:2765` · status line: none · consolidated row: Verified (line 489)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2767 | checkbox | 0 | [x] | display name. (Each device's name as the daemon reports it; this computer's can be | Pending |
| 2769 | checkbox | 0 | [x] | online/offline/path. (2026-12-11: selecting a device opens its details: Online or Offline | Pending |
| 2772 | checkbox | 0 | [x] | advanced capability/technical details. (2026-12-11: "Technical details" folds the device | Pending |
| 2782 | acceptance | 0 | — | Friendly and diagnostic data are visually separated. | Pending |

### P12-009

Implement settings UI · `TODO.md:2784` · status line: none · consolidated row: Partial (line 490)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2786 | checkbox | 0 | [x] | device name (2026-11-12: the daemon implements `SetDeviceName` with an owner-only `devi... | Pending |
| 2787 | checkbox | 0 | [x] | remembered networks (Settings lists every remembered network, read-only; "Your network"... | Pending |
| 2788 | checkbox | 0 | [ ] | discovery/preferences (deferred: starting discovery has no visible effect until the app... | Pending |
| 2789 | checkbox | 0 | [x] | advanced policy area (2026-11-12: a collapsed, read-only "Advanced" part of Settings sh... | Pending |
| 2790 | checkbox | 0 | [x] | future Internet Sharing section hidden/disabled (absent: no Internet Sharing UI exists,... | Pending |
| 2796 | acceptance | 0 | — | Display-name change does not alter identity. | Pending |

### P12-010

Implement friendly diagnostics UI · `TODO.md:2798` · status line: none · consolidated row: Partial (line 491)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2800 | checkbox | 0 | [x] | “Diagnose a Problem” (the desktop section; findings only for conditions the daemon repo... | Pending |
| 2801 | checkbox | 0 | [x] | Bluetooth off/missing (`adapter_missing_or_disabled`). | Pending |
| 2802 | checkbox | 0 | [x] | required PAN capability unavailable (PANU or NAP unsupported). | Pending |
| 2803 | checkbox | 0 | [x] | daemon/backend unavailable (service unavailable, version mismatch and an unsupported ne... | Pending |
| 2804 | checkbox | 0 | [x] | permission denied (PolicyKit denial). | Pending |
| 2805 | checkbox | 0 | [x] | peer unreachable (devices reported unreachable are named). | Pending |
| 2806 | checkbox | 0 | [x] | address conflict (2026-11-12: the daemon returns the typed `org.blueroute.Error.Address... | Pending |
| 2807 | checkbox | 0 | [x] | stale/reconnecting state (reconnecting health and a lost service link; since 2026-11-12... | Pending |
| 2808 | checkbox | 0 | [ ] | routed peer unavailable. | Pending |
| 2809 | checkbox | 0 | [ ] | driver/firmware quirks. | Pending |
| 2815 | acceptance | 0 | — | Common UI errors point to useful guidance. | Pending |
| 2817 | evidence note | 0 | — | **Software partial (2026-11-07):** A \"Diagnose a problem\" section (`ui/src/diagnose.t... | Pending |

### P12-011

Desktop accessibility pass · `TODO.md:2819` · status line: none · consolidated row: Partial (line 492)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2821 | checkbox | 0 | [x] | keyboard navigation (only native buttons, inputs and forms in document order; no custom... | Pending |
| 2822 | checkbox | 0 | [x] | focus states (`:focus-visible` outline on a dedicated focus token in both themes). | Pending |
| 2823 | checkbox | 0 | [x] | semantic labels (labelled card regions, labelled forms and lists, alerts versus polite... | Pending |
| 2824 | checkbox | 0 | [x] | contrast (2026-11-12: every text/background token pair computed at WCAG AA or better in... | Pending |
| 2825 | checkbox | 0 | [x] | reduced motion where relevant (no animation; `prefers-reduced-motion` disables any). | Pending |
| 2831 | acceptance | 0 | — | Primary create/join/leave workflow is keyboard operable. | Pending |
| 2833 | evidence note | 0 | — | **Software partial (2026-11-07):** Create is a labelled native form that submits from t... | Pending |

### P12-012

Desktop end-to-end tests · `TODO.md:2835` · status line: none · consolidated row: Partial (line 493)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2837 | checkbox | 0 | [x] | fake/test daemon (2026-11-12: `apps/desktop/tests/bridge_end_to_end.rs` runs the real `... | Pending |
| 2838 | checkbox | 0 | [ ] | create/join (create covered end to end: the trimmed name reaches the daemon and invalid... | Pending |
| 2839 | checkbox | 0 | [x] | capability-limited states (adapter off: the adapter issue is reported, create is blocke... | Pending |
| 2840 | checkbox | 0 | [x] | reconnect/error states (typed PolicyKit denial, unsupported and operational refusals ma... | Pending |
| 2846 | acceptance | 0 | — | UI regressions are testable without physical Bluetooth for every run. | Pending |

### P13-001

Central desired-vs-observed reconciliation loop · `TODO.md:2852` · status line: none · consolidated row: Partial (line 499)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2854 | checkbox | 0 | [x] | startup reconciliation re-enumerates powered BlueZ adapters before restoring hosted NAP... | Pending |
| 2855 | checkbox | 0 | [x] | startup reconciliation re-queries NetworkManager devices, owned addresses and active in... | Pending |
| 2856 | checkbox | 0 | [x] | compare durable local-host membership with observed backend state before restoring. | Pending |
| 2857 | checkbox | 0 | [x] | bound startup corrective work to the deterministic host bridge/address/NAP/advertisemen... | Pending |
| 2858 | checkbox | 0 | [ ] | keep one long-running desired-vs-observed loop for BlueZ, NetworkManager, interface/add... | Pending |
| 2879 | acceptance | 0 | — | Recovery does not depend on remembered success of prior calls. | Pending |

### P13-002

Handle BlueZ restart · `TODO.md:2881` · status line: none · consolidated row: Partial (line 500)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2883 | checkbox | 0 | [x] | detect disappearance (the runtime worker sees no BlueZ owner; the host check fails and... | Pending |
| 2884 | checkbox | 0 | [x] | health transition (Degraded while BlueZ is gone or re-registration fails; back to Healt... | Pending |
| 2885 | checkbox | 0 | [x] | re-enumerate/reconcile (on a new BlueZ owner: a powered adapter is selected again and t... | Pending |
| 2891 | acceptance | 0 | — | BlueZ restart does not require BlueRoute restart. | Pending |

### P13-003

Handle NetworkManager restart · `TODO.md:2893` · status line: none · consolidated row: Partial (line 501)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2895 | checkbox | 0 | [x] | detect disappearance (no NetworkManager owner: the host check fails and health degrades). | Pending |
| 2896 | checkbox | 0 | [x] | preserve desired state (durable membership and the active runtime record are never clea... | Pending |
| 2897 | checkbox | 0 | [x] | reconcile after return (a new NetworkManager owner, or a missing owned address, re-ensu... | Pending |
| 2903 | acceptance | 0 | — | No duplicate/stale route accumulation. | Pending |

### P13-004

Handle Bluetooth adapter reset/change · `TODO.md:2905` · status line: none · consolidated row: Partial (line 502)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2907 | checkbox | 0 | [x] | power off/on. (2026-12-11, one adapter pair: a client waits for a powered adapter and | Pending |
| 2910 | checkbox | 0 | [x] | adapter disappearance/reappearance. (2026-12-11, simulated by unbinding the USB driver:... | Pending |
| 2912 | checkbox | 0 | [ ] | multiple adapters if present. | Pending |
| 2913 | checkbox | 0 | [ ] | capability refresh if active adapter changes. | Pending |
| 2940 | acceptance | 0 | — | UI reports degradation/recovery correctly. | Pending |

### P13-005

Handle suspend/resume · `TODO.md:2942` · status line: none · consolidated row: Partial (line 503)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2944 | checkbox | 0 | [x] | detect sleep/resume if needed. (2026-12-11: logind's `PrepareForSleep(false)`, matched to | Pending |
| 2946 | checkbox | 0 | [x] | avoid retry storms. (A resume runs one host check and restarts only a client reconnect | Pending |
| 2948 | checkbox | 0 | [ ] | reconcile on resume. (Software done: the host check runs at once and a given-up client | Pending |
| 2954 | acceptance | 0 | — | Tested suspend-capable platforms return to recoverable state. | Pending |

### P13-006

Add bounded retry/backoff · `TODO.md:2956` · status line: none · consolidated row: Verified (line 504)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2958 | checkbox | 0 | [x] | classify transient transport errors separately from permanent authentication/protocol/c... | Pending |
| 2959 | checkbox | 0 | [x] | bounded per-peer exponential backoff with retry exhaustion and no parallel attempts. | Pending |
| 2960 | checkbox | 0 | [x] | reset only after authenticated success or explicit cancellation; close pending sockets... | Pending |
| 2967 | acceptance | 0 | — | Unreachable/unsupported peers do not busy-loop CPU/logs. | Pending |

### P13-007

Add structured journald logging · `TODO.md:2969` · status line: none · consolidated row: Verified (line 505)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2971 | checkbox | 0 | [x] | emit one-line JSON request records with stable component/event/operation/outcome/failur... | Pending |
| 2972 | checkbox | 0 | [x] | use a process-local opaque request correlation ID and omit peer-controlled labels, addr... | Pending |
| 2973 | checkbox | 0 | [x] | log success/failure outcomes for every decoded daemon API request, including authorizat... | Pending |
| 2974 | checkbox | 0 | [x] | cover malformed payload logging and ensure request payloads are absent from structured... | Pending |
| 2980 | acceptance | 0 | — | Failed join can be diagnosed without leaking secrets. | Pending |

### P13-008

Add diagnostic snapshot model · `TODO.md:2982` · status line: none · consolidated row: Partial (line 506)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2984 | checkbox | 0 | [x] | daemon/kernel and BlueZ/NetworkManager versions plus adapter inventory and capability f... | Pending |
| 2985 | checkbox | 0 | [ ] | authenticated peers, interfaces/addresses, routes and topology (model fields are presen... | Pending |
| 2986 | checkbox | 0 | [x] | bounded recent API failures with timestamp, operation and coarse failure class. | Pending |
| 2992 | acceptance | 0 | — | CLI/TUI/GUI consume one representation. | Pending |

### P13-009

Add support bundle export · `TODO.md:2994` · status line: none · consolidated row: Recheck (line 507)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 2996 | checkbox | 0 | [x] | optional post-v1 if needed. (2026-12-11: `blueroute diagnostics export [PATH]`, and in the | Pending |
| 2999 | checkbox | 0 | [x] | redact secrets. (The daemon API returns no private keys or secret-store contents; IDs and | Pending |
| 3003 | checkbox | 0 | [x] | user review/warning. (The CLI, and the desktop app's "?" next to Support bundle, say what | Pending |
| 3009 | acceptance | 0 | — | Redaction tests cover all known secret fields. | Pending |

### P14-001

Write formal threat model · `TODO.md:3015` · status line: none · consolidated row: Verified (line 513)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3021 | unboxed | 0 | — | untrusted nearby Bluetooth devices; | Pending |
| 3022 | unboxed | 0 | — | paired-but-not-member devices; | Pending |
| 3023 | unboxed | 0 | — | malicious member; | Pending |
| 3024 | unboxed | 0 | — | spoofed/replayed/malformed control messages; | Pending |
| 3025 | unboxed | 0 | — | privilege escalation through daemon APIs; | Pending |
| 3026 | unboxed | 0 | — | hostile metadata/display names; | Pending |
| 3027 | unboxed | 0 | — | route injection; | Pending |
| 3028 | unboxed | 0 | — | future malicious gateway. | Pending |
| 3032 | acceptance | 0 | — | Threats, assumptions, mitigations, residual risk documented. | Pending |

### P14-002

Harden local D-Bus authorization · `TODO.md:3034` · status line: none · consolidated row: Partial (line 514)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3036 | checkbox | 0 | [x] | allowed callers: root alone may own the system-bus service name; local callers may send... | Pending |
| 3037 | checkbox | 0 | [x] | read/write policy: read-only commands bypass PolicyKit, every mutation has an exhaustiv... | Pending |
| 3038 | checkbox | 0 | [x] | denied-access tests confirm unauthorized create/join/leave/trust do not dispatch; missi... | Pending |
| 3039 | checkbox | 0 | [x] | normal-user D-Bus client tests run under an isolated session bus. | Pending |
| 3045 | acceptance | 0 | — | Arbitrary local process cannot perform unprotected privileged changes. | Pending |

### P14-003

Harden inter-node authentication · `TODO.md:3047` · status line: none · consolidated row: Partial (line 515)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3049 | checkbox | 0 | [x] | TLS peer identity, NodeId, NetworkId, certificate fingerprint and exporter-bound Hello/... | Pending |
| 3050 | checkbox | 0 | [x] | activation and inbound session processing require durable same-network peer approval an... | Pending |
| 3051 | checkbox | 0 | [x] | current wire protocol accepts no route/topology/membership mutations; forged extensions... | Pending |
| 3052 | checkbox | 0 | [ ] | wire verified sessions into the live daemon/PAN transport and complete the independent... | Pending |
| 3058 | acceptance | 0 | — | Non-member cannot inject accepted routing/topology updates. | Pending |

### P14-004

Validate peer-controlled fields · `TODO.md:3060` · status line: none · consolidated row: Partial (line 516)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3062 | checkbox | 0 | [x] | complete lengths/characters/ranges/bounds review for the current Hello/control envelope... | Pending |
| 3063 | checkbox | 0 | [x] | prevent C0/C1 control sequences, terminal ESC and common Unicode bidirectional-override... | Pending |
| 3064 | checkbox | 0 | [ ] | unsupported-message behavior across fully integrated authenticated daemon transport. | Pending |
| 3072 | acceptance | 0 | — | Fuzz/property tests cover parser/domain conversion. | Pending |

### P14-005

Verify shell-free privileged path · `TODO.md:3074` · status line: none · consolidated row: Verified (line 517)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3076 | checkbox | 0 | [x] | audit production code; document the sole fixed-argument `bluetoothd --version` probe in... | Pending |
| 3077 | checkbox | 0 | [x] | keep acceptance subprocess scripts isolated under `scripts/`; they use argument vectors... | Pending |
| 3081 | acceptance | 0 | — | Peer/user strings cannot become shell fragments. | Pending |

### P14-006

Security review persistence · `TODO.md:3083` · status line: none · consolidated row: Verified (line 518)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3085 | checkbox | 0 | [x] | permissions/ownership under the packaged systemd state-directory boundary. | Pending |
| 3086 | checkbox | 0 | [x] | symlink/path handling for final persisted file paths; parent-path protection assumption... | Pending |
| 3087 | checkbox | 0 | [x] | atomic writes and first-identity directory-entry durability. | Pending |
| 3088 | checkbox | 0 | [x] | corruption recovery fails closed without silently resetting identity or trust. | Pending |
| 3094 | acceptance | 0 | — | Sensitive state is protected under documented local threat model. | Pending |

### P15-001

Define Debian package contents · `TODO.md:3100` · status line: none · consolidated row: Partial (line 524)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3102 | checkbox | 0 | [x] | define daemon/CLI/TUI/desktop artifact paths and gate the empty TUI/desktop shells from... | Pending |
| 3103 | checkbox | 0 | [x] | define systemd unit path and ownership. | Pending |
| 3104 | checkbox | 0 | [x] | define D-Bus policy/service path and ownership. | Pending |
| 3105 | checkbox | 0 | [x] | define PolicyKit action path and ownership. | Pending |
| 3106 | checkbox | 0 | [x] | document reserved desktop metadata/icon paths and their P12 implementation dependency. | Pending |
| 3112 | acceptance | 0 | — | Manifest documented and reproducible. | Pending |

### P15-002

Build Debian package · `TODO.md:3114` · status line: none · consolidated row: Partial (line 525)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3117 | checkbox | 0 | [x] | automated locked release build in `packaging/debian/build-package.sh`. | Pending |
| 3118 | checkbox | 0 | [x] | declare and validate runtime dependencies. | Pending |
| 3119 | checkbox | 0 | [x] | install binaries and service policy into standard Debian locations; verify exact packag... | Pending |
| 3124 | acceptance | 0 | — | Package installs on clean supported Debian baseline on more than one compatible compute... | Pending |
| 3126 | evidence note | 0 | — | **SOFTWARE BUILD COMPLETE / HARDWARE DEFERRED:** `packaging/debian/build-package.sh` pr... | Pending |

### P15-003

First-install service behavior · `TODO.md:3129` · status line: none · consolidated row: Partial (line 526)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3131 | checkbox | 0 | [x] | enable/start the system daemon after installation using Debian systemd helpers. | Pending |
| 3132 | checkbox | 0 | [x] | fresh startup reconciles only persisted membership; an empty first-install state does n... | Pending |
| 3133 | checkbox | 0 | [ ] | GUI detects daemon and capability state. | Pending |
| 3139 | acceptance | 0 | — | Installation alone exposes no Bluetooth network or Internet uplink. | Pending |
| 3141 | evidence note | 0 | — | **IN PROGRESS:** package `postinst` enables and starts the service. The daemon creates... | Pending |

### P15-004

Upgrade test · `TODO.md:3143` · status line: none · consolidated row: Verified (line 527)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3145 | checkbox | 0 | [x] | older fixture (a package numbered 0.0.1 built from the same files stands in for an olde... | Pending |
| 3146 | checkbox | 0 | [x] | create state (real formats and file names: `node-id` and a v2 `memberships-v1` with one... | Pending |
| 3147 | checkbox | 0 | [x] | upgrade (a real `dpkg` upgrade in an isolated root; the service is restarted, never sto... | Pending |
| 3148 | checkbox | 0 | [x] | verify migration/service (the new build's `state_check` example loads the state as the... | Pending |
| 3154 | acceptance | 0 | — | Supported upgrade preserves identity/membership. | Pending |

### P15-005

Uninstall cleanup test · `TODO.md:3156` · status line: none · consolidated row: Recheck (line 528)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3158 | checkbox | 0 | [x] | stop service on package removal. | Pending |
| 3159 | checkbox | 0 | [x] | remove/disable package-owned service and policy files through dpkg and the systemd helper. | Pending |
| 3160 | checkbox | 0 | [ ] | verify no active routes/NAT/firewall state. | Pending |
| 3161 | checkbox | 0 | [x] | define retained/purged user data: retain `/var/lib/blueroute` on remove; delete it only... | Pending |
| 3165 | acceptance | 0 | — | Uninstall leaves no active BlueRoute networking configuration. | Pending |
| 3167 | evidence note | 0 | — | **POLICY IMPLEMENTED / ACCEPTANCE OPEN:** `prerm` stops the service and `postrm` masks... | Pending |

### P15-006

Define future distribution packaging boundary · `TODO.md:3169` · status line: none · consolidated row: Verified (line 529)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3171 | checkbox | 0 | [x] | identify Debian-specific packaging vs core runtime assumptions. | Pending |
| 3172 | checkbox | 0 | [x] | keep package scripts under `packaging/`, outside core crates. | Pending |
| 3173 | checkbox | 0 | [x] | document what another distribution would need to provide in `docs/P15-006-PACKAGING-BOU... | Pending |
| 3177 | acceptance | 0 | — | Adding another distribution does not require redesigning BlueRoute domain crates. | Pending |

### P16-001

Two-node clean-install acceptance · `TODO.md:3185` · status line: none · consolidated row: Partial (line 535)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3189 | checkbox | 0 | [ ] | install packages. | Pending |
| 3190 | checkbox | 0 | [ ] | create network on node A via GUI. | Pending |
| 3191 | checkbox | 0 | [ ] | discover/join on node B via GUI. | Pending |
| 3192 | checkbox | 0 | [ ] | verify TCP/UDP/IP. | Pending |
| 3193 | checkbox | 0 | [ ] | close GUIs. | Pending |
| 3194 | checkbox | 0 | [ ] | verify network persists. | Pending |
| 3198 | acceptance | 0 | — | No terminal networking commands are needed in normal workflow. | Pending |

### P16-002

Multi-client single-star acceptance · `TODO.md:3200` · status line: none · consolidated row: Open (line 536)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3202 | checkbox | 0 | [ ] | add clients up to documented capability ceiling. | Pending |
| 3203 | checkbox | 0 | [ ] | concurrent traffic. | Pending |
| 3204 | checkbox | 0 | [ ] | leave/rejoin. | Pending |
| 3205 | checkbox | 0 | [ ] | verify UI state. | Pending |
| 3209 | acceptance | 0 | — | Stable at documented **test-platform-specific** count. | Pending |

### P16-003

Routed topology acceptance · `TODO.md:3211` · status line: none · consolidated row: Open (line 537)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3213 | checkbox | 0 | [ ] | at least two PAN segments. | Pending |
| 3214 | checkbox | 0 | [ ] | cross-segment traffic. | Pending |
| 3215 | checkbox | 0 | [ ] | route diagnostics. | Pending |
| 3216 | checkbox | 0 | [ ] | hop performance. | Pending |
| 3220 | acceptance | 0 | — | Multi-hop claim has physical hardware evidence. | Pending |

### P16-004

Failure/recovery acceptance · `TODO.md:3222` · status line: none · consolidated row: Partial (line 538)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3224 | checkbox | 0 | [ ] | range loss. | Pending |
| 3225 | checkbox | 0 | [ ] | hub shutdown. | Pending |
| 3226 | checkbox | 0 | [ ] | daemon restart. | Pending |
| 3227 | checkbox | 0 | [ ] | BlueZ restart. | Pending |
| 3228 | checkbox | 0 | [ ] | NetworkManager restart. | Pending |
| 3229 | checkbox | 0 | [ ] | adapter reset. | Pending |
| 3230 | checkbox | 0 | [ ] | suspend/resume where applicable. | Pending |
| 3234 | acceptance | 0 | — | Expected behavior/results recorded; recoverable cases require no manual route/interface... | Pending |

### P16-005

Resource-use acceptance · `TODO.md:3236` · status line: none · consolidated row: Partial (line 539)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3238 | checkbox | 0 | [ ] | idle/active CPU. | Pending |
| 3239 | checkbox | 0 | [ ] | memory. | Pending |
| 3240 | checkbox | 0 | [ ] | scanning impact. | Pending |
| 3241 | checkbox | 0 | [ ] | sustained transfer impact. | Pending |
| 3245 | acceptance | 0 | — | Results are documented per test platform and hotspots tracked. | Pending |

### P16-006

Heterogeneous-node acceptance · `TODO.md:3247` · status line: none · consolidated row: Partial (line 540)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3249 | checkbox | 0 | [ ] | Build a BlueRoute network using at least two different Linux computer/Bluetooth-control... | Pending |
| 3250 | checkbox | 0 | [ ] | Verify capability exchange. | Pending |
| 3251 | checkbox | 0 | [ ] | Verify client/hub role selection respects differences. | Pending |
| 3252 | checkbox | 0 | [ ] | Verify normal traffic. | Pending |
| 3256 | acceptance | 0 | — | No Dell/Chromebook-specific assumption is required for interoperability. | Pending |

### P16-007

Client-only capability acceptance · `TODO.md:3258` · status line: none · consolidated row: Open (line 541)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3260 | checkbox | 0 | [ ] | Simulate or use a node unable/unwilling to act as NAP. | Pending |
| 3261 | checkbox | 0 | [ ] | Verify it can still join as PANU when supported. | Pending |
| 3262 | checkbox | 0 | [ ] | Verify topology never assigns prohibited role. | Pending |
| 3266 | acceptance | 0 | — | Partial capability is handled as policy, not whole-device rejection when participation... | Pending |

### P17-001

User guide · `TODO.md:3272` · status line: none · consolidated row: Partial (line 547)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3274 | checkbox | 0 | [x] | install (current Debian development-package path and release limitations documented). | Pending |
| 3275 | checkbox | 0 | [ ] | create/join/leave (host create/leave documented; production join and graphical workflow... | Pending |
| 3278 | checkbox | 0 | [x] | device status (available local-only CLI views and interpretation documented). | Pending |
| 3279 | checkbox | 0 | [x] | common recovery (read-only checks and safe escalation documented). | Pending |
| 3280 | checkbox | 0 | [x] | explain compatibility requirements without requiring PAN knowledge. | Pending |
| 3286 | acceptance | 0 | — | Guide does not imply Chromebook-specific product scope. | Pending |

### P17-002

Administrator/CLI guide · `TODO.md:3288` · status line: none · consolidated row: Partial (line 548)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3290 | checkbox | 0 | [x] | commands/JSON (current CLI commands and stable JSON mode are documented in `docs/ADMINI... | Pending |
| 3291 | checkbox | 0 | [x] | logs/diagnostics (systemd journal and available daemon/capability diagnostics are docum... | Pending |
| 3292 | checkbox | 0 | [ ] | topology diagnostics (not exposed yet). | Pending |
| 3295 | checkbox | 0 | [x] | local capabilities and their evidence sources are documented; remote capability exchang... | Pending |
| 3301 | acceptance | 0 | — | Admin can diagnose failed/unsupported link without source code. | Pending |
| 3303 | acceptance | 0 | — | The acceptance criterion remains open until live topology and detailed link diagnostics... | Pending |

### P17-003

Architecture documentation pass · `TODO.md:3305` · status line: none · consolidated row: Recheck (line 549)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3309 | checkbox | 0 | [x] | update `SPEC.md` to distinguish product goals from implemented and incomplete behavior. | Pending |
| 3310 | checkbox | 0 | [x] | include current implementation and target architecture diagrams. | Pending |
| 3311 | checkbox | 0 | [x] | add `docs/ADR-INDEX.md`. | Pending |
| 3312 | checkbox | 0 | [x] | document daemon/API/backend boundaries and current integration limits. | Pending |
| 3318 | acceptance | 0 | — | No known material architecture drift. | Pending |

### P17-004

Troubleshooting guide · `TODO.md:3320` · status line: none · consolidated row: Partial (line 550)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3324 | unboxed | 0 | — | Bluetooth disabled/missing; | Pending |
| 3325 | unboxed | 0 | — | adapter lacks required role/capability; | Pending |
| 3326 | unboxed | 0 | — | pairing failure; | Pending |
| 3327 | unboxed | 0 | — | BlueZ unavailable; | Pending |
| 3328 | unboxed | 0 | — | NetworkManager unavailable; | Pending |
| 3329 | unboxed | 0 | — | permission denied; | Pending |
| 3330 | unboxed | 0 | — | peer unreachable; | Pending |
| 3331 | unboxed | 0 | — | address conflict; | Pending |
| 3332 | unboxed | 0 | — | stale/reconnecting state; | Pending |
| 3333 | unboxed | 0 | — | routed peer unavailable; | Pending |
| 3335 | unboxed | 0 | — | driver/firmware quirks. | Pending |
| 3347 | acceptance | 0 | — | Common UI errors point to useful guidance. | Pending |

### P17-005

Define v1 support matrix · `TODO.md:3349` · status line: none · consolidated row: Partial (line 551)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3351 | checkbox | 0 | [ ] | tested Linux distributions. | Pending |
| 3352 | checkbox | 0 | [ ] | kernel baselines. | Pending |
| 3353 | checkbox | 0 | [ ] | BlueZ baselines. | Pending |
| 3354 | checkbox | 0 | [ ] | network backend/version. | Pending |
| 3355 | checkbox | 0 | [ ] | tested Bluetooth controllers and representative computer models. | Pending |
| 3356 | checkbox | 0 | [ ] | observed role/peer limitations. | Pending |
| 3357 | checkbox | 0 | [ ] | known quirks. | Pending |
| 3358 | checkbox | 0 | [ ] | distinguish tested from expected-compatible configurations. | Pending |
| 3362 | acceptance | 0 | — | Support is described by Linux/runtime/capability requirements, with model names used on... | Pending |

### P17-006

v1 release gate · `TODO.md:3364` · status line: none · consolidated row: Open (line 552)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3370 | checkbox | 0 | [ ] | CI green. | Pending |
| 3371 | checkbox | 0 | [ ] | physical acceptance green. | Pending |
| 3372 | checkbox | 0 | [ ] | heterogeneous-node acceptance green for broad portability claim. | Pending |
| 3373 | checkbox | 0 | [ ] | security review complete for enabled features. | Pending |
| 3374 | checkbox | 0 | [ ] | docs/support matrix current. | Pending |
| 3375 | checkbox | 0 | [ ] | package clean-install/upgrade/uninstall green. | Pending |
| 3376 | checkbox | 0 | [ ] | no Internet sharing unless P18 complete. | Pending |
| 3380 | acceptance | 0 | — | Release checklist records exact commit/build and tested platform identifiers. | Pending |

### P18-001

Implement external connectivity detector · `TODO.md:3388` · status line: none · consolidated row: Deferred (line 558)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3390 | checkbox | 0 | [ ] | distinguish link from verified Internet reachability. | Pending |
| 3391 | checkbox | 0 | [ ] | observe uplink changes. | Pending |
| 3392 | checkbox | 0 | [ ] | do not hard-code Wi-Fi as only uplink type. | Pending |
| 3396 | acceptance | 0 | — | Daemon can report external connectivity without offering it to peers. | Pending |

### P18-002

Implement gateway opt-in policy · `TODO.md:3398` · status line: none · consolidated row: Deferred (line 559)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3400 | checkbox | 0 | [ ] | share/do-not-share setting. | Pending |
| 3401 | checkbox | 0 | [ ] | default off. | Pending |
| 3402 | checkbox | 0 | [ ] | persist explicit preference. | Pending |
| 3403 | checkbox | 0 | [ ] | clear current state. | Pending |
| 3407 | acceptance | 0 | — | Having Internet never automatically enables sharing. | Pending |

### P18-003

Extend control plane with gateway advertisement · `TODO.md:3409` · status line: none · consolidated row: Deferred (line 560)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3411 | checkbox | 0 | [ ] | availability. | Pending |
| 3412 | checkbox | 0 | [ ] | willingness. | Pending |
| 3413 | checkbox | 0 | [ ] | metric/preference. | Pending |
| 3414 | checkbox | 0 | [ ] | freshness/withdrawal. | Pending |
| 3418 | acceptance | 0 | — | Advertisements are authenticated member messages. | Pending |

### P18-004

Implement gateway route selection · `TODO.md:3420` · status line: none · consolidated row: Deferred (line 561)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3422 | checkbox | 0 | [ ] | default-route candidates. | Pending |
| 3423 | checkbox | 0 | [ ] | path cost/preference. | Pending |
| 3424 | checkbox | 0 | [ ] | withdrawal/failure. | Pending |
| 3428 | acceptance | 0 | — | Core tests cover zero/one/multiple gateways. | Pending |

### P18-005

Implement IPv4 forwarding/NAT backend · `TODO.md:3430` · status line: none · consolidated row: Deferred (line 562)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3432 | checkbox | 0 | [ ] | choose NetworkManager shared mode or explicit nftables based on topology evidence. | Pending |
| 3433 | checkbox | 0 | [ ] | forwarding. | Pending |
| 3434 | checkbox | 0 | [ ] | NAT/masquerade. | Pending |
| 3435 | checkbox | 0 | [ ] | scoped firewall rules. | Pending |
| 3436 | checkbox | 0 | [ ] | cleanup. | Pending |
| 3440 | acceptance | 0 | — | Direct client reaches Internet through opted-in gateway. | Pending |
| 3441 | acceptance | 0 | — | Disable removes gateway-owned state. | Pending |

### P18-006

Implement DNS behavior · `TODO.md:3443` · status line: none · consolidated row: Deferred (line 563)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3445 | checkbox | 0 | [ ] | DNS source/forwarding. | Pending |
| 3446 | checkbox | 0 | [ ] | gateway change. | Pending |
| 3447 | checkbox | 0 | [ ] | stale DNS cleanup. | Pending |
| 3451 | acceptance | 0 | — | Client resolves names and uses gateway Internet. | Pending |

### P18-007

Prove routed-client Internet access · `TODO.md:3453` · status line: none · consolidated row: Deferred (line 564)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3459 | checkbox | 0 | [ ] | multi-hop default route. | Pending |
| 3460 | checkbox | 0 | [ ] | TCP/UDP/DNS. | Pending |
| 3461 | checkbox | 0 | [ ] | performance measurement. | Pending |
| 3465 | acceptance | 0 | — | Client not directly attached to gateway reaches Internet. | Pending |

### P18-008

Implement gateway failover · `TODO.md:3467` · status line: none · consolidated row: Deferred (line 565)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3469 | checkbox | 0 | [ ] | two approved gateways. | Pending |
| 3470 | checkbox | 0 | [ ] | preference. | Pending |
| 3471 | checkbox | 0 | [ ] | failure detection. | Pending |
| 3472 | checkbox | 0 | [ ] | withdrawal/re-route. | Pending |
| 3473 | checkbox | 0 | [ ] | loop prevention. | Pending |
| 3477 | acceptance | 0 | — | Physical test demonstrates bounded failover. | Pending |

### P18-009

Add desktop Internet Sharing UI · `TODO.md:3479` · status line: none · consolidated row: Deferred (line 566)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3481 | checkbox | 0 | [ ] | simple opt-in. | Pending |
| 3482 | checkbox | 0 | [ ] | explain shared connection. | Pending |
| 3483 | checkbox | 0 | [ ] | show provider on clients. | Pending |
| 3484 | checkbox | 0 | [ ] | unavailable/failover states. | Pending |
| 3485 | checkbox | 0 | [ ] | low-level details only in advanced view. | Pending |
| 3490 | acceptance | 0 | — | Non-technical user can enable/disable and understand state. | Pending |

### P18-010

Internet gateway security review · `TODO.md:3492` · status line: none · consolidated row: Deferred (line 567)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3494 | checkbox | 0 | [ ] | firewall exposure. | Pending |
| 3495 | checkbox | 0 | [ ] | malicious clients/gateways. | Pending |
| 3496 | checkbox | 0 | [ ] | DNS trust. | Pending |
| 3498 | checkbox | 0 | [ ] | route injection. | Pending |
| 3499 | checkbox | 0 | [ ] | accidental uplink exposure. | Pending |
| 3504 | acceptance | 0 | — | Threat model updated before production gateway release. | Pending |

### P19-001

IPv6/ULA support · `TODO.md:3510` · status line: none · consolidated row: Deferred (line 573)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3512 | checkbox | 0 | [ ] | per-network ULA prefix. | Pending |
| 3513 | checkbox | 0 | [ ] | per-segment prefixes. | Pending |
| 3514 | checkbox | 0 | [ ] | routed IPv6. | Pending |
| 3515 | checkbox | 0 | [ ] | evaluate IPv6 Internet gateway separately. | Pending |

### P19-002

Invitation code / QR enrollment · `TODO.md:3517` · status line: none · consolidated row: Deferred (line 574)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3519 | checkbox | 0 | [ ] | secure invitation representation. | Pending |
| 3520 | checkbox | 0 | [ ] | desktop QR workflow where possible. | Pending |
| 3521 | checkbox | 0 | [ ] | expiry/revocation. | Pending |

### P19-003

Topology visualization · `TODO.md:3523` · status line: none · consolidated row: Deferred (line 575)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3525 | checkbox | 0 | [ ] | advanced GUI graph. | Pending |
| 3526 | checkbox | 0 | [ ] | direct/routed links. | Pending |
| 3527 | checkbox | 0 | [ ] | health/path visualization. | Pending |

### P19-004

Battery-aware topology policy · `TODO.md:3529` · status line: none · consolidated row: Deferred (line 576)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3531 | checkbox | 0 | [ ] | AC/battery detection where available. | Pending |
| 3532 | checkbox | 0 | [ ] | prefer powered nodes when useful. | Pending |
| 3533 | checkbox | 0 | [ ] | anti-flap behavior. | Pending |

### P19-005

Implement/evaluate non-NetworkManager Linux backend · `TODO.md:3535` · status line: none · consolidated row: Deferred (line 577)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3537 | checkbox | 0 | [ ] | systemd-networkd or direct netlink option. | Pending |
| 3538 | checkbox | 0 | [ ] | implement behind P4 backend boundary. | Pending |
| 3539 | checkbox | 0 | [ ] | run common backend contract tests. | Pending |
| 3543 | acceptance | 0 | — | Core/topology/front ends require no changes for alternate backend. | Pending |

### P19-006

Additional Linux distribution support · `TODO.md:3545` · status line: none · consolidated row: Deferred (line 578)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3547 | checkbox | 0 | [ ] | define support criteria. | Pending |
| 3548 | checkbox | 0 | [ ] | packaging/service integration. | Pending |
| 3549 | checkbox | 0 | [ ] | run capability and network acceptance matrix. | Pending |

### P19-007

Remote management API · `TODO.md:3551` · status line: none · consolidated row: Deferred (line 579)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3553 | checkbox | 0 | [ ] | only with concrete use case. | Pending |
| 3554 | checkbox | 0 | [ ] | independent authentication/security design. | Pending |
| 3555 | checkbox | 0 | [ ] | never expose local privileged D-Bus directly over network. | Pending |

### P19-008

Multiple Bluetooth adapter policy · `TODO.md:3557` · status line: none · consolidated row: Deferred (line 580)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3559 | checkbox | 0 | [ ] | enumerate multiple local adapters. | Pending |
| 3560 | checkbox | 0 | [ ] | choose/prefer adapter by capability/policy. | Pending |
| 3561 | checkbox | 0 | [ ] | evaluate whether multiple radios may be used concurrently. | Pending |

### P19-009

Hardware capability database/cache · `TODO.md:3563` · status line: none · consolidated row: Deferred (line 581)

| Line | Kind | Depth | Source state | Text | Verdict |
| --- | --- | --- | --- | --- | --- |
| 3565 | checkbox | 0 | [ ] | Evaluate whether measured local capabilities should be cached. | Pending |
| 3566 | checkbox | 0 | [ ] | Never substitute model-name lookup for runtime validation where validation is possible. | Pending |
| 3567 | checkbox | 0 | [ ] | Version/invalidate cached evidence when kernel/firmware/BlueZ changes. | Pending |

