// Network: the home screen. Outside a network it explains BlueRoute, offers to start one and
// shows whether this computer is ready; inside one it shows the network, its health, a joined
// client's link and the way out.
import React, { useState } from "react";
import type { HealthLevel, NetworkSummary } from "../daemon";
import { AVAILABILITY_TEXT, HEALTH_TEXT, ISSUE_TEXT, REACHABILITY_TEXT } from "../text";
import { Button, Card, ListItem, StatusBadge } from "../components";
import type { Tone } from "../components";
import { Icon } from "../icons";
import type { DaemonApi, Snapshot } from "../useDaemon";
import type { Destination } from "../App";
import { ClientLink, CreateNetworkDialog, LeaveNetworkDialog } from "./actions";
import { deviceIcon, REACHABILITY_TONE } from "./DevicesScreen";

export const HEALTH_TONE: Record<HealthLevel, Tone> = {
  healthy: "ok",
  degraded: "warning",
  reconnecting: "progress",
  error: "error",
};

export function deviceCount(count: number): string {
  return count === 1 ? "1 device" : `${count} devices`;
}

export function NetworkScreen({
  snapshot,
  api,
  onChanged,
  navigate,
}: {
  snapshot: Snapshot;
  api: DaemonApi;
  onChanged: () => void;
  navigate: (destination: Destination) => void;
}) {
  // Only the network this computer is in; Settings lists every remembered one.
  const current = snapshot.networks.find((network) => network.id === snapshot.overview.network);
  return current === undefined ? (
    <NotInNetwork snapshot={snapshot} api={api} onChanged={onChanged} />
  ) : (
    <InNetwork
      network={current}
      snapshot={snapshot}
      api={api}
      onChanged={onChanged}
      navigate={navigate}
    />
  );
}

function HeroArt() {
  return (
    <div className="hero-art" aria-hidden="true">
      <div className="hero-art-core">
        <Icon name="bluetooth" />
      </div>
    </div>
  );
}

function NotInNetwork({
  snapshot,
  api,
  onChanged,
}: {
  snapshot: Snapshot;
  api: DaemonApi;
  onChanged: () => void;
}) {
  const { platform, overview } = snapshot;
  const [creating, setCreating] = useState(false);
  const canCreate = platform.create === "prerequisites_observed";
  const issues = platform.issues.filter((issue) => issue !== "production_join_unavailable");

  return (
    <div className="stack">
      <section className="hero" aria-labelledby="start-heading">
        <div>
          <p className="hero-overline">Get started</p>
          <h2 id="start-heading" className="hero-title">
            You are not part of a network yet
          </h2>
          <p className="hero-body">
            BlueRoute lets nearby Linux computers share a small private network over Bluetooth, with
            no Wi-Fi or router needed. One computer starts a network and the others join it.
          </p>
          <div className="actions">
            <Button
              variant="filled"
              icon="add"
              disabled={!canCreate}
              onClick={() => setCreating(true)}
              aria-describedby="create-note"
            >
              Start a network
            </Button>
            <Button
              variant="outlined"
              icon="bluetooth_searching"
              disabled
              aria-describedby="join-note"
            >
              Join a nearby network
            </Button>
          </div>
          <p id="create-note" className="supporting">
            {canCreate
              ? "You may be asked for your password to allow this."
              : `Starting a network: ${AVAILABILITY_TEXT[platform.create]}.`}
          </p>
          <p id="join-note" className="supporting">
            Joining ({AVAILABILITY_TEXT[platform.join]}) from this app is coming soon. For now, use
            the <code>blueroute</code> command.
          </p>
        </div>
        <HeroArt />
      </section>

      <Card id="ready-heading" heading="Is this computer ready?" icon="computer">
        <p className="supporting">{platform.summary}</p>
        <ul className="list" aria-label="Readiness">
          <ListItem
            icon="bluetooth"
            headline="Bluetooth"
            trailing={
              overview.adapter_available === null ? (
                <StatusBadge tone="neutral">Not confirmed yet</StatusBadge>
              ) : overview.adapter_available ? (
                <StatusBadge tone="ok">On</StatusBadge>
              ) : (
                <StatusBadge tone="error">Off or missing</StatusBadge>
              )
            }
          />
          <ListItem
            icon="hub"
            headline="Start a network"
            trailing={
              <StatusBadge tone={AVAILABILITY_TONE[platform.create]}>
                {AVAILABILITY_TEXT[platform.create]}
              </StatusBadge>
            }
          />
          <ListItem
            icon="bluetooth_searching"
            headline="Join a network"
            supporting="From this app: coming soon"
            trailing={<StatusBadge tone="neutral">Coming soon</StatusBadge>}
          />
          <ListItem
            icon="verified_user-fill"
            headline="BlueRoute service"
            trailing={
              <StatusBadge tone={HEALTH_TONE[overview.health]}>
                {HEALTH_TEXT[overview.health]}
              </StatusBadge>
            }
          />
        </ul>
        {issues.length > 0 && (
          <ul className="stack" aria-label="Things to fix">
            {issues.map((issue) => (
              <li key={issue}>
                <Notice issue={ISSUE_TEXT[issue]} />
              </li>
            ))}
          </ul>
        )}
      </Card>

      {creating && (
        <CreateNetworkDialog api={api} onCreated={onChanged} onClosed={() => setCreating(false)} />
      )}
    </div>
  );
}

