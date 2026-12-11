# CR-QUALIFY Part B evidence — 2026-12-11 (B1 host teardown)

**Result:** B1's first half, host teardown with a live PANU client attached outside BlueRoute,
**FAILED** on the first run (`fc93e98`): removal left the client connected (RIG-02). After the fix
in `25f9f0f`, the rerun **PASSED** every check of that half. B1's second
half (a BlueRoute-joined client, `experimental-join` on both machines) and B2 were **not run**, so
CR-QUALIFY-06..08 stay open. Two further defects seen on the rig, RIG-01 and RIG-03, were fixed
the same day and verified on the rig (see the end of this record).

Procedure: [CR-QUALIFY-PROCEDURE.md](CR-QUALIFY-PROCEDURE.md), Part B. Host names and Bluetooth
addresses are replaced with roles below; NetworkIds are kept.

## Environment

| | Host (H) | Client (C) |
| --- | --- | --- |
| Role | NAP host; package installed and removed here | PANU client, attached outside BlueRoute |
| OS | Debian 13 (trixie) | Debian 13 (trixie) |
| Kernel | 6.12.69+deb13-amd64 | 6.12.118+deb13-amd64 |
| systemd | 257.9-1~deb13u1 | 257.13-1~deb13u1 |
| BlueZ | 5.82-1.1 | 5.82-1.1 |
| NetworkManager | 1.52.1-1 | 1.52.1-1 |
| Controller | Intel USB `8087:0a2a`, `btusb`, firmware `ibt-hw-37.8.10-fw-22.50.19.14.f`, patch 0x43 | Intel AX200 USB `8087:0029`, `btusb` |
| Other Bluetooth state | none paired before the run | two paired, trusted devices; one connected and streaming audio throughout |
| Other networking | Wi-Fi (default route), wired link to C | Wi-Fi, two wired links (one to H), Docker bridges |

The two machines reach each other over a dedicated wired link used only for control (SSH). Wi-Fi
and wired links stayed up throughout; the checked traffic used only `bnep0`, with no default route
on it. C's adapter had to be re-initialized before the run (`modprobe -r btusb && modprobe btusb`):
it was present but unresponsive (`hci0` down, address 00:00:00:00:00:00).

Setup outside BlueRoute, identical for both runs:

- pairing with the project's probes: `bluez_pair_accept` on H, `bluez_pair_probe` on C; H then
  marked C trusted (`Device1.Trusted`), as in the P6-001 hardware evidence;
- the PANU link with `bluez_panu_probe` on C (hold 900 s), a temporary test address on C's
  `bnep0` (`ip addr add …/24 dev bnep0`), and ping from C to the host's bridge address;
- snapshots with `qa-snapshot.sh` (procedure A1 helper) on H and a read-only inventory on both
  (adapter, devices with Paired/Trusted/Connected, advertising instances, NetworkManager profiles,
  links, addresses, routes, rules, forwarding).

## Run 1 — `fc93e98` (Part A kit package, sha256 `989a3ec3…f912`): FAILED

Network `94bd7e058218b67459be7595c9d2d28c`, bridge `brb-94bd7e05`, 10.201.5.1/24.

| Check | Result | Observation |
| --- | --- | --- |
| Traffic over the bridge before removal | pass | 5/5 pings, rtt avg 37.7 ms |
| Removal succeeds | pass | `"outcome":"succeeded"`, 1 network, 0 remaining, exit 0 |
| NAP registration and advertisement gone | pass | advertising instances 1 → 0 |
| Host's owned profile, bridge and address gone | pass | only BlueRoute-owned entries left the snapshot |
| **Client's PANU link drops** | **FAIL** | H kept its session interface up, now unbridged; C kept `bnep0` up, pings unanswered, until C disconnected over a minute later |
| Pairings, trusted devices, other state unchanged | pass | H: only owned entries changed. C: only a Docker network went away, from a GitHub Actions runner job ending at that moment (Docker event log) |

### RIG-02: BlueZ 5.82 never disconnects a NAP's clients

`bnep_setup()` in BlueZ 5.82 `profiles/network/server.c` passes each accepted session to the
kernel (`bnep_server_add`) and then sets `na->setup = NULL` without adding it to `ns->sessions`.
So `server_remove_sessions()`, which runs when the NAP is unregistered or its owner leaves the bus,
has nothing to disconnect. The `session_free` that would close BlueZ's handle on the session's
L2CAP channel never runs either. Confirmed on the rig:

