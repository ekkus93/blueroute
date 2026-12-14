// Design preview for `npm run dev` only (open /preview.html?scenario=…&theme=dark): renders the
// real App against canned daemon answers, with no Tauri backend. Not part of the built app.
import React from "react";
import { createRoot } from "react-dom/client";
import { assertMaterialRegistered } from "../material";
import { applyTheme } from "../theme/preference";
import { App } from "../App";
import type { DaemonApi } from "../useDaemon";
import type { DesktopOverview, PlatformCheck } from "../daemon";

assertMaterialRegistered();
const params = new URLSearchParams(window.location.search);
const scenario = params.get("scenario") ?? "idle";
const theme = params.get("theme");
if (theme === "light" || theme === "dark") {
  window.localStorage.setItem("blueroute.theme", theme);
  applyTheme(theme);
}

const ready: PlatformCheck = {
  summary:
    "Local host prerequisites observed; creation still requires daemon policy authorization.",
  issues: ["production_join_unavailable"],
  create: "prerequisites_observed",
  join: "prerequisites_observed",
  join_enabled: false,
  internet_sharing_enabled: false,
};
const blocked: PlatformCheck = {
  ...ready,
  summary: "Bluetooth is off or missing.",
  issues: ["adapter_missing_or_disabled", "production_join_unavailable"],
  create: "blocked",
  join: "blocked",
};
const overview = (network: string | null): DesktopOverview => ({
  local_node: "7824ba2f1cdf8e5f59b9bfbfa2a00529",
  network,
  health: "healthy",
  adapter_available: scenario !== "blocked",
  can_host: scenario !== "blocked",
  can_join: null,
  authenticated_remote_peers: 1,
  internet_sharing_available: false,
  client_limit: { value: 4, source: "conservative_default" },
  local_key_fingerprint: "3f9a1c0e7b2d4a6f8e1c5b9d0a7f3e2c6b8d4f1a9e0c7b5d3a2f8e6c1b4d9a7f",
});
const inNetwork = scenario === "network" || scenario === "client";
const api: DaemonApi = {
  platformCheck: () => Promise.resolve(scenario === "blocked" ? blocked : ready),
  overview: () =>
    scenario === "error"
      ? Promise.reject("daemon_unavailable")
      : Promise.resolve(overview(inNetwork ? "net-1" : null)),
  networks: () =>
    Promise.resolve([
      { id: "net-1", name: "Studio Mesh", member_count: 3 },
      { id: "net-2", name: "Workshop", member_count: 1 },
    ]),
  devices: () =>
    Promise.resolve([
      { id: "7824ba2f1cdf8e5f59b9bfbfa2a00529", name: "home-pc", reachability: "local" as const },
      {
        id: "ae6aec543bd547d1dd6dd479f36f5bfd",
        name: "lab-pc",
        reachability: "direct_link" as const,
      },
      {
        id: "0c1d2e3f405162738495a6b7c8d9eaf0",
        name: "Old PC",
        reachability: "unreachable" as const,
      },
    ]),
  clientLink: () =>
    Promise.resolve(scenario === "client" ? { type: "established" as const } : null),
  createNetwork: () => new Promise((resolve) => setTimeout(resolve, 800)),
  leaveNetwork: () => new Promise((resolve) => setTimeout(resolve, 800)),
  retryClientReconnect: () => Promise.resolve(),
  exportSupportBundle: () =>
    Promise.resolve("/home/you/Downloads/blueroute-support-2026-12-11-134205-UTC.json"),
  setDeviceName: () => new Promise((resolve) => setTimeout(resolve, 800)),
};
const subscribe = (onSignal: (signal: "connected" | "changed" | "disconnected") => void) => {
  if (scenario === "lost") setTimeout(() => onSignal("disconnected"), 300);
  return Promise.resolve(() => {});
};

const root = document.getElementById("root");
const page = params.get("page");
const initial = page === "devices" || page === "diagnose" || page === "settings" ? page : "network";
if (root !== null) {
  createRoot(root).render(<App api={api} subscribe={subscribe} initialDestination={initial} />);
}
// ?click=<button text> presses that button once the page has loaded (to preview dialogs).
const click = params.get("click");
if (click !== null) {
  setTimeout(() => {
    const target = [
      ...document.querySelectorAll<HTMLElement>(
        "md-filled-button, md-outlined-button, md-filled-tonal-button, md-text-button",
      ),
    ].find((element) => element.textContent?.trim() === click);
    target?.click();
  }, 600);
}
