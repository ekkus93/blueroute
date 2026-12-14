// Shared visual components (P12-003) on Material 3: Google's @material/web components for
// buttons, fields and dialogs, plus cards, chips, notices, lists and a snackbar drawn with the
// Material color roles. States look and read the same everywhere. Meaning never relies on color
// alone: chips and notices carry an icon and text, and icons are hidden from screen readers.
import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import type { ReactNode } from "react";
import { Icon } from "./icons";
import type { IconName } from "./icons";

export type Tone = "ok" | "info" | "warning" | "error" | "progress";

const TONE_ICON: Record<Tone, IconName> = {
  ok: "check_circle-fill",
  info: "info-fill",
  warning: "warning-fill",
  error: "error-fill",
  progress: "sync",
};

export function Card({
  id,
  heading,
  icon,
  action,
  help,
  className,
  children,
}: {
  id: string;
  heading: string;
  icon?: IconName;
  action?: ReactNode;
  /** An explanation behind a "?" button next to the heading, instead of text on the card. */
  help?: ReactNode;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section className={["card", className].filter(Boolean).join(" ")} aria-labelledby={id}>
      <div className="card-header">
        {icon && <Icon name={icon} />}
        <h2 id={id} className="card-title">
          {heading}
        </h2>
        {help && <HelpButton topic={heading}>{help}</HelpButton>}
        <span className="card-header-fill" />
        {action}
      </div>
      {children}
    </section>
  );
}

/** A short status such as "Working well": icon plus text on a tonal chip. */
export function StatusBadge({
  tone,
  icon,
  children,
}: {
  tone: Tone | "neutral";
  icon?: IconName;
  children: ReactNode;
}) {
  const shown = icon ?? (tone === "neutral" ? undefined : TONE_ICON[tone]);
  return (
    <span className={`chip badge tone-${tone}`}>
      {shown && <Icon name={shown} />}
      {children}
    </span>
  );
}

/**
 * A message block. Errors interrupt assistive technology (`alert`); everything else is a
 * polite `status`. `live={false}` renders a static notice with no live region.
 */
export function Notice({
  tone,
  title,
  children,
  live = true,
  className,
}: {
  tone: Exclude<Tone, "progress">;
  title?: string;
  children?: ReactNode;
  live?: boolean;
  className?: string;
}) {
  const role = !live ? undefined : tone === "error" ? "alert" : "status";
  return (
    <div className={["notice", `tone-${tone}`, className].filter(Boolean).join(" ")} role={role}>
      <Icon name={TONE_ICON[tone]} />
      <div className="notice-body">
        {title && <strong className="notice-title">{title}</strong>}
        {children && <div>{children}</div>}
      </div>
    </div>
  );
}

export type ButtonVariant = "filled" | "tonal" | "outlined" | "text" | "danger" | "danger-outlined";

/** A Material 3 button. Defaults to `type="button"`, so it never submits a form by accident. */
export function Button({
  variant = "outlined",
  icon,
  type = "button",
  disabled,
  onClick,
  children,
  ...rest
}: {
  variant?: ButtonVariant;
  icon?: IconName;
  type?: "button" | "submit";
  disabled?: boolean;
  onClick?: () => void;
  children: ReactNode;
  "aria-describedby"?: string;
  form?: string;
}) {
  const props = {
    ...rest,
    type,
    disabled: disabled ?? false,
    hasIcon: icon !== undefined,
    className: variant.startsWith("danger") ? "danger" : undefined,
    onClick: disabled ? undefined : onClick,
  };
  const content = (
    <>
      {icon && <Icon name={icon} slot="icon" />}
      {children}
    </>
  );
  switch (variant) {
    case "filled":
    case "danger":
      return <md-filled-button {...props}>{content}</md-filled-button>;
    case "tonal":
      return <md-filled-tonal-button {...props}>{content}</md-filled-tonal-button>;
    case "text":
      return <md-text-button {...props}>{content}</md-text-button>;
    case "outlined":
    case "danger-outlined":
      return <md-outlined-button {...props}>{content}</md-outlined-button>;
  }
}

/** A labelled Material outlined text field. `onChange` receives the new text. */
export function TextField({
  label,
  value,
  onChange,
  disabled,
  supportingText,
  maxLength = 64,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  disabled?: boolean;
  supportingText?: string;
  maxLength?: number;
}) {
  return (
    <md-outlined-text-field
      label={label}
      aria-label={label}
      value={value}
      disabled={disabled ?? false}
      maxLength={maxLength}
      supportingText={supportingText}
      onInput={(event) => onChange((event.target as HTMLInputElement).value)}
    />
  );
}

/**
 * A Material dialog that is mounted while open. Closing animates, then calls `onClosed`, which
 * should unmount it. While `busy`, Escape and clicks outside do not close it.
 */
