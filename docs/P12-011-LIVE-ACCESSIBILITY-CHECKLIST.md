# P12-011 live keyboard and screen-reader checklist

**Task** · [P12-011](TODO.md#p12-011--desktop-accessibility-pass) desktop accessibility pass  
**Written** · 2026-12-13, against the app at `fe67bf3` (Material 3 lists from `c04ccb0`)  
**Status** · Not yet run

The unit tests check labels, roles and forms in a simulated browser, without the Material
components' own code. The keyboard was also checked in headless Chromium (2026-12-13). Neither is
the real app: a Tauri window on WebKitGTK, read by a screen reader through AT-SPI. This checklist
is that live pass. Run it with the keyboard only; do not touch the mouse or touchpad once the app
is open.

## Before you start

**Machine.** A Linux test machine with a working Bluetooth adapter, the `blueroute` and
`blueroute-desktop` packages installed from one build, and the BlueRoute service running. The
create, leave and rename steps change real state on this machine: they start a Bluetooth network,
leave it and rename the computer. Use a test machine, and rename it back at the end.

**Screen reader.** Orca, started from your desktop's accessibility settings or with `orca` in a
terminal. In GNOME, Super+Alt+S turns it on and off. Orca's modifier key is Insert (or Caps Lock
in the laptop layout); it is written **Orca** below.

**Record first.** Fill in the header of the results table at the end:

| Item | How to find it |
| --- | --- |
| BlueRoute version | `dpkg -s blueroute-desktop \| grep Version` |
| WebKitGTK | `dpkg -s libwebkit2gtk-4.1-0 \| grep Version` |
| Orca | `orca --version` |
| Desktop and session | For example GNOME 48 on Wayland |
| Adapter | The adapter's vendor and model (not its address) |

**Open the app** from the applications menu (**BlueRoute**) or with `blueroute-desktop`. Start
with this computer in no network, so the Network page shows **Start a network**.

**For every step, check three things:** the focus is visible (an outline or highlight you can
see), Orca says something that names the control and what it does, and nothing needs the mouse.
Write any surprise in the notes, even when the step passes.

## A. Navigation rail

1. Press Tab from the start of the window. **Expect:** focus lands on **Network** in the left
   rail; Orca says "Network", "button" and that it is the current page.
2. Press Tab three times. **Expect:** **Devices**, **Diagnose** and **Settings** in turn, each
   announced as a button.
3. On **Devices**, press Enter. **Expect:** the Devices page opens and Orca reports it as the
   current page. Repeat with Space on **Diagnose**.
4. Go back to **Network** with Shift+Tab and Enter.

## B. Network page, not in a network

1. Tab from the rail into the page. **Expect:** the help button (**About BlueRoute**), then
   **Start a network**. **Join a nearby network** is announced as unavailable (dimmed) and Tab
   skips it or Orca says it cannot be used.
2. On **About BlueRoute**, press Enter. **Expect:** a dialog opens and Orca reads its title and
   text. Press Escape. **Expect:** it closes and focus is back on **About BlueRoute**.
3. Do the same with **About joining**. **Expect:** it says joining from the app is coming soon.
4. With Orca's browse mode (**Orca**+A toggles it, or use the arrow keys), read the **This
   computer** card. **Expect:** each readiness row (Bluetooth, Start a network, Join a network,
   BlueRoute service) is read with its status. These rows are plain list items and are not
   focusable with Tab.

## C. Create a network (primary workflow)

1. On **Start a network**, press Enter. **Expect:** a dialog titled **Start a network** opens,
   focus moves into the name field, and Orca reads the field's label.
2. With the field empty, Tab to the buttons. **Expect:** **Start network** is announced as
   unavailable; **Cancel** is available.
3. Shift+Tab back to the field, type a name such as `Access test`, and press Enter.
   **Expect:** the form submits (Enter in the field is enough).
4. If a system password prompt appears, complete it with the keyboard. **Expect:** it takes focus
   and can be answered and confirmed without the mouse.
5. **Expect:** the dialog closes, Orca announces "The network “Access test” was created."
   without interrupting you, and focus is on the page, not lost (pressing Tab moves somewhere
   sensible).
6. Reopen the dialog and press Escape. **Expect:** it closes with nothing created, and focus
   returns to the button that opened it.

## D. In a network

1. Tab through the **Your network** card. **Expect:** the network's name and health are read,
   then **Leave this network**.
2. In the **Devices** card, Tab to **See all**. **Expect:** it is announced as a button and
   Enter opens the Devices page. Go back to Network.
