// @vitest-environment jsdom
import React from "react";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { HOST_CLOSED_NETWORK_REASON } from "./daemon";
import type { DaemonSignal, SubscribeToSignals } from "./signals";
import type { DaemonApi } from "./useDaemon";

afterEach(cleanup);

/** Fixtures shared by the tests below; each stands in for one daemon call. */
const ignoreSignal: (signal: DaemonSignal) => void = () => {};

const blockedPlatform: DaemonApi["platformCheck"] = () =>
  Promise.resolve({
    summary: "Bluetooth is off.",
    issues: ["adapter_missing_or_disabled"],
    create: "blocked",
    join: "blocked",
    join_enabled: false,
    internet_sharing_enabled: false,
  });

const connectingLink: DaemonApi["clientLink"] = () =>
  Promise.resolve({ type: "connecting", data: { attempt: 1 } });

const establishedLink: DaemonApi["clientLink"] = () => Promise.resolve({ type: "established" });

const gaveUpLink: DaemonApi["clientLink"] = () =>
  Promise.resolve({ type: "gave_up", data: { attempts: 8 } });

const hostKeyMissingLink: DaemonApi["clientLink"] = () =>
  Promise.resolve({ type: "needs_attention", data: { reason: "the host's key is missing" } });

const hostClosedLink: DaemonApi["clientLink"] = () =>
  Promise.resolve({ type: "needs_attention", data: { reason: HOST_CLOSED_NETWORK_REASON } });

const oldNameDevices: DaemonApi["devices"] = () =>
  Promise.resolve([{ id: "node-1", name: "Old name", reachability: "local" }]);

const notInNetworkOverview: DaemonApi["overview"] = () =>
  Promise.resolve({
    local_node: "node-1",
    network: null,
    health: "healthy",
    adapter_available: true,
    can_host: true,
    can_join: null,
    authenticated_remote_peers: null,
    internet_sharing_available: false,
    client_limit: null,
    local_key_fingerprint: null,
  });

function fakeApi(overrides: Partial<DaemonApi> = {}): DaemonApi {
  return {
    platformCheck: () =>
      Promise.resolve({
        summary: "This computer looks ready.",
        issues: ["production_join_unavailable"],
        create: "prerequisites_observed",
        join: "prerequisites_observed",
        join_enabled: false,
        internet_sharing_enabled: false,
      }),
    overview: () =>
      Promise.resolve({
        local_node: "node-1",
        network: "net-1",
        health: "healthy",
        adapter_available: true,
        can_host: true,
        can_join: null,
        authenticated_remote_peers: null,
        internet_sharing_available: false,
        client_limit: { value: 4, source: "conservative_default" as const },
        local_key_fingerprint: "ab".repeat(32),
      }),
    networks: () => Promise.resolve([{ id: "net-1", name: "Lab", member_count: 1 }]),
    devices: () =>
      Promise.resolve([
        { id: "node-2", name: "Bob's laptop", reachability: "routed" as const },
        { id: "node-3", name: "Old PC", reachability: "unreachable" as const },
      ]),
    clientLink: () => Promise.resolve(null),
    createNetwork: () => Promise.resolve(),
    leaveNetwork: () => Promise.resolve(),
    retryClientReconnect: () => Promise.resolve(),
    exportSupportBundle: () => Promise.resolve("/home/me/Downloads/blueroute-support-x.json"),
    setDeviceName: () => Promise.resolve(),
    ...overrides,
  };
}

function fakeSubscribe() {
  let emit: (signal: DaemonSignal) => void = ignoreSignal;
  const subscribe: SubscribeToSignals = (onSignal) => {
    emit = onSignal;
    return Promise.resolve(() => {});
  };
  return { subscribe, send: (signal: DaemonSignal) => emit(signal) };
}

const BUTTONS = "md-filled-button, md-filled-tonal-button, md-outlined-button, md-text-button";

/** The one Material button whose label is `name`, or `null`. */
function queryButton(name: string): HTMLElement | null {
  const found = [...document.querySelectorAll<HTMLElement>(BUTTONS)].filter(
    (element) => element.textContent?.trim() === name,
  );
  if (found.length > 1) throw new Error(`${found.length} buttons are labelled "${name}"`);
  return found[0] ?? null;
}

