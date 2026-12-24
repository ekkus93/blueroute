# P5 — Local Daemon Protocol

BlueRoute front ends communicate with the local daemon through the versioned `blueroute-protocol` contract. The semantic command, response, and event types remain independent of D-Bus so the same shared types can be tested without a bus and can be reused by every front end.

## API versioning

The v1 local service uses:

- service: `org.blueroute.Service1`
- object: `/org/blueroute/Service1`
- interface: `org.blueroute.Service1`
- current semantic API version: `1.14`

Major versions are incompatible. Minor versions are additive. A client may use a server with the same major version when the client's minor version is less than or equal to the server's minor version. P5-005 is responsible for enforcing this negotiation before normal commands are sent.

API 1.1 adds optional system metadata, live-observation slots, and bounded recent failures to `DiagnosticSnapshot`. An older 1.0 client can continue to consume the additive 1.1 response; newer interface/route/topology observations remain absent until implemented.

API 1.2 adds the commands `RecordJoinHost { network, node, fingerprint }` and `ClearJoinHost`, both behind the existing `org.blueroute.modify` PolicyKit action. They only record or forget the operator-confirmed host for a future join (P6-004 addendum); they grant no membership and do not enable `JoinNetwork`. A 1.1 server rejects a 1.2 client at version negotiation.

API 1.3 adds the read-only `GetClientLink` (response `ClientLink(Option<ClientLinkState>)`, `None` when this node is not a joined client) and `RetryClientReconnect` (behind `org.blueroute.modify`). `ClientLinkState` is `connecting { attempt }`, `waiting { attempt, retry_in_seconds }`, `established`, `needs_attention { reason }` or `gave_up { attempts }`, where `reason` is a user-safe message and never a raw diagnostic. They report and re-trigger the bounded restart reconnection of a persisted joined client (P6-009); `RetryClientReconnect` never changes membership and is refused with `InvalidState` when the node is not a joined client or a reconnection is already running. A 1.2 server rejects a 1.3 client at version negotiation.

Since P7-006 (no API version change), a joined client whose host closed the network reports `NeedsAttention` with the fixed reason `the host closed this network` (`blueroute_protocol::HOST_CLOSED_NETWORK_REASON`). Front ends recognise it and say to leave instead of reconnecting; an older front end shows the reason as written. On the control session, `NetworkClosed` is a terminal message added under control version 1. A peer daemon that predates it cannot decode it and ends the session, so an older client sees an ordinary loss and keeps reconnecting, as before P7-006. Delivery is best effort: a client that misses the message (unreachable, a failed write, or admitted at the instant of the commit) also sees an ordinary loss, never a closure that did not happen.

Since C-02 (no API version change), a host `LeaveNetwork` that was committed (hosting will not be restored) but whose cleanup is not finished fails with the D-Bus error name `org.blueroute.Error.LeaveCleanupPending` (`blueroute_protocol::LEAVE_CLEANUP_PENDING_ERROR`). It means the leave is not undone: repeat it to finish. It says nothing about whether any client received the best-effort `NetworkClosed`; see [CCR-R2 outcomes](CCR-R2-LEAVE-OUTCOMES.md) (since CCR-R2-01, text only). `blueroute-client` maps it to `ClientErrorKind::LeaveCleanupPending`; the CLI reports `"kind": "leave_cleanup_pending"` with its own exit status `6`; the TUI and desktop (`leave_cleanup_pending`) say the network is closing and to leave again. An older client classifies the unknown name as an operational failure and shows the message. A leave that fails before the commit keeps its standard error and changed nothing. `DiagnosticSnapshot` gains the optional, additive `closing_network { network, last_error }` (absent when nothing is closing; older readers ignore it), and health is Degraded while it is set. `CreateNetwork` and `JoinNetwork` are refused with `InvalidState` while a closure is pending. No control-protocol message changed.

Since CCR-R1-04 (no API version change), `DiagnosticSnapshot` also gains the optional, additive `unresolved_leave { network, reason }`. It is set while a host leave stopped before its commit has not been undone yet, for example because a rollback write failed, and also while a closing or leave-preparation record cannot be read. In that last case `network` is absent. It is never set for a committed closure, which is `closing_network`. Nothing was announced or closed, so the network stays current. While it is set, health is Degraded, `CreateNetwork` is refused with `InvalidState` and `JoinNetwork` with a message saying an earlier leave is not resolved yet. The daemon undoes an interrupted leave on its next check. The CLI and TUI diagnostics show it as `Unresolved leave:`. Older readers ignore it.

