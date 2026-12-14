// Settings (P12-009): this computer's name, the app's appearance, the networks this computer
// remembers, and the client limit (a policy setting, never a measured Bluetooth limit).
import React, { useLayoutEffect, useRef, useState } from "react";
import { LIMIT_SOURCE_TEXT } from "../text";
import { Button, Card, EmptyState, ListItem, StatusBadge } from "../components";
import { Icon } from "../icons";
import type { IconName } from "../icons";
import type { DaemonApi, Snapshot } from "../useDaemon";
import { useThemePreference } from "../theme/preference";
import type { ThemePreference } from "../theme/preference";
import { RenameDialog } from "./actions";

const THEMES: readonly { id: ThemePreference; label: string; icon: IconName }[] = [
  { id: "system", label: "Match my system", icon: "computer" },
  { id: "light", label: "Light", icon: "light_mode" },
  { id: "dark", label: "Dark", icon: "dark_mode" },
];

export function SettingsScreen({
  snapshot,
  api,
  onChanged,
}: {
  snapshot: Snapshot;
  api: DaemonApi;
  onChanged: () => void;
}) {
  const { overview, networks, devices } = snapshot;
  const [renaming, setRenaming] = useState(false);
  const [theme, setTheme] = useThemePreference();
  const name = devices.find((device) => device.reachability === "local")?.name ?? null;

  return (
    <div className="stack">
      <Card
        id="computer-heading"
        heading="This computer"
        icon="computer"
        help={
          <p>
            The name is only what people see. This computer's identity never changes, so networks
            and trusted devices are not affected by a rename.
          </p>
        }
      >
        <ul className="list">
          <ListItem
            icon="computer"
            avatarClass="primary"
            headline={name ?? "Name not reported yet"}
            trailing={
              <Button variant="tonal" icon="edit" onClick={() => setRenaming(true)}>
                Rename
              </Button>
            }
          />
        </ul>
      </Card>

      <div className="grid-2">
        <Card id="appearance-heading" heading="Appearance" icon="palette">
          <div role="radiogroup" aria-labelledby="appearance-heading">
            {THEMES.map((option) => (
              <ThemeChoice
                key={option.id}
                option={option}
                checked={theme === option.id}
                onSelect={() => setTheme(option.id)}
              />
            ))}
          </div>
        </Card>

        <Card
          id="limit-heading"
          heading="Connection limit"
          icon="group"
          help={
            <p>
              How many computers can connect at once while this computer runs a network. It is a
              setting that keeps networks stable, not a measured Bluetooth limit. Your administrator
              can change it.
            </p>
          }
        >
          {overview.client_limit === null ? (
            <p className="big-value">Not reported</p>
          ) : (
            <>
              <p className="big-value">{overview.client_limit.value}</p>
              <StatusBadge tone="neutral">
                {LIMIT_SOURCE_TEXT[overview.client_limit.source]}
              </StatusBadge>
            </>
          )}
        </Card>
      </div>

      <Card id="remembered-heading" heading="Remembered networks" icon="lan">
        {networks.length === 0 ? (
          <EmptyState icon="lan" title="No remembered networks" />
        ) : (
          <ul className="list" aria-label="Remembered networks">
            {networks.map((network) => (
              <ListItem
                key={network.id}
                icon="hub"
                headline={network.name}
                trailing={
                  network.id === overview.network ? (
                    <StatusBadge tone="ok">Current</StatusBadge>
                  ) : undefined
                }
              />
            ))}
          </ul>
        )}
      </Card>

      {renaming && (
        <RenameDialog
          api={api}
          current={name}
          onRenamed={onChanged}
          onClosed={() => setRenaming(false)}
        />
      )}
    </div>
  );
}

/** One appearance option: a Material radio, which reports selection with a native change event. */
function ThemeChoice({
  option,
  checked,
  onSelect,
}: {
  option: (typeof THEMES)[number];
  checked: boolean;
  onSelect: () => void;
}) {
  const ref = useRef<HTMLElement>(null);
  const selected = useRef(onSelect);
  // Layout effects run as the radio is committed, so it never appears without its listener and a
  // first change cannot be lost (a passive effect can run later than that).
  useLayoutEffect(() => {
    selected.current = onSelect;
  });
  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) return;
    const changed = () => selected.current();
    element.addEventListener("change", changed);
    return () => element.removeEventListener("change", changed);
  }, []);
  return (
    <label className="choice">
      <md-radio
        ref={ref}
        name="theme"
        value={option.id}
        checked={checked}
        aria-label={option.label}
      />
      <Icon name={option.icon} />
      <span>{option.label}</span>
    </label>
  );
}
