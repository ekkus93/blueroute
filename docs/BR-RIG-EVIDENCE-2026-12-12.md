# BR review fixes — hardware evidence, 2026-12-12 (two-machine rig)

*Redacted 2026-12-13: the NodeId and key fingerprints of the two machines are omitted. Build hashes and test network IDs are kept. The evidence is otherwise as recorded.*

**Result:** the three leave paths changed by the December review fixes **PASSED** on real
hardware: an ordinary joined-client leave (BR-06), a host leave with a joined client attached
(BR-02's bridge recheck and the accepted whole-device disconnect), and a joined-client leave after
the host device was removed from the client's BlueZ (the 2026-12-12 maintainer decision on BR-06).
Nothing outside BlueRoute's own state changed on either machine.

This is evidence for **this pair of adapters only** (CLAUDE.md: never generalize one adapter's
result). It does not open production join. Host names and Bluetooth addresses are replaced with
roles below; NetworkIds are kept. Same rig and roles as
[P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md).

## Build

Both machines ran `d800003` (CI run 48966390729 passed on that commit): the daemon built with
`cargo build --release --locked -p blueroute-daemon --features experimental-join`, and the CLI and
TUI with `cargo build --release --locked -p blueroute -p blueroute-tui`, installed over the
existing package. API 1.10. The PolicyKit policy is the shipped one (`org.blueroute.modify`
`allow_any=auth_admin`).

| File | SHA-256 |
| --- | --- |
| `blueroute-daemon` (experimental-join) | `47d06b8cba5e97c4bb25250bb1313cb4d69ca157433aec8649b67f687808942b` |
| `blueroute` | `4644100b01b3fbcf6865b704bce5c695516fa39c4907b3d147fae9d337d2c641` |
| `blueroute-tui` | `c8103b7bafcf868b05891c98691a921545bec68a51d020f4cf8a91a34d9d9e79` |

## Environment

| | Host (H) | Client (C) |
| --- | --- | --- |
| OS | Debian 13 (trixie) | Debian 13 (trixie) |
| Kernel | 6.12.118+deb13-amd64 | 6.12.69+deb13-amd64 |
| BlueZ | 5.82-1.1 | 5.82-1.1 |
| NetworkManager | 1.52.1-1 | 1.52.1-1 |
| Controller | Intel AX200 USB `8087:0029`, `btusb` | Intel USB `8087:0a2a`, `btusb` |
| Session | remote desktop (xrdp), with a PolicyKit agent | commands run with `sudo` over SSH |
| Other Bluetooth state | three paired devices; a headset connected throughout | only H |

Traffic was bound to the PAN interface (`ping -I`); the machines' wired link and Wi-Fi were never
used for it or changed. H's network: `RigT`, NetworkId `60cb37fb60e76e1f45fd1d39ead28f10`, bridge
`brb-60cb37fb`, 10.201.251.1/24. C's link came up as a renamed BNEP interface with 10.201.251.2/24.
Each join was preceded on C by `peer set-join-host` with H's NodeId and SPKI fingerprint (the pair
confirmed in the 2026-12-11 runs); H enrolled C's key with `peer enroll`. A completed leave clears
the recorded join host, so the second join recorded it again (by design).

A read-only inventory of both machines (BlueZ objects, paired devices, NetworkManager profiles,
links, addresses, routes, rules, forwarding) was taken before the tests, while joined, and after.

## Test 3 — ordinary joined-client leave (BR-06): PASSED

C joined (4.9 s), 5/5 pings to H over the PAN (about 34 ms), then `sudo blueroute network leave`
on C: exit 0 in 0.8 s.

- C: `Network: None`, Healthy; the PAN interface and its address are gone; BlueRoute's PANU
  profile `blueroute-panu-60cb37fb` is deleted; NetworkManager's own Bluetooth profile for H and
  the pairing with H are kept; BlueZ shows `Network1.Connected=false`.
- H: the bridge port went away; the network stayed up and Healthy.

## Test 1 — host leave with a joined client (BR-02): PASSED

C joined again (3/3 pings). On H, `blueroute network leave` was run **as the desktop user, without
sudo**; PolicyKit asked for the administrator password through the session's agent, and the leave
printed `Left BlueRoute network`.

