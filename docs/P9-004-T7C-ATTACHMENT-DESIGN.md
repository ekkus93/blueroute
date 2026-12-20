# P9-004 T7c: putting live links into the routing namespace

Status: design note, 2026-12-18. Nothing here is built. It describes how the host's and the
client's live Bluetooth links move into the private routing namespace that T7b built and the
T7c supervisor already keeps (see [P9-004 design](P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md) and the
[Codex handoff](HANDOFF-2026-12-15-CODEX.md)). The switch `BLUEROUTE_TOPOLOGY_ROUTES=1` stays
off by default, and with it off nothing below changes anything.

## 1. What exists today

| Part | Host side (create, restore, repair) | Client side (join, restore, reconnect) |
|---|---|---|
| Link | BlueZ NAP on an owned NetworkManager bridge profile; IPv4 is already disabled on it | BlueZ PANU, connected by an owned NetworkManager profile |
| Address | `ensure_address` adds the planned address to the bridge through NetworkManager | NetworkManager applies the planned client address with the link |
| Proof of ownership | NetworkManager `user.data` on the profile and address | the same, plus a BlueZ attachment check |
| Control listener | `bind_guarded_control_listener` binds in the host namespace on that address | not applicable |
| Control dial | not applicable | `connect_registered_panu_control_session` dials in the host namespace from the leased address, bound to the PANU device |
| Leave | stop the host and remove the profile and address | `leave_client_observed` removes the owned profile and checks the link is gone |

The worker from T7b already offers what the new path needs: `attach` (a carrier plus a
planned address becomes a MACVLAN in the namespace), `attachments`,
`bind_guarded_control_listener`, `dial_control`, `detach` and `stop`. The Bluetooth sockets and
the carriers stay in the host namespace, because Linux 6.12 keeps them there.

## 2. The decision this note asks for

In routes mode the planned address lives on a MACVLAN inside the private namespace and no
longer on the carrier. One consequence has to be accepted on purpose:

- **A normal program on this computer cannot reach a routed BlueRoute network.** The address
  is in another namespace. Only BlueRoute's own control sockets, which the worker creates
  there and hands out, can use it.
- **The routing mode is therefore a different product mode, not a refinement.** It is the
  reason the switch is separate, off by default, and never turned on for single-star networks,
  which have hardware evidence.
- **How an application reaches the namespace is not designed.** Entering a namespace needs
  administrative privilege. A daemon-side helper or a proxy socket are the candidates, and
  that is its own note. Until it exists, routes mode proves routing, not usefulness.

## 3. Rules

1. **The mode is chosen once per daemon start** from the switches, and applies to every
   network the daemon touches. It is never mixed on one network.
2. **A mismatch fails closed.** At start-up, a network whose existing state is in the other
   mode (a host address on the bridge while routes mode is on, or the reverse) is reported and
   left alone. Leave works in both modes, because it removes by observed ownership.
3. **The carrier keeps the proof of ownership.** NetworkManager still owns the profile
   (`user.data`, scoped by NetworkId). The namespace holds only MACVLANs the writer created, so
   everything inside it is BlueRoute's by construction and no foreign state can be touched
   there.
4. **A crash leaves no address behind.** The kernel destroys the namespace, and the MACVLANs in
   it, when the daemon exits. Only the carrier profile survives, and restore re-attaches it.
   This is expected from the design and must be proven by a test, not assumed.
5. **The worker exists before anything attaches to it.** Join and create wait for it, and the
   supervisor's 5 s tick only repairs. A worker that cannot start fails the join or create
   before any mutation, so there is nothing to roll back.
6. **Leave is synchronous.** It stops the control sessions, detaches, removes the carrier
   profile, then stops the worker and waits for its teardown result. Any failure leaves the
   leave unresolved and retryable, exactly as host leave behaves today (C-02).
7. **SPEC changes first.** Moving the address out of NetworkManager changes an invariant in
   `docs/SPEC.md`, so the first slice updates it in the same commit.

## 4. Host side

- `start_host` still ensures the bridge profile, starts NAP and advertises. In routes mode it
  skips `ensure_address` and instead observes the bridge as a carrier
  (`PanCarrier::observe_bridge`) and calls `attach` with the hub's planned address.
- `observed_owned_host_addresses`, `reassert_host`, `prepare_stop_host` and `stop_host` read
  the address from the worker's `attachments()` instead of from NetworkManager. The check
  "exactly the planned address, on the planned interface" is the same check against a different
  source.
- A recreated bridge changes its interface index. The writer refuses a stale carrier, so repair
  detaches and attaches again from a fresh observation. It never edits a MACVLAN in place.
- The listener comes from the worker's `bind_guarded_control_listener`, which already observes
  and binds under one command so a detach cannot slip between them.

## 5. Client side

