// Dev-only visual preview: mocks the Tauri backend so the window can be
// screenshotted in a normal browser. Not part of the app bundle.
// ?theme=dark|light&lang=vi|en&state=accounts|first|import|settings
import { mockIPC } from "@tauri-apps/api/mocks";
import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/barlow-semi-condensed/600.css";
import "@fontsource/barlow-semi-condensed/700.css";
import "@fontsource-variable/onest";
import "@fontsource/martian-mono/400.css";
import "@fontsource/martian-mono/500.css";
import App from "../src/App";

const q = new URLSearchParams(location.search);
const state = q.get("state") ?? "accounts";
const config = { theme: q.get("theme") ?? "dark", lang: q.get("lang") ?? "vi", afterLogin: "valorant", applySettings: true };

const accounts = [
  { id: "a", label: "Nhat", username: "nhat_main", hasPassword: true, isMain: true, isActive: state !== "first", session: "ready" },
  { id: "b", label: "Bạn A", username: "bana_vn", hasPassword: true, isMain: false, isActive: state === "first", session: state === "first" ? "never" : "ready" },
  { id: "c", label: "Bạn B smurf", username: null, hasPassword: false, isMain: false, isActive: false, session: "needsRelogin" },
];
const status = {
  apiAvailable: true, account: "Bạn_A#VN2", accountPuuid: "fr", isMyAccount: false, gameRunning: true,
  mySavedAt: "2026-11-25T21:40:00+07:00", pending: [{ puuid: "fr", name: "Bạn_A#VN2" }],
  canSave: false, canApply: true, canRestore: true,
};

mockIPC((cmd) => {
  switch (cmd) {
    case "get_config": return config;
    case "list_accounts": return state === "import" ? [] : accounts;
    case "startup_info": return { hasLiveSession: true, accountsEmpty: state === "import", unreadable: false };
    case "get_status": return status;
    case "plugin:event|listen": return 1;
    default: return null;
  }
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
