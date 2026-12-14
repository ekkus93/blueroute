// The Material 3 web components (Google's @material/web) the app uses. Importing a component
// module registers its element. Only main.tsx (and the dev preview) import this file, so unit
// tests render the same markup without the components' shadow DOM.
import { MdFilledButton } from "@material/web/button/filled-button.js";
import { MdFilledTonalButton } from "@material/web/button/filled-tonal-button.js";
import { MdOutlinedButton } from "@material/web/button/outlined-button.js";
import { MdTextButton } from "@material/web/button/text-button.js";
import { MdDialog } from "@material/web/dialog/dialog.js";
import { MdIconButton } from "@material/web/iconbutton/icon-button.js";
import { MdList } from "@material/web/list/list.js";
import { MdListItem } from "@material/web/list/list-item.js";
import { MdCircularProgress } from "@material/web/progress/circular-progress.js";
import { MdRadio } from "@material/web/radio/radio.js";
import { MdRipple } from "@material/web/ripple/ripple.js";
import { MdOutlinedTextField } from "@material/web/textfield/outlined-text-field.js";

/** Each element the app renders and the class that must be registered for it. */
const MATERIAL_ELEMENTS: Readonly<Record<string, CustomElementConstructor>> = {
  "md-filled-button": MdFilledButton,
  "md-filled-tonal-button": MdFilledTonalButton,
  "md-outlined-button": MdOutlinedButton,
  "md-text-button": MdTextButton,
  "md-dialog": MdDialog,
  "md-icon-button": MdIconButton,
  "md-list": MdList,
  "md-list-item": MdListItem,
  "md-circular-progress": MdCircularProgress,
  "md-radio": MdRadio,
  "md-ripple": MdRipple,
  "md-outlined-text-field": MdOutlinedTextField,
};

/** Fails at startup, not with a half-drawn page, if a component did not register. */
export function assertMaterialRegistered(): void {
  const missing = Object.entries(MATERIAL_ELEMENTS)
    .filter(([tag, element]) => customElements.get(tag) !== element)
    .map(([tag]) => tag);
  if (missing.length > 0) {
    throw new Error(`Material components not registered: ${missing.join(", ")}`);
  }
}
