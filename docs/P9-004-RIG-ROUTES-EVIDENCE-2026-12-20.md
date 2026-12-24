# P9-004 T7d rig evidence, routes mode — 2026-12-20 (two-machine rig)

**Result:** routes mode ([T7c](P9-004-T7C-ATTACHMENT-DESIGN.md)) ran on the same two-machine rig
as the [2026-12-15 re-test](P9-004-RIG-RETEST-EVIDENCE-2026-12-15.md). The first run **failed**:
the client's join stopped at the control dial with "connection refused". The cause was a defect
in the host, **RIG-34** below, fixed in `c5af882`. With the fix the same pair joined, passed
traffic, survived a daemon restart, a `SIGKILL` and a replaced carrier, and left cleanly.
Throughput differs between the modes in a steady way and its cause is **open** (see
[Throughput](#throughput-routes-mode-against-default-mode)).

This is evidence for **this pair of adapters only** (CLAUDE.md: never generalize one adapter's
result). It covers one host and one client. A second hub, routing between two segments and an
application reaching a routed network are **not covered**. Production join stays closed, and
routes mode stays off unless the daemon is built with `experimental-join` and records, acting and
`BLUEROUTE_TOPOLOGY_ROUTES=1` are all on.

## Environment

The machines, adapters and software versions are those of the
[2026-12-11 environment table](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md#environment): the
workstation hosts (H), the spare machine joins (C). Roles replace host names and Bluetooth
addresses below. The wired link carried only SSH control; all checked traffic used the Bluetooth
PAN. Wi-Fi and wired links stayed up on both machines. Both machines moved from `6290d0c` to a
hardware-test build of `3edaedd` (`experimental-join`), then to the same build with the fix.

The wired link between the machines flapped for a while during preparation (it
reported over 13,000 carrier changes since boot and dropped 40% of pings) and was stable again
after the cable was reseated. Nothing of BlueRoute's was involved; no step was run over it
while it was unstable.

Addresses below are written by their last octet. In routes mode the pool address lives on a
MACVLAN in the daemon's private namespace, so it never appears in the main namespace. The checks
inside the namespace were run with `nsenter` as root.

## Default mode on the new build (stage 0)

| Case | Result | 2026-12-15 |
| --- | --- | --- |
| Ping C→H, 50 packets | 50/50, avg 34 ms | 50/50, avg 32 ms |
| iperf3, 20 s, each way | 1.43 and 1.47 Mbit/s | 1.64 and 1.68 Mbit/s |
| C daemon restart | `established` in 1.1 s, same address | 1.1 s |
| Leave | `Network: None`, no BlueRoute profile left | same |
| Rejoin | 3 s, same `.121` address; ping 20/20, avg 32 ms | 6 s |

Throughput was about 12% below the earlier run, which is within what one run of a radio link
varies by; it is noted, not explained.

## Routes mode over a default-mode network (stage 1)

With routes mode switched on while H still hosted a network made in default mode (its host
address on the NetworkManager bridge):

- H logged one start-up line, `startup_mode_mismatch`, `outcome: refused`, `networks: 1`, with no
  identifiers, and started no worker. H's health was Degraded.
- H's NetworkManager bridge profile, its address, its Bluetooth profile and the bridge and
  `bnep` interfaces were identical before and after.
- C showed Reconnecting (nothing served its control session) while pings over the still-addressed
  bridge kept working, 5/5.

## Leave and recreate (stage 2)

H's leave of the refused network was not refused and the worker was already stopped. A new
network created in routes mode had its host address `.1` on a MACVLAN in the namespace and no
BlueRoute address in the main namespace. With no client the bridge and the MACVLAN had no
carrier.

## The first join failed (stage 3) — RIG-34

C's join took 3.7 s, brought up the Bluetooth link and C's MACVLAN, and then failed at the
control dial: "could not connect isolated PAN control socket (connection refused)". C cleaned up
(no profile, no interface). H was Healthy and listening in the namespace, but its journal showed
`host_runtime_repaired` every 15 s with no action running; the earlier default-mode
journals of this rig show no such event.

- **RIG-34 (fixed):** with no client, an H bridge has no carrier once a port has joined and left
  (a bridge that was never touched keeps its carrier, which is why the namespace tests did not
  see it). The attachment's liveness required carrier, so H's periodic repair found it not live
  and rebuilt the MACVLAN every tick, and the control listener bound to the first MACVLAN heard
  nobody. A host bridge attachment is now live without carrier; a PAN carrier still needs it.
  A new namespace test reproduces the case, fails without the change, and is in CI. The test of
  the route owner had encoded the old rule and was corrected.
- **RIG-35 (fixed in software, not seen on hardware):** reading the host's code after RIG-34
  showed the same symptom could return by another route. The control listener is bound to the
  MACVLAN device. A child rebuilt for any other reason, for example NetworkManager recreating H's
  bridge, has a new kernel index, so the old listener hears nothing, while the observed endpoint
  (address and port) is unchanged and supervision keeps it. The worker now records the child's
  index at bind time and reports the endpoint as not current once it changes, so the existing
  retire-and-rebind loop binds a new listener (`a02ad19`). A namespace test that replaces the
  bridge under a bound listener fails without the change. On the rig the same event was then
  provoked and the host side behaved as intended, but the client did not reconnect (see
  [RIG-36](#a-bridge-removed-under-a-live-client--rig-36)), so this fix is **not** confirmed
  on hardware.

## Routes mode, after the fix (stages 3 to 9)

| Case | Result |
| --- | --- |
| Join | 2 s; C's `.121` on a MACVLAN in its namespace; the carrier profile's IPv4 method `disabled`; no pool address in the main namespace; H's MACVLAN answers ARP |
| Ping inside the namespace, 50 | 50/50, min 18.5, avg 32.4, max 55.6 ms |
| C daemon restart | `established` in 1.1 s; H answered 0.05 s later |
| C daemon `SIGKILL` | no pool address left; the carrier profile kept; `established` in 3.2 s with a new MACVLAN; H answered 0.07 s later |
| H blocked in BlueZ on C for 20 s, then unblocked | the carrier was replaced; the MACVLAN was rebuilt, not refused; `established` 3.2 s after unblocking; ping 20/20 |
| C leave, then H leave | each worker stopped last; no MACVLAN, `bnep` interface or BlueRoute profile left on either machine |
| Return path inside C's namespace | `rp_filter` 2 (loose) on the MACVLAN, `all` 0; `arp_ignore`, `arp_filter`, `arp_announce`, `accept_local` all 0; forwarding off; one connected route and the default rules |

Seen during the run:

- After a restart C's new MACVLAN has a new hardware address. C reached H at once, because C's
  own ARP request refreshes H's entry. The case where H dials C first, with an old entry for
  C's address, was **not run**; it remains a question for a second hub.
- The routing namespace's loopback is down. Nothing in routes mode used it.
- A leftover NetworkManager profile on H that is not BlueRoute's was left alone throughout.

## Throughput, routes mode against default mode

The radio was slower in the afternoon than in the morning: default mode, which measured 1.4 to
1.5 Mbit/s in the morning, measured 0.4 to 0.5 Mbit/s with 50 to 58 ms pings. So the first
routes-mode numbers (0.3 to 0.6 Mbit/s) were compared with a stale baseline. Back to back, in the
order default, routes, default, routes (receiver rates, 15 s each way, on the same pair):

| Run | C→H | H→C | Ping before | Ping after the load |
| --- | --- | --- | --- | --- |
| default | 0.47 Mbit/s | 0.49 | 58 ms avg | 57 ms avg |
| routes | 0.23 | 0.63 | 51 ms | 773 ms avg, 4.5 s worst, 14 pings lost |
| default | 0.37 | 0.49 | 50 ms | 50 ms avg |
| routes | 0.20 | 0.63 | 47 ms | 1079 ms avg, 4.1 s worst, 13 pings lost |

Then four more routes-mode runs, alternating plain and with GSO limited to one frame on both
ends' MACVLANs (`gso_max_size 1514`, `gso_max_segs 1`, applied and read back):

| Run | C→H | H→C | Ping after the load |
| --- | --- | --- | --- |
| plain | 0.25 Mbit/s | 0.63 | 52 ms avg, 99 ms worst |
| limited | 0.24 | 0.63 | 52 ms avg, 79 ms worst |
| plain | 0.33 | 0.70 | 100 ms avg, 878 ms worst, 3 lost |
| limited | 0.29 | 0.70 | 2079 ms avg, 5630 ms worst, 18 lost |

What the runs show, and what they do not:

- Limiting GSO changed nothing in throughput or latency, so a 64 KB-packet burst from the MACVLAN
  is **not** the cause (a hypothesis that was tested and rejected).
- Across all six routes-mode runs C→H was 0.20 to 0.33 Mbit/s against 0.37 to 0.47 in default
  mode, and H→C was 0.63 to 0.70 against 0.49. The sum is about the same in both modes: routes
  mode moved share between the directions and did not lower the total.
- Pings before the load were the same in both modes (47 to 58 ms).
- After the load, 4 of the 6 routes-mode runs showed a backlog or lost pings, not tied to the GSO
  setting. The two default runs did not, but two runs cannot show that default mode is free of it.
- The queue settings of the MACVLAN and the Bluetooth link were **not read**; they are the next
  candidate.

### The same test with a second client machine (2026-12-23)

The same four phases (default, routes, default, routes; receiver rates, 15 s each way, 20 pings
before and after the load) with client C2, a second machine with its own adapter, in place of C.
H is the same host and adapter. The radio was faster than on the earlier afternoon.

| Run | C2→H | H→C2 | Ping before (avg) | Ping after the load (avg) |
| --- | --- | --- | --- | --- |
| default | 1.36 Mbit/s | 1.61 | 24 ms | 25 ms |
| routes | 1.56 | 1.61 | 26 ms | 27 ms, worst 50 ms |
| default | 1.42 | 1.53 | 22 ms | 29 ms |
| routes | 1.49 | 1.63 | 28 ms | 27 ms |

- **The difference seen with C did not appear.** Routes mode matched default mode within about
  10% in both directions, and after the load no routes-mode run showed a backlog or lost pings (C
  had 4 of 6 with a backlog or loss). The C→H shortfall in routes mode, and the ping backlog after
  the load, are therefore not something routes mode does by itself on this host.
- **Queue settings were read.** In both modes the Bluetooth device (`bnep0`) uses `fq_codel` with
  a 10240-packet limit, the same in both modes; the MACVLANs, on both ends and in both
  namespaces, use `noqueue`, so they add no queue of their own. The host MACVLAN's qdisc showed 0 dropped in
  the first routes-mode run, the one I read in detail. The earlier candidate, a queue setting of the MACVLAN, is not
  supported by this.
- **What this does not show.** Why C's runs were slower in routes mode is still not explained: it
  may have been C's adapter, its kernel or the radio conditions of that afternoon, and C is not
  available on the rig now, so the earlier runs cannot be repeated. Two runs per mode with one
  client adapter is not enough to say routes mode has no cost; a 10% difference would not show.

## A bridge removed under a live client — RIG-36

Test: with a client joined in routes mode, H's own NetworkManager bridge profile was taken down,
so NetworkManager removed the bridge device (a harsher event than NetworkManager recreating a
bridge by itself, which was not shown to happen). Five runs; the first judged recovery with a
broken client check and the second stopped watching 30 s after the break, so the third is the
complete one, the first agrees with it as far as it went, the fourth is the default-mode run
and the fifth added the kernel BNEP check below.

- **H recovered its side:** within 4 to 15 s a new bridge and a new MACVLAN (kernel index 2
  became 3) existed, a listener was bound again, and H stayed healthy. H's log has "NAP listener
  retired: InvalidState" one second after the break and a successful `host_runtime_repaired` a
  second later.
- **C did not reconnect:** it logged its lost control session 28 to 29 s after the break (both
  runs), then made seven reconnect attempts in 4.5 minutes, none established, and its pings
  inside the namespace returned nothing. Bringing the profile up again did not help.
- **H's BlueZ** logged exactly one `interface bnep0 added`, at the original join, and none after
  the repair. (It also logged "Device is already marked as connected" about every few seconds,
  but it did so before the break as well, so that line says nothing about reconnecting.)

**Default mode behaves the same.** The same test in default mode (H's address on the
NetworkManager bridge itself, no routes mode) gave the same result: H rebuilt its bridge and
re-added its address within about 7 s and stayed healthy; C lost its control session about 30 s
after the break, made eight reconnect attempts in about four minutes without establishing, its
pings failed, and bringing the profile up again changed nothing. So RIG-36 is **not** caused by
routes mode. One default-mode run; the same build as the routes-mode runs; an older build was not
tried, so whether it predates this work is not known.

**Cause observed (fifth run, routes mode).** Before the break H had one BNEP interface bridged
into its bridge (one port) and C's PAN connection was active. From the moment the bridge was
removed until the end, 4.5 minutes later, H's BNEP interface existed with **no master**, the
rebuilt bridge had **no ports**, and C's PAN connection still read as active, while C made
reconnect attempts and none established. Bringing the profile up again changed nothing. So the
client's kernel BNEP session survives the bridge's removal as an orphan, attached to nothing,
and C's link looks up to C although it leads nowhere. This is the situation the header of
`bnep.rs` (RIG-02) describes for a removed NAP. The repair of the bridge (`reassert_host`)
recreates the bridge and its address only; it does nothing about the clients' BNEP sessions, and
it repairs the Bluetooth side only when BlueZ itself restarted. The same cause is the likely one
in default mode, which was not re-run with the check. The fix and its first rig runs are in the
next section.

### RIG-36, the fix on the rig (parts 1 and 2)

The fix ends the stale sessions of the clients the host had bridged (known from before the
break, because the new bridge no longer proves which sessions are its own) so that they
reconnect into the new bridge; see [the design](P9-004-RIG-36-ORPHANED-SESSIONS-DESIGN.md). The
first build with it was run once in each mode, the bridge profile taken down about five seconds
after the join both times.

- **Routes mode, one run: recovered.** H's `bnep0` read "no master" at the break and had a master
  again 8 s later, the new bridge had one port, C's link stayed established and its pings stayed
  steady for the 4 minutes watched. H's journal shows `host_runtime_repaired` four seconds after
  the break, BlueZ's "No matching connection for device" ten milliseconds later (the device
  disconnect of the release), and a new `interface bnep0 added` into the new bridge 3.7 s after
  that. The release itself logged nothing, so that this was the fix is read from the timing. Loss
  was not recorded in that run (the script kept only the round-trip line).
- **Default mode, one run: did not recover.** H's `bnep0` stayed "no master" and the bridge stayed
  without ports for the whole run; C made eight reconnect attempts and none established, and the
  final ping lost every packet. H's journal has **no** `host_runtime_repaired` and no release in
  the window: the bridge and its address were back within 10 s and the host check found nothing to
  repair, so the part-2 trigger ("this pass rebuilt the bridge") never fired. Most likely
  NetworkManager put the bridge back itself; that was not shown. The control listener was
  retired at the break and its rebind was refused with `InvalidState` about every 12 s to the end
  of the window, which is a separate open question.

So the first fix works only when the host is the one that rebuilds the bridge. The follow-up
(part 5) treats the bridge as replaced when its kernel interface index changes or it was seen
missing, and logs each release (`host_orphans_released`); it needs its own rig run.

### The part-5 run was blocked: H's Bluetooth controller stopped working (2026-12-22 and 23)

The part-5 build was installed on both machines, but no default-mode run got past the join, and
then H's controller failed outright. The controller is an Intel AX200 (USB ID 8087:0029); this is
one adapter's result and says nothing about other adapters.

- **Advertising went silent.** H's LE advertisements were not heard by C (which heard 41 to 101
  other devices in each scan) nor by an Android phone running a scanner app, for both the
  BlueRoute advertisement (manufacturer data, company id 0xFFFF) and a plain test advertisement.
  H itself heard C's test advertisement at -43 dBm, so its receive side worked. The join failed
  with "no nearby device is advertising that BlueRoute network".
- **The adapter said it was advertising.** A Bluetooth monitor capture on H showed every
  advertising command succeed: extended advertising parameters (non-connectable, 1280 ms
  interval, channels 37, 38 and 39, TX power 7 dBm), random address, data, enable, and later
  disable and remove. No error status related to advertising appeared. Classic Bluetooth
  transmit worked in the same capture (a classic connection to another device completed).
- **BlueRoute said Healthy.** While nothing could discover it, BlueRoute reported Healthy and
  hosting, because it only has the adapter's and BlueZ's word that the advertisement is on air
  (see Open).
- **What did not help.** Turning the adapter off and on through BlueZ, and unloading and
  reloading the `btusb` driver (the adapter came back as a new index), did not bring the
  advertisements back. H's kernel and BlueZ logs showed no errors before the failure.
- **After a shutdown and start (twice), the controller did not initialise.** The kernel logged
  `Reading Intel version command failed (-110)` and `command 0xfc05 tx timeout` about 7 seconds
  into each boot, BlueZ listed no controller, and BlueRoute reported an error with no adapters
  (`CapabilityUnavailable` at start-up, which is the correct response). Wi-Fi on the same machine
  loaded its firmware normally.
- **What cleared it.** Unbinding and rebinding the controller's USB port (the one device, not the
  driver) made BlueZ list a controller again, BlueRoute report Healthy with one adapter, and C
  hear H's BlueRoute advertisement. A full power drain and a BIOS Bluetooth toggle were not
  tried. Why the controller got stuck is not established (a stuck controller or a failing card are
  both possible), so this is a reset, not a repair. Both machines also restarted at about the same
  time on 2026-12-22 for a reason that was not established.

### RIG-36, part 5 on the rig (2026-12-23, default mode, one adapter pair)

Five runs of the bridge-removal test in default mode, with the part-5 build on H (the last two
with a build that also logs what the orphan watch holds, `host_orphans_watch`). Two recovered and
three did not.

- **Recovered (two runs).** The break was at second 0. The host check rebuilt the bridge about a
  second later and logged `recorded: 1, replaced: true, rebuilt: true`; `host_orphans_released`
  reported one client 3 to 4 seconds after the break; a new BNEP interface was bridged into the
  new bridge and the client's link was established and pinging with no loss about 12 to 15 seconds
  after the break. No listener rebind was refused. This is the first hardware evidence that
  treating a restored bridge as replaced and releasing the recorded sessions works in default
  mode.
- **Not recovered (three runs, the last of them with the watch logging).** The watch had the
  client recorded and counted the bridge as replaced, but the release did not finish until about
  four minutes later, after the client's link had dropped. For all of that time the host check
  held the host's transition guard, so every control-listener rebind was refused with
  `InvalidState: a conflicting BlueRoute network transition is already in progress` (20 refusals
  in one run). This explains the "`InvalidState` about every 12 s" seen in the 2026-12-20
  default-mode run. The step that did not return is most likely BlueZ's `Disconnect` call on the
  client's device, which had no time limit; the logs of those runs do not show it directly.
- **Not explained.** Why the same code was stuck in three runs and not in two. Nothing in the
  logs separates them: the number of devices the client had connected before the join was 1 in
  one successful run and 0 in the other. Later runs were also further from the controller reset.
- **What changed in the code.** The BlueZ disconnect during an orphan release is limited to 15
  seconds; on a timeout the pass ends with an error, the guard is released, and the client stays
  pending for the next pass (`host_orphans_bluez_disconnect` logs the time taken and the outcome).
- **The bounded build on the rig (one run, 2026-12-23).** The first BlueZ disconnect of the
  orphaned client did not return and was cut off at the 15 s limit (`host_orphans_bluez_disconnect`,
  `elapsed_ms` 15000, `failed`); the pass ended with an error, the host's transition guard was
  freed, and the client stayed pending. The next pass retried: the disconnect succeeded in about
  2 s, the client was released, and it was bridged again about 40 s after the break with 0% loss
  (`recovered by itself`). So the hang ended in a retry, as designed. One run only: the earlier
  runs failed three times in five, so more runs are needed before saying how often BlueZ hangs
  or whether the bound always recovers. Why BlueZ's first call hung is not known.
  A second run on the bounded build did not hang: the disconnect succeeded in about 2.5 s on the
  first try, the client was released and bridged again about 57 s after the break with 0% loss.
  So the hang is intermittent: once in two runs on this build, and three stuck passes in five
  runs before the bound.
- **Part 5 in routes mode (one run, 2026-12-23, bounded build).** The host recorded the client
  while it was bridged, saw its bridge as replaced and rebuilt at the break, and released the
  orphaned session two seconds later: BlueZ's disconnect succeeded in about 2.2 s, then the kernel
  session ended. The client was bridged again about 55 s after the break, with 0% loss on a
  10-packet ping (`recovered by itself`). This is the first routes-mode run of the part-5 code; the
  2026-12-20 routes-mode run, before it, did not recover. One run, one adapter pair, and the
  control listener's retire line at the break said the listener "lost durable network ownership",
  the same words as at the end of the run, when the network really is left. At the break the
  network was not lost: the supervision tick found the network still current but the control
  endpoint no longer the one the listener was bound to (the bridge was replaced and the address
  moved to a new MACVLAN), and retired the deaf listener so the control worker could bind a new one,
  which is the designed retire-and-rebind (T7d); the script's `listener=1` seven seconds later is
  the new one. Only the message was wrong, and it now says the endpoint moved. Read from the code
  and the journals. **Seen on the rig, 2026-12-24** (build `0ed3c6f` on both machines, C2 as the
  client, routes mode, one run): at the break the host logged "active NAP listener's control
  endpoint is no longer the one this network owns", then rebound, and the later "lost durable
  network ownership" line appeared only when the network was left at the end of the run. BlueZ's
  disconnect took 2.23 s, the host released the one client and repaired itself, and the client was
  bridged again with 0% loss (`recovered by itself`). The same build in default mode, one run: the
  host's BlueZ disconnect took 2.26 s and the client recovered by itself; the API reported 1.14 on
  both machines. One run each, one adapter pair.

- **Part 5, a batch of six on the current build (2026-12-24).** Build `0ed3c6f` on both machines,
  C2 as the client. One wrapper ran three rounds of default then routes mode back to back and saved
  each run's journal. All six recovered by themselves, and the client's 10-ping check afterwards
  lost nothing in any of them. BlueZ's disconnect succeeded every time and took 2.25 to 2.78 s
  (default 2.66, 2.25 and 2.41 s; routes 2.70, 2.58 and 2.78 s); none hung to the 15 s bound, and
  each run released one client. In all three routes runs the host logged "control endpoint is no
  longer the one this network owns" at the break and "lost durable network ownership" only when the
  network was left. With the two single runs earlier the same day, that is four of four in each
  mode on this build. One adapter pair; this says nothing about other adapters.

- **Part 5 with a different client machine (one run, 2026-12-23, default mode, bounded build).**
  Client C2 is a second machine: Ubuntu 22.04, kernel 6.8, BlueZ 5.64 and its own Bluetooth
  adapter, running a release build of the same commit made in an Ubuntu 22.04 container (the host's
  build needs a newer glibc). H's side is unchanged. At the break the host saw its bridge as
  replaced, BlueZ's disconnect succeeded in about 2.5 s, the orphaned session was released, and the
  client was bridged again within about 10 s with 0% loss (`recovered by itself`). This is the
  first part-5 result on a second client adapter. It is one run, and says nothing about other
  adapters. A setup lesson: C2 and H must be paired while H's network is running, or C2's record
  of H has no network service and the join is refused with "pair the two computers again while the
  host has its network running".
  The same client machine also recovered in routes mode (one run): the host released the session
  3 s after the break (BlueZ's disconnect took about 2.5 s) and the client was bridged again
  about 9 s after it, with 0% loss. The routes-mode switch on C2 was not read back from C2's
  journal; the post-run ping, which goes through the client's routing namespace, passed.

## Open

- **Throughput and latency under load in routes mode (open, narrowed):** the differences seen
  with the first client did not appear with a second client machine (see above), so routes mode
  is not slow by itself on this host; why the first client differed is not known, and that client
  is not available to test.
- **RIG-36:** a client does not reconnect after H's bridge is removed under it (above); fixed in
  software for a bridge the host rebuilds and, with part 5, for one NetworkManager puts back; the
  part-5 build recovered in two of five default-mode runs and, with the 15 s bound, in both runs
  since (one hung disconnect was cut off and retried; see above); the routes-mode run of the part-5
  build recovered once (above); more runs are not done.
- **Discoverability is only partly checked (2026-12-24):** BlueRoute still reports Healthy and
  hosting while a host's advertisement is not heard by anyone, when the adapter accepted it but
  the controller transmits nothing, because a host cannot hear its own advertisement (one adapter,
  and its receive side worked in the fault, so a scan by the host would not have caught it either).
  Two limited measures were chosen: the running host now reads BlueZ's `ActiveInstances` count
  and registers the advertisement again when it is 0 (it counts other programs' advertisements
  too, so it proves BlueZ lost everything, not that ours is registered, and an unreadable count is
  trusted), and a join that finds no advertisement now says the host's controller may not be
  transmitting although it reports Healthy. Seeing the advertisement from another computer, for
  example a connected member reporting it, was not built; it would need a protocol change and
  helps only hosts that already have a member.
- **Default-mode listener rebind:** explained by the stuck release above (the host check holds the
  transition guard, so the rebind is refused); the guard is now released after at most 15 seconds
  per client. Whether the BlueZ call still hangs on the rig, and why only in some runs, is open.
- Whether H's 15-second repair events stop after the fix on the running rig (the diagnostic
  window after the fixed build started was five seconds).

## Not run

- A second hub, routing between segments, and any application reaching a routed network (there
  is no entry point into the namespace yet; see the design note).
- Client reboot, NetworkManager restart (they would drop the wired and Wi-Fi links).
- Other adapters.
