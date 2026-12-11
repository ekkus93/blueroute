# P1-004 ADR — Which service owns each part of a Bluetooth PAN link

**Status:** Accepted, 2026-12-11. Implemented and tested on one two-machine rig
([platform reports](platforms/RIG-2026-12-11.md)); not yet checked on other controllers.

## Decision

BlueRoute uses BlueZ for Bluetooth roles and NetworkManager for everything IP, and owns only
resources it has tagged:

| Part | Owner | How |
| --- | --- | --- |
| NAP registration (host) | BlueZ `org.bluez.NetworkServer1` | `Register("nap", bridge)` on the host's adapter, while the daemon hosts a network |
| Host bridge and its IPv4 address | NetworkManager | a bridge profile tagged with BlueRoute's `user.data` (NetworkId); STP off (RIG-06) |
| PANU connection (joined client) | NetworkManager | a Bluetooth (PANU) profile that names the host device, carries the lease address and BlueRoute's `user.data`; NetworkManager connects it through BlueZ (RIG-05) |
| Client's IPv4 address | NetworkManager | the address lives in that PANU profile; nothing is set on the interface directly |
| Teardown, host | BlueRoute, then BlueZ and NetworkManager | disconnect each client whose PAN link sits on BlueRoute's own bridge (exact peer from the kernel's BNEP connection list, then BlueZ `Device1.Disconnect`; RIG-02), unregister the NAP, delete the tagged bridge profile |
| Teardown, joined client | BlueRoute, then NetworkManager | end the control session, disconnect the PANU link, delete the tagged PANU profile last, once the link is proven gone |
| Package removal | `blueroute-daemon --remove-owned-networking` | the same teardown for every tagged resource ([CR-F5](CR-F5-REMOVAL-CLEANUP.md)) |

Only resources tagged with BlueRoute's `user.data` (scoped by NetworkId) are ever changed or
deleted; anything else is foreign and left alone.

## Why

Tested on the rig, 2026-12-11:

- **NetworkManager ignores a PAN interface it did not connect itself** (RIG-05). A client link
  made directly through BlueZ `Network1.Connect` never got its address from a NetworkManager
  profile, so the PANU connection must come from a NetworkManager Bluetooth profile.
- **NetworkManager has no NAP server role**, so the host side registers the NAP with BlueZ and
  gives BlueZ a NetworkManager-owned bridge to attach clients to.
- **BlueZ keeps a client's PAN link open after the host's NAP registration goes away**
  (B1 first half). Unregistering is not a teardown; the host disconnects its clients itself.
- **Tagged NetworkManager profiles make cleanup provable**: after a crash, a restart or package
  removal, BlueRoute can tell its own bridge and PANU profiles from the user's by `user.data`
  alone (Part A and Part B qualification).
- **No shell commands**: every step is a D-Bus call to BlueZ or NetworkManager, or the two
  BNEP `ioctl` calls in `bnep.rs` ([P14-005](P14-005-SHELL-FREE-AUDIT.md)).

## Rejected

- **Everything through BlueZ, with addresses set on the interface directly:** works for the
  link, but NetworkManager then treats the interface as foreign, and removal would need a second
  way to prove which addresses are BlueRoute's.
- **Everything through NetworkManager:** it cannot act as a NAP server.

## Open

- Other controllers and distributions may behave differently; see SPEC §36.
- Suspend, reboot and NetworkManager restarts were not tested on the rig.