- Reconnect uses `connect_owned_panu_carrier`, which activates the profile with IPv4 off, then
  observes the interface and attaches the planned client address.
- `JoinIpLease` records the MACVLAN, so the join check `lease.interface() == link.interface()`
  is wrong in this mode. The link will carry which mode it is in, and the check compares the
  lease with the right interface for that mode. No other check is relaxed.
- The dial's pre-flight keeps every guard it has and swaps their source: the BlueZ attachment
  check is unchanged, and the NetworkManager address snapshot becomes "the worker lists this
  attachment, and the carrier has no IPv4 address of its own".
- As built in 3a, the dial's two mode-dependent parts are one `ControlTransport` on the route:
  the connect step, and an optional own proof of the lease. The carrier check stays out for now:
  an attachment that is live in the worker already proves the same carrier is still the one it
  rides on, and a later address on the carrier itself does not reach the namespace.
- The dial itself is split from the guards. Approval, pin, deadline, BlueZ and source-address
  checks stay in `connect_registered_panu_control_session`. Only the `connect` call becomes a
  parameter, which is `connect_tcp_from_ipv4_on_device` today and `dial_control` in routes mode.
  The finished stream goes into the same pinned TLS handshake.

## 6. Failure cases each slice must test

| Case | Required result |
|---|---|
| Worker cannot start at join or create | fails before any mutation, nothing to undo |
| Attach fails after the link is up | link and profile are removed as today, join guard is released only when that is proven |
| Attach fails on restore or repair | reported, retried on the next tick, the carrier is left alone |
| Detach fails on leave | leave stays unresolved and is retried, membership is kept |
| Worker stop fails on leave | same, and the worker is not reported gone |
| Daemon restarts with the other mode | reported, nothing changed, leave still works |
| Carrier replaced under a live attachment | the attachment is refused and rebuilt from a fresh observation |
| A foreign interface or address in the host namespace | never touched |

Each is written with a fake worker first, and a sabotage that keeps the old behaviour must
fail its test.

## 7. Slices

1. **Host seam (written 2026-12-18).** SPEC change, an addressing source for the host runtime, the worker-backed
   implementation, and the host failure tests above.
2. **Dial split (written 2026-12-18).** `connect_registered_panu_control_session` takes the connect step as a
   parameter. No behaviour change in the default mode.
3. **Client path (3a written 2026-12-18: the transport, the lease and the proofs. 3b-1 written: the uplink logic and the reconciler hooks. 3b-2 written: the system client and join runtimes branch on routes mode, still
not constructed by the daemon).** Carrier mode in join, restore and reconnect, the lease check, and the
   client failure tests.
4. **Ordering (4a written 2026-12-18: `RouteOwner::ensure` and `stop_network`, behind the
   `RouteWorkers` trait. 4b written 2026-12-20: the runtimes call them and `main` builds the mode
   through `RoutesMode`. 4c written 2026-12-20: the start-up mode-mismatch report and refusal, rule 2, for a host address
   left on its bridge).** Synchronous worker start before attach, and synchronous stop on leave, in
   `RouteOwner`. A create or join asks for its worker before it mutates anything; because it
   commits membership last, the worker is pinned (ten minutes at most, or until membership
   names the network) so the 5 s tick does not stop it. A failed teardown on leave is remembered
   and returned on every retry, so the leave stays unresolved until the daemon restarts.
5. **Namespace tests (written 2026-12-20, `routes_namespace_tests.rs`).** Both ends over stand-in
   carriers, including the crash case in rule 4 and the stale-carrier case. They found one
   defect, fixed in the same slice: an attachment whose carrier had been replaced was no longer
   live but still held its segment, so attaching again was refused until the worker restarted.
   `attach_pan` now removes a conflicting attachment that is no longer live and rebuilds it.

A host with no client is idle, not lost: its bridge has no carrier once a port has joined and
left, so a host bridge attachment is live without carrier (found on the first radio run,
2026-12-20; a PAN carrier still needs its carrier).

A control listener is bound to the MACVLAN device it was created on. The worker records that
device's kernel index at bind time and reports the endpoint as not current once the child has
another index, so the owner's existing retire-and-rebind loop replaces a listener that a rebuilt
child left deaf.

## 8. Not covered, still open

- **Hardware.** MACVLAN over BNEP has never run on a radio. The first test should be one
  carrier, one MACVLAN and one ping, before any of slices 3 to 5 is trusted on a rig. Routing
  between two hubs also needs a third computer that can host.
- **Return paths.** `rp_filter` and the namespace's other defaults have not been examined. A
  test inside the namespace must assert them, not assume them.
- **A segment that loses its hub.** What the routes do while the uplink is gone is undecided.
- **The application entry point** from section 2.
- **Logging.** The worker still prints with `eprintln!` where the rest of the daemon logs JSON.
