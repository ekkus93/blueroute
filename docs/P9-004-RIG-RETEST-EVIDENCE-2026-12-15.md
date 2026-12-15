# P9-004 rig re-test evidence — 2026-12-15 (two-machine rig)

**Result:** with a client's address derived from its NodeId (T6d3c2a), joining, traffic, restarts,
link loss, leave and rejoin all **PASSED** on the same two-machine rig as the
[2026-12-11 join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md). With topology records and
acting switched on, the first run found two defects, RIG-30 and RIG-31. Both were fixed in
`4e28a4a` and `6290d0c`, and the cases that showed them then **PASSED**. A third, smaller defect
(RIG-32) was seen once and recovered by itself; it is still open.

This is evidence for **this pair of adapters only** (CLAUDE.md: never generalize one adapter's
result). Member hubs and moves between hubs need a third machine that can host and were **not
run**. Production join stays closed.

## Environment

The machines, adapters and software versions are those of the
[2026-12-11 environment table](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md#environment): the
workstation hosts (H), the spare machine joins (C). Roles replace host names and Bluetooth
addresses below. The wired link carried only SSH control; all checked traffic used the Bluetooth
PAN. Wi-Fi and wired links stayed up throughout on both machines.

Builds, all `experimental-join` hardware-test builds: `fa588ae` for the first run, then
`6290d0c` (which contains `4e28a4a`) for the re-run. Both machines ran the same build each time.

Before the first join, C's cached service list for H lacked the network service (NAP): the two
had last been paired while H was not hosting. Pairing again while H hosted fixed it. The first
pairing attempt left both sides unpaired: the probe ran while BlueZ was still removing the old
entry and saw a stale "paired" object. A second attempt paired both sides.

## Acting off (build `fa588ae`)

| Case | Result |
| --- | --- |
| Join | 6 s; C's address in the network's /24 ends in `.121`, as its NodeId gives, not `.2` |
| Ping C→H, 50 packets | 50/50, avg 32 ms |
| iperf3 20 s, each way | 1.64 Mbit/s C→H, 1.68 Mbit/s H→C |
| C daemon restart | `established` in 1.1 s, same interface and address |
| `bluetoothd` restart on C | loss seen within 1 s; `established` 8 s after the restart, same address; ping 10/10 |
| C blocks H in BlueZ for 20 s | loss seen within 1 s; `established` 7 s after unblocking, same address; pairing kept |
| Leave | no PAN interface and no BlueRoute profile left; Healthy |
| Rejoin | 6 s; same `.121` address |
| H daemon restart | C `established` again 2 s later |

## Acting on, first run (build `fa588ae`)

Both machines ran with `BLUEROUTE_TOPOLOGY_RECORDS=1` and `BLUEROUTE_TOPOLOGY_ACT=1` (a systemd
drop-in). H verified signed records from both nodes and proposed C as a client of H. C stayed
connected across both daemons' restarts and for 5 minutes after the plan was adopted. Then:

- **RIG-31:** after C's daemon restarted, H ended C's new control session before admitting it,
  and C could not get back in. A joined client signed no radio hint, so H's actuator could never
  name C's link, and its allow-list stayed empty. That allow-list gated control sessions, and
  records travel only over them, so C's first session got in only because the list did not exist
  yet.
- **RIG-30:** C's leave, run while C was reconnecting after that refusal, deleted C's profile;
  0.2 s later C's own reconnect run, already inside a step, added and activated it again. The
  leave reported success, but the link and profile stayed, and the next join was refused with
  `AddressConflict`. The leftover profile was removed by hand before the re-run.

## Acting on, re-run (build `6290d0c`)

| Case | Result |
| --- | --- |
| Join | 7 s, `.121`; H's proposed topology lists both records |
| C daemon restart after adoption (RIG-31) | H logged the old session ending and the new one active 1 s later; no refusal; ping 10/10 |
| Leave while C is reconnecting (C blocks H) (RIG-30) | the leave waited 14.4 s for the run to finish its step, then removed the profile; 25 s after unblocking: no profile, no address, no BNEP session, pairing kept |
| Rejoin | 6 s, `.121`; ping 10/10 |
| H daemon restart (RIG-31, before H holds C's record) | H admitted C again 1.7 s after the restart; Healthy and up past the next adoption; ping 10/10 |

Seen during the re-run:

- **RIG-32 (open):** once, with no action running, C's session ended because its periodic check
  of durable peer approval found the approval store briefly locked by another reader in the same
  daemon ("retry safely"), and treated that as an authorization failure. C reconnected at once;
  NetworkManager logged no change, so the link stayed up.
- For about 20 s after each start, C's member actuator logged a failed tick every 5 s ("attached
  to a device no verified record names") until H's record with its radio hint arrived. Nothing
  was changed; the noise is harmless.
- H's diagnostics still head the proposed topology "nothing acts on it", which is no longer true
  with acting on.
- The leave's wait came in under its 20 s limit, but not by a wide margin.
- **RIG-33 (open):** after acting was switched off on both machines (H restarted, then C 27 s
  later), C's first reconnect failed in setup ("TLS/Hello/registry admission failed") just as H
  logged the old session ending. C stopped at `needs_attention` with its link up, health
  Degraded, and did not retry. `network reconnect` was established 3 s later and Healthy.

## Not run

- Member hubs and moves between hubs (need a third machine that can host).
- Client reboot, NetworkManager restart (they would drop the wired and Wi-Fi links).
- Other adapters.
