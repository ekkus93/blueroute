# BlueRoute user guide (development build)

**Status: not a finished consumer release.** BlueRoute has a Linux background service, a command-line client and a terminal app (package `blueroute`), and a desktop app (package `blueroute-desktop`). Hosting and inspecting a local network work. **Joining is disabled in every packaged build** until it has passed a two-computer test on real hardware, so this is not yet a complete two-computer networking solution.

## What BlueRoute does

BlueRoute aims to let compatible Linux computers communicate using ordinary local TCP/IP over Bluetooth, without a Wi-Fi access point. One computer offers a network and another will eventually join it. Multi-hop routing and Internet sharing are not production-ready; Internet sharing is not enabled.

Compatibility depends on the **actual Bluetooth controller, driver, kernel and networking services**, not the laptop brand. A machine may be able to join as a client but not host. Dell Chromebook 3100 systems are development fixtures, not the product's hardware requirement.

## Before installing

The initial development and packaging baseline is **Debian 13** with BlueZ, NetworkManager, systemd and system D-Bus. Bluetooth must be enabled and the adapter must support the intended role. Other distributions and controllers are not automatically qualified. No general-availability installer exists yet.

### Controlled Debian development-package installation

1. Follow [development prerequisites](DEVELOPMENT.md) for Debian build packages and the pinned Rust toolchain.
2. From a checkout of the intended revision, run the locked checks:
   ```sh
   cargo fmt --all -- --check
   cargo check --workspace --locked
   cargo clippy --workspace --all-targets --locked -- -D warnings
   cargo test --workspace --locked
   ```
3. Run `packaging/debian/build-package.sh`. The script validates its Debian package manifest and dependencies, **not** clean installation on your specific computer.
4. On a controlled Debian test machine with a matching amd64 architecture, install the generated packages with the Debian package manager. `blueroute` holds the service, the command-line client and the terminal app; `blueroute-desktop` adds the desktop app and its menu entry, and needs a graphical desktop. From the checkout:
   ```sh
   sudo apt install ./target/debian/blueroute_0.1.0_amd64.deb
   # on a computer with a desktop, optionally:
   sudo apt install ./target/debian/blueroute-desktop_0.1.0_amd64.deb
   ```
5. Verify the installed service and client:
   ```sh
   systemctl status blueroute.service
   blueroute --version
   blueroute status
   ```

