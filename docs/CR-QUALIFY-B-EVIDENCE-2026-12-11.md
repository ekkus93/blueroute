# CR-QUALIFY Part B evidence — 2026-12-11 (B1 and B2 adapter recovery)

**Result:** B1's first half, host teardown with a live PANU client attached outside BlueRoute,
**FAILED** on the first run (`fc93e98`): removal left the client connected (RIG-02). After the fix
in `25f9f0f`, the rerun **PASSED** every check of that half. Two further defects seen on the rig,
RIG-01 and RIG-03, were fixed the same day and verified on the rig.

B1's second half needed the first real BlueRoute join between two machines. Getting there found
six more defects (RIG-04..09, fixed in `799afef` and `6df2d84`). With them fixed, the client
joined in 7 s, traffic flowed both ways, and client-side removal **PASSED** both the
Bluetooth-stopped and Bluetooth-running checks. One check, a PANU link to a third device being
left alone, could not be exercised with two machines, so CR-QUALIFY-06 and 08 stay open. B2
**PASSED**: adapter recovery, and the connected desktop and TUI.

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

## B1 with a BlueRoute-joined client

Roles are swapped for this half: **C** (the AX200 machine) hosts the network and **H** (the
`8087:0a2a` machine) joins it, so removal on the client runs on H. Both machines ran the package
built from the fix tree (sha256 `998071e0…f2df`) with the daemon replaced by the `experimental-join`
build (`cargo build --release --locked -p blueroute-daemon --features experimental-join`): C's from
the tree before RIG-08/09 (`eb02a0b5…`; those fixes change only the joining side), H's from the
tree committed as `6df2d84` (`6c7396d9…`). Keys were exchanged with `peer local-key`, `peer enroll`
on C and `peer set-join-host` on H, read over the wired link by the operator (Claude), not
confirmed by a person.

### Defects found on the way to the first join

- **RIG-04 (fixed `799afef`): a host not yet seen blocks every later join.** A join attempted
  before H had seen C's advertisement failed inside the PANU step, after the transition was marked
  as possibly holding live resources; every later join was refused as "already in progress" and
  the confirmed host record was discarded. The host lookup now runs in the read-only preflight.
  On the rig, a join with no advertising host visible failed cleanly, kept the record (157 bytes)
  and did not block the next attempt.
- **RIG-05 (fixed `6df2d84`): NetworkManager ignores a PAN interface it did not connect.** With
  the link connected through BlueZ `Network1.Connect`, the join failed with "cannot configure an
  address on an interface NetworkManager does not know"; a link held for 24 s never appeared in
  NetworkManager 1.52.1's device list. A NetworkManager Bluetooth (PANU) profile activated in 4 s
  with its address. The joiner now owns one such profile per network, carrying the ownership
  metadata, the host's address and the lease address; leave and removal delete it last.
- **RIG-06 (fixed `6df2d84`): host bridges hold new clients for about 30 s.** C's bridge used
  NetworkManager's default STP, so the new port sat in `listening` and `learning` and the client's
  TCP dial failed with "No route to host". Owned bridges now have STP off (`stp_state` 0 after the
  update).
- **RIG-07 (fixed `6df2d84`): the pre-dial lease check could never pass.** NetworkManager's active
  observation reports `10.201.166.0/24` for an address `10.201.166.2/24` (normalized networks and
  route destinations), but the check looked for the exact host address. It now compares by
  segment, and still rejects the segment active on any other interface. The same observation named
  the Bluetooth device by its host address instead of its IP interface; it now uses the IP
  interface.
- **RIG-08 (fixed `6df2d84`): the join commit failed on a briefly held lock.** "another BlueRoute
  daemon is updating peer approval": the commit met the live control session's brief hold on the
  peer-pin lock and failed at once. It now waits up to 5 s.
- **RIG-09 (fixed `6df2d84`): NetworkManager loses a race with udev's rename.** One activation
  failed with "Error connecting with bluez: cannot find device bnep0": udev had already renamed the
  interface to `enx…`. Activation is retried up to 3 times; the next join succeeded.

### Results

`blueroute discover start` on H, then `network join` (7 s): health Healthy, link "connected to the
host", the PAN interface on H carried 10.201.122.2/24 from the owned profile
`blueroute-panu-8884d87a`, and C showed one NAP session bridged into `brb-8884d87a`. Ping H→C 5/5
(avg 34.8 ms), C→H 3/3 (avg 21.3 ms).