API 1.4 adds `authenticated_control_peers: Option<Vec<NodeId>>` to `DiagnosticSnapshot` (P6-007). On a host it lists, sorted, the peers that currently hold a control session authenticated by pinned TLS 1.3, the exporter-bound Hello and current durable approval (rechecked every supervision tick); it is `None` when the daemon runs no host control worker. It counts control sessions, not observed PANU links, and is never a measured radio capacity. A 1.3 server rejects a 1.4 client at version negotiation.

API 1.5 adds `EnrollPeerKey { node, fingerprint }` behind `org.blueroute.modify` (P7-003). On a node that is in a network, it trusts `node` and pins `fingerprint` (canonical lowercase SPKI SHA-256 hex) in one step; the operator reads both values on the peer with `blueroute peer local-key` and compares them out of band. It is refused with `InvalidState` when the node is in no network, and with `AuthenticationFailed` when a different key is already pinned for that peer; repeating the same pin is a no-op. Possession of the key is still proven by mutual TLS 1.3 on every connection. A 1.4 server rejects a 1.5 client at version negotiation.

API 1.6 adds the first BlueRoute-specific D-Bus error name, `org.blueroute.Error.AddressConflict` (`blueroute_protocol::ADDRESS_CONFLICT_ERROR`). `CreateNetwork` and `JoinNetwork` return it when the network's private IPv4 range overlaps one already in use on the computer; every other failure keeps its standard `org.freedesktop.DBus.Error.*` name. Clients classify failures only by exact error name, never by message text: `blueroute-client` maps this name to `ClientErrorKind::AddressConflict`. The CLI keeps exit status `1` (the exit contract is unchanged) but reports `"kind": "address_conflict"` in its JSON error with specific advice, and the desktop shows `address_conflict`. A 1.5 client treats the new name as an ordinary operational failure.

API 1.7 adds the D-Bus signal `StateChanged(revision: u64)` on `org.blueroute.Service1`
(`blueroute_protocol::STATE_CHANGED_SIGNAL`). The daemon emits it after any change a client could
observe in its snapshots (see SPEC §11 for producers and timing). It carries no state: a receiver
rereads. The revision increases with every emission of one daemon process; signals are coalesced,
so one may stand for several changes, and an occasional one may change nothing visible. It is a
separate signal rather than a new `Event` variant, so a 1.6 client, which only matches `Event`,
never receives anything it cannot decode. `blueroute-client` exposes it through
`BlueRouteClient::changes()` / `EventSubscription::next_change()`, and the shared watcher reports it
as a change. A 1.6 server rejects a 1.7 client at version negotiation.

API 1.8 adds the D-Bus error name `org.blueroute.Error.PeerAuthenticationFailed`
(`blueroute_protocol::PEER_AUTHENTICATION_ERROR`, RIG-12). `JoinNetwork` returns it when the host
could not be authenticated: its control key did not match the recorded one, or it did not admit
this node. Before 1.8 this was the standard `AccessDenied`, which clients could not tell apart
from a PolicyKit denial. Only `JoinNetwork` uses it; every other `AuthenticationFailed` keeps
`AccessDenied`. `blueroute-client` maps it to `ClientErrorKind::PeerAuthentication`. The CLI keeps
exit status `4` but reports `"kind": "peer_authentication"` with advice about the host's key, and
the desktop shows `peer_authentication`. A 1.7 client classifies the name as an operational
failure. A 1.7 server rejects a 1.8 client at version negotiation.

API 1.9 adds `reported` to each peer in `ListNodes` / `GetNode`: the software version and
capabilities from the peer's authenticated Hello, shown as that computer's report and never used
for a decision (see SPEC). A 1.8 server rejects a 1.9 client at version negotiation.

API 1.10 says why PolicyKit refused a change. The reply keeps the standard
`org.freedesktop.DBus.Error.AccessDenied` name and its message, and adds the reason as a second
string: `dismissed` (the password prompt was closed), `no_prompt` (a password was needed but no
prompt could be shown) or `not_allowed` (this caller may not make changes at all, which only a
local PolicyKit rule produces); see `blueroute_protocol::AuthorizationRefusal` and
P5-007. Because the name and the first string are unchanged, an older client classifies and shows
the refusal exactly as before. `blueroute-client` reads the code with
`ClientError::authorization_refusal()`, which returns `None` for any other error, an older
daemon, or an unknown code. The TUI and the desktop app (`authorization_dismissed`,
`no_password_prompt`, `session_not_allowed`) word the refusal from the code. A 1.9 server rejects
a 1.10 client at version negotiation.

