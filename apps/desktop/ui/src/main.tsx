import React, { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { assertMaterialRegistered } from "./material";
import { applyStoredTheme } from "./theme/preference";
import { App } from "./App";

const container = document.getElementById("root");
if (container === null) {
  throw new Error("BlueRoute UI root element is missing");
}

assertMaterialRegistered();
applyStoredTheme();
createRoot(container).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
