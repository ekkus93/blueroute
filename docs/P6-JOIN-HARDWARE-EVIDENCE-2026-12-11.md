# P6 join hardware evidence — 2026-12-11 (two-machine rig)

**Result:** a BlueRoute join between two machines works on this rig, and holds up under traffic,
restarts, link loss and key revocation once eight defects found here were fixed (RIG-10..13,
RIG-16 and RIG-18 behaviour, RIG-12 reporting; all in `be9ed69`). Every case that could be run on
two machines **PASSED** with the fixed builds. Cases that need a reboot of the client, a
NetworkManager restart, a third device or physical movement were **not run** and are listed at the
end. One limitation of this link was found: under two-way bulk load the client's uplink can starve
long enough for the control session to expire (it recovers by itself).

This is evidence for **this pair of adapters only** (CLAUDE.md: never generalize one adapter's
result). It does not by itself open production join; that is a separate decision.

Earlier the same day the first-ever join and Part B removal ran on the same rig:
[CR-QUALIFY-B-EVIDENCE-2026-12-11.md](CR-QUALIFY-B-EVIDENCE-2026-12-11.md). Host names and
Bluetooth addresses are replaced with roles below; NetworkIds are kept.

## Environment

Roles are reversed from the Part B record: the workstation hosts, the spare machine joins.

| | Host (H) | Client (C) |
| --- | --- | --- |
| Role | NAP host (`network create`, `peer enroll`) | PANU client (`network join`) |
| OS | Debian 13 (trixie) | Debian 13 (trixie) |
| Kernel | 6.12.118+deb13-amd64 | 6.12.69+deb13-amd64 |
| BlueZ | 5.82-1.1 | 5.82-1.1 |
| NetworkManager | 1.52.1-1 | 1.52.1-1 |
| Controller | Intel AX200 USB `8087:0029`, `btusb` | Intel USB `8087:0a2a`, `btusb` |
| Other Bluetooth state | two paired devices; one connected and streaming audio (A2DP) throughout | only H |
| Other networking | Wi-Fi, two wired links (one to C), Docker bridges | Wi-Fi (default route), wired link to H |

The wired link carries only SSH control. All checked traffic used the Bluetooth PAN (H's bridge
`brb-16ffbbbd` at 10.201.189.1/24, C's PAN interface at 10.201.189.2/24, no default route on
either). Wi-Fi and wired links stayed up throughout on both machines.

Builds, all `experimental-join` hardware-test builds of the commits that became `be9ed69`:
C ran the client fixes (RIG-10, 11, 13, 16, then 18); H ran the RIG-13 host fix. NetworkId
`16ffbbbd5d4f485440077875d0fcabda`.

## Defects found and fixed

