// Devices (P12-008): every computer BlueRoute reports, this one first, with how it is reached.
import React from "react";
import type { Reachability } from "../daemon";
import { REACHABILITY_TEXT } from "../text";
import { Card, EmptyState, ListItem, StatusBadge } from "../components";
import type { Tone } from "../components";
import type { IconName } from "../icons";
import type { Snapshot } from "../useDaemon";

export const REACHABILITY_TONE: Record<Reachability, Tone | "neutral"> = {
  local: "neutral",
  direct_link: "ok",
  same_pan_segment: "ok",
  routed: "info",
  unreachable: "warning",
};

export function deviceIcon(reachability: Reachability): IconName {
  return reachability === "local" ? "computer" : "laptop_chromebook";
}

export function DevicesScreen({ snapshot }: { snapshot: Snapshot }) {
  const devices = [
    ...snapshot.devices.filter((device) => device.reachability === "local"),
    ...snapshot.devices.filter((device) => device.reachability !== "local"),
  ];
  return (
    <Card id="devices-heading" heading="Devices" icon="devices">
      {devices.length === 0 ? (
        <EmptyState icon="devices" title="No other devices are shown yet">
          When computers join your network, they appear here.
        </EmptyState>
      ) : (
        <ul className="list" aria-label="Devices">
          {devices.map((device) => (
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
  );
}
