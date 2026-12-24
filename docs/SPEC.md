# BlueRoute Specification

**Project:** BlueRoute  
**Repository:** `ekkus93/blueroute`  
**Document status:** Initial architecture specification  
**Product target:** Linux computers with supported Bluetooth hardware and Bluetooth PAN support  
**Initial development environment:** Debian 13 with BlueZ, NetworkManager, and systemd  
**Initial physical test hardware:** Dell Chromebook 3100 units are one convenient validation platform, not a product requirement  

## 1. Purpose

BlueRoute is a friendly Linux application for creating ordinary TCP/IP networks over Bluetooth without requiring Wi-Fi infrastructure. It is intended to make Bluetooth PAN networking practical for non-expert users while retaining strong command-line, diagnostic, and automation interfaces for administrators and developers.

BlueRoute is a **general Linux networking product**, not a Dell Chromebook application. Any Linux computer should be a potential BlueRoute node when its operating system, Bluetooth adapter/driver, BlueZ stack, and Bluetooth PAN/BNEP support satisfy the documented runtime requirements. Hardware-specific behavior is discovered, measured, and represented as capability data rather than encoded as model-specific assumptions.

Dell Chromebook 3100 systems running Debian are useful early development machines because they are available for hands-on testing. They are test fixtures, not the definition of supported hardware.

BlueRoute uses standard Linux Bluetooth PAN facilities rather than Bluetooth Mesh as the IP transport. Bluetooth links use BNEP with PAN roles such as PANU and NAP. Linux IP routing connects multiple PAN segments when a larger or multi-hop topology is needed.

The project has one shared Rust networking engine and multiple front ends:

- a background daemon that owns network state and keeps networking alive when no UI is open;
- a command-line interface for scripting, administration, and diagnostics;
- a terminal user interface for interactive use without a graphical desktop;
- a Tauri desktop application designed for non-technical users.

A later release may optionally route client traffic to the Internet through a BlueRoute node that has another usable uplink such as Ethernet, Wi-Fi, cellular, USB networking, or another routed interface. Internet sharing is not required for the initial LAN release, but the architecture must allow it without redesigning the core routing model.

## 2. Product scope and platform policy

### 2.1 Product scope

BlueRoute targets Linux computers, including but not limited to:

- laptops;
- desktops;
- Chromebooks converted to Linux;
- single-board computers;
- mini PCs;
- embedded Linux systems capable of running the daemon and required system services.

A device is not supported merely because it has a Bluetooth logo. Support depends on the complete Linux Bluetooth/PAN path actually working: controller, firmware, kernel driver, BlueZ, PAN/BNEP capabilities, and the network configuration backend.

### 2.2 Initial software baseline

The first implementation and packaging effort targets Debian 13 because it provides a stable development baseline. The initial production backend may require:

- Linux;
- BlueZ;
- Bluetooth PAN/BNEP support;
- NetworkManager;
- systemd and system D-Bus;
- a Bluetooth adapter whose Linux stack can perform the required PAN roles.

These are **software/runtime requirements**, not hardware-model requirements.

### 2.3 Portability requirement

Core logic must not depend on:

- Dell-specific hardware IDs;
- Chromebook-specific paths or firmware names;
- one Bluetooth controller family;
- one adapter's maximum peer count;
- one fixed interface name;
- one fixed radio range, MTU, throughput, or latency;
- one computer's power/battery behavior.

Those properties belong in runtime capability discovery, configuration, policy, diagnostics, or hardware test evidence.

### 2.4 Backend portability

The first Linux network backend may use NetworkManager. The architecture must isolate NetworkManager behind a typed adapter so a future backend for systemd-networkd, direct netlink, or another Linux network manager can be added without rewriting topology, identity, routing policy, or UI code.

## 3. Product principles

1. **Normal IP networking.** Applications see ordinary IP connectivity. SSH, HTTP, rsync, NFS, TCP, UDP, and normal IP software require no BlueRoute library.
2. **Standard Bluetooth PAN.** Use Linux Bluetooth PAN/BNEP rather than inventing an IP-over-Bluetooth-Mesh transport.
3. **Linux routing for multi-hop.** Multi-segment behavior is implemented with layer-3 routing between PAN links.
4. **Hardware agnostic by design.** Hardware limits are capabilities and measurements, never assumptions tied to one model.
5. **Use system networking primitives.** Orchestrate BlueZ, NetworkManager, the kernel routing stack, and established Linux services instead of reimplementing Bluetooth or TCP/IP.
6. **One engine, many interfaces.** CLI, TUI, and Tauri front ends use the same daemon API and domain model.
7. **Network survives UI exit.** Closing a UI must not tear down an active BlueRoute network.
8. **Friendly defaults.** Ordinary users should not need to understand PANU, NAP, BNEP, route metrics, NAT, or forwarding tables.
9. **Automatic recovery.** Temporary Bluetooth loss, service restarts, peer restarts, and topology changes should normally reconcile automatically.
10. **Least privilege.** Front ends are unprivileged; privileged operations go through narrow system-service and authorization boundaries.
11. **Diagnosable.** Simple user health status and detailed administrator diagnostics are both first-class requirements.
12. **Future gateway support.** Internet sharing is separate, opt-in, and modeled independently from Bluetooth link establishment.

## 4. Functional goals

BlueRoute shall eventually support:

- discovering nearby BlueRoute-capable Linux devices;
- pairing/trusting devices through a friendly workflow;
- creating a named BlueRoute network;
- joining and leaving an existing BlueRoute network;
- forming Bluetooth PAN links using standard Linux facilities;
- assigning and managing IP addresses automatically;
- providing normal IPv4 connectivity between directly connected members;
- routing traffic across multiple PAN segments;
- automatically selecting suitable PAN roles and topology;
- adapting policy to controller and system capabilities;
- reconnecting after transient failures;
- displaying node, link, route, topology, and health state;
- stable machine-readable CLI output;
- a Ratatui TUI;
- a polished Tauri desktop application;
- system-service integration and packaging;
- diagnostics suitable for heterogeneous Linux hardware;
- optional future Internet gateway advertisement, selection, forwarding, DNS, and NAT;
- future alternative Linux network backends without changing the core domain model.

## 5. User-experience goals

A non-technical user should be able to:

1. Open BlueRoute.
2. Choose **Create a Network** or select a nearby network and choose **Join**.
3. Complete a simple trust/pairing step if required.
4. See a clear connected/healthy state.
5. Use ordinary applications over the resulting IP network.

The UI may expose advanced diagnostics, but normal workflows must not require Bluetooth PAN or Linux routing terminology.

The product should report unsupported or partially supported hardware in user-centered language, for example:

- “Bluetooth is unavailable.”
- “This Bluetooth adapter does not support the required network mode.”
- “Your Linux Bluetooth service is not running.”
- “This system can join a network but cannot currently act as a hub.”

## 6. Non-goals

The initial project does not aim to:

- implement HCI, L2CAP, BNEP, TCP, UDP, IPv4, or IPv6 stacks;
- tunnel arbitrary IP packets through the Bluetooth Mesh protocol;
- replace BlueZ;
- become a Wi-Fi mesh manager;
- promise Wi-Fi-equivalent throughput;
- claim that every Linux/Bluetooth combination works without validation;
- provide Internet sharing in the first proof-of-concept milestone;
- expose an Internet uplink without explicit user opt-in;
- make hardware-model-specific code the normal solution to controller differences;
- expose raw topology controls as the default desktop experience.

## 7. Terminology

### Node
A Linux computer running the BlueRoute daemon.

### BlueRoute network
A logical trusted group of nodes that may form one or more PAN segments and route IP traffic between members.

### PAN
Bluetooth Personal Area Networking using BNEP.

### PANU
Bluetooth PAN User role. A node attaches to a PAN provider.

### NAP
Bluetooth Network Access Point role. A node accepts PAN clients and anchors a PAN segment.

### PAN segment
One local BNEP/IP segment consisting of a NAP and one or more PANU peers.

### Routed topology
A BlueRoute network with multiple PAN segments and one or more Linux nodes forwarding IP traffic between them.

### Direct peer
A node reachable over a direct Bluetooth PAN relationship.

### Routed peer
A node reachable through one or more BlueRoute routing nodes.

### Gateway
A BlueRoute node that optionally offers a route from the private BlueRoute network to an external network or the Internet.

### Capability
A discovered, measured, configured, or negotiated property of a node or adapter, such as whether it can act as NAP, whether routing is allowed, or how many simultaneous links should be attempted.

### Control plane
BlueRoute messages used for identity, membership, capability, topology, route, and health coordination.

### Data plane
Normal user IP traffic carried across PAN links and routed by Linux.

## 8. High-level architecture

