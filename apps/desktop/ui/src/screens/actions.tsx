// The app's mutations, each behind a Material dialog or button: create a network, leave it, ask a
// joined client to reconnect, and rename this computer. The daemon authorizes every one through
// PolicyKit, so each says a password may be asked for.
import React, { useRef, useState } from "react";
import type { ClientLinkState, DesktopError } from "../daemon";
import { clientLinkText, ERROR_TEXT } from "../text";
import { Button, Dialog, Notice, StatusBadge, TextField, useSnackbar } from "../components";
import type { DialogHandle, Tone } from "../components";
import type { IconName } from "../icons";
import { normalizeError } from "../useDaemon";
import type { DaemonApi } from "../useDaemon";

type Failed = DesktopError | "unknown";

/** A failed action: plain title and help, announced as an alert. */
export function Failure({ error }: { error: Failed }) {
  return (
    <Notice tone="error" title={`${ERROR_TEXT[error].title}.`}>
      {ERROR_TEXT[error].help}
    </Notice>
  );
}

/** A dialog that runs one daemon call: busy while it runs, closes on success, explains failure. */
function useAction(onDone: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Failed | null>(null);
  const dialog = useRef<DialogHandle | null>(null);
  const run = (call: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    call().then(
      () => {
        setBusy(false);
        onDone();
        dialog.current?.close();
      },
      (failure: unknown) => {
        setBusy(false);
        setError(normalizeError(failure));
      },
    );
  };
  return { busy, error, dialog, run };
}

export function CreateNetworkDialog({
  api,
  onCreated,
  onClosed,
}: {
  api: DaemonApi;
  onCreated: () => void;
  onClosed: () => void;
}) {
  const [name, setName] = useState("");
  const snackbar = useSnackbar();
  const trimmed = name.trim();
  const { busy, error, dialog, run } = useAction(() => {
    snackbar(`The network “${trimmed}” was created.`);
    onCreated();
  });
  const submit = (event?: React.FormEvent) => {
    event?.preventDefault();
    if (trimmed === "") return;
    run(() => api.createNetwork(trimmed));
  };

  return (
    <Dialog
      headline="Start a network"
      icon="hub"
      busy={busy}
      onClosed={onClosed}
      dialogRef={dialog}
      actions={
        <>
          <Button variant="text" disabled={busy} onClick={() => dialog.current?.close()}>
            Cancel
          </Button>
          <Button
            variant="filled"
            icon="add"
            disabled={busy || trimmed === ""}
            onClick={() => submit()}
          >
            {busy ? "Starting…" : "Start network"}
          </Button>
        </>
      }
    >
      <p>Give your network a name. Nearby computers see it when they look for a network to join.</p>
      <form onSubmit={submit} aria-label="Create a network">
        <TextField
          label="Network name"
          value={name}
          onChange={setName}
          disabled={busy}
          supportingText="You may be asked for your password to allow this."
        />
      </form>
      {error && <Failure error={error} />}
    </Dialog>
  );
}

export function LeaveNetworkDialog({
  api,
  networkName,
  onLeft,
  onClosed,
}: {
  api: DaemonApi;
  networkName: string;
  onLeft: () => void;
  onClosed: () => void;
}) {
  const snackbar = useSnackbar();
  const { busy, error, dialog, run } = useAction(() => {
    snackbar(`You left “${networkName}”.`);
    onLeft();
  });
  return (
    <Dialog
      headline="Leave this network?"
      icon="logout"
      busy={busy}
      onClosed={onClosed}
      dialogRef={dialog}
      actions={
        <>
          <Button variant="text" disabled={busy} onClick={() => dialog.current?.close()}>
            Stay
          </Button>
          <Button variant="danger" disabled={busy} onClick={() => run(() => api.leaveNetwork())}>
            {busy ? "Leaving…" : "Yes, leave"}
          </Button>
        </>
      }
    >
      <p>
        Other devices lose their connection through this computer. You may be asked for your
        password.
      </p>
      {error && <Failure error={error} />}
    </Dialog>
  );
}

export function RenameDialog({
  api,
  current,
  onRenamed,
  onClosed,
}: {
  api: DaemonApi;
  current: string | null;
  onRenamed: () => void;
  onClosed: () => void;
}) {
  const [name, setName] = useState("");
  const snackbar = useSnackbar();
  const trimmed = name.trim();
  const { busy, error, dialog, run } = useAction(() => {
    snackbar(`This computer is now “${trimmed}”.`);
    onRenamed();
  });
  const unchanged = trimmed === "" || trimmed === current;
  const submit = (event?: React.FormEvent) => {
    event?.preventDefault();
    if (unchanged) return;
    run(() => api.setDeviceName(trimmed));
  };
  return (
    <Dialog
      headline="Rename this computer"
      icon="edit"
      busy={busy}
      onClosed={onClosed}
      dialogRef={dialog}
      actions={
        <>
          <Button variant="text" disabled={busy} onClick={() => dialog.current?.close()}>
            Cancel
          </Button>
          <Button variant="filled" disabled={busy || unchanged} onClick={() => submit()}>
            {busy ? "Renaming…" : "Rename"}
          </Button>
        </>
      }
    >
      <p>
        This only changes the name people see. This computer's identity stays the same, so networks
        and trusted devices are not affected.
      </p>
      <form onSubmit={submit} aria-label="Rename this computer">
        <TextField
          label="New name"
          value={name}
          onChange={setName}
          disabled={busy}
          supportingText="You may be asked for your password."
        />
      </form>
      {error && <Failure error={error} />}
    </Dialog>
  );
}

const LINK_BADGE: Record<ClientLinkState["type"], { tone: Tone; label: string; icon?: IconName }> =
  {
    connecting: { tone: "progress", label: "Connecting" },
    waiting: { tone: "progress", label: "Retrying" },
    established: { tone: "ok", label: "Connected", icon: "link" },
    needs_attention: { tone: "warning", label: "Needs attention" },
    gave_up: { tone: "error", label: "Stopped trying", icon: "link_off" },
  };

/** A joined client's link to its host, with a retry only when the daemon stopped trying. */
export function ClientLink({
  link,
  api,
  onRetried,
}: {
  link: ClientLinkState;
  api: DaemonApi;
  onRetried: () => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Failed | null>(null);
  const canRetry = link.type === "gave_up" || link.type === "needs_attention";
  const badge = LINK_BADGE[link.type];

  const retry = () => {
    if (busy) return;
    setBusy(true);
    setError(null);
    api.retryClientReconnect().then(
      () => {
        setBusy(false);
        onRetried();
      },
      (failure: unknown) => {
        setBusy(false);
        setError(normalizeError(failure));
      },
    );
  };

  return (
    <div className="stack">
      <p>
        <output>
          <StatusBadge tone={badge.tone} icon={badge.icon}>
            {badge.label}
          </StatusBadge>{" "}
          <span>{clientLinkText(link)}</span>
        </output>
      </p>
      {canRetry && (
        <div className="actions">
          <Button
            variant="filled"
            icon="refresh"
            onClick={retry}
            disabled={busy}
            aria-describedby="retry-note"
          >
            {busy ? "Connecting…" : "Try connecting again"}
          </Button>
          <span id="retry-note" className="supporting">
            You may be asked for your password.
          </span>
        </div>
      )}
      {error && <Failure error={error} />}
    </div>
  );
}
