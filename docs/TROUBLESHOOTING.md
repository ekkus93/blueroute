# BlueRoute troubleshooting

BlueRoute depends on the system BlueZ service, a usable Bluetooth adapter, BNEP support, NetworkManager, system D-Bus, and systemd on the initial Debian baseline. Start with the daemon's read-only reports:

```bash
blueroute status
blueroute capability show
blueroute diagnostics show
sudo systemctl status blueroute.service
sudo journalctl -b -u blueroute.service
```

To report a problem, `blueroute diagnostics export` (or **Diagnose → Save to Downloads** in the desktop app) writes a support bundle: these reports in one file with IDs, names, Bluetooth addresses and keys replaced by placeholders. Read it before sharing it, and add the journal lines yourself.

For adapter, driver, firmware, and backend details, run the read-only [system capability probe](P4-010-CAPABILITIES.md#live-probe). Do not infer support from a computer model name; runtime controller capabilities vary.

## Common failures

### Bluetooth is disabled or no adapter is present

Check `blueroute capability show` for `adapter_usable`, then inspect `bluetoothctl show` and `rfkill list`. Enable Bluetooth through the system's normal administrator controls, then restart discovery. If no controller appears, inspect the system journal and the capability probe for kernel driver and sysfs details.

### The adapter cannot host a network

`nap` reports local NAP server support; `panu` reports local client prerequisites. A node may be able to join as a PANU client while being unable to host as NAP. Do not interpret a missing or unknown NAP capability as a general Bluetooth failure. Remote peer compatibility is only established by an actual connection attempt.

The daemon reprobes capabilities every 15 seconds, and creating a network checks the latest result, so after you fix the adapter (power it on, reload the driver) creation works without restarting BlueRoute once status shows hosting as available. A probe that fails reports hosting as unknown, which refuses creation until a later probe succeeds.

### BlueZ or NetworkManager is unavailable

Check `systemctl status bluetooth.service NetworkManager.service` and `journalctl -b -u bluetooth.service -u NetworkManager.service`. BlueRoute reports a stopped Bluetooth service as Error (nothing works until it is back) and missing capabilities as unsupported, and does not silently substitute shell commands or another backend.

On a computer hosting a network, BlueRoute checks itself every 15 seconds, and at once when the computer wakes from sleep. After BlueZ or NetworkManager restarts, or the adapter is unplugged and plugged in again, it sets the network up again by itself (the log shows `host_runtime_repaired`) and health returns to normal; no BlueRoute restart is needed. If health stays degraded and the log shows `host_runtime_check` with `outcome: failed`, the services are still down or the repair failed; its `failure_class` says which.

### The two computers are no longer paired after the adapter came back

After a Bluetooth adapter is unplugged and plugged in again (or its driver reloaded), BlueZ may ask to confirm a passkey with the other computer. With nobody there to answer, it can drop its stored pairing; BlueRoute never removes pairings itself. Joins and reconnects then fail with the "pair the two computers again" message. Check with `bluetoothctl devices Paired` on both computers; if one side no longer lists the other, remove the other computer from both sides' Bluetooth devices and pair them again while the host's network is running.

### Pairing fails

Confirm both devices are discoverable as required by their local policy, then inspect the BlueZ and BlueRoute daemon logs. Pairing/trust approval is separate from cryptographic control-channel key enrollment and network membership. Repeatedly approving a peer does not resolve an unsupported adapter role or an authenticated-session failure.

### A host refuses a joining computer

The host admits only computers whose key was enrolled with `blueroute peer enroll`, up to its configured client limit (`connection_policy_ceiling`, shown in diagnostics with its source). A computer over the limit gets a session refusal while its Bluetooth link may stay up. Check that the enrolled fingerprint matches the joining computer's own `blueroute peer local-key`, and how many authenticated peers diagnostics already shows.

### Host authentication failed

A join was refused because the host could not be authenticated: the host's control key did not match the one recorded with `blueroute peer set-join-host`, or the host has not enrolled this computer's key. The CLI says so specifically (JSON `"kind": "peer_authentication"`, exit status 4) and the desktop app explains it in plain words; both come from a typed daemon error (`org.blueroute.Error.PeerAuthenticationFailed`), not from message text. Compare the three values `blueroute peer local-key` prints on the host with what you recorded, and check that the host ran `blueroute peer enroll` with this computer's values. This is not a local permission problem; retrying with `sudo` does not help.

### Join finds no nearby device, but the host says it is hosting

The join says "no nearby device is advertising that BlueRoute network" although the host reports `Healthy` and is in range. BlueRoute trusts the adapter's success when it registers the advertisement, and one computer's Bluetooth controller was seen accepting every advertising command while transmitting nothing (2026-12, one adapter, [the evidence](P9-004-RIG-ROUTES-EVIDENCE-2026-12-20.md)). The host cannot hear itself, so it cannot detect that. BlueRoute does check that BlueZ still has an active advertising instance, and registers the advertisement again when it has none, but it cannot see whether the controller transmits. To tell the cases apart, scan from another computer (for example `bluetoothctl scan on`) and see whether the host's advertisement appears. A controller that is not transmitting was cleared in that one case by resetting its USB port; restarting `bluetooth.service` was not tried and needs the maintainer's say-so on the rig.

### Join says to pair the two computers again

The joining computer's Bluetooth record of the host was made before the host started its network, so it does not list the host's network service and NetworkManager will not connect to it. With the host's network running, remove the host from this computer's Bluetooth devices and pair the two again, then join. A failed join forgets the host recorded with `blueroute peer set-join-host`, so record it again before retrying.

### Permission denied

Changes (start, leave, rename, retry and the rest) need system authorization through PolicyKit; reading status never does. The refusal says which of three things happened:

- **"the password prompt was closed"**: you cancelled the password window. Try again.
- **"no password prompt could be shown here"**: a password is needed but no password window is running for your session. This is usual over SSH, and in a terminal started outside your desktop session. Run the one command as an administrator instead, for example `sudo blueroute network leave` (or start the terminal app with `sudo blueroute-tui`). Requests from root are allowed without a prompt, and the daemon still applies all its other checks.
- **"not allowed to make BlueRoute changes"**: a local PolicyKit rule refuses your account or session. The shipped policy never does this; ask the administrator who added the rule.

At a local desktop the password is remembered for a few minutes. In a remote desktop session (for example xrdp) the same window opens, but asks for the password every time.

### The daemon is unavailable or reports unsupported capability

Use `systemctl status blueroute.service`, inspect `journalctl -b -u blueroute.service`, and compare `blueroute --version` with the installed daemon package. CLI exit status `3` indicates unavailable/incompatible daemon; `5` indicates an unsupported capability; `4` indicates authorization denial.

### Peer is unreachable or the link is stale

Check that discovery sees the expected BlueRoute network and that both nodes have powered adapters. Discovery metadata is not authentication: a listed network is not a member and has no control session by being listed.

On a host, `blueroute diagnostics show` lists the computers holding an authenticated control session. On a joined client, `blueroute network link` shows the link to the host:

- `connecting` / `waiting`: BlueRoute is retrying with growing delays; nothing to do yet.
- `needs_attention`: the reason says what to fix (for example a missing host key); fix it, then run `blueroute network reconnect`. When the reason is `the host closed this network`, the host left on purpose: there is nothing to reconnect to, so run `blueroute network leave`. When the reason is that no powered Bluetooth adapter is available, nothing is needed: BlueRoute reconnects by itself once the adapter is back.
- `gave_up`: the host was unreachable for every attempt, about 30 minutes of retrying; membership is kept. When the host is back, run `blueroute network reconnect`. Waking the computer from sleep also starts it again.

Joining is not available in packaged builds yet, so these states only appear on a test rig. Capture daemon, BlueZ and NetworkManager logs plus capability-probe output for investigation.

### Unresolved leave

`blueroute diagnostics show` lists `Unresolved leave:` when a host leave stopped before it took effect and BlueRoute has not finished undoing it yet, usually because a file in its state directory could not be written. Nobody was told and the network is still hosted. BlueRoute retries by itself on its 15-second check and at the next start; until then health is Degraded and creating or joining a network is refused. If the reason says a record cannot be read, BlueRoute leaves that file alone and changes nothing, so check the state directory's disk and permissions.

### Leave cleanup pending

A host leave was committed (this computer will not host the network again) but removing its Bluetooth and network state did not finish. This does not show whether the joined computers got the closing message: BlueRoute sends it once, best effort, and nothing confirms receipt. A computer that got it stops reconnecting and says the host closed the network; one that did not sees an ordinary connection loss, keeps trying to reconnect for a while (up to 25 attempts) and then stops. The CLI exits with status 6 (JSON `"kind": "leave_cleanup_pending"`), and `blueroute diagnostics show` lists the network as closing with the last error. Run `blueroute network leave` again to finish it; the daemon also retries by itself with a growing delay, and at the next start. Until it finishes, creating or joining a network is refused and health is Degraded. Only resources carrying this network's BlueRoute ownership are removed.

### Address conflict

BlueRoute refuses an IPv4 segment that overlaps an observed active local prefix. The CLI then says so specifically (JSON `"kind": "address_conflict"`, exit status 1) and the desktop app explains it in plain words; both come from a typed daemon error, not from message text. Common causes are a VPN, a container or virtual-machine network, or another connection using the same private range. Inspect `ip -4 address` and `ip -4 route` before changing the configured pool. Preserve unrelated host routes and do not manually delete a route unless its ownership is established. A failed join remains fail-closed and should not be reported as membership.

### Routed peer is unavailable

Multi-hop route distribution and production routed topology are not enabled yet. Current routing capability is a local capability fact, not evidence that a peer route exists. Do not add a default route or enable Internet sharing to work around a missing BlueRoute route.

### Driver or firmware quirks

Record the distribution, kernel, BlueZ and NetworkManager versions, controller identifiers, driver and firmware, and the exact reproduction procedure. Use the [capability matrix](platforms/CAPABILITY_MATRIX.md) and hardware acceptance backlog to record results. Keep hardware-specific workarounds behind runtime capability/backend boundaries.

## Recovery limits

The daemon intentionally fails closed when persistent identity, membership, peer-pin, or TLS identity state is corrupt or insecure. Preserve the state directory and logs for diagnosis. Do not remove `/var/lib/blueroute` to make startup succeed; doing so can discard identity and trust state. Contact the project maintainer with the sanitized logs and system capability report if repair is needed.