function button(name: string): HTMLElement {
  const found = queryButton(name);
  if (found === null) throw new Error(`no button is labelled "${name}"`);
  return found;
}

const findButton = (name: string) => waitFor(() => button(name));

/** Opens the "?" explanation for `topic` and returns its text. */
async function help(topic: string): Promise<string> {
  fireEvent.click(await screen.findByLabelText(`About ${topic}`));
  const text = document.querySelector("md-dialog")?.textContent ?? "";
  fireEvent.click(button("Got it"));
  return text;
}
const isDisabled = (element: HTMLElement) => element.hasAttribute("disabled");

/** Moves to a page through the navigation rail. */
function goTo(page: "Network" | "Devices" | "Diagnose" | "Settings") {
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "BlueRoute" })).getByRole("button", {
      name: new RegExp(`^${page}`),
    }),
  );
}

/** A Material list (md-list), found by its label. */
function findList(label: string): Promise<HTMLElement> {
  return waitFor(() => {
    const list = document.querySelector<HTMLElement>(`md-list[aria-label="${label}"]`);
    if (list === null) throw new Error(`no list labelled ${label}`);
    return list;
  });
}

/** A selectable Material list row (a button row that opens a dialog), found by its headline. */
function findRow(headline: string): Promise<HTMLElement> {
  return waitFor(() => {
    const row = Array.from(
      document.querySelectorAll<HTMLElement>('md-list-item[type="button"]'),
    ).find((item) => item.querySelector('[slot="headline"]')?.textContent === headline);
    if (row === undefined) throw new Error(`no selectable row for ${headline}`);
    expect(row.getAttribute("aria-haspopup")).toBe("dialog");
    return row;
  });
}

/** Types into a Material text field (without its component registered, value is a plain prop). */
function typeInto(label: string, value: string) {
  const field = screen.getByLabelText(label) as HTMLElement & { value: string };
  field.value = value;
  fireEvent.input(field);
}

const notInNetwork = { overview: notInNetworkOverview };

test("the rail splits the app into pages and marks the current one", async () => {
  render(<App api={fakeApi()} subscribe={fakeSubscribe().subscribe} />);
  const rail = screen.getByRole("navigation", { name: "BlueRoute" });
  const current = () => within(rail).getByRole("button", { current: "page" }).textContent;
  expect(current()).toContain("Network");
  expect(await screen.findByRole("heading", { name: "Lab" })).toBeTruthy();
  goTo("Devices");
  expect(current()).toContain("Devices");
  expect(screen.getByRole("heading", { level: 1 }).textContent).toBe("Devices");
  expect(screen.queryByRole("heading", { name: "Lab" })).toBeNull();
  // Old PC is unreachable, so Diagnose says problems were found without relying on color.
  expect(within(rail).getByRole("button", { name: /^Diagnose/ }).textContent).toContain(
    "problems found",
  );
});

