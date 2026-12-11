// Material Symbols (Rounded, weight 400) used by the app. Each SVG is bundled at build time and
// drawn inline, so icons follow the text color and need no icon font or network access.
import React from "react";
import bluetooth from "@material-symbols/svg-400/rounded/bluetooth.svg?raw";
import hub from "@material-symbols/svg-400/rounded/hub.svg?raw";
import hubFill from "@material-symbols/svg-400/rounded/hub-fill.svg?raw";
import devices from "@material-symbols/svg-400/rounded/devices.svg?raw";
import devicesFill from "@material-symbols/svg-400/rounded/devices-fill.svg?raw";
import stethoscope from "@material-symbols/svg-400/rounded/stethoscope.svg?raw";
import stethoscopeFill from "@material-symbols/svg-400/rounded/stethoscope-fill.svg?raw";
import settings from "@material-symbols/svg-400/rounded/settings.svg?raw";
import settingsFill from "@material-symbols/svg-400/rounded/settings-fill.svg?raw";
import add from "@material-symbols/svg-400/rounded/add.svg?raw";
import logout from "@material-symbols/svg-400/rounded/logout.svg?raw";
import checkCircleFill from "@material-symbols/svg-400/rounded/check_circle-fill.svg?raw";
import errorFill from "@material-symbols/svg-400/rounded/error-fill.svg?raw";
import warningFill from "@material-symbols/svg-400/rounded/warning-fill.svg?raw";
import infoFill from "@material-symbols/svg-400/rounded/info-fill.svg?raw";
import sync from "@material-symbols/svg-400/rounded/sync.svg?raw";
import computer from "@material-symbols/svg-400/rounded/computer.svg?raw";
import laptopChromebook from "@material-symbols/svg-400/rounded/laptop_chromebook.svg?raw";
import cloudOff from "@material-symbols/svg-400/rounded/cloud_off.svg?raw";
import refresh from "@material-symbols/svg-400/rounded/refresh.svg?raw";
import edit from "@material-symbols/svg-400/rounded/edit.svg?raw";
import lan from "@material-symbols/svg-400/rounded/lan.svg?raw";
import link from "@material-symbols/svg-400/rounded/link.svg?raw";
import linkOff from "@material-symbols/svg-400/rounded/link_off.svg?raw";
import keyboardArrowDown from "@material-symbols/svg-400/rounded/keyboard_arrow_down.svg?raw";
import bluetoothSearching from "@material-symbols/svg-400/rounded/bluetooth_searching.svg?raw";
import group from "@material-symbols/svg-400/rounded/group.svg?raw";
import palette from "@material-symbols/svg-400/rounded/palette.svg?raw";
import schedule from "@material-symbols/svg-400/rounded/schedule.svg?raw";
import help from "@material-symbols/svg-400/rounded/help.svg?raw";
import verifiedUserFill from "@material-symbols/svg-400/rounded/verified_user-fill.svg?raw";
import radar from "@material-symbols/svg-400/rounded/radar.svg?raw";
import lightMode from "@material-symbols/svg-400/rounded/light_mode.svg?raw";
import darkMode from "@material-symbols/svg-400/rounded/dark_mode.svg?raw";
import contentCopy from "@material-symbols/svg-400/rounded/content_copy.svg?raw";
import download from "@material-symbols/svg-400/rounded/download.svg?raw";

const SOURCES = {
  bluetooth: bluetooth,
  hub: hub,
  "hub-fill": hubFill,
  devices: devices,
  "devices-fill": devicesFill,
  stethoscope: stethoscope,
  "stethoscope-fill": stethoscopeFill,
  settings: settings,
  "settings-fill": settingsFill,
  add: add,
  logout: logout,
  "check_circle-fill": checkCircleFill,
  "error-fill": errorFill,
  "warning-fill": warningFill,
  "info-fill": infoFill,
  sync: sync,
  computer: computer,
  laptop_chromebook: laptopChromebook,
  cloud_off: cloudOff,
  refresh: refresh,
  edit: edit,
  lan: lan,
  link: link,
  link_off: linkOff,
  keyboard_arrow_down: keyboardArrowDown,
  bluetooth_searching: bluetoothSearching,
  group: group,
  palette: palette,
  schedule: schedule,
  help: help,
  "verified_user-fill": verifiedUserFill,
  radar: radar,
  light_mode: lightMode,
  dark_mode: darkMode,
  content_copy: contentCopy,
  download,
} as const;

export type IconName = keyof typeof SOURCES;

/** Each source is one `<svg viewBox="0 -960 960 960"><path d="…"/></svg>`; keep only the path. */
const PATHS = Object.fromEntries(
  Object.entries(SOURCES).map(([name, svg]) => [name, /\sd="([^"]+)"/.exec(svg)?.[1] ?? ""]),
) as Record<IconName, string>;

/** A decorative icon. Meaning always comes from nearby text, so it is hidden from screen readers. */
export function Icon({
  name,
  slot,
  className,
}: {
  name: IconName;
  slot?: string;
  className?: string;
}) {
  return (
    <svg
      className={["icon", className].filter(Boolean).join(" ")}
      viewBox="0 -960 960 960"
      aria-hidden="true"
      focusable="false"
      slot={slot}
    >
      <path d={PATHS[name]} />
    </svg>
  );
}
