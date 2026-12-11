// Desktop UI over typed daemon snapshots (P12-002/004/005/007/008/009/010, partial). A navigation
// rail splits the app into four places: Network (start, see and leave the current network),
// Devices, Diagnose and Settings. The only mutations are creating and leaving a network, asking a
// joined client to reconnect to its host, and renaming this computer. Join stays disabled and
// says so. There is deliberately no Internet-sharing UI (v1 keeps it off).
import React, { useEffect, useState } from "react";
import { daemon as realDaemon } from "./daemon";
import { ERROR_TEXT } from "./text";
import { diagnose } from "./diagnose";
import { Button, EmptyState, Loading, Notice, SnackbarHost } from "./components";
import { Icon } from "./icons";
import type { IconName } from "./icons";
import { useDaemon } from "./useDaemon";
import type { DaemonApi, LinkState, View } from "./useDaemon";
import type { SubscribeToSignals } from "./signals";
import { NetworkScreen } from "./screens/NetworkScreen";
import { DevicesScreen } from "./screens/DevicesScreen";
import { DiagnoseScreen } from "./screens/DiagnoseScreen";
import { SettingsScreen } from "./screens/SettingsScreen";

export interface AppProps {
  api?: DaemonApi;
  subscribe?: SubscribeToSignals;
  /** The page shown first; the Network page unless a preview or test asks otherwise. */
  initialDestination?: Destination;
}

export type Destination = "network" | "devices" | "diagnose" | "settings";

const DESTINATIONS: readonly {
  id: Destination;
  label: string;
  icon: IconName;
  active: IconName;
}[] = [
  { id: "network", label: "Network", icon: "hub", active: "hub-fill" },
  { id: "devices", label: "Devices", icon: "devices", active: "devices-fill" },
  { id: "diagnose", label: "Diagnose", icon: "stethoscope", active: "stethoscope-fill" },
  { id: "settings", label: "Settings", icon: "settings", active: "settings-fill" },
];

export function App({ api, subscribe, initialDestination = "network" }: AppProps) {
  const effectiveApi = api ?? realDaemon;
  const { view, link, refresh } = useDaemon(effectiveApi, subscribe);
  const [destination, setDestination] = useState<Destination>(initialDestination);
  const problems = view.phase !== "loading" && diagnose(view, link).length > 0;

  return (
    <SnackbarHost>
      <div className="shell">
        <nav className="rail" aria-label="BlueRoute">
          <div className="brand-mark" title="BlueRoute">
            <Icon name="bluetooth" />
          </div>
          {DESTINATIONS.map((item) => {
            const current = item.id === destination;
            return (
              <button
                key={item.id}
                type="button"
                className="rail-item"
                aria-current={current ? "page" : undefined}
                onClick={() => setDestination(item.id)}
              >
                <span className="rail-indicator">
                  <md-ripple />
                  <Icon name={current ? item.active : item.icon} />
                </span>
                {item.label}
                {item.id === "diagnose" && problems && (
                  <>
                    <span className="rail-dot" aria-hidden="true" />
                    <span className="visually-hidden">(problems found)</span>
                  </>
                )}
              </button>
            );
          })}
          <span className="rail-spacer" />
          <ServicePill link={link} view={view} />
        </nav>
        <main className="content">
          <Page
            key={destination}
            destination={destination}
            view={view}
            link={link}
            api={effectiveApi}
            refresh={refresh}
            navigate={setDestination}
          />
        </main>
      </div>
    </SnackbarHost>
  );
}

/** The service connection at the foot of the rail: a quiet dot when live, a warning when not. */
function ServicePill({ link, view }: { link: LinkState; view: View }) {
  const lost = link === "disconnected" || view.phase === "error";
  const label = lost
    ? "Not connected to the BlueRoute service"
    : "Connected to the BlueRoute service";
  return (
    <span className={`service-pill ${lost ? "lost" : "live"}`} title={label}>
      <Icon name={lost ? "cloud_off" : "verified_user-fill"} />
      <span className="visually-hidden">{label}</span>
    </span>
  );
}

const TITLES: Record<Destination, { title: string; subtitle: string }> = {
  network: {
    title: "Network",
    subtitle: "Connect nearby Linux computers over Bluetooth.",
  },
  devices: { title: "Devices", subtitle: "Computers BlueRoute knows about." },
  diagnose: {
    title: "Diagnose a problem",
    subtitle: "What BlueRoute has noticed, and what to try.",
  },
  settings: { title: "Settings", subtitle: "This computer and how BlueRoute looks." },
};

function Page({
  destination,
  view,
  link,
  api,
  refresh,
  navigate,
}: {
  destination: Destination;
  view: View;
  link: LinkState;
  api: DaemonApi;
  refresh: () => void;
  navigate: (destination: Destination) => void;
}) {
  const { title, subtitle } = TITLES[destination];
  const headingId = `${destination}-title`;
  useEffect(() => {
    document.title = `${title} · BlueRoute`;
  }, [title]);

  return (
    <section className="page" aria-labelledby={headingId}>
      <header className="page-header">
        <div>
          <h1 id={headingId} className="page-title">
            {title}
          </h1>
          <p className="page-subtitle">{subtitle}</p>
        </div>
      </header>

      {link === "disconnected" && (
        <Notice
          className="banner"
          tone="warning"
          title="Lost contact with the BlueRoute service. Trying to reconnect…"
        >
          <p>What is shown below may be out of date until the service is back.</p>
        </Notice>
      )}

      {destination === "diagnose" ? (
        <DiagnoseScreen view={view} link={link} refresh={refresh} />
      ) : view.phase === "loading" ? (
        <Loading />
      ) : view.phase === "error" ? (
        <div className="card" role="alert">
          <EmptyState
            icon="cloud_off"
            title={ERROR_TEXT[view.error].title}
            action={
              <div className="actions">
                <Button variant="filled" icon="refresh" onClick={refresh}>
                  Try again
                </Button>
                <Button variant="text" onClick={() => navigate("diagnose")}>
                  Diagnose a problem
                </Button>
              </div>
            }
          >
            {ERROR_TEXT[view.error].help}
          </EmptyState>
        </div>
      ) : destination === "network" ? (
        <NetworkScreen snapshot={view.snapshot} api={api} onChanged={refresh} navigate={navigate} />
      ) : destination === "devices" ? (
        <DevicesScreen snapshot={view.snapshot} />
      ) : (
        <SettingsScreen snapshot={view.snapshot} api={api} onChanged={refresh} />
      )}
    </section>
  );
}