test("shows plain-language state, never offers Internet sharing, and disables the unwired join action", async () => {
  render(<App api={fakeApi()} subscribe={fakeSubscribe().subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  expect(screen.getByText("Working well")).toBeTruthy();
  expect(screen.getAllByText("Connected through another device").length).toBeGreaterThan(0);
  goTo("Devices");
  expect(screen.getAllByText("Not reachable right now").length).toBeGreaterThan(0);
  for (const page of ["Network", "Devices", "Diagnose", "Settings"] as const) {
    goTo(page);
    expect(screen.getByRole("main").textContent?.toLowerCase()).not.toContain("internet");
  }
  cleanup();

  render(<App api={fakeApi(notInNetwork)} subscribe={fakeSubscribe().subscribe} />);
  const join = await findButton("Join a nearby network");
  expect(isDisabled(join)).toBe(true);
  expect(await help("joining")).toContain("coming soon");
  expect(document.querySelector("md-dialog")).toBeNull();
});

test("keeps technical identifiers inside the collapsed technical details", async () => {
  render(<App api={fakeApi()} subscribe={fakeSubscribe().subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  for (const page of ["Network", "Devices", "Settings"] as const) {
    goTo(page);
    expect(screen.getByRole("main").textContent).not.toContain("node-2");
  }
  goTo("Diagnose");
  const details = screen.getByText("Technical details").closest("details");
  expect(details?.open).toBe(false);
  expect(details?.textContent).toContain("node-2");
});

test("Diagnose saves a support bundle and shows where; a failure is explained", async () => {
  const exportSupportBundle = vi
    .fn<DaemonApi["exportSupportBundle"]>()
    .mockRejectedValueOnce("export_failed")
    .mockResolvedValueOnce("/home/me/Downloads/blueroute-support-2026-12-11-134205-UTC.json");
  render(<App api={fakeApi({ exportSupportBundle })} subscribe={fakeSubscribe().subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  goTo("Diagnose");
  fireEvent.click(await findButton("Save to Downloads"));
  expect(await screen.findByText("The support bundle could not be saved.")).toBeTruthy();
  fireEvent.click(await findButton("Save to Downloads"));
  expect(
    await screen.findByText("/home/me/Downloads/blueroute-support-2026-12-11-134205-UTC.json"),
  ).toBeTruthy();
  expect(screen.queryByText("The support bundle could not be saved.")).toBeNull();
  expect(exportSupportBundle).toHaveBeenCalledTimes(2);
  // The explanation sits behind the "?" button, not on the card.
  expect(screen.queryByText(/Read it before you share it/)).toBeNull();
});

const twoDevices: DaemonApi["devices"] = () =>
  Promise.resolve([
    { id: "node-3", name: "Old PC", reachability: "unreachable" as const },
    { id: "node-1", name: "This PC", reachability: "local" as const },
  ]);

const reportingDevices: DaemonApi["devices"] = () =>
  Promise.resolve([
    { id: "node-1", name: "This PC", reachability: "local" as const },
    {
      id: "node-2",
      name: "Laptop",
      reachability: "direct_link" as const,
      reported: {
        software_version: "0.2.0",
        capabilities: {
          adapter_usable: { value: true, source: "discovered" as const },
          nap: { value: false, source: "discovered" as const },
          panu: null,
        },
      },
    },
  ]);

test("another device's reported version and capabilities sit under technical details", async () => {
  render(
    <App api={fakeApi({ devices: reportingDevices })} subscribe={fakeSubscribe().subscribe} />,
  );
  await screen.findByRole("heading", { name: "Lab" });
  goTo("Devices");
  fireEvent.click(await findRow("Laptop"));
  const details = document.querySelector("md-dialog details") as HTMLDetailsElement;
  expect(details.open).toBe(false);
  const text = details.textContent ?? "";
  expect(text).toContain("BlueRoute version0.2.0");
  expect(text).toContain("Bluetooth adapterYes");
  expect(text).toContain("Can start a networkNo");
  expect(text).toContain("Can join a networkNot reported");
  expect(text).toContain("Reported by this device.");
  fireEvent.click(button("Close"));
  // This computer reports nothing about itself here.
  fireEvent.click(await findRow("This PC"));
  expect(document.querySelector("md-dialog")?.textContent).not.toContain("BlueRoute version");
});

test("a device opens its details, with identifiers folded under technical details", async () => {
  render(<App api={fakeApi({ devices: twoDevices })} subscribe={fakeSubscribe().subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  goTo("Devices");
  fireEvent.click(await findRow("Old PC"));
  let dialog = document.querySelector("md-dialog") as HTMLElement;
  expect(dialog.textContent).toContain("Offline");
  expect(dialog.textContent).toContain("Not reachable right now");
  let details = dialog.querySelector("details");
  expect(details?.open).toBe(false);
  expect(details?.textContent).toContain("node-3");
  // Only this computer shows its key, for comparing by hand.
  expect(dialog.textContent).not.toContain("ab".repeat(32));
  fireEvent.click(button("Close"));
  expect(document.querySelector("md-dialog")).toBeNull();

  // A row is an md-list-item button row, so Enter and Space reach it as a click (the element's
  // own keyboard handling, which these tests do not load).
  fireEvent.click(await findRow("This PC"));
  dialog = document.querySelector("md-dialog") as HTMLElement;
  expect(dialog.textContent).toContain("This computer");
  expect(dialog.textContent).not.toContain("Offline");
  details = dialog.querySelector("details");
  expect(details?.textContent).toContain("node-1");
  expect(details?.textContent).toContain("ab".repeat(32));
});

test("explains a missing daemon with guidance and offers retry", async () => {
  const api = fakeApi({ overview: () => Promise.reject("daemon_unavailable") });
  render(<App api={api} subscribe={fakeSubscribe().subscribe} />);
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toMatch(/background service is not running/);
  expect(button("Try again")).toBeTruthy();
});

test("refreshes on daemon signals and shows a reconnecting banner when the link drops", async () => {
  const names = ["Lab", "Lab 2"];
  let call = 0;
  const api = fakeApi({
    networks: () =>
      Promise.resolve([{ id: "net-1", name: names[Math.min(call++, 1)] ?? "?", member_count: 2 }]),
  });
  const bus = fakeSubscribe();
  render(<App api={api} subscribe={bus.subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  act(() => bus.send("changed"));
  await screen.findByRole("heading", { name: "Lab 2" });
  act(() => bus.send("disconnected"));
  expect(screen.getByText("Reconnecting to BlueRoute…")).toBeTruthy();
  // Retained data stays visible but is labelled as possibly stale (WATCH-3).
  expect(screen.getByText("What you see may be out of date.")).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Lab 2" })).toBeTruthy();
  act(() => bus.send("connected"));
  await waitFor(() => expect(screen.queryByText("What you see may be out of date.")).toBeNull());
});

test("rereads once the live subscription is up, so an earlier change is not missed", async () => {
  // The first read sees "Lab"; the daemon then changes before the subscription exists, so no
  // signal for that change will ever come. The "connected" signal itself must cause a reread.
  const names = ["Lab", "Lab 2"];
  let call = 0;
  const api = fakeApi({
    networks: () =>
      Promise.resolve([{ id: "net-1", name: names[Math.min(call++, 1)] ?? "?", member_count: 2 }]),
  });
  const bus = fakeSubscribe();
  render(<App api={api} subscribe={bus.subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  act(() => bus.send("connected"));
  expect(await screen.findByRole("heading", { name: "Lab 2" })).toBeTruthy();
});

test("a failing signal subscription does not break the page", async () => {
  const subscribe = vi.fn<SubscribeToSignals>(() => Promise.reject(new Error("no events")));
  render(<App api={fakeApi()} subscribe={subscribe} />);
  expect(await screen.findByRole("heading", { name: "Lab" })).toBeTruthy();
});

async function openCreate() {
  fireEvent.click(await findButton("Start a network"));
  return screen.getByLabelText("Network name");
}

test("creates a network with the trimmed name, confirms it and refreshes", async () => {
  const createNetwork = vi.fn<DaemonApi["createNetwork"]>(() => Promise.resolve());
  const networks = vi.fn<DaemonApi["networks"]>(() =>
    Promise.resolve([{ id: "net-1", name: "Lab", member_count: 1 }]),
  );
  render(
    <App
      api={fakeApi({ ...notInNetwork, createNetwork, networks })}
      subscribe={fakeSubscribe().subscribe}
    />,
  );
  await openCreate();
  expect(isDisabled(button("Start network"))).toBe(true);
  typeInto("Network name", "  Workshop ");
  expect(isDisabled(button("Start network"))).toBe(false);
  fireEvent.click(button("Start network"));
  expect(await screen.findByText(/“Workshop” was created/)).toBeTruthy();
  expect(createNetwork).toHaveBeenCalledExactlyOnceWith("Workshop");
  await waitFor(() => expect(networks.mock.calls.length).toBeGreaterThan(1));
  // The dialog closed after success.
  expect(screen.queryByLabelText("Network name")).toBeNull();
});

test("shows plain guidance when creating fails and lets the user retry", async () => {
  const createNetwork = vi
    .fn<DaemonApi["createNetwork"]>()
    .mockImplementationOnce(() => Promise.reject("permission_denied"))
    .mockImplementationOnce(() => Promise.reject("invalid_name"));
  render(
    <App api={fakeApi({ ...notInNetwork, createNetwork })} subscribe={fakeSubscribe().subscribe} />,
  );
  await openCreate();
  typeInto("Network name", "Workshop");
  fireEvent.click(button("Start network"));
  expect((await screen.findByRole("alert")).textContent).toContain("do not have permission");
  fireEvent.click(await findButton("Start network"));
  await waitFor(() =>
    expect(screen.getByRole("alert").textContent).toContain("That name can't be used"),
  );
});

test("does not offer creation when the computer cannot start a network", async () => {
  render(
    <App
      api={fakeApi({ ...notInNetwork, platformCheck: blockedPlatform })}
      subscribe={fakeSubscribe().subscribe}
    />,
  );
  const start = await findButton("Start a network");
  expect(isDisabled(start)).toBe(true);
  fireEvent.click(start);
  expect(screen.queryByLabelText("Network name")).toBeNull();
  expect(screen.getByText("Not available on this computer")).toBeTruthy();
  expect(screen.getByRole("list", { name: "Things to fix" }).textContent).toContain(
    "Bluetooth is turned off",
  );
});

test("the create workflow is a labelled form that submits from the keyboard", async () => {
  const createNetwork = vi.fn<DaemonApi["createNetwork"]>(() => Promise.resolve());
  render(
    <App api={fakeApi({ ...notInNetwork, createNetwork })} subscribe={fakeSubscribe().subscribe} />,
  );
  await openCreate();
  typeInto("Network name", "Lab 2");
  fireEvent.submit(screen.getByRole("form", { name: "Create a network" }));
  await waitFor(() => expect(createNetwork).toHaveBeenCalledWith("Lab 2"));
});

test("an address conflict when creating explains the clash in plain words", async () => {
  const createNetwork = vi.fn<DaemonApi["createNetwork"]>(() => Promise.reject("address_conflict"));
  render(
    <App api={fakeApi({ ...notInNetwork, createNetwork })} subscribe={fakeSubscribe().subscribe} />,
  );
  await openCreate();
  typeInto("Network name", "Workshop");
  fireEvent.click(button("Start network"));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("already in use on this computer");
  expect(alert.textContent).toContain("VPN");
});

test("Diagnose a problem reports only what the daemon reported, with guidance", async () => {
  render(<App api={fakeApi()} subscribe={fakeSubscribe().subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  goTo("Diagnose");
  const list = await findList("Problems found");
  expect(list.textContent).toContain("Old PC can't be reached right now");
  expect(list.textContent).not.toMatch(/Bluetooth is off/);
  expect(screen.getByRole("region", { name: "Other things to try" })).toBeTruthy();
});

test("Diagnose a problem explains an unavailable service and a missing adapter", async () => {
  const down = fakeApi({ overview: () => Promise.reject("daemon_unavailable") });
  render(<App api={down} subscribe={fakeSubscribe().subscribe} initialDestination="diagnose" />);
  const list = await findList("Problems found");
  expect(list.textContent).toContain("background service is not running");
  cleanup();

  const noBluetooth = fakeApi({
    platformCheck: () =>
      Promise.resolve({
        summary: "Check Bluetooth.",
        issues: ["adapter_missing_or_disabled", "pan_host_unsupported"],
        create: "blocked",
        join: "blocked",
        join_enabled: false,
        internet_sharing_enabled: false,
      }),
  });
  render(
    <App api={noBluetooth} subscribe={fakeSubscribe().subscribe} initialDestination="diagnose" />,
  );
  const found = await findList("Problems found");
  expect(found.textContent).toContain("Bluetooth is off or missing");
  expect(found.textContent).toContain("lacks a needed network feature");
});

test("Diagnose a problem reports a client link that gave up or needs attention", async () => {
  render(
    <App
      api={fakeApi({ clientLink: gaveUpLink })}
      subscribe={fakeSubscribe().subscribe}
      initialDestination="diagnose"
    />,
  );
  const list = await findList("Problems found");
  expect(list.textContent).toContain("stopped trying");
  expect(list.textContent).toContain("still part of the network");
  cleanup();

  render(
    <App
      api={fakeApi({ clientLink: hostKeyMissingLink })}
      subscribe={fakeSubscribe().subscribe}
      initialDestination="diagnose"
    />,
  );
  const found = await findList("Problems found");
  expect(found.textContent).toContain("the host's key is missing");
});

test("a network its host closed says to leave, on the Network page and in Diagnose", async () => {
  render(
    <App api={fakeApi({ clientLink: hostClosedLink })} subscribe={fakeSubscribe().subscribe} />,
  );
  expect(await screen.findByText(/The computer that runs this network closed it/)).toBeTruthy();
  cleanup();
  render(
    <App
      api={fakeApi({ clientLink: hostClosedLink })}
      subscribe={fakeSubscribe().subscribe}
      initialDestination="diagnose"
    />,
  );
  const found = await findList("Problems found");
  expect(found.textContent).toContain("The computer that runs the network closed it");
  expect(found.textContent).not.toContain("Try connecting again");
});

test("leaving needs a confirmation, then calls the daemon once and refreshes", async () => {
  const leaveNetwork = vi.fn<DaemonApi["leaveNetwork"]>(() => Promise.resolve());
  const overview = vi.fn<DaemonApi["overview"]>(fakeApi().overview);
  render(<App api={fakeApi({ leaveNetwork, overview })} subscribe={fakeSubscribe().subscribe} />);
  fireEvent.click(await findButton("Leave this network"));
  expect(leaveNetwork).not.toHaveBeenCalled();
  fireEvent.click(button("Stay"));
  expect(queryButton("Yes, leave")).toBeNull();
  fireEvent.click(button("Leave this network"));
  fireEvent.click(button("Yes, leave"));
  await waitFor(() => expect(leaveNetwork).toHaveBeenCalledTimes(1));
  expect(await screen.findByText(/You left “Lab”/)).toBeTruthy();
  await waitFor(() => expect(overview.mock.calls.length).toBeGreaterThan(1));
});

test("a refused leave shows the reason and keeps the network", async () => {
  const leaveNetwork = vi.fn<DaemonApi["leaveNetwork"]>(() => Promise.reject("permission_denied"));
  render(<App api={fakeApi({ leaveNetwork })} subscribe={fakeSubscribe().subscribe} />);
  fireEvent.click(await findButton("Leave this network"));
  fireEvent.click(button("Yes, leave"));
  expect(await screen.findByText(/do not have permission/)).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Lab" })).toBeTruthy();
});

// CCR-R2-03: a pending leave proves the commit and unfinished cleanup, never that the other
// computers got the closing message.
test("a leave with cleanup pending says it is committed and never that computers were told", async () => {
  const leaveNetwork = vi.fn<DaemonApi["leaveNetwork"]>(() =>
    Promise.reject("leave_cleanup_pending"),
  );
  render(<App api={fakeApi({ leaveNetwork })} subscribe={fakeSubscribe().subscribe} />);
  fireEvent.click(await findButton("Leave this network"));
  fireEvent.click(button("Yes, leave"));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("cleanup is not finished");
  expect(alert.textContent).toContain("The leave is committed");
  expect(alert.textContent).toContain("Choose Leave again");
  expect(alert.textContent).toContain("did not get the closing message");
  expect(alert.textContent).not.toMatch(/told|received|delivered|notified/);
});

test("a refusal for this account says why and what to do instead", async () => {
  const leaveNetwork = vi.fn<DaemonApi["leaveNetwork"]>(() =>
    Promise.reject("session_not_allowed"),
  );
  render(<App api={fakeApi({ leaveNetwork })} subscribe={fakeSubscribe().subscribe} />);
  fireEvent.click(await findButton("Leave this network"));
  fireEvent.click(button("Yes, leave"));
  const alert = await screen.findByRole("alert");
  expect(alert.textContent).toContain("This account can't make BlueRoute changes");
  expect(alert.textContent).toContain("sudo blueroute");
  expect(screen.getByRole("heading", { name: "Lab" })).toBeTruthy();
});

test("a closed password window says nothing was changed", async () => {
  const leaveNetwork = vi.fn<DaemonApi["leaveNetwork"]>(() =>
    Promise.reject("authorization_dismissed"),
  );
  render(<App api={fakeApi({ leaveNetwork })} subscribe={fakeSubscribe().subscribe} />);
  fireEvent.click(await findButton("Leave this network"));
  fireEvent.click(button("Yes, leave"));
  expect((await screen.findByRole("alert")).textContent).toContain("Nothing was changed");
});

test("there is no leave button when not in a network", async () => {
  render(
    <App
      api={fakeApi({ networks: () => Promise.resolve([]) })}
      subscribe={fakeSubscribe().subscribe}
    />,
  );
  expect(await screen.findByText("No network yet")).toBeTruthy();
  expect(queryButton("Leave this network")).toBeNull();
});

test("a host or non-member shows no client link and no reconnect action", async () => {
  render(<App api={fakeApi()} subscribe={fakeSubscribe().subscribe} />);
  await screen.findByRole("heading", { name: "Lab" });
  expect(screen.queryByText(/computer that runs this network/)).toBeNull();
  expect(queryButton("Try connecting again")).toBeNull();
});

test("a connecting or connected client link has no retry button", async () => {
  render(
    <App api={fakeApi({ clientLink: connectingLink })} subscribe={fakeSubscribe().subscribe} />,
  );
  const connecting = await screen.findByRole("region", { name: "Connection to the host" });
  expect(connecting.textContent).toContain("Connecting");
  expect(queryButton("Try connecting again")).toBeNull();
  cleanup();

  render(
    <App api={fakeApi({ clientLink: establishedLink })} subscribe={fakeSubscribe().subscribe} />,
  );
  const connected = await screen.findByRole("region", { name: "Connection to the host" });
  expect(connected.textContent).toContain("Connected");
  expect(queryButton("Try connecting again")).toBeNull();
});

test("a client that gave up offers a retry that calls the daemon once and refreshes", async () => {
  const retryClientReconnect = vi.fn<DaemonApi["retryClientReconnect"]>(() => Promise.resolve());
  const clientLink = vi.fn<DaemonApi["clientLink"]>(() =>
    Promise.resolve({ type: "gave_up" as const, data: { attempts: 8 } }),
  );
  render(
    <App
      api={fakeApi({ clientLink, retryClientReconnect })}
      subscribe={fakeSubscribe().subscribe}
    />,
  );
  const link = within(await screen.findByRole("region", { name: "Connection to the host" }));
  expect(link.getByText(/stopped trying/)).toBeTruthy();
  fireEvent.click(button("Try connecting again"));
  await waitFor(() => expect(retryClientReconnect).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(clientLink.mock.calls.length).toBeGreaterThan(1));
});

test("a client needing attention shows the daemon's reason and a refused retry explains why", async () => {
  const retryClientReconnect = vi.fn<DaemonApi["retryClientReconnect"]>(() =>
    Promise.reject("permission_denied"),
  );
  render(
    <App
      api={fakeApi({ clientLink: hostKeyMissingLink, retryClientReconnect })}
      subscribe={fakeSubscribe().subscribe}
    />,
  );
  expect(await screen.findByText(/the host's key is missing/)).toBeTruthy();
  fireEvent.click(button("Try connecting again"));
  expect((await screen.findByRole("alert")).textContent).toContain("do not have permission");
});

test("explains BlueRoute plainly and shows health as a labelled badge", async () => {
  render(<App api={fakeApi(notInNetwork)} subscribe={fakeSubscribe().subscribe} />);
  expect(await help("BlueRoute")).toContain("share a small private network over Bluetooth");
  cleanup();

  const degraded = fakeApi({
    overview: () =>
      fakeApi()
        .overview()
        .then((overview) => ({ ...overview, health: "degraded" as const })),
  });
  render(<App api={degraded} subscribe={fakeSubscribe().subscribe} />);
  const badge = await screen.findByText("Working, with problems");
  expect(badge.className).toContain("tone-warning");
  expect(badge.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
});

/** The dialog's Rename button (the settings card has a tonal one with the same label). */
function rename(): HTMLElement {
  const buttons = [...document.querySelectorAll<HTMLElement>("md-filled-button")];
  return buttons.find((element) => element.textContent?.trim() === "Rename") as HTMLElement;
}

test("settings rename this computer, say identity is unchanged, and list remembered networks", async () => {
  const setDeviceName = vi.fn<DaemonApi["setDeviceName"]>(() => Promise.resolve());
  const devices = vi.fn<DaemonApi["devices"]>(() =>
    Promise.resolve([{ id: "node-1", name: "BlueRoute Device", reachability: "local" as const }]),
  );
  render(
    <App
      api={fakeApi({ setDeviceName, devices })}
      subscribe={fakeSubscribe().subscribe}
      initialDestination="settings"
    />,
  );
  const computer = await screen.findByRole("region", { name: "This computer" });
  expect(computer.textContent).toContain("BlueRoute Device");
  expect(await help("This computer")).toContain("identity never changes");
  expect((await findList("Remembered networks")).textContent).toContain("Lab");
  fireEvent.click(button("Rename"));
  // Empty or unchanged names cannot be submitted.
  expect(isDisabled(rename())).toBe(true);
  typeInto("New name", " BlueRoute Device ");
  expect(isDisabled(rename())).toBe(true);
  typeInto("New name", "  Kitchen laptop ");
  fireEvent.click(rename());
  expect(await screen.findByText(/now “Kitchen laptop”/)).toBeTruthy();
  expect(setDeviceName).toHaveBeenCalledExactlyOnceWith("Kitchen laptop");
  await waitFor(() => expect(devices.mock.calls.length).toBeGreaterThan(1));
});

test("a refused rename explains why and keeps the old name", async () => {
  const setDeviceName = vi.fn<DaemonApi["setDeviceName"]>(() =>
    Promise.reject("permission_denied"),
  );
  render(
    <App
      api={fakeApi({ setDeviceName, devices: oldNameDevices })}
      subscribe={fakeSubscribe().subscribe}
      initialDestination="settings"
    />,
  );
  fireEvent.click(await findButton("Rename"));
  typeInto("New name", "New");
  fireEvent.submit(screen.getByRole("form", { name: "Rename this computer" }));
  expect((await screen.findByRole("alert")).textContent).toContain("do not have permission");
  expect(screen.getByRole("region", { name: "This computer" }).textContent).toContain("Old name");
});

test("a remembered network this computer is not in shows only in settings, with no leave", async () => {
  render(<App api={fakeApi(notInNetwork)} subscribe={fakeSubscribe().subscribe} />);
  expect(await screen.findByText("No network yet")).toBeTruthy();
  expect(queryButton("Leave this network")).toBeNull();
  expect(screen.queryByText("Lab")).toBeNull();
  goTo("Settings");
  const remembered = await findList("Remembered networks");
  expect(remembered.textContent).toContain("Lab");
  expect(remembered.textContent).not.toContain("Current");
  // A limit the daemon does not report is shown as such, never as a number.
  expect(screen.getByRole("region", { name: "Connection limit" }).textContent).toContain(
    "Not reported",
  );
});

test("settings show the client limit as a labelled setting, not a measured limit", async () => {
  render(
    <App api={fakeApi()} subscribe={fakeSubscribe().subscribe} initialDestination="settings" />,
  );
  const limit = await screen.findByRole("region", { name: "Connection limit" });
  expect(limit.textContent).toContain("4");
  expect(limit.textContent).toContain("BlueRoute's cautious default");
  expect(await help("Connection limit")).toContain("not a measured Bluetooth limit");
});

test("the appearance choice applies at once and is remembered", async () => {
  window.localStorage.clear();
  render(
    <App api={fakeApi()} subscribe={fakeSubscribe().subscribe} initialDestination="settings" />,
  );
  const dark = await screen.findByLabelText("Dark");
  fireEvent(dark, new Event("change", { bubbles: true }));
  expect(document.documentElement.dataset.theme).toBe("dark");
  expect(window.localStorage.getItem("blueroute.theme")).toBe("dark");
  fireEvent(screen.getByLabelText("Match my system"), new Event("change", { bubbles: true }));
  expect(document.documentElement.dataset.theme).toBeUndefined();
  expect(window.localStorage.getItem("blueroute.theme")).toBeNull();
});