function Notice({ issue }: { issue: string }) {
  return (
    <div className="notice tone-warning">
      <Icon name="warning-fill" />
      <div className="notice-body">{issue}</div>
    </div>
  );
}

const AVAILABILITY_TONE = {
  prerequisites_observed: "ok",
  blocked: "error",
  unknown: "neutral",
} as const;

function InNetwork({
  network,
  snapshot,
  api,
  onChanged,
  navigate,
}: {
  network: NetworkSummary;
  snapshot: Snapshot;
  api: DaemonApi;
  onChanged: () => void;
  navigate: (destination: Destination) => void;
}) {
  const { overview, devices, clientLink } = snapshot;
  const [leaving, setLeaving] = useState(false);
  const preview = devices.slice(0, 4);

  return (
    <div className="stack">
      <section className="hero" aria-labelledby="network-heading">
        <div>
          <p className="hero-overline">Your network</p>
          <h2 id="network-heading" className="hero-title">
            {network.name}
          </h2>
          <div className="chips">
            <StatusBadge tone={HEALTH_TONE[overview.health]}>
              {HEALTH_TEXT[overview.health]}
            </StatusBadge>
            <StatusBadge tone="neutral" icon="group">
              {deviceCount(network.member_count)}
            </StatusBadge>
          </div>
          <div className="actions">
            <Button variant="danger-outlined" icon="logout" onClick={() => setLeaving(true)}>
              Leave this network
            </Button>
          </div>
        </div>
        <HeroArt />
      </section>

      {clientLink !== null && (
        <Card id="link-heading" heading="Connection to the host" icon="link">
          <ClientLink link={clientLink} api={api} onRetried={onChanged} />
        </Card>
      )}

      <Card
        id="devices-preview-heading"
        heading="Devices"
        icon="devices"
        action={
          <Button variant="text" onClick={() => navigate("devices")}>
            See all
          </Button>
        }
      >
        {preview.length === 0 ? (
          <p className="supporting">No other devices are shown yet.</p>
        ) : (
          <ul className="list">
            {preview.map((device) => (
              <ListItem
                key={device.id}
                icon={deviceIcon(device.reachability)}
                avatarClass={device.reachability === "local" ? "primary" : undefined}
                headline={device.name}
                supporting={device.reachability === "local" ? "This computer" : undefined}
                trailing={
                  device.reachability === "local" ? undefined : (
                    <StatusBadge tone={REACHABILITY_TONE[device.reachability]}>
                      {REACHABILITY_TEXT[device.reachability]}
                    </StatusBadge>
                  )
                }
              />
            ))}
          </ul>
        )}
      </Card>

      {leaving && (
        <LeaveNetworkDialog
          api={api}
          networkName={network.name}
          onLeft={onChanged}
          onClosed={() => setLeaving(false)}
        />
      )}
    </div>
  );
}