export function Dialog({
  headline,
  icon,
  busy = false,
  onClosed,
  actions,
  children,
  dialogRef,
}: {
  headline: string;
  icon?: IconName;
  busy?: boolean;
  onClosed: () => void;
  actions: ReactNode;
  children: ReactNode;
  dialogRef?: React.RefObject<DialogHandle | null>;
}) {
  const ref = useRef<HTMLElement & { close?: () => Promise<void> }>(null);
  const busyRef = useRef(busy);
  const closedRef = useRef(onClosed);
  // Layout effects, so the dialog is never in the page without its listeners (see ThemeChoice).
  useLayoutEffect(() => {
    busyRef.current = busy;
    closedRef.current = onClosed;
  });

  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) return;
    const closed = () => closedRef.current();
    const cancel = (event: Event) => {
      if (busyRef.current) event.preventDefault();
    };
    element.addEventListener("closed", closed);
    element.addEventListener("cancel", cancel);
    return () => {
      element.removeEventListener("closed", closed);
      element.removeEventListener("cancel", cancel);
    };
  }, []);

  useEffect(() => {
    if (dialogRef === undefined) return;
    dialogRef.current = {
      close: () => {
        const element = ref.current;
        // Without the registered component (unit tests) there is no animation to wait for.
        if (element?.close === undefined) closedRef.current();
        else void element.close();
      },
    };
  }, [dialogRef]);

  return (
    <md-dialog ref={ref} open>
      {icon && <Icon name={icon} slot="icon" />}
      <div slot="headline">{headline}</div>
      <div slot="content" className="dialog-content">
        {children}
      </div>
      <div slot="actions">{actions}</div>
    </md-dialog>
  );
}

export interface DialogHandle {
  close: () => void;
}

/**
 * A small "?" button that opens a short explanation. The screen itself stays free of
 * explanatory text; whoever wants the details asks for them.
 */
export function HelpButton({ topic, children }: { topic: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  const dialog = useRef<DialogHandle | null>(null);
  return (
    <>
      <md-icon-button
        className="help-button"
        aria-label={`About ${topic}`}
        onClick={() => setOpen(true)}
      >
        <Icon name="help" />
      </md-icon-button>
      {open && (
        <Dialog
          headline={topic}
          icon="help"
          onClosed={() => setOpen(false)}
          dialogRef={dialog}
          actions={
            <Button variant="text" onClick={() => dialog.current?.close()}>
              Got it
            </Button>
          }
        >
          {children}
        </Dialog>
      )}
    </>
  );
}

export function EmptyState({
  icon = "info-fill",
  title,
  children,
  action,
}: {
  icon?: IconName;
  title?: string;
  children?: ReactNode;
  action?: ReactNode;
}) {
  return (
    <div className="empty">
      <div className="empty-art">
        <Icon name={icon} />
      </div>
      {title && <p className="empty-title">{title}</p>}
      {children && <p className="empty-body">{children}</p>}
      {action}
    </div>
  );
}

export function Loading({ children = "Loading…" }: { children?: ReactNode }) {
  return (
    <div className="loading">
      <md-circular-progress indeterminate aria-hidden="true" />
      {/* <output> is a live status region by default (implicit role="status"). */}
      <output aria-busy="true">{children}</output>
    </div>
  );
}

/** A Material 3 list (`md-list`): rows inside move focus with the arrow keys. */
export function List({ label, children }: { label?: string; children: ReactNode }) {
  return (
    <md-list aria-label={label} className="list">
      {children}
    </md-list>
  );
}

/**
 * A Material 3 list row (`md-list-item`) with a leading avatar icon and optional trailing content.
 * `onSelect` makes it a button row (Enter or Space too) that opens a dialog. Its accessible name
 * is its text: the element does not pass an `aria-label` on.
 */
export function ListItem({
  icon,
  avatarClass,
  headline,
  supporting,
  trailing,
  onSelect,
}: {
  icon: IconName;
  avatarClass?: string;
  headline: ReactNode;
  supporting?: ReactNode;
  trailing?: ReactNode;
  onSelect?: () => void;
}) {
  return (
    <md-list-item
      type={onSelect === undefined ? "text" : "button"}
      aria-haspopup={onSelect === undefined ? undefined : "dialog"}
      onClick={onSelect}
    >
      <span slot="start" className={["avatar", avatarClass].filter(Boolean).join(" ")}>
        <Icon name={icon} />
      </span>
      <span slot="headline">{headline}</span>
      {supporting && <span slot="supporting-text">{supporting}</span>}
      {trailing && <span slot="end">{trailing}</span>}
    </md-list-item>
  );
}

const SnackbarContext = createContext<(message: string) => void>(() => {});

/** Shows short confirmations ("Network created") at the bottom of the window for a few seconds. */
export function SnackbarHost({ children }: { children: ReactNode }) {
  const [message, setMessage] = useState<{ text: string; key: number } | null>(null);
  useEffect(() => {
    if (message === null) return;
    const timer = setTimeout(() => setMessage(null), 4000);
    return () => clearTimeout(timer);
  }, [message]);
  const show = useCallback((text: string) => setMessage({ text, key: Date.now() }), []);
  return (
    <SnackbarContext.Provider value={show}>
      {children}
      <div aria-live="polite">
        {message && (
          <output className="snackbar" key={message.key}>
            <Icon name="check_circle-fill" />
            <span>{message.text}</span>
          </output>
        )}
      </div>
    </SnackbarContext.Provider>
  );
}

export function useSnackbar(): (message: string) => void {
  return useContext(SnackbarContext);
}
