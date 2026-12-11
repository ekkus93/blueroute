// Devices (P12-008): every computer BlueRoute reports, this one first, with how it is reached.
// Selecting one opens its details; identifiers stay folded under "Technical details".
import React, { useRef, useState } from "react";
import type { NodeSummary, Reachability } from "../daemon";
import { REACHABILITY_TEXT } from "../text";
import {
  Button,
  Card,
  Dialog,
  EmptyState,
  ListItem,
  StatusBadge,
  useSnackbar,
} from "../components";
import type { DialogHandle, Tone } from "../components";
import { Icon } from "../icons";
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

function CopyValue({ label, value }: { label: string; value: string }) {
  const snackbar = useSnackbar();
  const copy = () => {
    navigator.clipboard?.writeText(value).then(
      () => snackbar(`${label} copied`),
      () => snackbar("Could not copy"),
    );
  };
  return (
    <span className="copy-row">
      <span className="mono">{value}</span>
      <md-icon-button aria-label={`Copy ${label.toLowerCase()}`} onClick={copy}>
        <Icon name="content_copy" />
      </md-icon-button>
    </span>
  );
}

function reportedText(capability: { value: boolean } | null | undefined): string {
  if (capability === null || capability === undefined) return "Not reported";
  return capability.value ? "Yes" : "No";
}

export function DeviceDetails({
  device,
  fingerprint,
  onClosed,
}: {
  device: NodeSummary;
  /** This computer's key fingerprint; only shown for this computer. */
  fingerprint: string | null;
  onClosed: () => void;
}) {
  const dialog = useRef<DialogHandle | null>(null);
  const local = device.reachability === "local";
  const online = device.reachability !== "unreachable";
  return (
    <Dialog
      headline={device.name}
      icon={deviceIcon(device.reachability)}
      onClosed={onClosed}
      dialogRef={dialog}
      actions={
        <Button variant="text" onClick={() => dialog.current?.close()}>
          Close
        </Button>
      }
    >
      <div className="chips">
        {local ? (
          <StatusBadge tone="neutral" icon="computer">
            This computer
          </StatusBadge>
        ) : (
          <StatusBadge tone={online ? "ok" : "warning"}>
            {online ? "Online" : "Offline"}
          </StatusBadge>
        )}
      </div>
      {!local && (
        <dl className="kv">
          <dt>Connection</dt>
          <dd>{REACHABILITY_TEXT[device.reachability]}</dd>
        </dl>
      )}
      <details className="disclosure">
        <summary>
          <span>Technical details</span>
          <Icon name="keyboard_arrow_down" />
        </summary>
        <dl className="kv">
          <dt>Device ID</dt>
          <dd>
            <CopyValue label="Device ID" value={device.id} />
          </dd>
          {local && fingerprint !== null && (
            <>
              <dt>Key fingerprint</dt>
              <dd>
                <CopyValue label="Key fingerprint" value={fingerprint} />
              </dd>
            </>
          )}
          {!local && device.reported && (
            <>
              <dt>BlueRoute version</dt>
              <dd className="mono">{device.reported.software_version}</dd>
              <dt>Bluetooth adapter</dt>
              <dd>{reportedText(device.reported.capabilities.adapter_usable)}</dd>
              <dt>Can start a network</dt>
              <dd>{reportedText(device.reported.capabilities.nap)}</dd>
              <dt>Can join a network</dt>
              <dd>{reportedText(device.reported.capabilities.panu)}</dd>
            </>
          )}
        </dl>
        {!local && device.reported && <p className="supporting">Reported by this device.</p>}
      </details>
    </Dialog>
  );
}

export function DevicesScreen({ snapshot }: { snapshot: Snapshot }) {
  const [selected, setSelected] = useState<string | null>(null);
  const devices = [
    ...snapshot.devices.filter((device) => device.reachability === "local"),
    ...snapshot.devices.filter((device) => device.reachability !== "local"),
  ];
  // Follow live updates: the dialog shows the device's current record, and closes if it goes.
  const open = devices.find((device) => device.id === selected) ?? null;
  return (
    <Card id="devices-heading" heading="Devices" icon="devices">
      {devices.length === 0 ? (
        <EmptyState icon="devices" title="No other devices yet" />
      ) : (
        <ul className="list" aria-label="Devices">
          {devices.map((device) => (
            <ListItem
              key={device.id}
              icon={deviceIcon(device.reachability)}
              avatarClass={device.reachability === "local" ? "primary" : undefined}
              headline={device.name}
              supporting={device.reachability === "local" ? "This computer" : undefined}
              label={`${device.name}, details`}
              onSelect={() => setSelected(device.id)}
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
      {open !== null && (
        <DeviceDetails
          device={open}
          fingerprint={snapshot.overview.local_key_fingerprint ?? null}
          onClosed={() => setSelected(null)}
        />
      )}
    </Card>
  );
}
