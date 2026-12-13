# CR-F5: Removal Cleanup Design

Status: accepted (2026-11-13); **revised 2026-11-13 by FU-04** (see "Joined-client networks"): the original skip-and-succeed rule for an unobservable PANU link conflicted with CLEAN-5 and is withdrawn. Requirements: CLEAN-1–CLEAN-7 in
[CODE_REVIEW_REMEDIATION_SPEC.md](CODE_REVIEW_REMEDIATION_SPEC.md). This records CR-F5-01.

## What can remain after the service stops

| Resource | Created by | After `systemctl stop blueroute` |
| --- | --- | --- |
| BlueZ NAP registration (`NetworkServer1.Register`) | host start | Gone: BlueZ unregisters it when the daemon's D-Bus connection closes. |
| BlueZ advertisement | host start | Gone, for the same reason. |
| A client's NAP session, accepted by the host's NAP | client connect | **Remains** (RIG-02, observed on BlueZ 5.82): BlueZ never records the sessions it accepts, so unregistering the NAP disconnects nobody. Cleanup finds each session bridged into the network's owned bridge through the kernel (`BNEPGETCONNLIST`), disconnects each of those devices through BlueZ while `bluetoothd` runs, then ends the kernel sessions (`BNEPCONNDEL`) of the clients BlueZ dropped, and only then removes the address and the bridge. Every client is tried even when one fails, and a client that left by itself meanwhile counts as gone. If any client stays connected, its session is kept and so are the address and the bridge, so a retry can still prove that client is ours (review fixes, 2026-12-11). |
| PANU link of a joined client, made by NetworkManager from an owned Bluetooth profile (RIG-05) | join/reconnect | **Remains** while `bluetoothd` runs: NetworkManager, not the daemon, holds it. Cleanup disconnects a live PANU link it can prove is ours (its interface carries this network's owned address), then deletes the owned PANU profile last. |
| NetworkManager bridge profile and interface | host start | **Remains**, with BlueRoute ownership metadata (`user.data`, full NetworkId). |
| NetworkManager-owned IPv4 address | host start, join | **Remains**, carrying the NetworkId owner. |
| IP forwarding | nothing | The daemon never enables forwarding (routing is not implemented; P18 stays off). Cleanup must not touch forwarding. No lease exists to release. |
| Routes, NAT, firewall | nothing | Never created; cleanup adds no such behavior (CLEAN-3). |

So the stopped-service cleanup is NetworkManager state plus, for a host, the clients still
connected through its bridge, and for a joined client, a PANU link that must be observed: proven
ours and disconnected, or observed absent. A host's clients are proven its own by the kernel: only
a NAP session whose interface is a port of the owned bridge is touched. Disconnecting through BlueZ
drops every profile of that client device, because BlueZ has no per-session disconnect for NAP
clients; ending the kernel session alone leaves the client attached, because BlueZ also keeps its
own handle on the session's channel.

**Maintainer decision (2026-12-12, BR-02):** this whole-device disconnect is accepted behavior.
When a host leaves (or its package is removed), each computer connected to its network loses its
entire Bluetooth connection to the host, including any other profile between those two devices.
Nothing else is affected: only peers whose NAP session the kernel shows on a port of the owned
bridge are disconnected, after the bridge is re-observed as this network's own (BR-02), and other
devices and the peers' links to other devices are untouched.

## Entry point (CLEAN-1, CLEAN-7)

`/usr/libexec/blueroute/blueroute-daemon --remove-owned-networking`: a fixed maintenance mode of
the daemon binary, using the same typed adapters and ownership code as leave. It takes no other
argument, runs no external program, and refuses unless it runs as root (checked through the owner
of `/proc/self`, without `unsafe`). The state directory is the daemon's (`BLUEROUTE_STATE_DIR` or
`/var/lib/blueroute`). It is not on the D-Bus API, so no front end gains a privilege.

## Writer quiescence (CLEAN-2)

- The daemon holds an exclusive advisory lock on `<state>/daemon.lock` for its whole life and
  refuses to start when it cannot take it.
