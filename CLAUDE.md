# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Rust workspace (edition 2024, toolchain pinned to 1.95.0). Only the desktop frontend in `apps/desktop` uses Node (pinned: Node 26.13.0, npm 11.20.0; always `npm ci`). Building the workspace needs the GTK/WebKit dev libraries listed in `docs/DEVELOPMENT.md`. Python 3 is used only for `scripts/test_p6_006_*.py`.

## Required checks (CI runs all of these with `--locked`)

```
cargo fmt --all -- --check        # fix with: cargo fmt --all
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p blueroute-daemon --all-targets --features experimental-join --locked -- -D warnings
cargo test -p blueroute-daemon --features experimental-join --locked
```

`cargo test --workspace` includes `tools/doc-check`, which fails on broken doc links or anchors,
uneven Markdown tables and inconsistent task registers, and when an `#[ignore]` test has no CI
line running it (or a CI `--ignored` line selects nothing); `cargo run -p blueroute-doc-check
--locked` lists every finding (CCR-R3-06, CCF-INTEGRATION-04). A new ignored test needs its CI
line in `.github/workflows/ci.yml` and its entry below.

Integration tests are `#[ignore]` and need a private bus. Run each as:

```
dbus-run-session -- cargo test -p <pkg> --test <file> --locked -- --ignored --exact <name>
```

