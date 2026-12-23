# P9-004 RIG-36: a client's BNEP session orphaned by a removed bridge

Status: parts 1, 2, 3 and 5 implemented (the `blueroute-linux` functions, the daemon's host runtime,
the private-bus integration test, and detecting a replaced bridge by its kernel index); part 4, the rig run, passed
in routes mode and failed in default mode for parts 1 and 2 and has not been run for part 5. The
evidence is in
[the rig evidence](P9-004-RIG-ROUTES-EVIDENCE-2026-12-20.md#a-bridge-removed-under-a-live-client--rig-36).

## The defect

When a host's own bridge is removed under a connected client, the running host check
(`reassert_host`, every 15 seconds) recreates the bridge and its address, and nothing else. The
client's kernel BNEP session survives: its interface has no master, the new bridge has no ports,
and the client's PAN connection still looks active to the client, so it retries its control
connection over a link that leads nowhere. It never reconnects. This was observed in routes mode
(with a check on the kernel interfaces) and in default mode (without it). The header of
`crates/blueroute-linux/src/bnep.rs` (RIG-02) already describes the mechanism: BlueZ does not
record the NAP sessions it accepts, so nothing else ends them.

## What the repair must do

After it recreates the bridge, the host ends the sessions of the clients it had bridged, so that
each client's link drops and its own reconnect logic connects again. BlueZ then accepts the new
connection and bridges it into the new bridge by name. The NAP stays registered with BlueZ, so
no new registration is needed.

## Options considered

1. **End the orphaned sessions (chosen).** It reuses `bridged_clients`, `end_client_sessions`
   and `BluezBackend::disconnect_device` in the RIG-02 order (BlueZ drops the device, then the
   kernel session ends). It adds no `unsafe` and no new kernel interface. The client sees an
   ordinary disconnect.
2. **Re-attach the orphaned interface to the new bridge.** The client would not notice. But
   adding a bridge port needs either an `ioctl` (`unsafe`, which the workspace allows only for
   the two BNEP calls) or a new netlink path, and it leaves the client's and BlueZ's stale state
   in place. Not chosen.
3. **Ask NetworkManager.** It owns the bridge, not the BNEP interfaces. Not an option.

## Ownership: which sessions may be ended

The rule is unchanged: only a session BlueRoute accepted for this network is touched, and today
that is proved by the interface being a port of the network's own bridge. After the bridge is
removed that proof is gone, so it has to come from an earlier observation:

- Each running-check pass, while the bridge exists and is healthy, records the clients bridged
  into it (peer, adapter and interface name). That is one directory read and one control-socket
  read, 15 seconds apart.
- After a repair that recreated the bridge, a recorded client is **orphaned** only if all of
  these hold: its NAP session (same peer, NAP role, same interface name) is still listed, and
  its interface has no master. A session now bridged anywhere, a session of another role, a
  session of a peer that was never recorded and a session on a different interface are never
  touched.

## Parts

1. **`blueroute-linux`:** a way to read an interface's master (`BnepControl`), and
   `orphaned_clients(control, bridge, recorded)` returning the clients above. Unit tests against a
   fake control, including every case that must not be ended.
2. **The daemon's host runtime (`host_orphans.rs`, done):** each running-check pass records the
   bridged clients while the bridge was not rebuilt, and after a pass that rebuilt it, ends the
   orphaned ones in the RIG-02 order (`release_clients`, shared with client leave). A release
   that fails, or a check that cannot read, keeps its clients pending and the next pass retries
   them without waiting for another rebuilt bridge; a pending client that has gone by then is
   not released. The record is kept across a rebuilt pass and reset when a host starts or stops.
   The BlueZ and BNEP calls go behind the existing
   host-bluetooth seam so the sequencing is tested without a radio. Tests: the order, a failed
   disconnect that is retried on the next pass, and that nothing is ended when the bridge was
   not recreated.
3. **SPEC and CLAUDE.md:** SPEC section on the running check gains this repair in the same
   change as the code. An integration test with a stand-in kernel BNEP table (like the host
   actuator's) if the existing fakes can model a removed bridge. Done: `host_orphans::bus_tests` runs the real `BluezBackend` against a stand-in BlueZ and a
   stand-in kernel table that tracks each session's bridge: after a replaced bridge only the client
   that was not bridged again is released, BlueZ first, then the kernel session.
4. **The rig:** the bridge-removal test again, in routes mode and in default mode, expecting the
   client to reconnect and a new BNEP interface bridged into the new bridge. First run of the
   part 1 and 2 build: routes mode recovered, default mode did not (see the evidence document):
   the part-2 trigger was "this pass rebuilt the bridge", and in default mode the bridge was back
   before the host check ran.
5. **Detect the replacement, not the repair (done in software):** `interface_index` in
   `blueroute-linux` reads the bridge's kernel index; the watch notes it each pass and counts the
   bridge as replaced when this pass rebuilt it, when its index differs from the last seen, or
   when it was missing at an earlier pass. A pass with the bridge missing keeps the record (an
   empty list would erase who was there). Each release is logged as `host_orphans_released` with
   a count only, so the rig run can tell the repair from the client reconnecting on its own.
   Needs its own rig run, in both modes.

## Known limits

- A client that joined in the 15 seconds before the bridge was removed was not recorded and
  stays orphaned until it leaves and joins again.
- A daemon restart between the removal and the repair loses the record. The same applies.
- This repairs the bridge being removed under a live client. It says nothing about how often
  NetworkManager does that by itself, which was not shown.
- Hardware evidence is one adapter pair.