| ID | What went wrong on the rig | Fix |
| --- | --- | --- |
| RIG-10 | The PANU profile was connected before NetworkManager had created the Bluetooth device for the host, so the join failed. | Wait up to 8 s for that device first. |
| RIG-11 | After a control failure that was proven clean, the same daemon still refused the next join. | Retire the failed session and mark the join reconciled. A correct-key join on the same daemon then took 3.9 s. |
| RIG-12 | A wrong host key was reported as `AccessDenied`, so the CLI told the user to fix PolicyKit. | New error `org.blueroute.Error.PeerAuthenticationFailed` (API 1.8); exit status stays 4, advice is about the host key. |
| RIG-13a | Under bulk transfer the host dropped healthy sessions about once a minute: a read that finished just after its 10 ms slice counted as the peer going silent. | Judge against the real 30 s idle deadline. |
| RIG-13b | After such a drop, the reconnect handshake ran out of its 5 s budget (bulk RTT was 1–3 s) and was reported as a key mismatch, which stops reconnecting for good. | Running out of time is retryable; the budget is 15 s on both sides. A real mismatch still stops at once. |
| RIG-13c | The client never read the host's frames: heartbeats piled up unread (Recv-Q 480 → 1440 bytes in 20 s) and a Goodbye was never seen. | The client drains frames every tick (Recv-Q now 0); Goodbye or close ends the session for a reconnect. |
| RIG-16 | After `bluetoothd` restarted, reconnect failed with "the client address segment is in use by another network": the address that came back with the link was judged against the snapshot taken before. | Observe again after re-establishing the link. Verified: recovery in 5.8 s. |
| RIG-18 | On a host, an owned address removed with `ip addr del` was never put back: the check read the profile, which still listed it. | Also read the live address from NetworkManager's device configuration. Verified: restored in 5 s. |
| RIG-19 | A join failed when discovery had not seen the host yet; the operator had to run `discover start` and retry for up to about 40 s. | The locator scans for up to 30 s (rereading every 0.5 s) and always stops the scan (`b302125`). Verified: joined in 4.6 s with discovery off, and discovery was off again afterwards. |
| RIG-20 | A host with a network used 7.8% CPU with nobody connected: every 250 ms tick re-read NetworkManager's profiles twice over D-Bus. | Accept only when a connection is waiting; supervise once a second (`b302125`). Measured on C: 7.8% → 1.0% hosting, 0.3% → 0.07% idle. With a live session: host (A) 0.58%, client (C) 2.63%. |
| RIG-21 | A host paired before it started hosting is cached without its network service, so NetworkManager offers no Bluetooth device for it and the join failed with "is it paired?". | Check BlueZ's cached service list first and say to pair again while the host is hosting. |
| RIG-22 | After that failure, which left nothing behind, every later join was refused ("requires runtime reconciliation") until the daemon restarted. | A failed link attempt frees the next join when NetworkManager has no profile owned by the network and BlueZ shows no network link to the host. Verified: the next join ran and succeeded. |
| RIG-23 | A joined client still used about 2.5% CPU (C). Profiling each 1 s supervision tick showed 23 ms of CPU, 19 ms of it rereading every NetworkManager profile to prove the address lease. | Reread NetworkManager every 5 s; the approval, BlueZ link, frame and heartbeat checks stay at 1 s. Open the bus connections once per session, and build proxies without zbus's property cache (it subscribed to and fetched every property on each first read). Measured on C: 2.53–2.58% (`b302125`) → 1.33–2.30% over four samples. |
| RIG-24 | A client whose address was removed from the live link by hand stopped at `needs_attention`, and `network reconnect` did not help: the check took the profile's address as live, and the device lookup compared the PAN interface with NetworkManager's Bluetooth device name (the host's address), so it could not see the live address either. | Count only live addresses (matching the device's `IpInterface` too), and activate the owned profile again when it runs without its address. Verified: restored after a daemon restart in 4 s; removed while connected, back and re-established within 8 s. |
| RIG-25 | After C's adapter was unplugged and replugged, `network leave` failed ("failed to read Bluetooth PAN Connected state"): BlueZ no longer had the host's device object, and zbus reports that `UnknownObject` in its `FDO` variant, which the "already gone" checks did not match. | Name D-Bus errors in both forms; a missing object or interface now counts as absent everywhere it is checked. |
| RIG-26 | A host whose adapter was unplugged and replugged stopped advertising and serving NAP, yet reported Healthy: BlueZ kept running, so the repair (which only looked for a `bluetoothd` restart) saw nothing to do. | The host check also notices that the adapter no longer lists the NAP service, clears the stale registration and registers the NAP and advertisement again. Verified: both back 11 s after the replug. |
| RIG-27 | A joined client still used 1.2–1.5% CPU (C, `bd95940` code). Per-step CPU of each 1 s tick, from a throwaway instrumented build: about 7 ms, of which 3.1 ms was the 5 s NetworkManager reread averaged out (10 ms to read every profile, 5 ms for every device and IPv4 configuration), 1.2 ms the BlueZ link check, about 2 ms the four approval checks (each reads the trust files) and 0.1 ms the heartbeat. Each D-Bus call cost about 0.4 ms of CPU on C. | Reread NetworkManager when it reports a change (profile added, changed or removed; device, IPv4 configuration or active connection changed), and every 30 s in case a notice is lost. The notices come over their own bus connection, filtered by the bus to signals from NetworkManager's current owner; a full queue there cannot hold up NetworkManager replies. The IPv4 observation also reuses the backend's bus connection instead of opening one per call. Verified on C: 0.85–0.98% CPU over three 60 s samples (was 1.2–1.5%), Healthy; an address deleted by hand from the client's link was noticed on the next tick (1.7 s), and the client reconnected and had its address back at 5.1 s. The approval checks are unchanged: they are what makes a revoked key take effect within a second. |
| RIG-28 | After RIG-27 a joined client used 0.85–0.98% CPU (C). The largest remaining part was the BlueZ link check: three property reads every second, about 1.2 ms of CPU per tick. | Recheck the BlueZ link when BlueZ reports a change to that peer (its device or network profile), to its adapter, or either object appearing or going away, and every 10 s in case a notice is lost. The bus filters the notices to these objects and to BlueZ's current owner, so other Bluetooth devices (such as headphones) cause no work. Verified on C: 0.67% CPU over a 60 s sample, Healthy. Disconnecting the Bluetooth network link from C was noticed within 1.3 s (the client showed not established at 0.27 s), and C reconnected at 4.5 s and was Healthy again; its wired link and Wi-Fi stayed up. |
| P6-010 budget | With C's host blocked on H, C made its 8 attempts and gave up after about 6.5 minutes (14:20–14:27); after the block was lifted it stayed given up for 3 minutes until Retry (`network reconnect`), which reconnected it in 9 s. | Maintainer decision: keep trying for about 30 minutes, still bounded. The default is now 25 attempts (2 s doubling to 60 s), `5533827`. Verified on C: blocked for 12 minutes, C was on attempt 12 and still retrying (past the old limit); 11 s after the block was lifted it was established again by itself and Healthy. H's headset stayed connected and C's wired link and Wi-Fi stayed up. |