- `-p blueroute-daemon --test dbus_service dbus_service_round_trip_and_event`
- `-p blueroute-daemon --test authorization authorization_is_read_only_by_default_and_polkit_gates_mutations`
- `-p blueroute-client --test dbus_client client_queries_events_reconnects_and_fails_closed_on_incompatibility`
- `-p blueroute --test cli_exit_contract cli_exit_statuses_propagate_typed_broker_failures`
- `-p blueroute-desktop --test bridge_end_to_end desktop_bridge_end_to_end_over_a_private_bus`
- `-p blueroute-client --test owner_race`, `--test event_owner_race`, `--test ownership_period`, `--test queue_saturation`, `--test reconnect_deadline`, `--test owner_watch` and `--test watcher` (all their tests: run with `-- --ignored`, no `--exact`)
- `-p blueroute-daemon --test state_events` and `--test publisher_progress` (all their tests: run with `-- --ignored`, no `--exact`)
- `-p blueroute-desktop --test watch_integration` and `--test watch_handover` (all their tests: `-- --ignored`; each re-runs its own test binary with `DBUS_SYSTEM_BUS_ADDRESS` set to the private bus) and `-p blueroute-tui` with `-- --ignored tui_watcher`
- `-p blueroute-linux --test networkmanager_backend` (all its tests: `-- --ignored`; re-runs its own binary with `DBUS_SYSTEM_BUS_ADDRESS` set to the private bus and drives the real `NetworkManagerBackend` against a fake NetworkManager)
- `-p blueroute-linux --test sleep_watch` (all its tests: `-- --ignored`; a stand-in logind on the private session bus)
- `-p blueroute-linux --test nm_changes` (all its tests: `-- --ignored`; a stand-in NetworkManager on the private session bus)
- `-p blueroute-linux --test bluez_link_changes` (all its tests: `-- --ignored`; a stand-in BlueZ on the private session bus)
- `-p blueroute-linux --test host_changes` (all its tests: `-- --ignored`; stand-in BlueZ and NetworkManager on the private session bus)
- `-p blueroute-linux --test advertisement_lifecycle` (all its tests: `-- --ignored`; re-runs its own binary with `DBUS_SYSTEM_BUS_ADDRESS` set to the private bus and drives the real `BluezBackend` advertisement lifecycle against a stand-in BlueZ, C-01)
- `-p blueroute-linux --lib` with `-- --ignored --exact pan::tests::removed_adapter_bus::a_nap_on_a_removed_adapter_is_forgotten_without_asking_bluez` (a stand-in BlueZ on the private session bus; stopping the NAP on an adapter BlueZ no longer lists clears BlueRoute's record without asking BlueZ, P13-004)
- `-p blueroute-daemon --lib` with `-- --ignored --exact single_star::repair_bus_tests::repair_entry_point_recovers_the_advertisement_over_a_private_bus` (re-runs its own binary with `DBUS_SYSTEM_BUS_ADDRESS` set to the private bus; the daemon's running-host repair drives the real `BluezBackend` against a stand-in BlueZ, C-01)
- `-p blueroute-daemon --lib` with `-- --ignored --exact topology_actuator::host_bus_tests::the_host_actuator_releases_a_moved_client_over_a_private_bus` (re-runs its own binary with `DBUS_SYSTEM_BUS_ADDRESS` set to the private bus; the running host's topology actuator, from an adopted plan over real signed records, releases a moved client through the real `LinuxRadioLinks` and `BluezBackend` against a stand-in BlueZ and a stand-in kernel BNEP table, and its admission refuses that client afterwards; P9-004 T6d3e)
- `-p blueroute-daemon --lib` with `-- --ignored --exact host_orphans::bus_tests::a_replaced_bridge_frees_its_orphaned_clients_over_a_private_bus` (re-runs its own binary with `DBUS_SYSTEM_BUS_ADDRESS` set to the private bus; a host whose bridge was replaced ends the orphaned sessions of its recorded clients through the real `BluezBackend` against a stand-in BlueZ and a stand-in kernel BNEP table that knows each session's bridge: BlueZ drops the device first, a client bridged again is left alone; P9-004 RIG-36 part 3)
- `-p blueroute-daemon --lib` with `-- --ignored --exact join_network::refused_join_bus_tests::a_refused_join_does_not_block_the_next_over_a_private_bus` (re-runs its own binary with `DBUS_SYSTEM_BUS_ADDRESS` set to the private bus; the real join coordinator and `LinuxJoinRuntime` drive the real BlueZ and NetworkManager backends against stand-ins that answer like the rig's BlueZ, P6-011)
- `-p blueroute-daemon --lib` with `-- --ignored --exact closure_tests::failed_and_committed_host_leaves_reach_front_ends_over_dbus_as_the_client_sees_them` (a stand-in PolicyKit and the real service on the private session bus, with a real client session on loopback; C-02)
- `-p blueroute-daemon --lib` with `-- --ignored --exact closure_tests::ccf_integration_early_and_late_leave_faults_over_dbus_into_a_real_client` (a stand-in PolicyKit and the real service, transaction, file stores with injected faults and control worker on the private session bus, with a real client session; the early preparation, guard, unresolved and unconfirmed outcomes and the later teardown and final-save failures, finished by the production tick; CCF-INTEGRATION-01)
- `unshare --user --map-root-user --net cargo test -p blueroute-linux --test isolated_routes --locked -- --ignored` (all its tests; the route writer, MACVLAN attachments and forwarding inside a private user and network namespace, P9-004 T7b)
- `-p blueroute-linux --test networkmanager_carrier` (all its tests: `-- --ignored`; re-runs its own binary under `unshare --user --map-root-user --net` and `dbus-run-session`, migrating an owned PANU profile to a carrier without an IPv4 lease against a fake NetworkManager, P9-004 T7c)
- `-p blueroute-daemon --features experimental-join --lib` with `-- --ignored --exact topology_route_worker::tests::the_route_owner_serves_control_and_releases_attachments_on_stop` (re-runs its own binary under `unshare --user --map-root-user --net`; the route owner binds and dials control sockets on an attachment and releases it on stop, P9-004 T7c)
- `-p blueroute-daemon --features experimental-join --lib` with `-- --ignored --exact routes_namespace_tests::<name>` for each of `both_ends_attach_dial_and_leave_through_their_owners_in_real_namespaces`, `a_killed_daemon_leaves_no_address_behind_and_a_restart_attaches_again`, `a_replaced_carrier_is_not_a_live_attachment_and_is_rebuilt_not_refused`, `an_idle_host_stays_live_and_keeps_its_listener_until_a_client_arrives` and `a_host_whose_bridge_was_replaced_still_hears_its_client` (each re-runs its own binary under `unshare --user --map-root-user --net`; routes mode over the real route workers, started and stopped through `RoutesMode`, with a bridge and veth pairs as stand-in carriers: a host and a client attach, dial and leave, a killed daemon leaves no address and a restart attaches again, a replaced carrier is rebuilt instead of refused, and a host with no client, whose bridge has no carrier, stays live and keeps its listener, and a host whose bridge was replaced retires its deaf listener and binds a new one, P9-004 T7c slice 5 and T7d)
- `-p blueroute-daemon --features experimental-join --lib` with `-- --ignored --exact two_hub_namespace_tests::a_client_of_a_member_hub_reaches_the_host_across_the_hub_until_the_router_approval_is_withdrawn` (re-runs its own binary under `unshare --user --map-root-user --net` with `BLUEROUTE_TOPOLOGY_RECORDS=1` and `BLUEROUTE_TOPOLOGY_ACT=1`; three nodes, each with its own real route worker and namespace and the others' signed topology records: a host, a member hub that is a client of the host and the hub of its own segment, and a client of the hub; the real worker tick plans and applies the routes and the hub's forwarding, a client connects to a listener in the host's namespace across the hub, and withdrawing the hub's router approval removes the routes and the forwarding, P9-004 T7d)

Desktop frontend checks (run in `apps/desktop`, also in CI): `npm run format:check`, `npm run lint`, `npm run typecheck`, `npm test`, `npm run build`.

Max line width is 100. The workspace denies `unsafe_code`; the only exception is the two BNEP
`ioctl` calls in `crates/blueroute-linux/src/bnep.rs` (RIG-02), each with `#[allow(unsafe_code)]`
and a `SAFETY` comment. Do not add others. `dbg!` is denied. Warnings fail CI.

## Architecture rules

- `apps/*` (daemon, cli, tui, desktop) are front ends. They must contain no Bluetooth or routing logic and go through the daemon API (`org.blueroute.Service1` on the system D-Bus) via `blueroute-client`.
- Hardware-specific code stays behind the capability and Linux adapter boundaries in `crates/blueroute-linux`. Domain logic goes in `blueroute-core`, shared types in `blueroute-protocol`.
- Changing an invariant requires updating `docs/SPEC.md` first or in the same change.
- Production code never shells out (no `nmcli`/`bluetoothctl`); see `docs/P14-005-SHELL-FREE-AUDIT.md`.
- Never touch foreign routes, devices, IPs or state. Cleanup is limited to resources carrying BlueRoute ownership metadata (NetworkManager `user.data`, scoped by NetworkId).
- Internet sharing (P18) stays off for v1.

## Fail-closed security model

- Production JoinNetwork stays blocked until the maintainer opens it. Authenticated P7 transport is
  built; hardware coverage beyond one rig pair is not (see `docs/SPEC.md`).
- Advertisements, MAC/IP claims, display names and trust-only approvals are NOT authenticated membership.
- Authorization binds to NetworkId, NodeId, an independently confirmed SPKI SHA-256, a TLS 1.3 peer-key proof, an exporter-bound Hello, and current durable approval.
- The desktop bridge is read-only except `create_network`, `leave_network`, `retry_client_reconnect` and `set_device_name` (the only Tauri mutations; the daemon still enforces PolicyKit), plus `export_support_bundle`, which takes no arguments and writes one new private file in Downloads at a path the bridge chooses: unknown stays unknown, the platform check treats "unknown" as unsupported, Join is disabled, and internet sharing is hidden.

## Testing

- Deterministic tests must run without Bluetooth hardware. Physical behavior needs separate hardware evidence (`docs/HARDWARE_ACCEPTANCE_BACKLOG.md`). Never generalize one adapter's result to others.
- Use the platform terms Supported / Tested / Experimental / Unsupported (defined in `CONTRIBUTING.md`) consistently.

## Tasks, commits and docs

- `docs/TODO.md` is the authoritative backlog (task IDs like P12-004). `docs/SPEC.md` holds the architecture.
- Do not tick a TODO checkbox until its acceptance criteria are met. Keep "SOFTWARE COMPLETE / HARDWARE DEFERRED" distinct from full COMPLETE. Older status paragraphs may be stale, so prefer the code and later dated evidence.
- Commits use Conventional Commits with a task scope (`feat(desktop): ...`, `docs(P12): ...`) and reference the task ID.
- Workflow: commit directly to master, then verify CI on the exact pushed head. Run `cargo fmt --all` before committing.
