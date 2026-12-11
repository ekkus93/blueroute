// The user's light/dark choice. "system" follows the desktop's setting. Stored only in this
// app's local storage; it is a display preference, never sent to the daemon.
import { useEffect, useState } from "react";

export type ThemePreference = "system" | "light" | "dark";

const KEY = "blueroute.theme";

function stored(): ThemePreference {
  try {
    const value = window.localStorage.getItem(KEY);
    return value === "light" || value === "dark" ? value : "system";
  } catch {
    return "system";
  }
}

export function applyTheme(preference: ThemePreference): void {
  const root = document.documentElement;
  if (preference === "system") delete root.dataset.theme;
  else root.dataset.theme = preference;
}

/** Applies the stored preference once at startup, before the first paint of the app. */
export function applyStoredTheme(): void {
  applyTheme(stored());
}

export function useThemePreference(): [ThemePreference, (preference: ThemePreference) => void] {
  const [preference, setPreference] = useState<ThemePreference>(stored);
  useEffect(() => {
    applyTheme(preference);
    try {
      if (preference === "system") window.localStorage.removeItem(KEY);
      else window.localStorage.setItem(KEY, preference);
    } catch {
      // Storage can be unavailable; the choice still applies for this session.
    }
  }, [preference]);
  return [preference, setPreference];
}
