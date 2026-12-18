# Repeated Blueman pairing popup on Debian 13

Observed December 15, 2026 on Debian 13 with BlueZ `5.82-1.1`, Blueman `2.4.4-1`, and Xfce Notifyd `0.9.7-2`. The peer name and hardware address are omitted from this note.

## What happened

- The top-right notification repeatedly flashed **Bluetooth** and **Pairing request for: [peer]**, with **Confirm** and **Deny** buttons. It disappeared before either button could be clicked.
- A session D-Bus capture showed `blueman-applet` calling `org.freedesktop.Notifications.Notify`, then calling `CloseNotification` about 90–200 ms later. The cycle repeated every few seconds during the capture.
- During the incident, `bluetoothctl info` reported the peer as paired, bonded, trusted, and connected.

## Workaround used

The peer was blocked locally with `bluetoothctl block <peer-address>`. BlueZ then reported `Blocked: yes` and `Connected: no`, with the saved pairing and bond intact. No new pairing popup for that peer appeared during a 24-second D-Bus check. The block can be reversed in Bluetooth Manager or with `bluetoothctl unblock <peer-address>`.

## Investigation

- The saved session-bus capture contains eight popups from 21:38:09 to 21:38:39 PST. None displayed a
  numeric confirmation value. Blueman 2.4.4 uses this prompt for the BlueZ pairing agent's
  `RequestAuthorization` and `RequestConfirmation` callbacks. `RequestAuthorization` fits
  the captured text and is used for incoming Just Works pairing. A confirmation with a zero
  passkey also omits the number in this Blueman version. The session-bus capture cannot distinguish
  those callbacks or show why Blueman closed the popups.
  [Blueman agent source](https://github.com/blueman-project/blueman/blob/2.4.4/blueman/main/applet/BluezAgent.py)
  · [BlueZ Agent API](https://manpages.debian.org/trixie/bluez/org.bluez.Agent.5.en.html)
- The local BlueRoute service was running. In the checked-out source, BlueRoute skips
  `Device1.Pair` if BlueZ already reports the device paired. Its own pairing timeout is 60 seconds.
  PAN attachment uses `Network1.Connect("nap")`. A PAN reconnect could still coincide with
  Bluetooth authentication, but the recorded notification calls cannot attribute the trigger.
  [BlueRoute pairing and agent design](P4-004-PAIRING.md)
- A read-only check of the peer's journal found repeated `device_confirm_passkey` failures and
  `No agent available for request type 2` at the same wall-clock seconds as the eight popups.
  The peer had an established BlueRoute session during that window. At 21:40:41 PST, when the
  local block was applied, its BNEP interface disconnected. BlueRoute reported the session lost
  at 21:40:42, then tried to reconnect and eventually stopped after 25 attempts with membership
  kept. The peer's journal explains what was failing during the popups and establishes when
  BlueRoute's reconnect loop began. The first trigger for the earlier authentication attempts is
  still unknown.
- After removing the block, the connection and pairing notifications resumed. The peer's
  controller trace showed it as the Bluetooth Low Energy central, sending SMP Pairing Request
  packets and aborting with `Numeric comparison failed`. The controller then reported
  `Authentication Failure` on disconnect. The desktop machine's BlueZ `Connected` property
  repeatedly flipped while the peer still reported BlueRoute reconnect stopped and neither end
  showed an active PAN link. The trace identifies which machine sent the pairing requests.
  The process or Bluetooth policy that first triggered the Low Energy connects remains unknown.
- Restoring the device-specific block stopped the desktop notification calls in a 20-second
  check and preserved the pairing. This also keeps the BlueRoute PAN link down. On the peer,
  BlueZ 5.82 records a Classic link key and no Low Energy long-term key for the desktop machine.
  The running daemon does not expose the experimental `PreferredBearer` property. In the 5.82
  source, setting this property to `bredr` removes the peer from Low Energy auto-connect.
  Whether this cures the loop while allowing PAN has yet to be tested on this rig.
  [BlueZ 5.82 device implementation](https://github.com/bluez/bluez/blob/5.82/src/device.c#L3243-L3249)
- BlueRoute registers its discovery advertisement as a connectable `peripheral`. A controlled
  reproduction should compare it with a `broadcast` advertisement carrying the same manufacturer
  data. BlueZ requires omitting the `Discoverable` property for that mode. Linux can also choose
  a non-resolvable private address for a non-connectable advertisement. Today's BlueRoute
  discovery uses the advertising device's address as the PAN transport handle, so this mode
  change alone can break join.
  [BlueRoute advertisement](../crates/blueroute-linux/src/network_discovery.rs)
  · [BlueZ advertisement API](https://manpages.debian.org/trixie/bluez/org.bluez.LEAdvertisement.5.en.html)
  · [Linux 6.12 advertising address selection](https://github.com/torvalds/linux/blob/v6.12/net/bluetooth/hci_sync.c#L1168-L1177)

## Runtime workaround with PAN restored

On the initiating peer, remove the desktop's **LE Public** entry from the controller's action list
with `btmgmt --index 0 del-device -t 1 <desktop-address>`. This management command is distinct
from unpairing and preserves the Classic bond. Lift the desktop-side block and retry the existing
BlueRoute membership. In the live check, the client reported connected, the desktop reported one
authenticated peer, and five pings passed over the Bluetooth PAN with about 29 ms mean RTT. A
17-second check after reconnect recorded no new pairing prompts or passkey failures. This changes
runtime controller state. Persistence across restarts and adapter resets has not been verified.
[BlueZ management API](https://github.com/bluez/bluez/blob/5.82/doc/mgmt-api.txt)

## Follow-up

Read the local system journals for `bluetooth.service`, `blueroute.service`, and
`NetworkManager.service` around the capture window. They required elevated access during this
investigation. For a controlled reproduction, correlate both machines' logs with
system-bus `Device1.Pair`, `Device1.CancelPairing`, `Network1.Connect`, and `Agent1`
callbacks, including `Cancel`. Resolve local method callers to their processes. If the system bus
shows an agent request without a local pairing call, use a Bluetooth controller trace to determine
the direction of the underlying pairing exchange.
