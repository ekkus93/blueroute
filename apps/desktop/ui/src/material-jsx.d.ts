// JSX types for the Material web components in ./material.ts. React 19 passes these props to the
// elements as properties, and on* props for known events through its event system.
import type React from "react";

type Base = React.DetailedHTMLProps<React.HTMLAttributes<HTMLElement>, HTMLElement>;

interface ButtonProps extends Base {
  disabled?: boolean;
  type?: "button" | "submit" | "reset";
  hasIcon?: boolean;
  form?: string;
}

interface TextFieldProps extends Base {
  label?: string;
  value?: string;
  disabled?: boolean;
  required?: boolean;
  maxLength?: number;
  supportingText?: string;
  error?: boolean;
  errorText?: string;
  name?: string;
}

interface DialogProps extends Base {
  open?: boolean;
  quick?: boolean;
}

interface RadioProps extends Base {
  name?: string;
  value?: string;
  checked?: boolean;
  disabled?: boolean;
}

declare module "react" {
  // eslint-disable-next-line @typescript-eslint/no-namespace
  namespace JSX {
    interface IntrinsicElements {
      "md-filled-button": ButtonProps;
      "md-filled-tonal-button": ButtonProps;
      "md-outlined-button": ButtonProps;
      "md-text-button": ButtonProps;
      "md-icon-button": ButtonProps;
      "md-dialog": DialogProps;
      "md-divider": Base;
      "md-elevation": Base;
      "md-focus-ring": Base & { inward?: boolean };
      "md-circular-progress": Base & { indeterminate?: boolean };
      "md-radio": RadioProps;
      "md-list": Base;
      "md-list-item": Base & { type?: "text" | "button" | "link"; disabled?: boolean };
      "md-ripple": Base & { disabled?: boolean };
      "md-outlined-text-field": TextFieldProps;
    }
  }
}