API 1.11 adds `recent_link_transitions` to `GetDiagnostics`: the latest authenticated control
sessions starting (`active`) and ending (`disconnected`), each with a Unix time in milliseconds and
the peer's NodeId, oldest first and at most 16 (`blueroute_protocol::DiagnosticLinkTransition`,
P11-005). They are the sessions `topology` draws as links; they say when a link came or went, not
why. The field is absent when the daemon runs no control worker, and the list is kept in memory
only. An older client ignores the field. A 1.10 server rejects a 1.11 client at version
negotiation.

API 1.12 adds `proposed_topology` to `GetDiagnostics` (`blueroute_protocol::DiagnosticProposedTopology`,
P9-004 T5c): the multi-hub plan this node computes from the verified topology records it holds.
It has an `inputs_digest` (SHA-256 of the records planned from, without their sequences and
lifetimes, so it stays the same while the facts do and two nodes showing the same digest planned
from the same facts), the record origins (`reporting`), the chosen `hubs`, the planned star
`links` and hub-to-hub `uplinks` (each `{hub, client}`), the `unserved` nodes, the `partitions`
(served nodes grouped by connectivity), and a `plan_error` instead of the lists when no plan
could be computed. It is the proposal only, never the adopted plan (only a hardware-test
build with acting on adopts and acts on a plan). No router is approved yet, so
`uplinks` is empty and separate stars show as separate partitions. The field is absent when no
verified record is held. An older client ignores it. A 1.11 server rejects a 1.12 client at
version negotiation.

API 1.13 adds `SetRouterApproval { node, approved }` behind `org.blueroute.modify` (P9-004 T6a,
CLI `blueroute peer approve-router` and `peer revoke-router`). It approves a member this node
approved and pinned itself as a router, a hub that may carry an uplink between stars, or
withdraws the approval. The approval is carried network-wide as the router flag of this host's
vouch for the member. Only `experimental-join` builds started with topology records accept it;
every other build refuses it with `CapabilityUnavailable`. A member that is not approved and
pinned here is refused with `AuthenticationFailed`, and `ForgetPeer` clears a router approval
together with the member. It also adds `routers` to `proposed_topology`: the reporting members
this node holds a router approval for. A member never becomes a router only through a voucher
it admitted itself. An older client ignores the field. A 1.12 server rejects a 1.13 client at
version negotiation.

API 1.14 adds `uncounted_router_hub` to `proposed_topology`: this node's own hub, when that hub
reports an uplink to another hub but this node holds no router approval for it. The host's
approval for a member hub reaches a client of that hub only through the hub, which never counts
as a router, so the client must enrol the approving host's key itself to route beyond the hub.
The field is absent otherwise and in builds without topology records. The CLI and TUI diagnostics
print a note when it is set; it is information only and changes nothing. An older client ignores
the field. A 1.13 server rejects a 1.14 client at version negotiation.

## Payload encoding

Commands, responses, and events use compact UTF-8 JSON produced by `serde_json::to_string`. The public helpers are:

- `encode_command` / `decode_command`
- `encode_response` / `decode_response`
- `encode_event` / `decode_event`

Protocol enums use an explicit snake-case `type` discriminator and a `data` field where a variant has payload data. For example:

```json
{"type":"create_network","data":{"name":"Lab network"}}
```

Stable identifiers are encoded as their canonical 32-character lowercase hexadecimal strings rather than implementation-specific byte arrays. `DisplayName` is decoded through its domain validator, so malformed or whitespace-only names do not bypass the same validation applied to locally constructed values.

Only protocol-facing core domain types implement serde. The wire format intentionally contains no D-Bus object paths, BlueZ types, NetworkManager types, or front-end-specific types.

## Determinism and fail-closed parsing

The protocol crate tests that every command variant round-trips, representative responses and all event categories round-trip, repeated encoding of the same value is byte-for-byte identical, malformed JSON is rejected, unknown command variants are rejected, malformed stable identifiers are rejected, and invalid display names are rejected during deserialization.

This JSON layer is the payload contract carried by the P5 D-Bus service. D-Bus remains responsible for local transport, service ownership, signals, and authorization; the JSON codec keeps the semantic protocol deterministic and testable independently of that transport.

## CI acceptance

GitHub Actions run `33579043013` passed the normal repository gates with the serialization implementation in place: formatting, locked workspace check, Clippy with `-D warnings`, and the complete locked workspace test suite all succeeded. The subsequent TODO closeout restored the normal read-only CI workflow before the final merge candidate was validated again.

## Reserved gateway behavior

`SetInternetSharing` and gateway-related events remain represented in the protocol for forward compatibility, but the current daemon must reject Internet-sharing mutations until the gateway phase implements them. Presence in the wire schema is not an authorization or feature-enablement signal.
