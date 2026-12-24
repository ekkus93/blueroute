# BlueRoute consolidated specification

**Review baseline** · 2026-12-12 · `050cb4a2469eb6af8154ad4fc06c8d8975f58b48`  
**Reconciled against** · 2026-12-12 · `af56171` (C-03; see [the evidence
record](CODE_REVIEW_CONSOLIDATED_REMEDIATION_EVIDENCE.md#c-03-reconciliation-evidence))

**Role.** This file is a review summary of the design, not the governing specification.
[SPEC.md](SPEC.md) is the authoritative architecture and invariants, and [TODO.md](TODO.md) is the
authoritative detailed task register with dated results; they win where they differ. Rows and
paragraphs below describe the `050cb4a` review baseline unless they name a later commit or
decision. Control vocabulary, closure semantics and the local membership rule were reconciled
after C-02 on 2026-12-12 (C-03-05): see the "Host closure" row below, [SPEC.md](SPEC.md)
invariant 14 and [P5-PROTOCOL.md](P5-PROTOCOL.md).

This specification brings together the product design, current behavior, accepted decisions, and
release requirements. The [consolidated backlog](TODO_CONSOLIDATED.md) tracks implementation and
acceptance. The [original specification](SPEC.md), [original backlog](TODO.md), [architecture
decisions](ADR-INDEX.md), and linked evidence retain the chronology and detailed acceptance
procedures. Where a dated report describes an earlier build, use it for the conditions it actually
exercised.

## Product and platform

BlueRoute lets compatible Linux computers form a local IPv4 network over standard Bluetooth
PAN/BNEP, including where no Wi-Fi infrastructure is available. Ordinary applications such as SSH,
HTTP, file transfer, and TCP/UDP tools work over the resulting IP network using the Linux stack. The
desktop is the primary non-technical experience. The CLI serves administration and automation, and
the TUI provides a keyboard-driven interactive interface.

Debian 13 is the initial build and packaging target, with BlueZ, NetworkManager, systemd, system
D-Bus, and PolicyKit. A computer's usable roles depend on its controller, firmware, driver, kernel,
Bluetooth stack, and network backend. Model names identify test specimens. Runtime checks, observed
capabilities, and explicitly sourced policy determine eligibility. A node that can join as a PAN
user (PANU) can participate even when it cannot act as a network access point (NAP).

The Linux stack supplies Bluetooth and IP transport. Multi-hop networking uses IP routing across
separate PAN segments. Bluetooth Mesh, a custom networking stack, Wi-Fi mesh management, and a
universal connection limit or throughput guarantee are outside product scope. Internet sharing is a
later opt-in extension.

### Current implementation and evidence

| Area | Current behavior at the review baseline | Acceptance boundary |
| --- | --- | --- |
| Host and discovery | The daemon creates a named network, applies owned IPv4, registers a NAP and advertises the network ID. It restores persisted host state and has a normal running repair path. | Hosting has physical evidence. Advertisement retry landed in `13d185b`; C-01's recovery-boundary defect was fixed in `3e578b9` and covered through the repair entry point in `fc324c3`. On 2026-12-12 the rig passed adapter loss and return with repair in about 2 s and no daemon restart, discovery from the other computer, join and traffic ([record](BR-RIG-EVIDENCE-2026-12-12.md)). Qualification on the release candidate is open. Teardown ownership recheck landed in `1363700`; third-device physical preservation is open. |
| Join and reconnect | A default-off `experimental-join` build can join through the CLI, authenticate both roles, recover the client link, and leave. The published/default path keeps join closed. Since the baseline: a join refused before any link exists no longer blocks later joins (P6-011, `93e48cd`; automated end-to-end test open), and a host leave sends terminal `NetworkClosed` so joined clients stop reconnecting and say so (P7-006, rig pass; C-02 adds adverse failure requirements still open). | One two-machine pair exercised authenticated join and traffic. Reboot, multiple clients, sustained two-way contention, additional adapters, and the maintainer's gate decision remain open. |
| Host closure (since `8512c66`, C-02; durable guard since CCR-R1, 2026-12-13) | A host leave checks first (refused: nothing changes and nobody is told). It then writes a preparation record and the older-reader guard (membership role unknown), each checked, and durably commits a closing intent. A failure before the commit rolls both back and hosting continues; until that is undone, diagnostics show `unresolved_leave` and health is Degraded (CCR-R1). After the commit it attempts to tell authenticated clients with the terminal `NetworkClosed` (best effort; a completed write is not receipt and nothing acknowledges it, CCR-R2; 500 ms per session capped at 5 s, scoped to the listener generation, new admissions refused), tears down and saves `NotMember`. After the commit it is never undone: a cleanup failure returns `org.blueroute.Error.LeaveCleanupPending` (CLI exit 6), diagnostics show `closing_network`, health is Degraded, create and join are refused, and a repeated leave, the maintenance tick or startup finishes it. A client that receives `NetworkClosed` from its pinned host reports `NeedsAttention` ("the host closed this network") and stops reconnecting, but keeps `Member`: a peer message never changes local membership. An older peer cannot decode the message and sees an ordinary loss. | Software: `closure_tests` (18, including a private-bus test), mutation-checked; successful leave passed on the rig. Failed-leave and restart cases are covered in software only. On the candidate `6151bd1` (2026-12-12): host close, client leave and ordinary-loss recovery on the rig (CCR-QUALIFY-03), and package removal finishing a pending closure (`9750036`) on an installed client machine (CCR-QUALIFY-04). Status after a closure that startup or the tick finishes: `6151bd1` and the CCR-CLOSEOUT fix. CCR-R1 (2026-12-13): the crash and fault matrix over the production stores, and both earlier daemons' readers run against every durable combination (software only). CCR-R2: the pending-cleanup outcome claims the commit and never delivery, in every front end (software only). |
| Client interfaces | CLI commands use the shared daemon client. TUI and desktop expose create, leave, retry the host link, and rename through narrow, authorized commands. Desktop and TUI joining are unavailable. | The TUI refresh race (BR-01) was fixed in `a803616`. Production graphical join and a full accessibility pass remain open. |
| Topology and routes | Core models, planners, fake executors, and Linux route/forwarding adapters exist. The daemon has no live routed topology or route distribution. | Physical routing, hub reformation and topology failover remain open. |
| Diagnostics | Shared status, system capabilities, recent failures, owned interface detail, authenticated control peers, client reconnect state, and a support-bundle export are available. | Live topology and route observations are missing. The support-bundle overlapping-token defect (BR-04) was fixed in `9d499ec`; qualification on the candidate is open. |
| Debian lifecycle | The core and desktop packages build. Isolated dpkg checks and an installed-system Part A rerun passed. Part B exercised both cleanup roles and adapter/UI recovery on one pair. | Foreign-link preservation, expanded hardware coverage, and final lifecycle acceptance remain open. |
| Internet sharing | The default build refuses enablement. No gateway orchestration, DNS, default route, NAT, or firewall policy is installed. | Separate post-core-product work. |

The [December join evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md) and [rig
inventory](platforms/RIG-2026-12-11.md) distinguish traffic and recovery observations from release
acceptance. The [installed-system rerun](CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md) and [physical
removal record](CR-QUALIFY-B-EVIDENCE-2026-12-11.md) describe the tested cleanup cases.

## Architecture and ownership

```mermaid
flowchart LR
    CLI[CLI] --> Client[Shared daemon client]
    TUI[TUI] --> Client
    Desktop[Desktop UI] --> Bridge[Tauri Rust bridge]
    Bridge --> Client
    Client -->|System D-Bus| Daemon[BlueRoute daemon]
    Daemon --> Core[Domain policy]
    Daemon --> Store[Durable state]
    Daemon --> Linux[Linux adapters]
    Linux --> BlueZ[BlueZ]
    Linux --> NM[NetworkManager]
    Linux --> Kernel[Linux networking]
    Daemon <-->|Pinned TLS control over PAN| Peer[Peer daemon]
```

| Layer | Responsibility |
| --- | --- |
| `blueroute-core` | Hardware-independent identities, membership, capabilities, health, IPv4 allocation, topology, route and forwarding intent, retry/recovery policy, and errors. |
| `blueroute-protocol` | Typed local commands, responses, and events. Inter-node framing, session validation, and control messages. Shared presentation data and export redaction. |
| `blueroute-linux` | Bluetooth and IP backend traits and Linux implementations. BlueZ and NetworkManager operations, ownership inventories and leases, kernel observations, and secure durable storage. |
| `blueroute-client` | Typed local transport, owner/version validation, subscription lifecycle, watcher, and shared support-bundle collection. |
| `blueroute-daemon` | The authority for desired state, transitions, runtime ownership, control sessions, reconciliation, authorization, and diagnostics. It runs without a graphical login. |
| CLI, Ratatui TUI, Tauri desktop | Read typed snapshots and send explicitly supported commands through the shared client. Frontend shutdown leaves daemon-owned networking running. |

Keep backend-specific objects and operations out of the domain model and frontend code. A future
backend must fit the same ownership and observation contracts. The existing [backend contract
tests](P4-011-NETWORK-BACKEND-CONTRACTS.md) are the starting point for qualifying it.

The daemon serializes incompatible state transitions, protects installation state from concurrent
instances and maintenance, and distinguishes durable intent from observations. An observation that
identifies a resource by name, address, or device path must be backed by current ownership evidence
before privileged mutation. Full logical IDs and specific current resource identity carry ownership.
A stale handle cannot authorize action on a replacement.

## Domain and persistence

- A `NodeId` identifies an installation, a `NetworkId` identifies a logical network, and segment and
  link identifiers identify their own objects. IP addresses, Bluetooth addresses, interface names,
  and editable display names are mutable attributes. Renaming preserves keys, trust, and membership.
- A network has remembered membership, a display label, and peer records. Trust and current
  membership are independent. Configuration and identity are validated at startup. Corrupt,
  inaccessible, or unsupported durable state fails visibly without silently recreating an identity
  or resetting trust.
- The membership file is historically named `memberships-v1`. Its internal schema is v3. The
  explicit older-format migration chain preserves IDs, names, and peer state. Older v2 members are
  migrated as hosts because that schema predates joined clients. A v3 active member with an
  unresolved role cannot be treated as either role by assumption.
- Persist node identity, local display name, remembered networks, membership role, approvals,
  control keys/pins, the confirmed pending host, and the joiner's minimal host record as applicable.
  A stored BlueZ device path is an observation hint. Recover attachment, interface, lease, routes,
  links, and control session from live observations and authorized intent.
- Persist sensitive data under the protected state-directory boundary. Use owner-only file modes,
  reject unsafe file and directory identities as required by each store, use atomic state
  replacement, and preserve enough state to recover safely after an interruption. Keep key material
  and credentials out of logs and diagnostic exports.
- Capabilities distinguish support for PANU, NAP, routing, the backend, and applicable
  power/link/gateway facts. Report whether a value was measured, observed, configured, conservative,
  or unknown. A configured peer ceiling is a policy bound. Radio capacity needs independent
  measurement. A peer's authenticated Hello facts are attributed claims for display.

See the [persistence contract](PERSISTENCE.md), [persistence review](P14-006-PERSISTENCE-REVIEW.md),
and [platform matrix format](platforms/CAPABILITY_MATRIX.md).

## Local API and authorization

The current semantic API is **1.14**. Service and interface are `org.blueroute.Service1` and the
object path is `/org/blueroute/Service1`. A client accepts equal major versions and a server minor
at least as high as its own requirement. Commands, responses, and typed events have a deterministic
JSON codec with validated domain values. The public response schema changes additively within a
major version.

| Operation family | Contract |
| --- | --- |
| Status and diagnostics | `GetStatus`, `GetCapabilities`, `ListNetworks`, `ListNodes`, `GetNode`, `GetClientLink`, and `GetDiagnostics` are reads. Report unavailable or unknown data explicitly. |
| Network operation | `CreateNetwork`, `JoinNetwork`, `LeaveNetwork`, discovery start/stop, and `RetryClientReconnect` go through daemon authorization. The production join gate must be checked before link mutation. |
| Identity and trust | `SetDeviceName`, `TrustPeer`, `ForgetPeer`, `RecordJoinHost`, `ClearJoinHost`, and `EnrollPeerKey` require authorization. A pending host record grants no network membership. |
| Internet sharing | `SetInternetSharing` is reserved under a distinct authorization action and remains unavailable as an enabled feature. |

The shared client resolves the well-known service name to a unique owner. Version negotiation,
request, and response remain bound to that owner. A compatible owner that has relinquished the name
but remains connected may finish an in-flight operation. The successor must pass its own version
check for a later request. A lost reply never causes replay of a command that might have been
delivered.

An event subscription binds to one continuous ownership period. Idle owner loss, bus closure,
incompatible replacement, and relinquish-and-reacquire end the old subscription. Owner notifications
remain observable while validating events. The final ownership decision uses broker receive ordering
so queued obsolete events are suppressed. Stream draining and a bounded backlog preserve progress
under pressure. A lagged or retired subscription releases match streams and leads to fresh
negotiation. The explicit `reconnect(timeout)` operation bounds the combined read-only lookup,
Version negotiation, and retry waits, checks the deadline before dispatch and before accepting an
outcome, and sends nothing with a zero budget. The frontend watcher has its own bounded reconnect
schedule and may use owner-appearance notices as wake hints.

After state updates, the daemon emits `StateChanged(revision)` as a snapshot invalidation. Revision
orders emissions within one daemon process. Startup, committed mutations, runtime observations,
discovery and peer updates must converge to an observable final snapshot. Sampling cannot block the
emitter, including during shutdown. A failed signal retains pending invalidation and cannot undo a
successful operation. Failed reads must not cause a recurring stream of self-triggered reloads. Read
again when a compatible subscription starts. During an in-flight snapshot read, coalesce incoming
invalidations into at least one trailing read. Mark retained data stale when disconnected and
discard late results from a disposed UI effect or obsolete owner as applicable.

Only root owns the service name. Read-only inspection works for intended local users. Every
privileged mutation uses the broker-supplied identity and a daemon-side PolicyKit decision. A
missing authority or unsuccessful authorization fails closed. The shipped ordinary modify action
allows an administrator prompt in remote sessions with an agent. Active local sessions can retain
authentication according to policy. In sessions without an agent, the UI explains the problem and
may name the equivalent administrator command. The frontend never invokes privilege escalation on
the user's behalf.

Classify D-Bus failures by exact name. `AddressConflict` and `PeerAuthenticationFailed` are distinct
BlueRoute error types. API 1.10 keeps the standard `AccessDenied` name for PolicyKit refusals and
can include a reason distinguishing a dismissed prompt, an unavailable prompt, and a caller that is
forbidden by policy. Unknown or older refusal codes fall back to ordinary denial handling. Use the
established CLI statuses 0 success, 1 operational failure, 2 usage/configuration, 3
unavailable/incompatible daemon, 4 authorization/peer authentication, and 5 unsupported capability.

See the [wire contract](P5-PROTOCOL.md), [authorization policy](P5-007-AUTHORIZATION.md), [client
contract](P5-005-CLIENT.md), and [owner/queue/reconnect
requirements](CODE_REVIEW_RECONNECT_DISPATCH_SPEC.md).

## Single-star networking

### Discover, create, and address

1. Discover BlueZ service owners, powered adapters, devices and local backend capabilities through
   typed interfaces. Discovery lifecycle is bounded and stoppable. The LE advertisement contains the
   logical network ID and is a candidate locator, with no authority over membership or trust.
2. Check fresh hosting capability and current backend prerequisites before creation. Choose a new
   network identity and a deterministic private IPv4 segment from the configured pool. Detect
   overlap against live local addresses and non-default IPv4 routes, including foreign networks. A
   conflicting candidate can be retried with a different network identity within the bounded create
   policy. Re-observe and exempt only the exact owned address and connected prefix when restoring
   it.
3. Create the owned NetworkManager bridge and address with the supported settings, register the NAP
   through BlueZ `NetworkServer1`, and publish discovery. Commit host membership and publish its
   state after required setup. On failure, unwind acquired resources and keep actionable evidence if
   rollback cannot finish.
4. NetworkManager owns the client PANU profile and lease. The single-star plan derives host and
   first-client addresses deterministically. Multi-client operation requires documented per-peer
   allocation with unique, conflict-checked addresses and restart-safe ownership, then
   representative capacity tests. The authenticated control-session ceiling and the physical PANU
   attachment limit are separate.

The [PAN backend ADR](P1-004-PAN-BOUNDARY-ADR.md) explains the BlueZ and NetworkManager split. The
[IPv4 allocation record](P6-005-IPV4-ALLOCATION.md) describes the bootstrap plan and validation.
DHCP or another allocator can be evaluated through the addressing/backend contract without changing
logical identity.

### Enroll and join

Bluetooth pairing and BlueRoute approval are different decisions. The initial operator enrollment
confirms each peer's full logical ID and control-key fingerprint through an independent channel. The
joiner stores the expected network, host node, and SPKI fingerprint. The host enrolls the joiner's
node and fingerprint. Repeating the same enrollment is idempotent. Changing an existing key requires
explicit revocation and enrollment under the trust policy.

For a join with the gate enabled, the daemon checks authorization and dependencies, locates the
expected host using an untrusted hint, activates the owned PANU profile and observes the lease,
verifies the host over the pinned control connection, and rechecks approval at commit. Only then
does it record client membership and publish success. Reverse-order rollback closes the session and
removes proven owned changes. A provably clean failure permits retry. An unresolved failure retains
enough intent and ownership proof for reconciliation. Ordinary builds retain the default-off
compile-time gate and refuse the production join path before acquiring resources. Opening it
requires the maintainer decision and evidence in P6-004.

### Leave, restart, and recover

- A host stops advertising and accepting new attachments, tears down its owned NAP sessions and
  backend state, and clears membership after successful cleanup. Existing cleanup uses whole-device
  BlueZ disconnect for NAP clients whose channels persisted after unregister. Since `1363700` the
  exact bridge is re-observed as this network's own before any client is disconnected. By
  maintainer decision (2026-12-12, `b1ee6a5`), disconnecting a client device that is proven
  attached to the owned bridge also drops that same peer's other profiles; this is accepted.
  Other devices, and a peer's links to third devices, stay protected. The physical third-device
  comparison remains open under BR-02 ([decision](CR-F5-REMOVAL-CLEANUP.md)).
- A joined client stops its supervisor, proves the recorded attachment belongs to this network,
  disconnects it when present, independently observes it gone, removes the owned profile last, and
  clears membership only after success. A missing/corrupt record without equivalent live proof must
  retain state and produce a retryable diagnostic (`7d944a4`). By maintainer decision
  (2026-12-12, `d800003`), a missing host device object (unpaired) or no Bluetooth adapter at all
  counts as the link being gone for this client leave only; package removal keeps the stricter
  rule that an unresolved device stays inconclusive and fails cleanup
  ([decision](P6-004-JOIN-ORCHESTRATION.md)). BR-06's remaining restart and partial-state cases
  stay open.
- Startup and running recovery use persisted role and the latest observations. A host restores
  bridge, IPv4, NAP, and advertisement. A client adopts or restores its exact owned endpoint and
  authenticated session. Recovery must retry unfinished components independently, including an
  advertisement that failed after successful NAP registration. Health reflects the complete current
  serving state.
- Service and relevant device/address changes wake reconciliation through filtered notifications.
  Periodic checks cover missed notices. The current host fallback is 15 seconds with a one-second
  coalescing window for notices. Logind wake requests a host check and can restart an exhausted
  client reconnect. Physical suspend/resume remains unqualified.
- Client reconnect is bounded, cancellable, and avoids duplicate concurrent attempts. The current
  default is 25 attempts with delays starting at 2 seconds and capped at 60 seconds. Older rig
  results used a different attempt budget. Exhaustion keeps membership and exposes a reason and
  manual retry. When waiting for a powered adapter, recovery can resume after its return. Explicit
  retry while connected or already reconnecting succeeds without starting another run.
- Capability loss and operational failures produce typed health and link states. Required service
  absence can be Error, reconnection progress should be visible, and a node can remain usable for a
  supported role. Maintain state during transient failures and preserve foreign resources and
  existing default routes.

See the [join design](P6-004-JOIN-ORCHESTRATION.md), [client restart
design](P6-009-CLIENT-RECONCILIATION.md), and [remaining hardware
scenarios](HARDWARE_ACCEPTANCE_BACKLOG.md).

## Inter-node control and trust

The control plane uses TCP over the PAN and mutually authenticated TLS 1.3 with explicitly enrolled
SPKI key pins. A session requires proof of key possession and current durable, network-scoped
approval. The exporter-bound Hello/HelloAck binds logical peer, network, channel, protocol version,
and directional transcript. Source IP, MAC, Bluetooth pairing, and display metadata alone authorize
no action. Revalidate ownership and approval before accepting a session and during supervision.
Revocation ends the affected session and prevents reuse of the old key or generation. A healthy
unrelated session survives a peer's failure.

The current control wire accepts Hello, HelloAck, Heartbeat, and Goodbye with bounded strict JSON
frames, checked length before allocation, replay protection, scope checks, and monotonic session
lifecycle. The current frame payload limit is 16 KiB. Truncated, malformed, oversized, out-of-order,
unknown, and cross-network input fails closed. Input claims remain separate from locally observed
facts. Session IDs, retry bookkeeping and cleanup are generation-scoped, so late teardown cannot
retire a replacement.

The daemon bounds pending handshakes, active sessions, message I/O, and teardown. A stalled
handshake cannot block unrelated accepted sessions, revocation, or worker shutdown. The current host
limits pending handshakes to four with a 15-second handshake budget and supervises live ownership
and durable approval on a roughly one-second interval. The separate admission ceiling is sourced
from local policy. Refusing a control session does not free a radio slot for an already attached
PANU device.

The current wire has no topology, route, or peer-membership mutation message. The [control transport
decision](P7-001-CONTROL-TRANSPORT.md) and [threat model](P14-001-THREAT-MODEL.md) govern
authorization, validation, and protocol evolution.

## Routed topology

The routed product uses distinct private prefixes per PAN segment with kernel IPv4 forwarding
between eligible segments. Keep discovered candidate neighbors separate from verified active edges.
Model link quality, path cost, loss, adapter capacity, and local authorization as inputs. Prefer
stable working paths. Use deterministic tie-breaking, hysteresis, bounded retry, and
make-before-break ordering where resources allow.

Graph insertion and update must be deterministic and failure-atomic. Validate endpoints, segment
identity, and agreement with the segment's NAP before modifying indexes. Identical insertion
preserves attached members, and invalid ID rebinding changes nothing. Removing one link must keep
any membership still supported by another link or an explicit valid entry. Derive graph membership
from the receiving graph's observations.

The accepted P8-005 direction uses authenticated, origin-signed link-state records and local route
calculation, with no peer-supplied kernel route. Link-state must be fresh and bounded, protected
against sequence rollback and replay, and tied to a known origin key for the network. A live graph
edge requires agreement from both endpoints with the same valid segment. Transit requires explicit
network-scoped router approval in addition to relevant capability. The proposed multi-segment role
model must preserve v3 state on migration and support a node that hosts one segment and joins
another under the same network. Host-mediated pin distribution is the accepted design direction. Its
authority, revocation, and relay behavior need the reviewed wire and threat-model contract before
production use.

Start with deterministic software models, then a read-only runtime graph, then owned Linux route
application and forwarding behind the appropriate gate. Each route must have a valid identity
binding, next hop, metric, and ownership. Never adopt foreign routes, addresses, or default routes.
On loss or expiry, withdraw affected owned routes or choose a verified alternate; reflect
unreachable state when none exists. Forwarding is enabled only for observed, authorized transit and
restored according to its recorded baseline. NAT and firewall changes belong to future gateway
policy. The v1 routing design retains BlueRoute-owned planning and defers Babel by default.

See the [link-state design](P8-005-TOPOLOGY-DISTRIBUTION.md), [routing
decision](P8-009-DYNAMIC-ROUTING-ADR.md), and [software integration
backlog](TODO_CONSOLIDATED.md#p8--routed-topology).

## Frontends and diagnostics

- **CLI.** Provide discoverable help, stable `--json` output and exit codes, explicit confirmations
  where required, and typed read and mutation commands through `blueroute-client`. Cover status,
  networks, devices, trust/enrollment, capabilities, discovery, diagnostics, export, and client
  recovery. Document which commands require a join-capable test build.
- **TUI.** Provide Network, Devices, Diagnose, and Settings with accessible keyboard focus,
  navigation, resize, exit, actionable errors, and reconnection status. Current fixed daemon
  mutations are create, leave, retry, and rename. Trust and key enrollment remain CLI operations.
  Closing the TUI restores the terminal and releases observation resources.
- **Desktop.** Provide actionable first-run readiness, create/leave, nearby selection and trust when
  join is enabled, network and device views, recovery, and settings. Display labels in plain
  language and fold advanced details. Provide keyboard flow, visible focus, semantic labels,
  contrast, and reduced-motion behavior. The Rust bridge grants only fixed calls and a constrained
  support-bundle save. Web content cannot choose filesystem paths, run a command, or access system
  D-Bus directly.
- **Live state.** Shared read APIs deliver typed data. Show availability, provenance and freshness
  clearly. A list of authenticated control peers is evidence of sessions. A physical or
  routed-device count requires its own live observation. Separate local health and peer-reported
  facts from inferred or unknown reachability.
- **Diagnostics and support.** Include daemon/API/kernel and backend versions, adapter and driver
  inventory, sourced capabilities, current membership and client-link phase, owned interfaces and
  addresses, peers and recent typed failures. Add live routes and topology as they are wired. Export
  through the shared collector, which produces a new owner-only file and never overwrites an
  existing one. Pseudonymize identifying values consistently across structured fields and free text,
  including overlapping names and IDs. State what information the export retains and tell the user
  to review it before sharing.
- **Logging.** Use structured journald events for state transitions, request outcome, and safe error
  categories. Bound retained failure history and repetitive output. Exclude credentials, private
  keys, payloads, and untrusted labels from structured request logs.

See the [user guide](USER_GUIDE.md), [administrator guide](ADMINISTRATOR.md), and [troubleshooting
guide](TROUBLESHOOTING.md). The backlog tracks places where current wording still disagrees with
shipped behavior.

## Packaging and maintenance

Debian ships `blueroute` for the daemon, CLI, TUI, unit and system policy. A separate
`blueroute-desktop` package supplies the desktop binary, embedded frontend, launcher, and icon.
Service activation starts the daemon and reconciles existing membership. An empty installation
creates no network or gateway. Systemd captures daemon logs, limits restarts, and protects the state
directory.

| Lifecycle operation | Required outcome |
| --- | --- |
| Start or restart | Discover and re-observe current state. Restore known role and ownership without consulting frontend lifetime. |
| Upgrade | Preserve identity, trust and network intent. Migrate supported state and restart according to the package policy. Keep remove/purge operations out of the upgrade path. |
| Remove or deconfigure | Stop the service, serialize maintenance against daemon startup, clean verified installation-owned runtime state and preserve durable user data. Report undetermined teardown as failure with enough state to retry. |
| Abort or retry | Retain the executable and metadata needed to recover, restore service eligibility on abort, and re-observe partial work on retry. |
| Purge | Delete retained state after successful runtime cleanup. Preserve foreign state and settings. |
| Reinstall | Restore service eligibility and combine retained state with current safe observations. |

The stopped-service helper is root-only, bounded, and has a fixed maintenance entry point. Hold the
instance lock and use the removal marker to keep writers quiescent. Inventory owned resources by
full IDs. Preserve unknown active roles, orphaned client records, unresolved PANU ownership, and
uncertain backend observations for retry. Continue safely independent cleanup on partial failure.
Verify absence before destroying ownership evidence. Ill-defined scope does not justify
disconnecting an unrelated Bluetooth profile, deleting a foreign bridge, or restoring someone else's
forwarding setting. Current single-star daemon builds install no routed forwarding, NAT, or firewall
state. If routed or gateway code later creates any of them, its disable, leave and maintenance paths
need equivalent ownership and baseline protections.

Production networking uses typed system interfaces. The current BNEP module has two kernel ioctl
call sites explicitly permitted by CI, while repository guidance still states that unsafe Rust is
forbidden. Resolve that policy discrepancy before calling the cleanup boundary closed. See the
[package manifest](P15-001-PACKAGE-MANIFEST.md), [removal design](CR-F5-REMOVAL-CLEANUP.md), and
[qualification procedure](CR-QUALIFY-PROCEDURE.md).

## Future Internet sharing and optional work

Internet sharing stays off by default and separate from local networking. Later work must
distinguish a present uplink, verified external reachability, and a user's explicit willingness to
share. Ethernet, Wi-Fi, cellular, and other uplinks may be considered. A gateway design needs
authenticated advertisements and withdrawal, suitable path selection and failover, scoped forwarding
and firewall policy, NAT where needed, DNS behavior, and clean disable/leave/uninstall. Security
review and physical direct- and multi-hop acceptance precede enablement.

IPv6/ULA, invitations and QR enrollment, topology visualization, battery-aware policy, additional
Linux backends/distributions, remote administration, multi-adapter policy, and a versioned
capability cache are optional work. Any remote management design requires a separate authentication
and privilege model. Cache entries require provenance and an invalidation policy consistent with
live observations.

## Validation and release

- **Deterministic checks.** Run pinned Rust formatting, workspace check, strict Clippy, locked
  tests, and the frontend locked install, formatting, lint, type checks, tests and build. Exercise
  permission, migration, regression sensitivity, backend observations, rollback, cancellation,
  replay, owner loss, and malformed input. Use real private D-Bus and isolated package tests for the
  actual service boundaries.
- **System simulation.** Use fake services and isolated namespace/veth tests where appropriate for
  interface/route/forwarding behaviors. Results apply to the simulated Linux behavior.
- **Installed and physical qualification.** Record the date, source SHA, build commands and artifact
  hashes, actual computer/controller/driver/firmware, distribution, kernel, BlueZ, backend, systemd
  and authorization environment, topology, commands, independent observations, isolation from
  alternate paths, failures and cleanup. Scope conclusions to the tested candidate and combination.
  Track idle/active CPU, memory, scan cost, throughput, latency, loss, contention and recovery where
  relevant.
- **Support claims.** Publish tested configurations and limitations separately from the development
  baseline and expected compatibility. Each support claim needs reproducible acceptance evidence.
  Record platform-specific role, performance, and concurrency results.
- **First useful milestone.** On two compatible nodes, demonstrate daemon-managed create and
  authenticated join, automatic IPv4, ordinary TCP/UDP without infrastructure, verified PAN path
  isolation, clean teardown, restart reconciliation, and useful diagnostics. The December
  experiments establish several clauses on one pair. The default gate and other required cases
  remain open.
- **v1 local-network release.** Require reliable graphical create/discover/join/leave,
  UI-independent networking, recovery on representative platforms, physically demonstrated routed
  stars with failover where applicable, documented heterogeneous and client-only behavior, a current
  support matrix, clean install/upgrade/removal on identified targets, exact-build CI and security
  review. Shared CLI/TUI/desktop state and accessible diagnostics are part of acceptance. Internet
  sharing stays disabled until its own requirements pass.

Use the [development guide](DEVELOPMENT.md) for commands, the [hardware
backlog](HARDWARE_ACCEPTANCE_BACKLOG.md) for test procedures, and the [support matrix
draft](P17-005-SUPPORT-MATRIX-DRAFT.md) for existing evidence scope.
