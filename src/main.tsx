import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { initLang } from "./lib/i18n";

document.body.className = "theme-dark";

// The language first: texts are read while the modules load.
await initLang(await invoke<string>("language").catch(() => "fr"));
const [{ default: App }, { AppProviders }] = await Promise.all([import("./App"), import("./lib/store")]);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AppProviders>
      <App />
    </AppProviders>
  </StrictMode>,
);