## Results with the fixed builds

### Join and leave (P6-004)

| Case | Result |
| --- | --- |
| Join with the wrong host key | Refused; no profile, address or link left behind. |
| Join with the correct key on the same daemon | Established in 3.9 s (after RIG-11). |
| Leave | 0.7 s; nothing owned left. |
| Leave while waiting to reconnect | 0.28 s; no profile, address or link; pairing kept. |
| Rejoin after leave | Succeeded on the 4th try, after about 40 s of discovery (see notes). |

### Traffic (P6-006) and baseline (P1-005)

| Check | Result |
| --- | --- |
| Ping C→H, 100 packets | 100/100, avg 47.6 ms (19–91 ms); idle ping 28–32 ms |
| SSH over the PAN | PASS |
| 16 MiB TCP, C→H | PASS in 80 s, SHA-256 `341aacac…40df1` matches; no session drop |
| 16 MiB TCP, H→C | PASS in 79 s, same hash; no session drop |
| UDP 256 × 1 KiB, paced 10 ms | 0 lost, both directions |
| UDP 256 × 1 KiB, unpaced burst | lost 2 (C→H) and 5 (H→C); an earlier C→H burst lost 1 |
| iperf3 30 s, C→H | 1.62 Mbit/s received |
| iperf3 30 s, H→C | 1.64 Mbit/s received |
| Name resolution | the host's bare name does not resolve; `.local` resolves through mDNS to the wired address, not the PAN. Use PAN IP addresses. |

### Client restarts and link loss (P6-009, P6-010)

| Case | Result |
| --- | --- |
| Client daemon restart with a live link | `established` again in 2.3 s; same interface (link kept, not re-made). |
| `bluetoothd` restart on C | `established` in 5.75 s on a new PAN interface; ping OK (after RIG-16). |
| C's Bluetooth driver reloaded (`btusb`) | `established` in 7.8 s; C's Wi-Fi and wired link untouched. |
| Link blocked 20 s (H blocks C in BlueZ) | Loss seen within 1 s; `established` 12 s after unblocking. |
| Link blocked past the reconnect budget | 8 attempts, `gave_up` at +220 s, health Degraded, membership kept, no further attempts; `network reconnect` after unblocking → `established` in 6 s. |
| Session held idle | Connected and Healthy for 20 min without a drop. |

### Host restarts and revocation, seen from the client

H ran a timed script (09:43:16 start):

| Step on H | Seen on C |
| --- | --- |
| A: stop `blueroute.service` for 90 s, then start | Loss logged 1.4 s after the stop; reconnected after the start (a live session existed again before step B). |
| B: restart `blueroute.service` | Loss logged; reconnected (a live session existed again before step C). |
| C: `peer forget` C | Session lost, reconnect refused: `needs_attention` ("outbound PANU control TLS/Hello/registry admission failed"), health Degraded, and no further attempts for over 2 minutes. |
| D: `peer enroll` C again | `network reconnect` → `established` in 2.2 s; ping 3/3. |

The monitor that would have timed steps A and B to the second had expired; the journal shows each
loss and that a session was live again before the next step, which bounds each recovery under 50 s.

### Single host (P13-001..003, P6-008), on C

| Case | Result |
| --- | --- |
| `systemctl restart bluetooth` | `host_runtime_check` failed once, then `host_runtime_repaired` 15.5 s later; advertisement back; Healthy. |
| Owned address removed with `ip addr del` | Restored in 5 s (`host_runtime_repaired`); other active connections unchanged (after RIG-18; before it, never restored). |
| Owned address removed with `nmcli` | Not possible: NetworkManager refuses to remove the only address of a manual profile. |
| `systemctl stop bluetooth`, left stopped 40 s | Logged once, not every tick. Health was **Error**; the backlog expected Degraded, and the maintainer decided the same day that Error is right (nothing works until Bluetooth is back). Started again: Healthy in 4 s. |
| Leave after a failed restore | Restore failed with `AddressConflict` (a foreign dummy interface on the same range); `network leave` succeeded; no bridge, no owned profile, no advertisement; the foreign interface and its address untouched. |