```text
                         Linux system

                 +-------------------------+
                 |   blueroute-daemon      |
                 |       Rust              |
                 |-------------------------|
                 | identity/membership     |
                 | capabilities            |
                 | topology                |
                 | addressing              |
                 | route decisions         |
                 | reconnect/recovery      |
                 | health/diagnostics      |
                 +------------+------------+
                              |
                       system D-Bus
                              |
              +---------------+----------------+
              |                                |
          +---v---+                    +-------v--------+
          | BlueZ |                    | NetworkManager |
          +---+---+                    +-------+--------+
              |                                |
        Bluetooth/BNEP                  interfaces,
                                         addresses,
                                         routes, DNS,
                                         forwarding

                              ^
                              |
                     BlueRoute local API
                              |
              +---------------+----------------+
              |               |                |
       +------v-----+   +-----v------+   +-----v---------+
       | CLI        |   | TUI        |   | Tauri desktop |
       | blueroute  |   | blueroute- |   | blueroute-    |
       |            |   | tui        |   | desktop       |
       +------------+   +------------+   +---------------+
```

The daemon is authoritative for active network state. Front ends must not independently manipulate BlueZ, the network manager, interfaces, or routes.

### Current implementation status and boundaries

This specification describes the product target. The following status records what the current Rust workspace actually wires together; planned behavior above must not be read as evidence that the feature is already available.

#### Implemented software boundaries

Status reviewed 2026-11-13 (code-review remediation, CR-F7). "Implemented" means implemented and tested in software; physical Bluetooth acceptance is tracked separately and is still outstanding for everything joining involves.