- Cleanup takes the same lock without waiting. If a daemon still holds it, cleanup fails ("stop
  blueroute.service first") and changes nothing.
- Before touching anything, cleanup writes `<state>/removal-pending`. A daemon refuses to start
  while it exists, so nothing (manual start, reconnect, startup restoration, control worker) can
  recreate networking during or after cleanup. `postinst` deletes the marker on `configure`
  (reinstall, upgrade) and on `abort-remove`/`abort-deconfigure`, then starts the service.

## Scope (CLEAN-2, CLEAN-3)

- Known networks: every NetworkId in this installation's membership registry, plus the client
  record's network. For each, remove NetworkManager addresses and profiles whose ownership is
  that exact NetworkId (`leave_observed`), disconnecting first a live PANU link to the recorded
  host device when it runs on an interface carrying that ownership.
- Resources carrying BlueRoute ownership for a NetworkId this installation does not know (another
  installation, a purged one): preserved and reported as unresolved. They do not fail removal,
  because they are not this installation's.
- Anything without BlueRoute ownership metadata is never touched.

### Classification (LC-CLEANUP, SCOPE-1..3)

Every known network is classified from its persisted membership and the client record before
anything is removed (`removal_scope`, `ScopeClass`). The membership store accepts exactly four
combinations; a client record never overrides a known role. The host's closing record
(`closing-host`, beside the membership file; C-02) is read too, and resolves only the network it
names. So is the leave's preparation record in the same directory (`leave-prepared-v1`, CCR-R1),
which also resolves only the network it names. Removal never edits either record or the
membership, so a failed removal keeps all of them for the daemon that `postinst abort-remove` or
a reinstall starts.

| Persisted membership | Client record | Class | Cleanup |
| --- | --- | --- | --- |
| `member`/`host` | Absent, or a stale record | `Host` | Host-only cleanup (NetworkManager only) |
| `member`/`client` | With or without a host hint | `Client` | Joined-client rules below |
| `member`/`none`, named by the closing record | Present or absent (no hint taken) | `ClosingHost` | A committed host leave whose cleanup did not finish: host-only cleanup, as for `Host` (maintainer decision 2026-12-12) |
| `member`/`none`, named only by the preparation record | Present or absent (no hint taken) | `PreparedHost` | A host leave interrupted after its guard and before its commit: the preparation proves the host and the package is going, so host-only cleanup, as for `Host` (CCR-R1-06) |
| `member`/`none`, named by neither | Present or absent | `UnknownRole` | Untouched; `unresolved_roles`; cleanup fails |
| `not-member`/`none` | Absent, or a stale record | `CompletedLeave` | Host-only cleanup; a stale record adds no client obligation |
| No membership row | Record names the network | `OrphanClientRecord` | Untouched; `unresolved_roles`; cleanup fails |
| Unreadable, invalid or unsupported store, closing record or preparation record | Any | — | Cleanup fails before anything is removed |

An unresolved role is not proven-absent client work, even when no owned NetworkManager state
is left and even with Bluetooth up: a host hint alone never resolves it and never authorizes a
disconnect. Its owned profile and address, membership and client record all stay, and other
networks are still cleaned. Each run re-reads the stores. No daemon path assigns a role
to such a network, so in practice the only way forward is the manual administrator recovery
([ADMINISTRATOR.md](ADMINISTRATOR.md#removal-with-an-unresolved-role)). That recovery
establishes the facts (no PAN link, owned state removed) before it removes the records: the
network's membership lines and the client record if it names the same NetworkId. Removing only
the membership turns a matching record into an OrphanClientRecord, which is unresolved in its
own right, so both go together (QR-RECOVERY, RLC-02). A record naming another network is that
network's and stays. Bluetooth becoming available proves nothing about the role. The current daemon writes
`member`/`none` only during a host leave (CCR-R1), beside a preparation or closing record that
names the network, which makes it `PreparedHost` or `ClosingHost`. A completed leave stores
`not-member`/`none`. Without such a record, `member`/`none` comes only from damaged, hand-edited
or otherwise unexpected state.

### After a downgrade (CCF-INTEGRATION-02, 2026-12-13)

An older package's removal program classifies today's records by its own rules. Both earlier
removal programs, `af56171` (before C-02) and `b5d7b41` (C-02), are checked against every durable
state in `closure_tests::ccf_integration_older_removal_against_every_durable_state`:
- None of them cleans a `client` network as a host, or cleans a `member`/`none` network as a host
  without a record proving it hosted that network.
- A host leave interrupted before its commit (`member`/`none` named only by a preparation) is
  refused by both: cleanup fails and touches nothing.
- A committed host leave whose cleanup is pending is refused by the pre-C-02 program, which
  cannot read the closing record, and cleaned as a host by the C-02 one.

A refusal is safe but blocks the older package's removal. Reinstalling the current package lets
its daemon finish or undo the leave, after which removal succeeds. Alternatively, the manual
unknown-role recovery in [ADMINISTRATOR.md](ADMINISTRATOR.md) applies. This is a simulated
classification, not an installed downgrade; see the CCF-INTEGRATION-02 journal for its limits.

### Joined-client networks (FU-04, REMOVE-1..3)

A network is a joined-client network when its persisted membership role is `client`; the client
record only supplies the recorded host device (a record left behind by a leave is ignored).
Bluetooth being unreachable is not evidence that its PANU link is gone, so:

- With Bluetooth up and the host device recorded, the link to that device is disconnected only
  when it runs on an interface carrying this network's ownership, and then observed again; the
  owned address and profile (the proof) are removed only after it is observed gone. A link that
  is already absent counts as gone. A link to another device, or one on an interface without this
  network's ownership, is never touched.
- "No link observed" counts only when BlueZ has the recorded host device object; a missing
  object (no adapter, a stale or renumbered path) is inconclusive.
- Otherwise (Bluetooth unreachable, no recorded host device, or BlueZ without that device) the
  network is left completely untouched, counted as `unresolved_client_links`, and cleanup fails. A retry with Bluetooth
  back finds the proof still in place.
- Host networks never need Bluetooth.

No new durable cleanup record exists: the NetworkManager ownership metadata stays the proof
(maintainer decision, 2026-11-13).
- An unreadable membership registry fails cleanup: ownership cannot be proven.

## Order, bounds and failure (CLEAN-4, CLEAN-5)

1. Root check, lock, marker.
2. Load the registry and client record.
3. Connect NetworkManager (required when any network is known; with none known there is nothing
   this installation can own, so cleanup succeeds without it). Connect BlueZ best effort; without
   it, host networks are still cleaned and joined-client networks are left unresolved.
4. Per known network: PANU first (while the owned profile still proves it, then observed gone),
   then addresses, then profiles. One network's failure does not stop the others.
5. Reobserve. Success only if no address or profile owned by a known network remains, no step
   failed, no joined-client link is unresolved, and no network's role is unresolved.
6. The whole run is bounded by 60 seconds; a timeout is a failure.

Logs are JSON lines with categories, counts and coarse failure classes only. Exit status 0 is
success, 1 is failure (resources remain, a client link or a role is unresolved, a backend was unreachable, timeout, a
running daemon),
2 is a refused invocation. A retry reobserves and resumes; every step is idempotent. Membership is
never cleared to hide a failure.

## Debian behavior (CLEAN-6)

| Script, action | Behavior |
| --- | --- |
| `prerm remove`, `prerm deconfigure` | Stop the service, then run the cleanup. A cleanup failure fails `prerm`, so dpkg keeps the package installed and runs `postinst abort-remove` (or `abort-deconfigure`). |
| `postinst abort-remove`, `abort-deconfigure` | Delete the marker, start the service again. |
| `prerm upgrade`, `failed-upgrade` | Nothing: the service keeps running and `postinst configure` restarts it on the new binary. Networking is not torn down for an upgrade. |
| `postinst configure` | Delete the marker; unmask; enable on a first install or if the unit was enabled before, otherwise keep the administrator's disable (as debhelper does); reload systemd; start (fresh) or restart (upgrade). |
| `postrm remove` | Mask the unit, keeping its enablement for a reinstall (QA-A-01: disabling here left a reinstalled service disabled and stopped); reload systemd. Durable state stays. |
| `postrm purge` | Delete `/var/lib/blueroute`, then forget and unmask the unit (`deb-systemd-helper purge`, `unmask`). Purge of an installed package runs `prerm remove` first, and purge of a removed package follows a successful remove, so the state is deleted only after cleanup succeeded. |

Forced removal or manual administrator intervention after a failed cleanup is outside the success
guarantee. Physical qualification (no active networking after uninstall on real hardware) is
CR-QUALIFY.