## Adapter power-off and unplug (P13-004), on C

The unplug is simulated by unbinding and rebinding C's Bluetooth USB device from `btusb` (its Wi-Fi
is a separate PCIe card and its wired link a separate USB NIC). Final builds: client 022dd45c
(`p13a`), host da7ff41d (`p13b`).

| Case | Before the fixes | With them |
| --- | --- | --- |
| Client: adapter powered off 20 s | `needs_attention` ("no powered Bluetooth adapter"), Degraded, and it never reconnected after power-on (2+ min) | Same state while off; reconnected by itself 5 s after power-on, Healthy 10 s after |
| Client: adapter unplugged 20 s | Same; then `network leave` failed (RIG-25) | Health Error while gone (adapter missing); reconnected 5 s after the replug, Healthy 10 s after |
| Host: adapter powered off 25 s | Advertisement and NAP kept by BlueZ; Degraded while off, Healthy after | Same |
| Host: adapter unplugged 25 s | Error while gone; then Healthy with no advertisement and no NAP (RIG-26) | Error while gone; advertisement and NAP back, Healthy, 11 s after the replug |

A client that is waiting for its adapter keeps `needs_attention` with that reason, so the user is
told, and checks for a powered adapter every 2 s; `network reconnect` meanwhile is a no-op. A
client whose bounded retries ran out while no adapter was powered waits the same way.

Observation (BlueZ, not BlueRoute): in the first unplug run, C's BlueZ asked to confirm a passkey
3 s after the replug, had no agent to answer, and deleted its stored bond with A. BlueRoute never
removes devices. The same case on the next run kept the bond. Re-pairing restored it. The two
earlier bond losses on C this day may have the same cause.

Not run: a host repair followed by a client joining it (A was the only other machine and hosting);
multiple adapters (each machine has one); suspend/resume (P13-005: C cannot be suspended safely on
this rig). After a resume the same paths apply (bounded client reconnect with backoff, the client's
wait for an adapter, and the host's 15 s repair check), but that is untested.

## Limitation found: uplink starvation under two-way load

With iperf3 running in both directions at once, C→H carried 0 bytes for about 2 minutes (426
retransmits) while H→C ran at 1.6 Mbit/s. The control session expired correctly at 30 s and
recovered by itself afterwards; the link and address were unaffected. H's adapter was also
streaming audio to a headset, which may be the cause (not confirmed). This is a property of this
link, not a BlueRoute defect, but heavy two-way use can interrupt the control session here.

## Notes

- **Pairing must be stored.** C's adapter had `Pairable=false`, so pairing worked but no bond was
  stored, and restarting `bluetoothd` on C lost it. Setting `Pairable` and pairing again fixed it.
  A rig must check that both sides keep the bond before restart tests.
- **Health while `bluetoothd` is stopped** is Error (the capability probe classes "no BlueZ" as
  unsupported). The backlog expects Degraded. Either is defensible; the record keeps the backlog
  unticked for that line until it is decided.
- **Health after leave** can show the old Degraded for up to one 15 s check before turning
  Healthy.
- **Discovery** can take tens of seconds before `network join` finds the host; a join attempted
  earlier fails and must be retried.
- **`network reconnect` while connected** returned a generic failure ("already connected to the
  host") instead of a no-op. Fixed: it succeeds and starts nothing, also while a reconnect is
  already running.
- **Subcommand `--help`** printed the top-level help. Fixed: `blueroute network --help`,
  `blueroute help network` and `blueroute network reconnect --help` print that command's help.
- **CPU (RIG-20, RIG-23, fixed):** measured before the fixes at 1.5–2% idle and about 9% with a
  live session; see the defect table for the numbers after them. The 10 ms frame read once a second
  is not a cost (1.4 ms of CPU per tick). After RIG-27 and RIG-28 the client's remaining cost is
  mostly the once-a-second approval checks, kept so a revoked key takes effect within a second.

## Not run

- Client or host reboot (the spare machine is not rebooted on this rig).
- NetworkManager restart on either machine (it would drop the wired and Wi-Fi links).
- Adapter physically unplugged (simulated by unbinding the USB driver); range loss by walking away
  (simulated by blocking instead).
- Anything needing a third device: multiple clients, a PANU link to another device left alone.
- Host leave with NetworkManager stopped.