- `blueroute-core` contains hardware-independent identifiers, configuration, membership (schema v3 with a persisted host/client role; v4 adds a hub's one uplink, read and written only by `experimental-join` builds, P9-004 T4a), health, capability, address allocation, NAP admission policy, topology and route-planning models.
- `blueroute-protocol` contains the versioned local D-Bus command/response/event types (API 1.14), bounded control-frame codecs, replay/session models and strict peer claims.
- `blueroute-linux` contains direct system-D-Bus adapters for BlueZ and NetworkManager, PAN lifecycle operations, address/route/forwarding ownership helpers, durable state stores, service-owner observation and the read-only system capability probe.
- `blueroute-client` provides the version-gated system-D-Bus client used by every front end. Each operation is bound to one validated daemon owner (CR-F8), an event subscription ends when that owner goes away or is replaced even without an event (CR-F2), including while an event's version is being checked, and an event is delivered only if its owner still holds the name after that check (FU-02). A subscription belongs to one continuous ownership period: once its owner gives the name up, the subscription is over even if the same connection takes the name back (A→B→A). Ownership notices are ordered against the final `GetNameOwner` reply by receive position, and a returning owner is reached only through a fresh, revalidated subscription (LC-OWNER). zbus stops reading a connection while any of its match streams is full, so a subscription keeps reading its ownership-notice and signal streams during every await of its own checks: queued notices are settled before the final check, a period end that arrives while the final check is pending is recorded and ordered against its reply (one before the reply withholds the item, one after it retires the next call), and undelivered signals wait in a backlog of at most 256 items, past which the subscription ends with a typed lag error rather than stall the connection. Retirement (including one found after the decision), lag and drop release the subscription's streams, so a retired handle holds nothing back; only a call cancelled after reading a period end leaves its streams until the next call or drop (QR-QUEUE). `reconnect(timeout)` retries only the read-only owner lookup and Version negotiation, never a command, and its `timeout` bounds the whole operation: one deadline from the first poll covers every lookup, negotiation and retry delay (delays are cut to the time left). Two checks enforce it. Before dispatch, every poll checks the deadline before advancing pending negotiation and each new lookup or Version call is started only before it, so an expired reconnect sends nothing new even when a reply that arrived while it was not polled would let it move on (RRC-01); a call started in time may still be answered afterwards. After each attempt, an outcome counts only if decided before the deadline (a later reply loses, compatible or not, and the result is the typed `ReconnectTimeout`). A zero budget contacts nothing, and the informational server version changes only on a timely compatible reply (RQR-01). The one shared watcher behind the desktop and TUI reconnects with bounded backoff and rereads on every change signal. A notice that the service's well-known name got an owner cuts a backoff wait short, so a restarted service is picked up at once; the notice is only a hint to try now, never a connection: the attempt still validates the owner and its version.
- `blueroute-daemon`:
  - hosts networks (create, startup restore, a 15-second running check that repairs the host after BlueZ or NetworkManager restarts, after its adapter disappears and comes back, after its owned address is removed, after its bridge is removed under a connected client (it then ends the kernel session that client still holds, so the client reconnects into the new bridge, whether the host rebuilt the bridge or NetworkManager put it back first; BlueZ gets at most 15 s per client to drop it, after which the pass ends and the client stays pending for the next, so a stuck BlueZ call never holds the host check or the listener rebind; RIG-36), and leave, including after a failed restore);
  - runs the inbound control listener, which admits only peers whose keys are pinned, over mutual TLS 1.3 with an exporter-bound Hello, up to the configured NAP policy ceiling; each handshake (at most 4 at once, each bounded by 15 s) runs on a helper thread and its result passes the post-TLS ownership checks on the worker, so a stalled connection never delays heartbeats, reads or revocation of live sessions (RV-05); a host leave is a transaction (C-02): it first checks everything that can fail, then durably commits a closing intent, and only then has the worker send a terminal `NetworkClosed` control message to the authenticated client sessions of that listener (500 ms per session, capped at 5 s, best effort, before any teardown; new admissions are refused from the commit on), and a joined client that receives it from its pinned host stops reconnecting and reports `NeedsAttention` ("the host closed this network") while keeping its membership for the user to leave; a peer message never changes local membership (P7-006);
  - holds the full join path (confirmed-host record, PANU, owned lease, supervised pinned control session, commit-time host authorization), restart reconciliation and link-loss reconnection for a joined client, and observation-based client leave, which clears membership only once the link is observed gone or cannot exist (host device unpaired or no adapter; BR-06, decision 2026-12-12) and otherwise fails for a retry;
  - accepts typed key enrollment on both sides (`RecordJoinHost` on the joiner, `EnrollPeerKey` on the host);
  - reports health, capabilities, diagnostics (including the host's authenticated control peers) and the client link, and announces every observable change with the `StateChanged` signal (API 1.7, §11);
  - checks hosting against the latest capability observation, so recovery needs no restart (§13);
  - removes its owned networking on package removal through a root-only maintenance mode (§31).
- `blueroute` (CLI) covers every daemon command with JSON output and typed exit codes. `blueroute-tui` is a full-screen Ratatui interface laid out like the desktop app (Network, Devices, Diagnose, Settings, sharing its readiness check from `blueroute_protocol::platform_check` and its support-bundle save from `blueroute_client::support_bundle`), with device details and the same four changes as the desktop app (create, leave, retry the host link, rename this computer), each one fixed daemon command authorized by PolicyKit through the session's own agent; without an agent it is refused and the TUI shows the equivalent `sudo blueroute` command. Key enrollment and removal stay CLI commands. The desktop app (Tauri, React) shows status, creates and leaves networks, retries a joined client's link, renames the computer, diagnoses problems and saves a support bundle. Its only mutations are `create_network`, `leave_network`, `retry_client_reconnect` and `set_device_name`, each individually granted; the daemon still enforces PolicyKit. `export_support_bundle` (P13-009) only reads, then writes one new, owner-only, redacted file into the user's Downloads folder (or home folder) under a name the bridge chooses: web content passes no path and gets no other filesystem access.

#### Incomplete end-to-end behavior

- **Production join is closed.** Every packaged build, and every CI build that is run or shipped, refuses `JoinNetwork` and every client-runtime mutation. CI also lints and tests the daemon with the feature on, after the package is built, so the test-rig build cannot rot; no binary from those steps is run outside the tests or shipped (2026-12-13). Only a build with the default-off `experimental-join` Cargo feature, meant for two-machine test rigs, can open the gate, and only with every join dependency wired. On 2026-12-11 joining, traffic, restart reconnection, link-loss recovery, revocation and client leave passed on one two-machine rig with hardware-test builds (one adapter pair, Intel AX200 host and Intel `8087:0a2a` client; [evidence](P6-JOIN-HARDWARE-EVIDENCE-2026-12-11.md)). Reboots, NetworkManager restarts, multiple clients and other adapters are still unproven, and the gate stays closed until the maintainer decides to open it.
- The desktop Join workflow (P12-006) stays disabled until join passes hardware acceptance.
- **Topology distribution is partly built.** Since P9-004 T5a (2026-12-14) the control wire carries origin-signed `link_state` and `member_vouch` records, checked for form when decoded; it still carries no route, membership or other command. Since T5b (2026-12-14) the daemon verifies received records (against the session peer's pin, or a key vouched for through a bounded chain from it), keeps them in forward-only stores and relays them unchanged; it acts on none of them. It sends them only in an `experimental-join` build started with `BLUEROUTE_TOPOLOGY_RECORDS=1`, because a peer from before T5a ends the session on one. Route planning, segment allocation, failover and forwarding remain software models with no live multi-segment topology to act on. Since T6d2 (2026-12-14) a `link_state` record may carry `radio_address`, its origin's adapter address in canonical form (12 lowercase hex digits, unicast). It is signed with the record and is only a locator hint: a client dialling that address still has to authenticate the hub's pinned or vouched key over TLS. A record without the field encodes exactly as before. A node from before T6d2 refuses a record that carries it.
- **Diagnostics are partial.** The daemon reports local health and capabilities, owned interface addresses on a host, and the host's authenticated control peers. It does not report observed PANU links per peer, routes or a topology graph.
- **Adapter changes are handled while running; suspend/resume is untested.** An adapter power cycle or re-plug (P13-004) is recovered without a restart: a joined client waits for a powered adapter and reconnects, and a host re-registers its NAP and advertisement (observed on one adapter pair, 2026-12-11). If the hosting adapter is gone from BlueZ's adapter list (for example hci0 replaced by hci1), BlueZ has dropped the NAP and advertisement with it: the host clears only its own records of them, without calling BlueZ, and registers both on the adapter it selects now (P13-004, software only). While the NAP is listed, a host also reads BlueZ's `ActiveInstances` count for the adapter and registers the advertisement again when it is 0; a count that cannot be read is trusted, and nothing here proves a controller transmits it (P9-004 discoverability, software only). A BlueZ that cannot be read is an error, never taken as a missing adapter. With more than one adapter, a host starts on, or moves to, the first adapter in object-path order that can host now: powered, with BlueZ's NAP server (`NetworkServer1`) and LE advertising (`LEAdvertisingManager1`) on that adapter's own object. A powered adapter missing either is passed over; if no adapter can host, starting fails with a missing capability, distinct from no powered adapter. The `nap` capability is judged the same way, per adapter, and is read again on every capability probe, so it follows an adapter that goes, returns or is replaced; adapters that cannot be read leave it unknown. A joined client looks for its host on every powered adapter (P13-004, software only; no machine with two adapters has been tested). On resume (P13-005) the daemon reads systemd-logind's `PrepareForSleep(false)` signal (read-only: no inhibitor lock, never delays a suspend), runs the host check at once and restarts a joined client's reconnect if it had given up; otherwise the same bounded paths and timers apply. No real suspend has been observed.
- **Packaging is Debian only.** `blueroute` ships the daemon, CLI and TUI; `blueroute-desktop` is a separate package. Install, upgrade, removal and purge, including removal cleanup, passed qualification Part A in a disposable Debian 13 VM without a Bluetooth adapter on 2026-11-17 (`fc93e98`, [evidence](CR-QUALIFY-A-EVIDENCE-2026-11-17-RERUN.md)). Part B, with real adapters, ran on one pair on 2026-12-11 ([evidence](CR-QUALIFY-B-EVIDENCE-2026-12-11.md)): host teardown with an outside PANU client, joined-client removal and adapter recovery (B2) passed; leaving a third device's PANU link alone needs a third machine and stays open (CR-QUALIFY-06/08). Installation on representative machines (P15) is not yet qualified.
- Internet sharing is not implemented and remains disabled by default.

```mermaid
flowchart LR
    cli[CLI] --> client[blueroute-client]
    tui[TUI] --> client
    desktop[Desktop app] --> bridge[Tauri bridge: fixed commands] --> client
    client -->|versioned system D-Bus, PolicyKit for mutations| daemon[blueroute-daemon]
    daemon --> core[core and protocol models]
    daemon --> linux[Linux adapters]
    linux --> bluez[BlueZ]
    linux --> nm[NetworkManager]
    daemon --> listener[Inbound control listener: pinned mutual TLS]
    daemon -.->|closed unless experimental-join build| join[Join, client reconnect and leave]
    join -.-> panu[PANU link and pinned control session]
```

The implementation backlog and acceptance status are maintained in [TODO.md](TODO.md); physical evidence and deferred hardware requirements are tracked in [HARDWARE_ACCEPTANCE_BACKLOG.md](HARDWARE_ACCEPTANCE_BACKLOG.md).

## 9. Proposed Rust workspace

```text
blueroute/
├── Cargo.toml
├── docs/
│   ├── SPEC.md
│   └── TODO.md
├── crates/
│   ├── blueroute-core/
│   ├── blueroute-protocol/
│   ├── blueroute-linux/
│   └── blueroute-client/
├── apps/
│   ├── daemon/
│   ├── cli/
│   ├── tui/
│   └── desktop/
│       ├── src-tauri/
│       └── src/
└── tests/
```

### `blueroute-core`

Hardware-independent domain logic:

- identities;
- capability model;
- topology graph;
- link/path scoring;
- route planning;
- state machines;
- addressing policy;
- health model;
- configuration model;
- events and domain errors.

It must contain no Dell/Chromebook assumptions, shell commands, BlueZ object paths, NetworkManager object paths, or UI types.

Topology graph invariants (CR-F3): every link's endpoints are nodes, its segment exists and has the same NAP, and its PANU is a member of that segment; a segment's members are exactly its NAP, the PANUs of its links, and members added explicitly before insertion (which must be nodes, and stay until the node is removed). `add_segment` returns `true` for a new segment, whose members are rebuilt from this graph (its NAP, explicit members, and the PANUs of its links here), so a segment cloned from another graph never brings members justified only there (FU-03); reinserting an existing SegmentId with the same NAP keeps it and its members (`false`); a different NAP is refused. `add_link` returns `true` for a new link; the same LinkId with the same segment and endpoints updates only state, health and cost (`false`); any other change of an existing LinkId is refused rather than rebound. Every check runs before mutation, so a refused call leaves the whole graph unchanged, and removing one of several links to a member keeps it a member.

### `blueroute-protocol`

Shared versioned protocol types:

- local API version;
- commands and responses;
- events;
- status snapshots;
- diagnostics;
- inter-node control envelopes where appropriate;
- compatibility rules.

### `blueroute-linux`

Linux-specific adapters:

- BlueZ D-Bus client;
- Bluetooth discovery and pairing;
- PANU/NAP lifecycle;
- NetworkManager backend;
- interface inspection;
- address and route application;
- forwarding/firewall adapters;
- system capability discovery;
- Polkit integration where necessary.

The crate must expose typed interfaces to the core rather than leak D-Bus types across the architecture.

### `blueroute-client`

Reusable daemon client for CLI, TUI, and Tauri backend:

- daemon connection;
- API version negotiation;
- typed request helpers;
- event subscriptions;
- daemon-restart reconnection;
- shared presentation/view models where useful.

### Applications

- `blueroute-daemon`: long-running network service;
- `blueroute`: CLI;
- `blueroute-tui`: Ratatui UI;
- `blueroute-desktop`: Tauri desktop UI.

## 10. Daemon model

The daemon is a long-running system service on the initial Debian/systemd backend.

Responsibilities include:

- own BlueRoute configuration and runtime state;
- discover platform and Bluetooth capabilities;
- observe BlueZ and network-manager state;
- create and tear down PAN links;
- perform membership and topology logic;
- apply addresses and routes;
- maintain peer control sessions;
- reconnect/reconcile when policy allows;
- expose a stable local API;
- emit state-change events;
- persist durable settings and trust state;
- produce structured diagnostics.

The daemon must not require a graphical session. Active networking continues after all front ends exit.

## 11. Local daemon API

The initial local IPC mechanism is system D-Bus. A versioned service/interface namespace should be reserved early, for example:

```text
org.blueroute.Service1
/org/blueroute/Service1
```

Representative semantic operations:

- `GetStatus`
- `GetCapabilities`
- `ListNetworks`
- `CreateNetwork`
- `JoinNetwork`
- `LeaveNetwork`
- `ListNodes` / `GetNode`: this computer plus the peers with a live mutually authenticated control session (a host's clients; a joined client's host while its session is up), each named from its ID. API 1.9 adds `reported` to each peer: the software version and capabilities from its Hello. Authentication proves who sent them, not that they are true, so they are shown as that computer's report and never used for any decision.
- `SetDeviceName` (a display label kept owner-only in the state directory; never part of identity, keys, membership or authorization)
- `StartDiscovery`
- `StopDiscovery`
- `TrustPeer`
- `ForgetPeer` (on a host, a live control session of that peer ends within about a second: the
  host rechecks durable approval about once a second, not on every 250 ms tick, which cost about
  8% CPU on an idle host; RIG-20. With no session and no handshake in progress the listener's
  NetworkManager-backed ownership recheck runs every 3 s, since every accept already observes it
  afresh, while the saved membership is read every 250 ms so a leave still closes the listener
  at once; RIG-29)
- `RecordJoinHost` / `ClearJoinHost` (joiner-side host record; not membership, see P6-004 addendum)
- `EnrollPeerKey` (API 1.5, P7-003: on a node in a network, trust a peer and pin the control key its operator read out with `peer local-key`; typed before first contact, then proven by mutual TLS on every connection. A different existing pin is refused; `ForgetPeer` removes both)
- `SetRouterApproval` (API 1.13, P9-004 T6a, `experimental-join` builds with topology records only; refused elsewhere with `CapabilityUnavailable`): approve, or withdraw approval of, a member this node approved and pinned itself as a router, a hub that may carry an uplink. It is carried as the router flag of this host's vouch for that member; ForgetPeer clears it.
- `GetClientLink` / `RetryClientReconnect` (restart and link-loss reconnection of a joined client; see P6-009 and P6-010). Once established, the reconnector watches the supervised control session; when it ends by itself (link, TLS or idle loss) a fresh bounded reconnect starts, while a session stopped by a leave is not a loss. A leave cancels reconnecting and waits for a run in the middle of a step to finish it, at most 20 s, before it removes anything; one that does not finish in time refuses the leave with nothing removed. A cancelled run makes no new link, lease or session (RIG-30). The reconnector makes a bounded number of attempts with capped backoff (25 attempts, 2 s doubling to 60 s: about 30 minutes in all), then stops, keeps `Member`, reports `Degraded` and waits for the user. When it stopped because no powered adapter was available (or ran out of attempts while none was), it instead keeps reporting that reason and starts again by itself once a powered adapter is back. `RetryClientReconnect` on a client that is already connected or already reconnecting succeeds and starts nothing; on a node that is not a joined client it is refused. Health reports the worse of the capability observation and the reconnection state.
- Errors: standard `org.freedesktop.DBus.Error.*` names, plus `org.blueroute.Error.AddressConflict` (API 1.6) when a network's private IPv4 range overlaps one already in use, and `org.blueroute.Error.PeerAuthenticationFailed` (API 1.8) when `JoinNetwork` fails because the host could not be authenticated. Clients classify failures by exact name only, never by message text.
- `GetDiagnostics` (API 1.4 adds `authenticated_control_peers`: the host's peers with a live authenticated control session, reported against the labelled policy ceiling; control sessions, not PANU links, and not a radio limit)
  - `topology` (P13-008) is the star as this daemon sees it: the same nodes `ListNodes` lists (this computer and every peer with a live mutually authenticated control session) and one link from this computer to each peer, `Active` and `Healthy` while its session is listed. A link stands for that session, not for radio quality. A daemon without a control worker reports `None`.
  - `routes` is BlueRoute's own route table. It is empty: a single star routes nothing, and the running host check removes any route left on the network's owned profile (P13-001). A routed topology (P8) will fill it.
  - `interfaces` are the interfaces carrying live addresses the current network owns: the host's bridge while hosting, a joined client's PANU interface otherwise. On a client an unreadable membership store or an unreachable NetworkManager leaves them `None` (unknown), never empty.
  - `observed_peers` stays `None`: Bluetooth discovery is not authenticated, so it is never reported as peers.
  - `recent_link_transitions` (API 1.11, P11-005) lists the latest of those sessions starting (`active`) and ending (`disconnected`) with a timestamp and the peer, oldest first and at most 16. It is kept in memory only, says when a link came or went and not why, and is absent without a control worker.
  - `proposed_topology` (API 1.12, P9-004 T5c) is the multi-hub plan this node computes from the verified topology records it holds: an inputs digest (unchanged while the facts are), the record origins, hubs, star links, hub-to-hub uplinks, unserved nodes and partitions, or the reason no plan could be computed. It is the proposal only, never the adopted plan: only an `experimental-join` build with acting switched on adopts a plan, once it has persisted, and acts on that (invariant 19). Absent when no verified record is held.
- future `SetInternetSharing`

Representative events:

- network discovered/lost;
- node discovered/changed;
- node connected/disconnected;
- capabilities changed;
- network joined/left;
- topology changed;
- route changed;
- health changed;
- Internet availability changed;
- authorization required/failed.

The typed events above are the protocol's vocabulary; the current daemon does not emit them yet.
What it does emit (API 1.7) is the payload-free `StateChanged(revision u64)` signal, after every
change a client could observe in its snapshots: a mutating request (announced whether it succeeded
or not, since a failure is recorded in diagnostics), and worker observations of health,
capabilities, system diagnostics, authenticated control peers and the joined client's link phase.
One publisher thread owns emission. It is woken by marks from the request path and the workers and
also rechecks the in-memory snapshots every 250 ms; a separate sampler thread reads the network list every second (sooner after a request, each read bounded by 10 s, a timeout counting as a failed read), so a slow membership store or BlueZ never delays an announcement (FU-01). Shutdown cancels a pending read and joins both threads, so a change
reaches connected observers within one second even from a producer that does not mark. It emits
outside every state lock; unchanged observations and failed reads emit nothing (a failed read's caller already has the error, and announcing it would make every front end repeat it); bursts coalesce into one pending
invalidation that is never dropped; a failed emission is logged without payload and retried, and
never turns a committed change into a failed request. Receivers treat a signal only as "reread":
the revision orders signals of one daemon process and is not a state version. The publisher also announces once when it starts and once when its first network sample lands, so a change made before its baselines existed is never absorbed silently (FU-05). Front ends also
reread when a new owner-bound subscription is established, so a change between their first read
and the subscription is never missed (CR-F1).

All public IPC interfaces are versioned. Clients must fail clearly on incompatible daemon versions.

## 12. Bluetooth and Linux networking integration

### 12.1 BlueZ

Production Bluetooth operations should use BlueZ D-Bus APIs rather than parsing `bluetoothctl` output. Development shell tools may be used during characterization only.

Required areas:

- adapter enumeration and state;
- device discovery;
- device properties;
- pairing and trust;
- connection state;
- PAN profile access;
- NAP registration and PANU connection through the selected production boundary;
  a joined client's PANU link is made by NetworkManager from a Bluetooth (PANU) profile that
  carries BlueRoute ownership metadata, names the host device and holds the lease address, since
  NetworkManager does not manage a PAN interface it did not connect (RIG-05); a host's owned
  bridge has STP off, so a new client forwards at once (RIG-06);
- error mapping;
- capability and failure reporting.

Experimental cross-star IPv4 route writes (P9-004 T7b) belong to a new, private Linux
network namespace per local BlueRoute network. Only its BlueRoute worker may administer
networking there, including attachment changes. The writer uses its own live route ledger,
checks non-owned destinations in the namespace before additions, and deletes only an exact
observed route it installed. It never writes topology routes or policy rules to the host
namespace. Applications must explicitly enter the routing namespace without network
administration privileges to use its paths. Runtime PAN attachment, application entry, and
forwarding wiring are T7c work.

In that routes mode (`BLUEROUTE_TOPOLOGY_ROUTES=1`, off by default and never used by a single
star), a hosting node's bridge stays a layer 2 carrier owned in NetworkManager and its planned
address belongs to a MACVLAN the route worker creates in the namespace, so the address is no
longer a NetworkManager address and a program in the host namespace cannot reach it. The mode is
chosen once per daemon start and never mixed on one network. With routes mode on and no worker
running, hosting operations fail instead of falling back to the host namespace, and removing
the address from a stopped worker succeeds because its namespace, and the MACVLAN in it, is
gone. P9-004 T7c slice 1 builds the host side
([design](P9-004-T7C-ATTACHMENT-DESIGN.md)); nothing constructs the isolated mode yet.

### 12.2 BNEP/PAN data plane

The data plane is standard Bluetooth PAN using BNEP.

Initial proof-of-concept topology:

```text
             NAP node
          /     |     \
       PANU    PANU   PANU
```

The exact number of PANU clients is adapter/system dependent. BlueRoute must not assume a universal limit.

### 12.3 NetworkManager

The initial Debian backend should use NetworkManager D-Bus for IP/network state where practical. Production code must not depend on parsing `nmcli`.

NetworkManager-specific implementation belongs behind the Linux network-backend abstraction.

### 12.4 No Bluetooth Mesh IP tunneling

BlueRoute does not encapsulate arbitrary TCP/IP packets into Bluetooth Mesh messages. Multi-hop connectivity is provided by Linux IP routing between standard PAN links.

## 13. Capability model

Hardware and software differences are expected and must be explicit.

A node capability snapshot may include:

- Bluetooth adapter present/usable;
- controller/driver identity for diagnostics;
- PANU support;
- NAP support;
- practical simultaneous-link limit or policy ceiling;
- routing/forwarding capability;
- available network backend;
- power/battery information where available;
- observed link-quality information;
- external connectivity present;
- future willingness to share Internet.

Capabilities may be **discovered**, **measured**, **configured**, or **conservatively defaulted**. Diagnostics should distinguish these sources where useful.

Capability freshness (CR-F4): the daemon probes capabilities at startup and again every 15 seconds. Each observation is published in status and, under the same lock, handed to the operation-time hosting gate, so `CreateNetwork` and host restoration check the latest observation, never a startup copy: recovery is usable without a restart, and a lost or failed observation (a failed probe publishes unknown) closes the gate again. Readiness only describes the last observation; creation still requires authorization, no current membership, a free address range and backend success, and a prerequisite lost after the check fails the backend step with the normal rollback. Recording an observation never touches networking. Two copies are latched at startup on purpose: the control worker's and join control's `connection_policy_ceiling`, which is configured policy rather than a live measurement, and the capabilities they describe themselves with in `Hello`, which no current receiver uses for any decision.

A capability failure on one node should not unnecessarily make the entire network unsupported. For example, a node that can act only as a client may still participate as PANU.

## 14. Network topology

### 14.1 Single-star baseline

The first operational milestone is one NAP with one or more PANU clients and ordinary IP traffic between members.

### 14.2 Interconnected stars

Larger networks may use multiple PAN segments:

```text
        client A       client B
            \             /
                hub 1
                  |
                  | routed PAN relationship
                  |
                hub 2
              /       \
        client C     client D
```

Traffic from client A to client D is routed IP traffic:

```text
client A -> hub 1 -> hub 2 -> client D
```

### 14.3 Routing, not giant bridging

The preferred multi-segment architecture is layer-3 routing rather than one large bridged layer-2 domain. This reduces loop/broadcast problems and makes path ownership explicit.

### 14.4 Automatic role selection

Ordinary users do not select PANU/NAP roles. The topology engine considers:

- candidate direct neighbors;
- node/adapter capabilities;
- practical connection ceilings;
- current node degree/load;
- link stability/quality where measurable;
- path cost/hops;
- power status where relevant;
- gateway capability in later releases;
- topology stability and anti-flap policy.

A device model name is never a topology-policy input by itself.

Multi-hub planning (P9-004, design accepted 2026-12-14, [design](P9-004-MULTI-HUB-TOPOLOGY-DESIGN.md)): every node computes the same plan from the same origin-signed inputs and changes only its own links; there is no coordinator and no topology command. A link forms only when both ends' plans contain it, because a hub admits only the clients its own plan assigns. Stars are joined by a spanning tree of **uplinks** (a hub attached as a client of one other hub), only through hubs that claim routing and hold a router approval. Groups the candidate graph does not join are reported as separate partitions. The pure planning (`connect_nap_stars`, `local_nap_part`, `diff_local_nap`), the signed `LinkState` and `MemberVouch` records (signed with the control TLS key and verified against the signer's pin) and the report, vouch and graph stores exist. The control wire accepts both records (form only); the daemon neither sends nor uses them yet. A vouch admits a member only through at most three vouches back to a local approval, each counted only under the key it verified against; a local revocation overrides any vouch, and vouches that name different keys for one member refuse it.

### 14.5 Topology convergence

BlueRoute should favor a healthy existing topology over constant optimization. Hub loss or range loss should trigger bounded reformation where alternate physical links exist.

Anti-flap rule (P9-006): a freshly selected NAP plan replaces the running one only through the per-network rebuild gate (`TopologyRebuildGate` in `blueroute-core`):

- a plan is realizable only if every hub can host with a usable adapter and stays within its ceiling, every client can join with a usable adapter, every link has an observed edge in both directions and no node appears twice; its cost is the sum of each link's worse path cost plus a fixed cost per unserved candidate larger than any path-cost difference;
- while the running plan is realizable, a different proposal must cost at least the configured improvement less, the running plan must have been in place for the minimum dwell, and the same proposal must persist for the configured time; a proposal that changes or falls below the threshold restarts that wait;
- an unrealizable running plan is replaced without dwell or persistence; an unrealizable proposal is never applied;
- after a failed rebuild, the next attempt waits the base delay, doubling per consecutive failure up to the maximum; a successful rebuild clears the history;
- a clock that goes backwards is refused.

Until the multi-hub topology executor (P9-004, P9-005) runs in the daemon, the gate is a tested policy with no live caller; the running single star is not rebuilt.

## 15. Addressing

### 15.1 IPv4 first

Initial production networking uses IPv4. Each routed PAN segment should have a distinct private subnet selected from a BlueRoute-managed pool.

BlueRoute must detect conflicts with active local networks and avoid installing overlapping routes.

### 15.2 Identity is not address

Logical node identity is independent of Bluetooth MAC address, IP address, interface name, hostname, and display name.

### 15.3 DHCP vs explicit assignment

NetworkManager shared-mode DHCP may be used for early single-star prototypes, but final multi-segment addressing must support deterministic orchestration. The addressing abstraction must prevent an early DHCP choice from becoming a protocol assumption.

Since P9-004 T6d3c2 (2026-12-14; maintainer decision) a hub is `.1` of its segment and each client's address in a segment comes from its own NodeId alone: `.2` plus the first four NodeId bytes (big-endian) modulo the segment's client slots (`client_address`). A joining client knows it before it holds any record, and it never moves when others join or leave. Two clients of one star can share a slot (about 1 in 250 per pair in a /24). The hub then refuses the later one at admission (`colliding_client`), so both never use one address. That refusal guards addresses and authorizes nobody. This replaces the bootstrap plan's shared `.2` for every joined client. `first_client` remains only for the hardware example tools. The join path changed with it and needs a rig re-test before it counts as tested again.

### 15.4 IPv6

IPv6/ULA support is planned. Core destination and identity models must not require redesign when IPv6 is added.

## 16. Routing

The Linux kernel forwards packets. BlueRoute computes desired route state and applies it through a network backend.

The route model must support:

- BlueRoute segment/prefix destinations;
- logical-node destinations where needed;
- reachability and next hop;
- metric/path cost;
- ownership so BlueRoute removes only its own state;
- future default/Internet routes.

Route decisions should account for reachability, link state, path cost, freshness, topology stability, and optional gateway preference.

The first routed version may centrally compute routes if that simplifies correctness. Babel or another mature dynamic-routing protocol may be evaluated later after PAN behavior is characterized.

## 17. Inter-node control plane

BlueRoute needs authenticated, versioned control communication separate from user traffic.

Control information may include:

- stable node identity;
- network identity;
- software/protocol version;
- capabilities;
- neighbor/link observations;
- membership state;
- topology state;
- route information;
- health;
- future gateway advertisements.

Messages must be bounded and validated. Source IP or Bluetooth display name alone is not proof of BlueRoute identity.

**Current decision:** The selected transport is TCP over the PAN data plane with mutually authenticated TLS 1.3 and explicit per-node SPKI key pins. See [P7-001-CONTROL-TRANSPORT.md](P7-001-CONTROL-TRANSPORT.md). Key verification and live daemon transport integration remain implementation gates; this decision does not enable production joining by itself.

A proposed production-join design (operator-confirmed host identity, untrusted peer locator, pinned dial, per-network supervisor) is recorded as an unreviewed addendum in [P6-004-JOIN-ORCHESTRATION.md](P6-004-JOIN-ORCHESTRATION.md); it changes no invariant until accepted.

## 18. Identity, pairing, and trust

BlueRoute distinguishes:

1. Bluetooth device pairing/trust managed through BlueZ.
2. BlueRoute network membership managed by BlueRoute.

Bluetooth pairing does not automatically grant membership.

Each installation has a stable generated node identity and a user-editable display name. Each BlueRoute network has a stable network identity and a human-friendly name.

The initial enrollment flow may use explicit approval. Future invitation codes/QR enrollment may be added.

## 19. Security and privilege requirements

- Front ends run unprivileged.
- Privileged networking uses the narrowest practical daemon/system-service boundary.
- Prefer BlueZ/NetworkManager D-Bus APIs over privileged shell commands.
- Use D-Bus/Polkit policy where appropriate.
- Never construct shell commands from peer-controlled data.
- Validate all local IPC and peer protocol input.
- Persist secrets with restrictive permissions.
- Treat display names and Bluetooth metadata as untrusted presentation data.
- Treat a peer's Hello facts (version, capabilities) as its own claims: display them as reported by that peer, never decide anything from them.
- Do not automatically expose an Internet uplink.
- Internet sharing is explicit, visible, and reversible.
- Logs redact secrets and credentials.
- Forget/revoke operations require clear user intent.

A formal threat model is required before production-ready automatic multi-node trust or Internet gateway support.

## 20. Persistence

Durable state may include:

- node identity;
- display name;
- known BlueRoute networks;
- membership/trust data;
- remembered peers;
- user preferences;
- topology policy overrides;
- future gateway preferences.

Transient state such as interface names, RSSI, live routes, and temporary IP addresses is not durable identity.

Persistent schemas must be versioned and migrations tested.

## 21. Reliability and reconciliation

BlueRoute must expect:

- Bluetooth adapters disappearing/reappearing;
- adapters with different feature sets;
- peers moving out of range;
- suspend/resume;
- daemon restart;
- BlueZ restart;
- NetworkManager restart;
- stale BNEP interfaces;
- pairing failures;
- address conflicts;
- partial network partitions;
- hub loss;
- simultaneous topology events.

Recovery should reconcile desired state against observed BlueZ, network-manager, interface, address, and route state rather than assume prior commands succeeded.

While the daemon runs this is one long-running loop (P13-001). The host check (re-assert a persisted hosted network from observation) runs as soon as BlueZ or NetworkManager restarts (its bus name changes owner) or reports a change that could affect the host: a NetworkManager profile, device, address or active connection, or a Bluetooth adapter changing, appearing or going away. A burst of notices is gathered for one second and asks for one check. It also runs every 15 seconds, and after waking from sleep, so nothing depends on a notice arriving: a notice only changes when the check runs, never what it decides. Signals about remote Bluetooth devices (headphones, scan results) and from senders that do not own the service's name are ignored. A joined computer's supervisor follows its own link the same way (RIG-27, RIG-28). Each host check also compares the routes the network wants with the routes on its BlueRoute-owned NetworkManager profiles and removes the ones it does not want. A single star wants none, so any route on a profile this network owns (left by an earlier build, or added by hand) is removed. Routes owned by another network and routes on profiles BlueRoute does not own are never touched, and an owned route that shares a destination with one of them is refused, not guessed at. The check never adds a route: adding one needs the whole kernel table to rule out a foreign route at that destination, so a routed topology (P8) adds its routes through the P8-005 executor.

Retries must be bounded with backoff and retryability classification.

## 22. Future Internet gateway extension

Internet sharing is post-core-product and disabled by default.

A node may eventually report:

- external connectivity present;
- connectivity type;
- Internet reachability verified;
- willingness to share;
- gateway preference/cost.

“Has Internet” and “willing to share Internet” are distinct.

Potential path:

```text
BlueRoute client
      |
      v
one or more routed PAN segments
      |
      v
BlueRoute gateway
      |
      v
Ethernet / Wi-Fi / cellular / other uplink
      |
      v
Internet
```

Gateway implementation must cover forwarding, NAT/masquerading where required, DNS, default-route advertisement/selection, firewall policy, cleanup, loop prevention, and optional failover.

The gateway backend may use NetworkManager shared networking or explicit nftables/forwarding, depending on proven topology needs.

## 23. CLI requirements

Representative commands:

```text
blueroute status
blueroute capability show
blueroute network list
blueroute network create <name>
blueroute network join <id-or-name>
blueroute network leave
blueroute node list
blueroute node show <id>
blueroute peer trust <id>
blueroute peer forget <id>
blueroute discover
blueroute diagnose
```

Read-only commands should support stable JSON output. Exit codes should distinguish usage/configuration, daemon unavailable, authorization failure, unsupported capability, and operational failure.

The CLI is a daemon client, not a second network implementation.

## 24. TUI requirements

The Ratatui TUI should provide:

- overall status;
- nearby/known networks;
- connected nodes;
- node details;
- capabilities;
- diagnostics;
- settings.

Keyboard interactions should be discoverable on screen and usable without a graphical session.

## 25. Tauri desktop requirements

The desktop application is the primary non-technical experience.

Prominent actions:

- Create a Network
- Join
- Leave
- Devices
- Settings
- Diagnose a Problem

Default terminology should say:

- “network” rather than “PAN segment”;
- “device/computer” rather than “PANU”;
- “connected through another device” rather than “multi-hop routed peer”;
- “Internet sharing” rather than “NAT/default-route advertisement.”

The desktop UI should adapt to capabilities. It must not offer a role/action that the local system cannot perform, and it should explain why when useful.

The Tauri Rust backend uses `blueroute-client`; browser-side code never receives unrestricted system D-Bus or shell access.

## 26. Diagnostics and observability

Diagnostics should include:

- BlueRoute and daemon/API versions;
- Linux distribution/kernel;
- BlueZ version/state;
- network-backend version/state;
- Bluetooth adapter/controller/driver identity;
- discovered capabilities and their source;
- current BlueRoute network;
- direct and routed peers;
- BNEP/PAN interfaces;
- addresses;
- BlueRoute-owned routes;
- topology graph;
- recent state transitions/errors;
- authorization failures;
- future gateway state.

The daemon logs to journald on systemd systems. Support bundles, when added, must redact secrets.

## 27. Error model

At minimum distinguish:

- unsupported platform/runtime;
- missing Bluetooth adapter;
- adapter disabled;
- required PAN capability unavailable;
- BlueZ unavailable;
- network backend unavailable;
- peer unavailable;
- pairing rejected/failed;
- authorization denied;
- PAN setup failure;
- address conflict;
- route application failure;
- topology failure;
- protocol incompatibility;
- corrupt persisted state;
- internal error.

Front ends convert these into audience-appropriate messages while preserving low-level context for advanced diagnostics.

## 28. Hardware and platform characterization

BlueRoute must characterize **capability classes**, not one computer model.

For every hardware/software combination used for acceptance, record:

- system/vendor/model for reproducibility only;
- Linux distribution and kernel;
- BlueZ and network-backend versions;
- controller/chipset and kernel driver;
- PANU/NAP behavior;
- reliable simultaneous link count;
- connection establishment/reconnection behavior;
- sustained TCP/UDP stability;
- latency/throughput;
- CPU/memory use;
- suspend/resume behavior where applicable;
- range-loss recovery;
- routed two-hop behavior where applicable.

Dell Chromebook 3100 machines may provide the first such report. At least one materially different Linux/Bluetooth hardware platform should be included before making broad v1 portability claims.

No controller limit should become a global constant. Policy uses per-node capabilities, conservative defaults, or measured/configured ceilings.

## 29. Testing strategy

### Unit tests

Deterministic core tests cover identifiers, serialization, state machines, capability handling, topology, routes, addressing, policy, health aggregation, and migrations.

### Adapter tests

Linux adapters use trait boundaries and fakes/mocks to test D-Bus translation, errors, idempotency, and reconciliation.

### Network integration tests

Linux network namespaces/virtual interfaces should test route/address logic independently of physical Bluetooth where possible.

### Hardware acceptance

Physical tests prove Bluetooth claims. CI must never be presented as proof that a Bluetooth controller behaves correctly.

The acceptance matrix should include multiple adapters/hardware classes over time, not only the initial Chromebook fixtures.

### UI tests

- CLI contract/JSON tests;
- TUI state/view tests;
- Tauri component tests;
- desktop end-to-end tests against a fake/test daemon;
- selected full-stack hardware workflows.

## 30. CI and quality gates

The repository should enforce, as introduced:

- `cargo fmt --all -- --check`;
- clippy under an agreed warning policy;
- Rust unit/integration tests;
- frontend formatting/lint/type checks;
- Tauri/frontend tests;
- documentation checks where practical;
- dependency/security checks as appropriate;
- reproducible packaging checks.

Hardware acceptance remains a separate gate.

## 31. Packaging and installation

Initial packaging target is Debian. The installed package set may include:

- `blueroute-daemon`;
- CLI;
- TUI;
- desktop application;
- systemd unit;
- D-Bus service/policy files;
- Polkit files if required;
- desktop metadata/icons;
- configuration directories;
- man pages/documentation.

Uninstall must not leave active BlueRoute routes, forwarding, NAT/firewall rules, or unintended network profiles.

How (CR-F5, [CR-F5-REMOVAL-CLEANUP.md](CR-F5-REMOVAL-CLEANUP.md)): on `remove`/`deconfigure`, `prerm` stops the service and runs `blueroute-daemon --remove-owned-networking`, a root-only maintenance mode that holds the daemon's instance lock, leaves a marker that keeps any daemon from starting, removes the NetworkManager state owned by the networks this installation knows, and succeeds only when a reobservation finds none left. For a hosted network it first disconnects the clients whose NAP sessions the kernel shows bridged into that network's own bridge (RIG-02: BlueZ keeps them connected after the NAP registration is gone), each through BlueZ first and then its kernel session; the same happens on every host leave, and only after the bridge is re-observed as this network's own (BR-02). The BlueZ disconnect drops every profile between the host and that client device: accepted as product behavior (maintainer decision 2026-12-12), since BlueZ has no per-session NAP disconnect. A client that stays connected keeps the address and the bridge in place, so a retried leave or cleanup still finds it. For a joined-client network it first disconnects the PANU link it can prove is ours and observes it gone, then removes the owned PANU profile last; if Bluetooth is unreachable, the host device is unknown, or BlueZ has no object for it, that network's state is kept as proof and cleanup fails (FU-04). A network whose role cleanup cannot establish (an active membership with no stored role, or a client record without a membership) is left untouched and fails cleanup too, even with nothing left to remove; only a completed leave (`not-member`), a known role, or a committed host leave is cleaned (LC-CLEANUP). A committed host leave is an active membership with no stored role that the host's closing record names (C-02). That record resolves only the network it names, and its cleanup is host-only. An unreadable closing record fails cleanup before anything is removed (maintainer decision 2026-12-12). Resources owned by networks this installation does not know are preserved and reported. A cleanup failure fails `prerm`, so dpkg aborts the removal and `postinst abort-remove` restarts the service. Upgrades tear nothing down. Durable state is kept on remove and deleted on purge, which always follows a successful cleanup. The daemon never enables forwarding and creates no routes, NAT or firewall rules, so there are none to remove.

Future distribution packaging may be added without changing the daemon/core architecture.

## 32. Support matrix

Every release should publish a support/test matrix using software and capability criteria rather than a single device model.

It should list:

- tested distributions;
- minimum/tested kernel versions;
- BlueZ versions;
- network backend and versions;
- tested Bluetooth controllers/hardware examples;
- observed role/connection limitations;
- known driver/firmware issues;
- packaging status by distribution.

A listed computer model is evidence of testing, not an architectural requirement.

## 33. Performance and resource expectations

Bluetooth performance varies substantially by controller, radio environment, BlueZ/kernel behavior, topology, and hop count. BlueRoute must not publish a universal throughput or peer-count promise without evidence.

BlueRoute is intended for workloads such as management, SSH, local services, application control, and file transfer where Bluetooth performance is acceptable.

The daemon should be lightweight on modest Linux hardware. Idle CPU should be near-zero apart from necessary timers/events, and discovery scanning should not run continuously without policy justification.

## 34. Initial release layering

### Layer A — PAN proof of concept

- two compatible Linux nodes;
- one NAP and one PANU;
- IPv4 connectivity;
- TCP and UDP traffic;
- exact capabilities/versions recorded.

### Layer B — Managed single-star network

- daemon;
- persistent identities;
- multiple clients where capabilities permit;
- automatic addressing;
- create/join/leave;
- CLI diagnostics;
- reconnection.

### Layer C — Routed interconnected stars

- multiple PAN segments;
- forwarding;
- topology graph;
- automatically applied routes;
- multi-hop TCP/IP;
- failure recovery.

### Layer D — Friendly applications

- TUI;
- Tauri desktop workflow;
- packaging and installation.

### Layer E — Internet gateway

- explicit opt-in;
- forwarding/NAT/DNS;
- gateway advertisements;
- default-route selection;
- optional failover.

## 35. Core-product acceptance

BlueRoute reaches its initial local-network objective when, on the documented supported Linux baseline:

1. A non-technical user can create a network from the desktop app.
2. Another compatible Linux device can discover and join it from the desktop app.
3. IP networking works without manual `ip`, `nmcli`, or `bluetoothctl` commands.
4. Ordinary TCP/UDP applications work.
5. Closing the UI does not stop networking.
6. Temporary connectivity loss results in understandable state and automatic recovery when possible.
7. CLI, TUI, and desktop show the same daemon state.
8. Diagnostics explain platform capabilities, interfaces, addresses, peers, topology, and routes.
9. Multi-segment routing is physically proven before the product claims routed-topology support.
10. Behavior is not dependent on Dell Chromebook-specific code or assumptions.
11. Internet sharing remains absent/off until its separate acceptance criteria are complete.

## 36. Open engineering questions

These should be answered with prototypes/ADRs rather than assumptions:

- Which BlueZ/NetworkManager API boundary is most reliable for PANU/NAP lifecycle? (Partly
  answered on one rig, 2026-12-11: NAP through BlueZ `NetworkServer1`, PANU through a
  NetworkManager-owned Bluetooth profile; see RIG-05 in
  [CR-QUALIFY-B-EVIDENCE-2026-12-11.md](CR-QUALIFY-B-EVIDENCE-2026-12-11.md) and the
  [P1-004 ADR](P1-004-PAN-BOUNDARY-ADR.md).)
- How consistently do common Linux Bluetooth controllers expose PAN roles?
- What capability probes can reliably distinguish supported/unsupported role combinations?
- How should BlueRoute choose a conservative connection ceiling before hardware-specific measurements exist?
- What pre-PAN mechanism best identifies a device as BlueRoute-capable?
- What enrollment method best balances friendliness and trust security?
- What IPv4 pool minimizes collisions?
- What inter-node control transport/authentication best fits PAN links?
- Should routed topology be centrally coordinated, distributed, or hybrid?
- Is Babel or another routing protocol advantageous after PAN constraints are understood?
- Which D-Bus/Polkit permissions are required on the initial Debian backend?
- How should suspend/resume affect hub responsibility?
- Which link-quality metrics are portable enough for topology policy?
- When should a node decline a hub role because of controller limits or power state?
- What gateway/NAT approach best fits routed multi-segment networks?
- What abstraction is needed to add a non-NetworkManager Linux backend later?

## 37. Architectural invariants

Unless deliberately revised:

1. BlueRoute targets compatible Linux computers, not a specific computer model.
2. Hardware-dependent behavior is modeled as capability/policy data.
3. BlueRoute carries normal IP over standard Bluetooth PAN/BNEP links.
4. Bluetooth Mesh is not the IP transport.
5. Multi-hop connectivity is solved at the IP routing/topology layer.
6. The daemon is authoritative for network state.
7. CLI, TUI, and desktop share the daemon API.
8. Front ends do not require root privileges.
9. The core is separated from Linux/BlueZ/network-backend adapters.
10. NetworkManager is an initial backend, not a core-domain dependency.
11. Internet sharing is a distinct, opt-in gateway feature.
12. The default UI hides low-level networking concepts.
13. Hardware connection limits are measured/discovered/configured rather than globally assumed.
14. A host leave is irreversible once committed (C-02). Its order is: read-only preparation (transition guard, durable load, host role, owned bridge and address, runtime ownership); the preparation record (`closing-host/leave-prepared-v1`, which proves this node hosted the network; CCR-R1-02); the membership role set to unknown, checked: the older-reader guard, which every v3 restore path refuses (CCR-R1-03); the durable closing intent (`closing-host-v1`, scoped to one NetworkId, beside the membership file, so the v3 membership schema is unchanged), which is the commit; the `NetworkClosed` announcement, only after the commit write returned success; teardown; the `NotMember` save; retiring the preparation; clearing the intent. A failure before the intent leaves hosting and clients untouched, nothing is announced, and the role and the preparation are rolled back, each checked; a rollback that fails is finished by startup or the tick from the preparation. A commit write that reported an error and could not be cleared is decided from disk: finished if the intent is there, rolled back if not. Until then, an intent on disk is shown as `closing_network` with health Degraded, as any committed closure is, and create and join are refused (CCF-INTEGRATION-01, 2026-12-13). Until a leave stopped before its commit is undone, or while a closing or preparation record cannot be read, diagnostics show `unresolved_leave` (separate from `closing_network`), health is Degraded, create and join are refused, and the network stays current (CCR-R1-04). After it, nothing starts or reasserts hosting for that network (not a failed save, not the 15 s maintenance tick, not daemon startup), create and join are refused, and unfinished cleanup is retried by the tick with backoff (15 s doubling to 5 min), at once by a repeated leave, and at startup. A leave that fails after the commit returns `org.blueroute.Error.LeaveCleanupPending` (CLI exit status 6) and diagnostics show `closing_network` with the last error; health is Degraded until it finishes. That error proves the commit and unfinished cleanup, never that any client received `NetworkClosed`: the announcement is best effort, a completed write is not receipt, and the protocol has no acknowledgement for it. No interface may say clients were told on the strength of any leave outcome ([CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md), CCR-R2-01). Once it finishes, by the tick, a repeated leave or startup, status no longer reports that network as current (startup reads the current network again after its reconciliation, and the service records a closure still pending at startup so that a later tick that finishes it clears the network). A client that received `NetworkClosed` therefore always agrees with the host's durable state. A close request names the listener generation it was made for, so a withdrawn, cancelled or stale request can never end a later network's sessions. **Amendment selected 2026-12-13 (CCR-R1), implemented 2026-12-13** (CCR-R1-02 to CCR-R1-06; the regression matrix and older-reader evidence are CCR-R1-07 and -08)**:** the role-unknown membership write is the older-reader guard and moves before the commit, where its result is checked; a preparation record (`leave-prepared-v1`, beside the closing record) written before it lets a failure before the commit roll back to hosting; the announcement follows only a commit write that returned success; and recovery covers every durable combination, including the earlier unsafe closing record beside `Member`/`host`, which is guarded and then finished. No v3 membership or `closing-host-v1` format change. See the [CCR-R1 design](CCR-R1-DURABLE-CLOSURE-DESIGN.md). A closing record beside `Member`/`host`, which only an earlier C-02 daemon writes, gets the guard written before anything else, and stays reported as pending with the error if that write fails. A closing record naming a `client` row, or a network with no row, is kept, nothing is torn down or restored, and status gives the reason. A closing record that cannot be read is kept and shown as an unresolved leave (CCR-R1-05). Package removal cleans a `Member`/`none` network named only by a valid preparation record as a host (`PreparedHost`), fails without touching anything if either record cannot be read, and never edits the records (CCR-R1-06).
15. The control wire carries topology *facts*, never routes or commands (P8-005 D1, P9-004 D1, since 2026-12-14). A `link_state` or `member_vouch` record is trusted only after its signature verifies against the key pinned or vouched for its origin; every node computes its own plan and routes from verified facts. A relay forwards a record unchanged and never re-signs it. A record's lifetime runs from its receipt, so a store keeps the last sequence it accepted from each origin after the record expires, and an identical copy relayed later never extends a held record's life.
16. Membership schema v4 (P9-004 D7, since 2026-12-14) records, per network, at most one uplink: the parent hub of a hosting member, and only of one. A registry with no uplink is written as v3, byte for byte, so earlier daemons still read it. A registry with one is written as v4, which earlier daemons refuse as a future schema. Only `experimental-join` builds read or write v4. Every other build refuses a v4 file as an earlier daemon does, never reads it with the uplink ignored and never rewrites it as v3. Nothing records an uplink until the acting stage (T6), and real uplinks wait for multi-client hardware evidence.
17. Vouched admission (P9-004 D6, since 2026-12-14; `experimental-join` builds started with `BLUEROUTE_TOPOLOGY_RECORDS=1` only). Every other build admits exactly as before: the node's own durable approval and the key pinned for it. With vouched admission, a hub may also admit a member it holds no record of (no approval, no pin, no revocation). That needs an unexpired vouch chain, at most 3 long, that ends at a member the hub approved itself and covers exactly the key TLS verified. The TLS 1.3 key proof, the exporter-bound Hello, the NetworkId and the per-frame recheck are unchanged. Only a node's own approvals are chain roots: a member admitted by vouch never is, and a host vouches only for members it approved itself. ForgetPeer in an `experimental-join` build first records a durable revocation (`revoked-members-v1`, beside the key pins, under the same lock). From then on no vouch admits that member, whether as member or as voucher, across restarts, until an explicit enrollment lifts it. A live session of a revoked member ends at the next approval recheck.
18. Uplinks join stars only through routers (P9-004 D3, D9, answer 4; since 2026-12-14). A router is a member whose admission at the planning node carries a router approval: the node's own, or the router flag of an unexpired vouch for the same key from a voucher admitted within the chain bound. A voucher admitted only through the member never counts, so no member can make itself a router with a second key it holds. Router approvals are planning inputs and part of the inputs digest. Both ends of an uplink must be routers. A client of a member hub sees that hub as a router only if it has itself enrolled the approving host's key (an independent confirmation, as for its own host): the host's vouch for the hub reaches the client only through the hub, which never counts. Without that enrolment the client reaches only its hub's segment (2026-12-23, `two_hub_namespace_tests`). The daemon reports that case as `uncounted_router_hub` in the proposed topology (API 1.14) and the CLI and TUI diagnostics print a note; nothing acts on it.
19. Each node changes only its own links, and only towards a plan its rebuild gate adopted (P9-004 D4, D5; since 2026-12-14, `LocalNapOperator`, not yet wired to any backend). Proposal persistence is at least 45 s, two record refreshes, so both ends of a link have the same records before either acts. Until a plan is adopted no link is changed. Admissions come first, a client detaches before it attaches, and a hub releases a client assigned elsewhere only once the client's new link is seen or after 60 s. A failed step drops the adopted plan; the next attempt waits out the gate's failure backoff and replans from observed links. A client dials only the hub its adopted plan attaches it to (none before adoption or after a failure), expecting the key it pinned or, with vouched admission, the key a chain from its own approvals vouches for; it never dials an unknown or revoked member. A hub's NAP accepts only the clients its adopted plan assigns plus those still linked while their release waits; a proposal alone admits nobody. Control sessions stay open to every admitted member, since records travel over them. Steps are carried out only by `TopologyActuator` (T6d), and only in `experimental-join` builds started with both `BLUEROUTE_TOPOLOGY_RECORDS=1` and `BLUEROUTE_TOPOLOGY_ACT=1`. It narrows the NAP allow-list to the permitted clients before any step. After each step it observes again and requires exactly that step's effect, and it stops at the first error or mismatch. Since T6d3b a running host's control worker builds one over its own radio and ticks it after each record refresh, only with both switches on. Only then does the host sign its adapter address into its record. Since 2026-12-15 a joined client does too, under the same two switches, with the address of the adapter its link uses: without it, its hub cannot name the client's link (rig 2026-12-15). Since T6e2c3c a joined member acts too, under the same two switches, every 5 s, with its own (not fixed-role) operator: it may become a member hub, and stop being one. Since T6d3c3b2 it acts on a thread of its own, not inside its control session, since a move ends that session. It acts only while this node is a joined client, and only once the network operations, the reconnector and the trust are in place. Its radio backend (T6d2b) names links only through unambiguous radio hints from verified records. An address two members claim names neither, and a PANU link to an unnamed device fails closed. With acting on, the hub's NAP admission ledger (`NetworkNapAdmission`) refuses any client outside the actuator's allow-list from its first tick (T6d3a). Since T6d3d a hub's control worker refuses a session (`plan_admits`, after the policy ceiling and the address check) only to a client its adopted plan attaches to another hub and that is not linked here while its release waits. **Decision 2026-12-15:** control sessions are not gated by the allow-list. Records travel over them, so a hub that lacks a member's current record (after a restart, or once it expired) refused that member for good under the earlier allow-list rule, as the rig showed. Before adoption, and for a client the plan does not mention, nobody is refused; pins, approval and the policy ceiling still apply. Each actuator keeps its refusal set from its last observation. The first host's worker publishes it on its peer board after each record refresh, and a member hub's thread publishes its own in a separate slot, cleared when the actuator goes; both only with acting on. A client either set refuses is refused; a set for another network refuses nobody; an unreadable board refuses. Since T6d3c3a a client's reconnector can carry out a move to a member hub. Nothing asks it to yet. The target is held in memory only, so a restart reconnects to the network's first host. A move stops the current session and drops the current link before dialling the hub's radio. The client dials from its own address in the hub's segment and expects the hub's pinned or vouched key. A target naming another client's address, or a pin for another hub or network, is refused. A move that ends without a session forgets the target and reconnects to the network's first host. That host is the one member a client approved itself, so the client always keeps that way back. A leave forgets the target. Since T6d3c3b a member client's actuator moves it through the reconnector (`ClientMoves`), and since T6d3c3b2 the member actuator is built that way. Leaving a hub parks the client: the session stops and the link goes, and nothing reconnects until the next hub is named or 60 s pass, after which the client reconnects to the network's first host. Joining the first host clears any target. Joining a member hub sets the target the adopted plan gives, and the step succeeds only once the session is up, within a bound. A join to a hub the adopted plan does not assign changes nothing.
20. A hub binds its control listener and reports its segment only from its own address, as the address plan allows it (P9-004 D8, T6e2c1; since 2026-12-14). The network's first host must hold exactly its bootstrap address, and nothing else on the bootstrap segment counts as a hub. Any other hub must hold the `.1` of a pool segment of the pool's segment size (`hub_segment_of`). Any other address fails closed: no listener, and no segment in the record. Every existing ownership check (owner, bridge, conflicts, observed presence) applies unchanged to either kind of hub. Only the network's first host hosts today; a member hub's role is runtime only and does not survive a restart (T6e2 decision).
21. A node has one record and one signer (P9-004 T6e2c3a; since 2026-12-14). While its control worker holds a listener it alone signs the node's record, with the uplink its outbound session notes (hub and pinned key), as a session peer and an approval. The outbound session signs nothing while hosting is noted. Each note lapses 15 s after its last renewal, so a stopped path stops counting without a teardown step. The first host's fixed-role actuator runs only on a listener at the bootstrap address; a member hub's own actuator is never the control worker's.
22. A member hub hosts only through the host's own setup and teardown, and never at the cost of its uplink (P9-004 T6e2c3b; since 2026-12-14). Only a client member of the current network, with no closure pending and outside any other transition, may start one, at a hub address the plan allows that is not on the bootstrap segment, on the network's own bridge. Stopping removes only what that hosting set up (its NAP, advertisement, address and bridge). With nothing hosted it does nothing, never the network-wide removal of owned state that a host leave falls back to. The first host's bootstrap address is never reported as a member hub's. A member hub whose segment another hub's verified record outranks (`hub_must_yield`; an unreadable prefix counts as outranked) stops hosting before anything else, and its actuator replans from what it then observes; its next start chooses past the winning segment (T6e2c3c). Foreign prefixes are not passed to the segment choice yet; the host setup refuses a segment that collides with an active route, so that step fails closed.

## 38. Documentation requirements

As implementation progresses, maintain:

- architecture decision records;
- developer setup instructions;
- protocol/API documentation;
- daemon D-Bus documentation;
- platform support matrix;
- hardware capability/test reports;
- troubleshooting guide;
- packaging/install guides;
- user guides for desktop/TUI/CLI;
- security/threat-model documentation.

This document defines the intended architecture and product direction. `docs/TODO.md` decomposes it into implementation tasks and acceptance gates.