Installation should not create a network automatically. The daemon owns system networking and continues running independently of the CLI. **Do not delete `/var/lib/blueroute`** to fix an error: it contains persistent identity, membership and TLS keys. Removing the package first removes the networking BlueRoute set up, and fails rather than leave it behind (see [ADMINISTRATOR.md](ADMINISTRATOR.md#removing-the-package)). Clean-install and package-removal behavior still require installed-system acceptance.

## Check capabilities and local status

Run as your normal user:

```sh
blueroute status
blueroute capability show
blueroute diagnostics show --summary
```

`status` shows the local node, current network and health. `capability show` reports whether the local computer can host a network (NAP) or connect as a client (PANU), with evidence sources. **Unknown does not mean supported.** The reported connection-policy ceiling is not a measured Bluetooth client limit.

`diagnostics show --summary` is a short overview; `blueroute diagnostics show` gives more detail. On a computer hosting a network, "Authenticated control peers" counts the computers that hold a verified connection to it, against the configured limit (a setting, not a measured Bluetooth limit). Fields that say **unavailable** are not reported yet; routes and the network layout are among them. A healthy local daemon does not prove a peer connection or working traffic. `blueroute node list` reports the local node only.

### Terminal app

On a text terminal, run `blueroute-tui` (or `cargo run -p blueroute-tui --locked` from a source checkout). It is laid out like the desktop app, with the same four pages and wording: **Network** (your network's name, health and devices with **Leave this network**, a joined computer's connection to its host with **Try connecting again** when it stopped, or outside a network **Start a network** and whether this computer is ready), **Devices** (choose one for its details), **Diagnose** (what BlueRoute noticed, other things to try, **Save to Downloads** for a support bundle, and the technical details) and **Settings** (rename this computer, the connection limit and remembered networks). Tab or the arrow keys move between buttons and rows, Enter chooses, ← → or `1`–`4` change page, `?` explains the page, Esc closes a window and `q` quits; `l`, `c`, `t` and `e` are shortcuts for leave, start, retry and rename. It updates by itself when the daemon reports any change, and while it has lost contact with the service it says that the view may be out of date, then reconnects by itself (retrying after 1 s, doubling up to 30 s).

Changes need an administrator password. The system's usual password window opens over the terminal while the app keeps running, at a local desktop and in a remote desktop session (for example xrdp) alike; remote sessions are asked every time. If a change is refused, a window says why (you closed the password window, or no password window could open, as over SSH) and what to do; it stays until you close it. Where no password window can open, run the one `sudo blueroute …` command the window shows (see *Permission denied* in the troubleshooting guide). Admitting or removing another computer's key stays a shell command (`blueroute peer enroll` / `peer forget`), as in the desktop app. A service of a different version is reported as such, and a missing or incompatible daemon is reported as unavailable, never as a made-up healthy state.

### Desktop app

After installing `blueroute-desktop`, open **BlueRoute** from the applications menu (or run `blueroute-desktop`). The desktop app shows the same status in plain language. It can create and leave a network, ask a joined computer to reconnect to its host, rename this computer, and help diagnose problems. Every change may ask for your password. Joining is shown but disabled until it is available. To run it from a source checkout instead, see [DEVELOPMENT.md](DEVELOPMENT.md).

## Create a local network (host-only development flow)

On a host-capable computer:

```sh
blueroute network create "My local network"
blueroute network list
blueroute status
```

Network creation may prompt for PolicyKit authorization. It establishes hosted local state, **not** proof that a remote computer joined. The daemon manages BlueRoute-owned Bluetooth and IP resources; do not manually configure bridges or routes for the normal flow.

Discover nearby candidate networks with:

```sh
blueroute discover start
blueroute network list
blueroute discover stop
```

Discovery metadata is **not** authenticated identity or permission to join.

### Joining and peer trust: not yet available end-to-end

`blueroute network join NETWORK_ID` exists in the CLI. The authenticated join behind it is built and has passed a two-computer test on one pair of Bluetooth adapters, but every packaged build still refuses it until it is proven more widely. There is no end-user join procedure today. When it opens, a join finds the host by itself, scanning for up to 30 seconds if the host has not been seen yet; `discover start` is not needed first.

`blueroute peer trust NODE_ID` records legacy peer trust; it does **not** enroll a verified TLS key, authenticate a control session or grant membership. `blueroute peer local-key` and `blueroute peer verify-local-key` are read-only identity inspection/comparison aids; they do not enroll keys. Never accept an advertised fingerprint merely because it appeared in discovery.

When join becomes available, both computers confirm each other's keys out of band. On each computer, `blueroute peer local-key` shows its NodeId and key fingerprint. Read them aloud or compare them on screen, never from a nearby advertisement:

```sh
# on the joining computer: record the host it will trust
blueroute peer set-join-host NETWORK_ID HOST_NODE_ID HOST_FINGERPRINT
# on the host: trust the joining computer and pin its key
blueroute peer enroll JOINER_NODE_ID JOINER_FINGERPRINT
```

```sh
blueroute network link       # read-only: a joined client's link to its host
blueroute network reconnect  # try again after the link stopped retrying or needs attention
```

These two commands only matter for a joined client, which cannot exist yet because join is not available. Today `network link` reports that this computer is not a joined client.

### Leave a locally hosted network

```sh
blueroute network leave
blueroute status
```

Leave checks first and then commits: from that moment the leave counts as done and this computer never hosts the network again. It then sends every connected computer it can reach a closing message, once and best effort. A computer that gets it stops trying to reconnect and says the host closed the network (it still chooses when to leave the network itself); one that does not, for example because it was out of range, sees an ordinary connection loss: it keeps trying to reconnect, up to 25 times over at least 20 minutes, then stops and waits for its user. BlueRoute cannot confirm which computers got the message. Leave also works after a daemon restart in which the network could not be restarted: it removes only what carries this network's BlueRoute ownership. If a check fails before the commit, the leave is refused, you stay in the network and nothing is sent. If undoing such a refused leave cannot finish at once, `blueroute diagnostics show` lists an unresolved leave until BlueRoute finishes undoing it (see *Unresolved leave* in the [troubleshooting guide](TROUBLESHOOTING.md#unresolved-leave)). If removing its state fails after the commit, `blueroute network leave` exits with status 6, `blueroute diagnostics show` lists the network as closing, and running leave again finishes it (the daemon also retries by itself); that status says the leave is committed, not that the other computers got the message. A refused leave is not a successful teardown.

Leaving disconnects every computer connected to the network from this one completely: if one of them also used another Bluetooth connection with this computer (for example audio), that connection drops too. Their connections to other devices are not affected.

## Name this computer

```sh
blueroute node set-name "Kitchen laptop"
```

The name is only what people see. This computer's identity (its NodeId and keys) never changes, so networks and trusted devices are unaffected. The desktop app has the same option under Settings.

## Read device status

```sh
blueroute node list
blueroute diagnostics show
blueroute --json status
```

`blueroute node list` shows this computer plus the computers it has a live authenticated connection with: a host's joined computers, and a joined computer's host. Each of those also shows the BlueRoute version it reports, and `blueroute node show NODE_ID` adds the capabilities it reports. These are that computer's own claims, shown for information; BlueRoute never decides anything from them. JSON output is for scripts; human output is for inspection. A visible network, adapter or local node is not evidence of authenticated remote membership.

## Common problems and safe recovery

| Symptom | First checks |
| --- | --- |
| Bluetooth off or missing | `blueroute capability show`, then `rfkill list` and system Bluetooth settings. |
| Cannot host | Inspect NAP capability; a PANU-only computer may eventually join but cannot necessarily host. |
| Daemon unavailable | `systemctl status blueroute.service` and `sudo journalctl -b -u blueroute.service`. |
| Status "Working, with problems" after Bluetooth or NetworkManager restarted | Wait about 15 seconds: a hosting computer checks itself and sets its network up again. If it stays degraded, check that both services are running. |
| Permission denied | The refusal says why and what to do: try again and enter the password, or where no password window can open (for example over SSH) run the one `sudo blueroute …` command it shows. See *Permission denied* in the [troubleshooting guide](TROUBLESHOOTING.md#permission-denied). |
| Visible network but join fails | Production join is disabled; discovery does not authenticate. |
| Address conflict | Inspect `blueroute diagnostics show` and `ip -4 route`; preserve unrelated routes. |
| Hosted network refuses leave | Preserve persistent state and collect logs; unknown ownership fails closed. |

See [troubleshooting](TROUBLESHOOTING.md) for driver/firmware problems, additional diagnosis and recovery limits. See the [administrator guide](ADMINISTRATOR.md) for complete CLI commands, JSON and service administration.

## Reporting a problem

`blueroute diagnostics export` writes `blueroute-support.json` in the current folder (or give another file name). It holds BlueRoute's status, diagnostics, networks, devices and connection state, with IDs, names, Bluetooth addresses and keys replaced by placeholders such as `id-1` and `mac-1`; versions, health and the IP addresses on BlueRoute's own interfaces are kept. The file is readable by you only and an existing file is never overwritten. Read it before attaching it to a bug report. It does not include system logs; add `journalctl -u blueroute.service` output yourself if asked.

In the desktop app, **Diagnose → Support bundle → Save to Downloads** writes the same bundle to your Downloads folder (your home folder if there is none), named with the date and time in UTC, for example `blueroute-support-2026-12-11-215111-UTC.json`, and shows where it went.

## What remains before the intended user experience

BlueRoute still needs independently verified key enrollment, production authenticated joining, joined-client leave/recovery, the full Ratatui TUI and desktop workflows and real multi-device Bluetooth acceptance. Physical tests must establish that traffic actually uses Bluetooth rather than Wi-Fi and document the exact tested Linux/controller combinations. This guide describes **currently available development behavior**, not a plug-and-play release.