- H: `Network: None`, Healthy; no bridge, no BNEP link, no 10.201 address, no BlueRoute profile.
  The full inventory after the leave is **identical** to the one taken before the tests, including
  all three pairings and the connected headset.
- C: its PAN interface was disconnected. It kept `Member` and started its bounded reconnect
  (`Health: Reconnecting`, "attempt 2 failed; trying again in 4 s"), as specified for a host that
  goes away. The two machines still showed a BlueZ device connection, made by C's reconnect
  attempts.

The leave passed the new re-observation of the bridge's ownership before disconnecting C. The
whole-device disconnect (accepted 2026-12-12) did not affect H's headset.

## Test 2 — leave after the host device is removed (BR-06 decision): PASSED

With C still a member and reconnecting, H's device was removed from C's BlueZ
(`bluetoothctl remove`; the device object disappeared). Then `sudo blueroute network leave` on C:
exit 0 in 0.26 s, `Network: None`, Healthy, no PAN interface, no address, no BlueRoute profile.
Before the 2026-12-12 decision this leave was refused for good.

Two observations, both checked against C's NetworkManager journal:

- C's daemon deleted `blueroute-panu-60cb37fb` about 2 s **before** the leave started, right after
  the device removal. That was the in-flight reconnect attempt rolling back its own profile when
  the device vanished (`connect_managed_panu`'s cleanup). The profile is BlueRoute's own.
- NetworkManager's own Bluetooth profile for H also disappeared. It has no file under
  `/etc/NetworkManager/system-connections`: NetworkManager generates it in memory for a paired
  device and drops it when the device is removed. There is no `connection-delete` audit entry for
  it, so BlueRoute did not delete it.

## Not covered

- **BR-03** (advertisement retry after NAP repair): its physical check (adapter replug on the host,
  then discovery from the other machine) was not run. The exact failure it fixes cannot be forced on
  real hardware; it is covered by the software tests. (Run later the same day; see "C-01:
  advertisement repair after the adapter goes away" below.)
- **BR-02's third-device case** (a host leave leaves an unrelated PANU link to a third device alone)
  needs a third machine (CR-QUALIFY-06/08).
- **BR-01** (TUI trailing refresh) and **BR-04** (support-bundle redaction) need no hardware; their
  software tests are the evidence.
- After test 2 the two machines were no longer paired with each other; they were paired again
  before the P7-006 check below.

## Observation for later

When a host leaves, its joined clients are not told: C kept retrying the link, which with the
current schedule (25 attempts, delays from 2 s up to 60 s) lasts about 30 minutes before it gives up
and keeps `Member` with a manual retry. A "network closed" message from the host would let clients
stop at once. This is a possible improvement, not a defect. It became P7-006, checked below.

## P7-006: host leave tells the client

Later the same day, with H and C both on 37f435a (the join-enabled hardware-test daemon on both).
The two machines were paired again first, with H's network running (see P6-011 below for why that
order matters).

1. H created network `a0fc21f64abc46aa1b898ee862172b28` and enrolled C's key; C recorded H as its
   join host and joined in 4 s. C's link: "connected to the host".
2. C's link state was sampled once a second. H ran `blueroute network leave` ("Left BlueRoute
   network").
3. C's daemon logged `BlueRoute's host closed the network; not reconnecting` at 04:52:50.8; the
   next sample (04:52:51.6) read "Link: the host closed this network. Run `blueroute network leave`
   to finish leaving it." All 22 samples until C's leave read the same; there was no reconnect
   attempt. C kept `Member` (health Degraded), as designed.
4. C ran `blueroute network leave` at 04:53:14: "Left BlueRoute network" in 0.4 s. Afterwards C was
   in no network and Healthy, with no PAN interface and no BlueRoute-owned NetworkManager profile;
   H was in no network and Healthy.

Result: PASSED. P7-006's acceptance is met.

## P6-011: a refused join blocked later joins

C's first join attempt after the re-pairing was refused: C's BlueZ record of H lacked the network
service, because the machines had been paired before H's network was running (the RIG-21 message,
working as intended). After pairing again with the network running, C's next join failed with
"another BlueRoute join operation is already in progress or requires runtime reconciliation". C had
no BlueRoute-owned NetworkManager profile and no PAN interface, so nothing needed cleaning up. A
restart of C's daemon cleared the guard and the join then succeeded. Recorded as P6-011.

## P6-011: rig check of the fix

C on 93e48cd (the fix), H still on 37f435a (the fix only matters on the joining side). C's daemon
was started at 05:01:20 and not restarted again during this check.

1. The machines were paired while H was not hosting, so C's BlueZ record of H had no network
   service (NAP). H then created network `46ec1c818c68c40533d53568b7c2a84c` and enrolled C's key.
2. C recorded H as join host and joined: refused with "this computer's record of the host does not
   include its network service; pair the two computers again while the host has its network
   running". Two more attempts (each after recording the join host again, which a failed join
   clears) were refused the same way. None failed with "another BlueRoute join operation is already
   in progress", the error the bug produced.
3. The machines were paired again with H's network running; C's record now listed NAP. C joined in
   4 s ("Link: connected to the host"), still without a daemon restart.

Result: PASSED. One pairing run (05:20) did not happen on C at all (its log and BlueZ files were
unchanged); the next run worked. Not a BlueRoute issue.

## Throughput, for comparison with 2026-12-11

Same pair, a network of H's with C joined (C on 93e48cd, H on 37f435a), over the PAN addresses.

| Test | Result | 2026-12-11 |
| --- | --- | --- |
| ping C→H, 20 packets | 0% loss, RTT 20–46 ms (avg 33) | not measured |
| iperf3 30 s, C→H | 1.65 Mbit/s received, 0 retransmits | 1.62 Mbit/s |
| iperf3 30 s, H→C | 1.71 Mbit/s received, 0 retransmits | 1.64 Mbit/s |
| iperf3 30 s, both at once | C→H 1.27 Mbit/s (bursty), H→C 0.31 Mbit/s (about 20 s with nothing) | one direction 0 bytes for about 2 min, control session expired |

In the both-ways run one direction still starved, the other way round from last time. C's link
stayed "connected to the host" in all 55 one-second samples from the start of the run until 25 s
after it; ping was normal right after. The stall was shorter than the 30 s control-session limit,
so this does not show that a longer stall would be survived.

## C-01 and C-02 build on the rig

Later the same day, H and C were both updated to `8512c66` (C-01 advertisement recovery and C-02
transactional host leave) while H hosted network `46ec1c818c68c40533d53568b7c2a84c` with C joined.

- Restarting H's daemon for the update dropped C's control session; C reconnected by itself and
  read "connected to the host" again before the next step.
- H ran `blueroute network leave`: "Left BlueRoute network", then H was in no network and Healthy
  (a pending closure would show Degraded). This is the C-02 path: checks, durable closing intent,
  announcement, teardown, `NotMember` save, intent cleared.
- C logged `BlueRoute's host closed the network; not reconnecting` at 07:03:02.0 and its link
  state switched in the same one-second sample; all 18 samples until C's leave read the same.
- C's leave completed in 0.3 s; C was then in no network and Healthy with no PAN interface.

Result: the successful closure path still meets P7-006 on the new code. Not covered here: the
failure cases C-02 fixes (teardown refusal, failed save, restart mid-leave) and C-01's physical
rediscovery after an adapter repair.

## C-01: advertisement repair after the adapter goes away (BR-03 test 4, CCR-QUALIFY-02): PASSED

Both computers ran `8512c66`. C hosted a new network `e76c57ede962946dd68b2623f1bcde46` with H's
key enrolled. C's daemon started at 07:01:02 and was never restarted during this check
(`NRestarts=0` at the end). Here H and C keep their machine names; for this section only, C is
the host and H joins.

1. **Adapter removed and returned.** C's Bluetooth controller (a USB device) was unbound from its
   driver at 07:16:02 and bound again at 07:16:07. While it was gone, C's health read Error. The
   daemon logged `host_runtime_repaired` at 07:16:09.1. By 07:16:10 BlueZ listed the NAP server
   again, `LEAdvertisingManager1.ActiveInstances` was 1, and health read Healthy. C's wired and
   Wi-Fi links stayed up throughout.
2. **Discovery from the other computer.** H had not scanned since the network was created. Its
   first scan (`crates/blueroute-linux/examples/bluez_network_scan.rs`, 15 s) found exactly one
   advertised network, `e76c57ede962946dd68b2623f1bcde46`. The advertisement it saw was the
   one the daemon restored itself.
3. **Join and traffic.** H re-paired with C while C hosted, so H's BlueZ record lists NAP (RIG-21).
   The first join failed (`device-state=30`). C's bluetoothd logged `Authentication attempt
   without agent` and `server.c:auth_cb() Access denied`: C's pairing window paired H but left
   it `Trusted=false`, and no agent was present to approve the NAP connection. After `Trusted`
   was set on C for H's device, H joined in 5 s and read "Link: connected to the host" and Healthy.
   Ping H→C: 10/10, 0 % loss, rtt 18.9/34.4/41.7 ms. iperf3 H→C for 10 s: 2.62 Mbit/s sent,
   1.31 Mbit/s received, 0 retransmissions.
4. **Close.** C ran `blueroute network leave`: "Left BlueRoute network", then no network and
   Healthy. Within 3 s H's link read "the host closed this network" (P7-006 and C-02 on this path
   too). Afterwards C had no `brb-`/`bnep` interface, no BlueRoute NetworkManager connection, and
   `ActiveInstances` 0.

The injected registration-failure regression is covered by its software test
(`crates/blueroute-linux/tests/advertisement_lifecycle.rs`), not by this hardware run.

**Follow-up found.** When a host's own pairing window accepts the joiner, the joiner is left
untrusted, so BlueZ refuses NAP without an agent. Earlier runs never hit this: H hosted and the
joiner's pairing tool trusted the host. Either the host-side window should trust the paired peer,
or the procedure should say so.

**Fixed and rechecked.** The accept tool (`examples/bluez_pair_accept.rs`) now records which
peers were paired before its window opens. When the window closes, it trusts only those that
paired during it (`peers_paired_since`, unit tested). Peers paired earlier keep their state. The
daemon has no incoming-pairing path, so it is unchanged. Rig recheck: C hosted a fresh network
with H's key enrolled. C's old record of H was deleted, then H re-paired. The tool printed
`trusted newly paired peer` and listed H as `paired=true trusted=true`. H joined on the first
attempt in 5 s ("connected to the host", Healthy), with no manual trust step, and C's
bluetoothd logged no `without agent` refusal. Ping 5/5, rtt average 38.8 ms. C's leave reached H
as "the host closed this network", and C was left with no `brb-`/`bnep` interface.

## CCR-QUALIFY-01 and -03: the rig candidate `6151bd1` (2026-12-12 evening)

**Build.** H ran the `6151bd1` package (`blueroute_0.1.0_amd64.deb`, SHA-256
`69144e6f371e273999a8c37cc871c74312c8fbfd3b35729ddecbbcfbaec4fc47`; daemon
`f94a03735e98c439f0472c3e8f3e458022e42dad58129eec6ee6af23cfd44254`), installed over the earlier
build with `dpkg -i`. This is the build CCR-VALIDATE checked (CI run `49075100586`). C ran the same
package, with its daemon replaced for the session by the `6151bd1` source built with
`--features experimental-join` (SHA-256
`d1aa2a847d79299e610fb3e63e44592e1db9a8dd98fb512edf48838454135b5c`), since joining needs the
hardware-test gate. C's log read "join gate OPEN: hardware-test build". The CLI
(`a3b777c9…f5f8`) was the packaged one on both machines. Afterwards C's package daemon was
reinstalled, which closed the gate again. Environment, controllers and topology are as at the top of
this record, with H hosting and C joining. Traffic was bound to the PAN interface (`ping -I`), and
the wired link, Wi-Fi, NetworkManager and BlueZ services were not changed. H's headset stayed
connected throughout.

**Setup.** H created `RigQ` (`b88922f3b17c5fa940940bbbaf0580e4`) and enrolled C's key. C's BlueZ
record of H lacked the network service (they last paired while C hosted), so the pair was paired
again with H's network running, using the usual pairing window, which now trusts the new peer. C
recorded H (its NodeId and SPKI, the pair confirmed earlier) as its join host and joined in 23 s.
Link: "connected to the host", 5/5 pings, about 35 ms.

### Client recovery after ordinary loss: PASSED

On C, `Device1.Disconnect` on H's device dropped the link without any BlueRoute leave. C's state
was sampled once a second. At +2 s it read Reconnecting, "connecting to the host (attempt 1)", and
at +10 s "connected to the host" again, with 3/3 pings. There was no daemon restart.

### Host-close notification: PASSED

With C joined, C's link and health were sampled once a second for 4 minutes while H ran
`sudo blueroute network leave` ("Left BlueRoute network"). At 22:28:23.89, C logged "BlueRoute's
host closed the network; not reconnecting". At the next sample, 22:28:24.39, the link read "the
host closed this network" (health Degraded). That held for the rest of the window, with **0
reconnect attempts** in C's journal. C kept `Member` and had no PAN address. On H: in no network,
Healthy, no bridge, BNEP link or 10.201 address. The only NetworkManager change was BlueRoute's own
bridge profile removed. Every other interface, the three pairings and the connected headset were
unchanged. C then ran `blueroute network leave`: "Left BlueRoute network" in 0.37 s, in no network,
Healthy, NetworkManager as before the join, `Network1.Connected=false`.

### Normal client leave while the host keeps hosting: PASSED

H created `RigQ2` (`9c633bae39c86866ff64984271f620ee`) and enrolled C again. C's first join was
refused after its 30 s scan with "no nearby device is advertising that BlueRoute network" (see
below). Nothing was set up, and the retry was admitted (P6-011). The retry joined in 7.6 s, 5/5
pings. C then left: 0.66 s, in no network, Healthy, no PAN address, NetworkManager as before the
join, `Network1.Connected=false`, H still paired. H kept hosting `RigQ2`, Healthy, with its bridge
and address, and only C's BNEP session gone. H then left to clean up: no bridge, BNEP link or
BlueRoute profile.

### Observation: the host's advertisement is rarely received (P6-012)

When the join was refused, C's BlueZ still cached H's manufacturer data for the network H had left
(`BR` 1 1 `b88922f3…`). H was advertising the new network: one active advertisement, NAP listed. A
25 s `btmon` capture on C during a normal scan received H's BlueRoute advertisement
(`425201019c633bae…20ee`) **once**, about 18 s in. H's other reports in that capture carried only a
3-byte TX-power advertisement. So the locator's 30 s scan can miss the host. That matches the
earlier "up to about 40 s" note in `peer_locator.rs`, and the 23 s first join. The data is correct;
reception is intermittent. Filed as [P6-012](TODO.md#p6-012--a-join-can-miss-a-host-advertisement-that-is-rarely-received).

**End state.** Both machines idle, in no network, Healthy, on the `6151bd1` package daemon, paired
with each other (C's record of H now includes NAP), no BlueRoute-owned NetworkManager state.

## P6-012: the network scan with the controller's duplicate filter off (2026-12-13, `89c5fb8`)

**Cause, checked on C (Intel `8087:0a2a`, kernel 6.12.69, BlueZ 5.82).** For a plain
`StartDiscovery`, `btmon` shows the kernel starting the LE scan with `Filter duplicates: Enabled`.
With a discovery filter that sets an RSSI threshold, the scan runs with `Filter duplicates:
Disabled`. H sends two advertisements (a TX-power one and BlueRoute's), and with the filter on, C
reported only the first one heard from H in each scan cycle. The plain scan also interleaves LE
with classic inquiry, so LE scanning was off for about 10 s of each cycle. The fix (`89c5fb8`) runs
BlueRoute network scans as LE only with an RSSI threshold of -127, which drops nothing.

**Trials.** H: package `6151bd1`, unchanged (the fix is on the scanning side). C: the hardware-test
join build of `6151bd1` (old scan, daemon `d1aa2a84…`) or of `89c5fb8` (new scan, daemon
`386a02f1…`), alternating. Each trial created a new network on H, trusted C's key and had C join
it at once with no retry, while C's BlueZ still cached H's previous network (the original failure
condition). Then both left.

| Trial | C's scan | Controller duplicate filter | Network advertisement first received | Join (s) |
| --- | --- | --- | --- | --- |
| 1 | old | Enabled | 2.2 s into the scan | 9.4 |
| 2 | new | Disabled | 3.4 s | 10.3 |
| 3 | old | Enabled | 0.8 s | 7.4 |
| 4 | new | Disabled | 0.9 s | 7.8 |
| 5 | old | Enabled | 25.3 s, after the scan restarted | 32.0 |
| 6 | new | Disabled | 0.8 s | 7.0 |

In trial 5 (old), C's controller reported H once in the first LE period (its TX-power advertisement,
at 1 s), then nothing from H until LE scanning stopped at 10.4 s. It resumed at 20.8 s, and the
BlueRoute advertisement came 4.5 s later, near the 30 s scan limit. With the new scan, LE scanning
never paused and H's reports arrived about once a second, alternating between its two
advertisements. All six joins succeeded with no retry, so the old scan's failure did not happen in
these three tries; trial 5 shows how close it came.

**Scope.** One adapter pair, with C's controller as the scanner. Whether the kernel turns off
another controller's duplicate filter for an RSSI threshold was not checked; H's AX200 was not used
as the scanner.

**End state.** C back on the `6151bd1` package daemon (`f94a0373…`), both machines idle, in no
network, Healthy.

## Adapter repair on `b227d5e`, and P6-012 with the other controller scanning (2026-12-13)

For this section H and C keep their machine names, and **C is the host, H joins**, as in the C-01
check at `8512c66`. C ran the `b227d5e` daemon (plain build, `4b218c1f…`). H ran the hardware-test
join build of `b227d5e` (`4cfbf788…`), or of `6151bd1` (`d1aa2a84…`) for the old-scan trials.
Both machines went back to the `6151bd1` package daemon (`f94a0373…`) at the end, idle and
Healthy.

**Adapter repair (BR-03 test 4 / CCR-QUALIFY-02 repeated): PASSED.** While C hosted, its Bluetooth
controller's USB interface was unbound from btusb and bound again, three times in three runs.
Each time health read Error while the controller was gone. The daemon logged
`host_runtime_repaired` 1.4 s after the rebind each time, and BlueZ listed the NAP server and one
active advertisement with health Healthy 1.5 to 2.0 s after it, all on the same adapter path.
`NRestarts=0` throughout, and C's wired and Wi-Fi links stayed up. In the third run H then:
- scanned, finding exactly the restored network, with live reports of it during the scan;
- joined it in 5.0 s ("connected to the host", Healthy);
- pinged C 10/10 with 0 % loss (rtt avg 28.9 ms).

C's leave reached H as "the host closed this network", and C was left with no `brb-` or `bnep`
interface.

**Rig finding: a pairing made just before the reset did not survive it.** In the first two runs,
H had re-paired with C (C's pairing window) shortly before the reset. After the reset, C had no
record of H, in memory or on disk, while H still held a bond. With no bonded device, C's BlueZ
left page scan off, so H's joins failed with "Host is down" (no answer to H's classic connection
request). In the third run H re-paired after the reset. Then C reported H as paired, bonded and
trusted, with a stored key, and page scan on, and the join worked. Why the earlier pairing was
not kept was not established. It concerns BlueZ pairing on this rig, not BlueRoute, which does
not pair; the `8512c66` check had also re-paired after the reset.

**P6-012 with H's AX200 scanning.** Six trials, alternating H's old scan (`6151bd1`) and new scan
(`b227d5e`). Each time C created a new network and H joined it at once with no retry, while H's
BlueZ still cached C's previous network.

| Trial | H's scan | Controller duplicate filter | Network advertisement first received | Join (s) |
| --- | --- | --- | --- | --- |
| 1 | old | Enabled | 3.91 s into the scan | 8.7 |
| 2 | new | Disabled | 0.04 s | 6.1 |
| 3 | old | Enabled | 5.13 s | 11.1 |
| 4 | new | Disabled | 0.03 s | 6.0 |
| 5 | old | Enabled | 6.47 s | 11.3 |
| 6 | new | Disabled | 2.57 s | 8.4 |

The AX200 scans with extended scanning commands; the kernel turned its duplicate filter off for
the new scan, as on C's controller. C sends only the BlueRoute advertisement, so in this direction
the old scan was not starved the way H's two advertisements starved it on 2026-12-12. Its first
report was still later in every trial. All six joins succeeded with no retry.

