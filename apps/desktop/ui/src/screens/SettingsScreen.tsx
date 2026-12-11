// Settings (P12-009): this computer's name, the app's appearance, the networks this computer
// remembers, and the client limit (a policy setting, never a measured Bluetooth limit).
import React, { useEffect, useRef, useState } from "react";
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
      <Card id="computer-heading" heading="This computer" icon="computer">
        <ul className="list">
          <ListItem
            icon="computer"
            avatarClass="primary"
            headline={
              <>
                This computer is called <strong>{name ?? "(not reported yet)"}</strong>.
              </>
            }
            supporting="Only the name people see. Its identity never changes."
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

        <Card id="limit-heading" heading="Advanced" icon="group">
          <dl className="stack">
            <dt className="supporting">
              Computers that can connect at once while this computer runs a network
            </dt>
            <dd className="list-headline">
              {overview.client_limit === null
                ? "not reported"
                : `${overview.client_limit.value} (${LIMIT_SOURCE_TEXT[overview.client_limit.source]})`}
            </dd>
          </dl>
          <p className="supporting">
            This is a setting that keeps networks stable, not a measured Bluetooth limit. Your
            administrator can change it.
          </p>
        </Card>
      </div>

      <Card id="remembered-heading" heading="Remembered networks" icon="lan">
        {networks.length === 0 ? (
          <EmptyState icon="lan">No networks are remembered on this computer.</EmptyState>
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
  useEffect(() => {
    selected.current = onSelect;
  });
  useEffect(() => {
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