3. On **Leave this network**, press Enter. **Expect:** a dialog titled **Leave this network?**
   with **Cancel** and **Yes, leave**. Press Escape. **Expect:** nothing changes and focus
   returns to **Leave this network**.
4. Open it again, Tab to **Yes, leave** and press Enter (answer any password prompt).
   **Expect:** Orca announces "You left “Access test”." and the page shows the not-in-a-network
   view with focus on the page.

Create the network again (section C) before section E, so the Devices page has rows.

## E. Devices page

1. Open **Devices** from the rail and Tab into the list. **Expect:** focus lands on the first
   device row (this computer). Orca reads the row's text (its name and "This computer").
   The rows are Material list items: Orca announces them as list items rather than buttons, and
   should say that the row opens a dialog ("has popup").
2. Press Down Arrow and Up Arrow. **Expect:** focus moves between rows. Press Tab. **Expect:**
   focus leaves the list instead of visiting every row.
3. On a row, press Enter. **Expect:** the device's details dialog opens and Orca reads its title.
4. In the dialog, Tab through: the **Copy …** buttons are announced with what they copy; on one,
   press Enter. **Expect:** Orca announces "… copied" politely.
5. On **Technical details**, press Enter or Space. **Expect:** it expands and Orca reports it as
   expanded; again collapses it.
6. Press Escape (or Tab to **Close** and press Enter). **Expect:** the dialog closes and focus
   returns to the row that opened it.
7. On another row, press Space instead of Enter. **Expect:** the same dialog behaviour.

## F. Diagnose page

1. Open **Diagnose**. **Expect:** the page heading is read, then **What BlueRoute noticed** with
   **Check again**. If problems are listed, browse mode reads each with its advice.
2. Press Enter on **Check again**. **Expect:** the check runs again and focus stays usable.
3. In **Other things to try**, Tab to each tip and press Enter. **Expect:** each expands and
   collapses, announced as expanded or collapsed.
4. Tab to the **Support bundle** help button and open and close it with Enter and Escape.
5. Press Enter on **Save to Downloads**. **Expect:** Orca announces "Support bundle saved"
   politely. (This writes one file to Downloads; delete it afterwards.)
6. On **Technical details**, press Enter. **Expect:** it expands and its contents can be read.

## G. Settings page

1. Open **Settings**. Tab to **Rename** and press Enter. **Expect:** a dialog titled **Rename
   this computer**, with focus in the name field holding the current name.
2. Without changing the name, Tab to the buttons. **Expect:** the confirm button is announced as
   unavailable.
3. Change the name and press Enter in the field. **Expect:** it submits (answer any password
   prompt) and Orca announces "This computer is now “…”." Rename it back the same way.
4. Tab into **Appearance**. **Expect:** focus lands on the selected choice, announced as a radio
   button with its label and position (for example "Light, radio button, selected, 2 of 3").
5. Press Down Arrow and Up Arrow. **Expect:** the selection moves, Orca announces each choice,
   and the app's colours change at once. Choose **Match my system** at the end.
6. Press Tab. **Expect:** focus leaves the group (it does not visit each radio button).
7. Use browse mode to read **Connection limit** and **Remembered networks**. **Expect:** the
   limit and each remembered network (with **Current** where it applies) are read.

## H. When the service is unavailable (optional)

This needs the service stopped, so do it only on a test machine where that is acceptable:
`sudo systemctl stop blueroute`, then wait for the app to notice.

1. **Expect:** Orca announces the problem without you moving focus (it is an alert), and the
   page offers **Try again** and **Diagnose a problem**, reachable with Tab.
2. Start the service again with `sudo systemctl start blueroute` and press Enter on **Try again**.
   **Expect:** the app recovers and focus stays usable.

## Results

| Field | Value |
| --- | --- |
| Date | |
| Tester | |
| BlueRoute version | |
| WebKitGTK | |
| Orca | |
| Desktop and session | |
| Adapter | |

| Step | Pass, fail or skipped | Notes |
| --- | --- | --- |
| A1–A4 | | |
| B1–B4 | | |
| C1–C6 | | |
| D1–D4 | | |
| E1–E7 | | |
| F1–F6 | | |
| G1–G7 | | |
| H1–H2 | | |

## Afterwards

- Record the results as dated evidence under P12-011 in `TODO.md`, with the header values above.
  Name machines by role, not by host name or address.
- A failure is a P12-011 defect: note the step and what Orca said or where focus went.
- P12-011's acceptance asks for the create, join and leave workflow. Join is not available in the
  app yet, so a full pass still leaves the join part open until it is.
- One known limitation comes from the Material component, not BlueRoute: device rows are
  announced as list items, not buttons (step E1). Record what Orca actually says.
