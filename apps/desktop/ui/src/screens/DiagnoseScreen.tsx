// Diagnose a problem (P12-010): what the daemon reported, general things to try, and the
// technical details (identifiers stay here, collapsed, out of the everyday screens).
import React from "react";
import { diagnose, GENERAL_TIPS } from "../diagnose";
import { Button, Card, EmptyState, ListItem, Loading } from "../components";
import { Icon } from "../icons";
import type { LinkState, View } from "../useDaemon";

function tri(value: boolean | null): string {
  if (value === null) return "not confirmed yet";
  return value ? "yes" : "no";
}

export function DiagnoseScreen({
  view,
  link,
  refresh,
}: {
  view: View;
  link: LinkState;
  refresh: () => void;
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