- stopping the daemon (the NAP's owner) left the session up; a new connect then failed in BlueZ
  with `Server error, bridge not initialized` (the NAP was gone) yet still produced an unbridged
  BNEP interface on H;
- ending the session in the kernel (`BNEPCONNDEL`) removed it from H's bridge and from H's kernel
  list, but C stayed connected: BlueZ's leaked handle keeps the channel open;
- `Device1.Disconnect` on H for C's device dropped the link on both sides.

The CR-F5 design assumed the NAP registration going away was the whole teardown. It is not.

**Fix (decision B, 2026-12-11):** a host disconnects its own clients. The kernel's BNEP control
socket (`BNEPGETCONNLIST`) names each session's interface and peer exactly; only NAP sessions
(role 0x1116) on a port of the network's own bridge are ended (`BNEPCONNDEL`), and each such peer
is then disconnected through BlueZ (`Device1.Disconnect`) and observed disconnected. This runs
after the NAP is unregistered and before the bridge is removed, in live host leave, in host leave
after a restart, and in package removal. A failure keeps the bridge as proof and fails the leave or
removal. The two `ioctl` calls are the workspace's only `unsafe` code
(`crates/blueroute-linux/src/bnep.rs`; CI checks this). `Device1.Disconnect` drops every profile of
that client device: BlueZ has no per-session disconnect for NAP clients.

## Run 2 — `25f9f0f` (package built from its tree, sha256 `fa9f6aba…811c`): PASSED

H was purged first and matched its pre-test snapshot exactly (profiles, addresses, routes, rules,
links). Network `288efec8719ba5928ffcbf5597fed737`, bridge `brb-288efec8`, 10.201.200.1/24. Before
removal, H's kernel listed one NAP session (role 0x1116) on `brb-288efec8`'s only port.

| Check | Result | Observation |
| --- | --- | --- |
| Traffic over the bridge before removal | pass | 5/5 pings, rtt avg 42.6 ms |
| Removal succeeds | pass | `"outcome":"succeeded"`, 1 network, 0 remaining, exit 0, in about 10 s |
| NAP registration and advertisement gone | pass | advertising instances 1 → 0 |
| Host's owned profile, bridge and address gone | pass | H's profiles, addresses, routes, rules and links equal the pre-install snapshot |
| Client's PANU link drops | pass | within the removal: H lists no BNEP session and its session interface is gone; C's `bnep0` is gone and C's device for H reports `Connected` false |
| Pairings, trusted devices, other state unchanged | pass | both sides still paired and trusted; C's audio device stayed connected; the only other differences are the dropped link itself |

`bluetoothd` on H logged `No matching connection for device` once during removal; the device was
disconnected regardless.

**Host leave with the daemon running (same candidate).** Reinstalling restored network
`288efec8…` from the kept state (a second `network create` was refused, as expected). With C
attached again (one NAP session on the bridge's only port), `blueroute network leave` on H took
3 s; afterwards H listed no BNEP session, the bridge and session interface were gone, advertising
instances were 0, C's `bnep0` was gone, and C's audio device stayed connected.

## Not run

- B1 with a BlueRoute-joined client (`experimental-join` on both machines), including removal on
  the client with `bluetooth.service` stopped and started.
- B2: adapter recovery without restart, and the connected desktop and TUI.
- Other adapters, distributions or BlueZ versions. These results hold for this pair only.

## Other defects seen on the rig (fixed)

- **RIG-01: a host with no clients reports Degraded and its listener cycles.** With no client
  attached (the bridge has no carrier), H's journal shows `BlueRoute NAP listener retired:
  InvalidState` and `host_runtime_check` failing with `InvalidState` every 15 s, and health
  alternates between Degraded and Healthy. It settles to Healthy once a client attaches.
- **RIG-03: restarting the daemon while hosting fails to restore the host.** After
  `systemctl stop` and `start` with the bridge still present, startup reconciliation failed with
  `AddressConflict`; the host stayed Degraded, the NAP was not registered (BlueZ refused clients
  with `bridge not initialized`) and the listener bind was denied repeatedly, until the network was
  left and created again.

**RIG-01 cause and fix.** The host runtime serializes every operation on one transition guard,
and a contended guard failed at once with `InvalidState`. While idle, the control listener observes
its endpoint every 250 ms, so the 15-second health check (which reasserts the host under the same
guard) regularly met it: the check failed (Degraded) or the listener's observation failed (retired).
With a client attached the listener spends its time in session work and they rarely met. Host
operations now wait up to 10 s for the guard instead.

**RIG-03 cause and fix.** On start, the conflict check exempts the host's own owned address, but
NetworkManager reports the bridge's address (10.201.x.1/24) and its subnet route (10.201.x.0/24).
Only the exact address was exempt, so the route counted as a foreign use of the segment. The unit
test used a `.0` address, which hid this. Both entries for the owned bridge's own segment are now
exempt; anything else on the bridge, and the segment on any other interface, still conflicts.

**Verified on the rig with the fixed build (package sha256 `4573dbe7…92d6`):**

- an idle host (no client) stayed Healthy for 150 s, with no listener retirement and no failed
  host check in the journal;
- `systemctl restart blueroute` while hosting with no client: no `AddressConflict`, Healthy within
  20 s, advertising instances 1, the control listener bound on the host address, and a client
  then connected and was bridged in;
- restart with that client attached: Healthy, the client's session stayed on the bridge, no
  retirement or failed check over the next 40 s; `network leave` then disconnected it.
