// Diagnose a problem (P12-010): what the daemon reported, general things to try, and the
// technical details (identifiers stay here, collapsed, out of the everyday screens).
import React, { useState } from "react";
import { diagnose, GENERAL_TIPS } from "../diagnose";
import { Button, Card, EmptyState, ListItem, Loading, useSnackbar } from "../components";
import type { DesktopError } from "../daemon";
import { Icon } from "../icons";
import { normalizeError } from "../useDaemon";
import type { DaemonApi, LinkState, View } from "../useDaemon";
import { Failure } from "./actions";

/** Save a redacted support bundle (P13-009); the app chooses where, in the Downloads folder. */
function SupportBundle({ api }: { api: DaemonApi }) {
  const snackbar = useSnackbar();
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const [error, setError] = useState<DesktopError | "unknown" | null>(null);
  const save = () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    api.exportSupportBundle().then(
      (path) => {
        setBusy(false);
        setSaved(path);
        snackbar("Support bundle saved");
      },
      (failure: unknown) => {
        setBusy(false);
        setError(normalizeError(failure));
      },
    );
  };
  return (
    <Card
      id="bundle-heading"
      heading="Support bundle"
      icon="download"
      help={
        <>
          A file to attach to a bug report: BlueRoute's status, diagnostics, networks, devices and
          connection state. IDs, names, Bluetooth addresses and keys are replaced with placeholders.
          Read it before you share it.
        </>
      }
      action={
        <Button variant="tonal" icon="download" onClick={save} disabled={busy}>
          {busy ? "Saving…" : "Save to Downloads"}
        </Button>
      }
    >
      {error && <Failure error={error} />}
      {saved && (
        <dl className="kv">
          <dt>Saved</dt>
          <dd className="mono">{saved}</dd>
        </dl>
      )}
    </Card>
  );
}

function tri(value: boolean | null): string {
  if (value === null) return "not confirmed yet";
  return value ? "yes" : "no";
}

export function DiagnoseScreen({
  view,
  link,
  refresh,
  api,
}: {
  view: View;
  link: LinkState;
  refresh: () => void;
  api: DaemonApi;
}) {
  const findings = diagnose(view, link);
  return (
    <div className="stack">
      <Card
        id="diagnose-heading"
        heading="What BlueRoute noticed"
        icon="stethoscope"
        action={
          <Button variant="tonal" icon="refresh" onClick={refresh}>
            Check again
          </Button>
        }
      >
        {view.phase === "loading" ? (
          <Loading>Checking…</Loading>
        ) : findings.length === 0 ? (
          <EmptyState icon="check_circle-fill" title="No problems found">
            BlueRoute has not reported any problems.
          </EmptyState>
        ) : (
          <ul className="list" aria-label="Problems found">
            {findings.map((finding) => (
              <ListItem
                key={finding.id}
                icon="warning-fill"
                avatarClass="tone-warning"
                headline={`${finding.title}.`}
                supporting={finding.help}
              />
            ))}
          </ul>
        )}
      </Card>

      <Card id="tips-heading" heading="Other things to try" icon="help">
        <div className="tips">
          {GENERAL_TIPS.map((tip) => (
            <details key={tip.id} className="disclosure tip">
              <summary>
                <span>{tip.title}</span>
                <Icon name="keyboard_arrow_down" />
              </summary>
              <p className="supporting">{tip.help}</p>
            </details>
          ))}
        </div>
      </Card>

      <SupportBundle api={api} />

      {view.phase === "ready" && (
        <section className="card" aria-label="Technical details">
          <details className="disclosure">
            <summary>
              <Icon name="lan" />
              <span className="card-title">Technical details</span>
              <Icon name="keyboard_arrow_down" />
            </summary>
            <dl className="kv">
              <dt>This computer's ID</dt>
              <dd className="mono">{view.snapshot.overview.local_node ?? "not assigned"}</dd>
              <dt>Current network ID</dt>
              <dd className="mono">{view.snapshot.overview.network ?? "none"}</dd>
              <dt>Bluetooth adapter</dt>
              <dd>{tri(view.snapshot.overview.adapter_available)}</dd>
              <dt>Can start a network</dt>
              <dd>{tri(view.snapshot.overview.can_host)}</dd>
              <dt>Can join a network</dt>
              <dd>{tri(view.snapshot.overview.can_join)}</dd>
              {view.snapshot.devices.map((device) => (
                <React.Fragment key={device.id}>
                  <dt>{device.name}</dt>
                  <dd className="mono">{device.id}</dd>
                </React.Fragment>
              ))}
            </dl>
          </details>
        </section>
      )}
    </div>
  );
}