- [x] **`bluetooth.service` stopped on H:** `apt-get remove blueroute` failed with
  `"unresolved_client_links":1` and `"remaining_owned_resources":1`; the package stayed installed
  and the service was running again. The owned PANU profile stayed. The link, and with it the live
  address, had already gone when `bluetoothd` stopped; the address stays configured in the profile.
- [x] **`bluetooth.service` started, remove again:** succeeded (`"outcome":"succeeded"`,
  `"unresolved_client_links":0`), in 10 s. The restarted daemon had reconnected the link once
  Bluetooth was back, so cleanup disconnected a live link rather than finding it gone. Afterwards H
  had no BlueRoute profile, no PAN interface and no bridge; C listed no NAP session.
- [ ] **A PANU link to any other device is left alone:** not exercised. H had no PANU link to a
  third device, and two machines cannot provide one.
- [x] **Whether BlueZ dropped the link when the daemon stopped:** with RIG-05 the link is held by
  NetworkManager, not the daemon, so stopping the daemon does not drop it; it dropped when
  `bluetoothd` stopped. Not observed separately during the package's own service stop.
- [x] **Foreign state:** H's addresses, routes, rules, links and `ip_forward` match the snapshot
  taken before the join, and the pairing with C is kept. The other differences are expected
  (`dpkg` state, service state, the state directory) or not BlueRoute's: BlueZ cached C's GATT
  services after the connection, and NetworkManager's own in-memory "<C's host name> Network" profile for the
  paired device appeared after pairing and vanished when `bluetoothd` stopped. NetworkManager's
  audit log shows no D-Bus add or delete of that profile; every BlueRoute add and delete is listed
  there.

Also seen: a joiner must run `blueroute discover start` first, or join fails with "no nearby
device is advertising that BlueRoute network"; and the PAN interface gets an IPv6 link-local
address although the profile sets `ipv6.method disabled`. Neither is BlueRoute-owned state.

## B2. Adapter recovery without restart: PASSED

On H with the plain package (sha256 `4573dbe7…92d6`): with the adapter powered off and the daemon
restarted, `capability show` reported `adapter_usable` and `nap` false and `network create` was
refused (`this Linux node does not expose BlueZ NAP capability`). After powering the adapter on,
`nap` was reported true after 10 s and `network create` succeeded, with the service never
restarted (`NRestarts=0`). The network was left afterwards.

## B2. Connected desktop and TUI: PASSED

On C, logged in on its X11 desktop: the desktop app (`blueroute-desktop-app`, release build
with the embedded frontend) and the TUI (`blueroute-tui` in an xterm) side by side, both built
from trees with no desktop, TUI, client or protocol change since `eb98bd4`, against C's
`experimental-join` daemon. A root script made each change and logged it with a millisecond
timestamp; a recorder captured the screen about every 0.25 s and logged when
`org.blueroute.Service1` appeared or disappeared on the system bus. The operator (Claude) read the
frames; no person watched the apps.

| Step (command returned at) | Desktop app updated | TUI updated |
| --- | --- | --- |
| `network create "UI Check"` (03:22:38.306) | +0.16 s, "UI Check · 1 device" | +0.42 s, new current network |
| `network leave` (03:22:46.555) | +0.21 s, "You are not part of a network yet." | +0.47 s, "none reported" |
| `systemctl stop blueroute` (03:22:57.105; bus name gone 57.237) | +0.13 s, "Lost contact … may be out of date" | +0.40 s, "Lost contact; view may be out of date" |
| `systemctl start blueroute` (03:23:07.204; bus name back 07.446) | +5.1 s, refreshed | +5.4 s, refreshed |

Both reconnected and refreshed with no user action. The 5 s after start is the watchers'
reconnect backoff (1, 2, 4, 8 s… up to 30 s, `reconnect_delay`), not the daemon: the bus name was
back 0.24 s after `start`. The procedure sets no limit for this step; after a longer outage the
refresh can lag a start by up to 30 s.

An earlier run the same morning saw the same timings where it could (leaving "Rig": both within
0.25 s; restart: refreshed 5.1–5.3 s after `start`), but another window covered both apps and the
first 4 s after `stop` were not recorded, so the rerun above is the evidence.

## Not run

- B1: a PANU link to a third device being left alone (needs a third machine).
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
