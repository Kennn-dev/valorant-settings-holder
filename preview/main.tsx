// Dev-only visual preview: mocks the Tauri backend so the window can be
// screenshotted in a normal browser. Not part of the app bundle.
// ?theme=dark|light&lang=vi|en&tab=shop|accounts|settings&state=accounts|first|import
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource/barlow-semi-condensed/500.css";
import "@fontsource/barlow-semi-condensed/600.css";
import "@fontsource/barlow-semi-condensed/700.css";
import "@fontsource/barlow/400.css";
import "@fontsource/barlow/500.css";
import "@fontsource/barlow/600.css";
import App from "../src/App";

const q = new URLSearchParams(location.search);
const state = q.get("state") ?? "accounts";
const config = {
  theme: q.get("theme") ?? "dark",
  lang: q.get("lang") ?? "vi",
  afterLogin: "valorant",
  applySettings: true,
  lastTab: q.get("tab") ?? (q.get("state") === "settings" ? "settings" : "shop"),
};
const now = new Date();
const nextReset = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1)).toISOString();
const tiers = [
  { name: "Deluxe", color: "#009587", icon: null },
  { name: "Premium", color: "#d1548d", icon: null },
  { name: "Ultra", color: "#fad663", icon: null },
  { name: "Select", color: "#5a9fe2", icon: null },
];
const offers = (names: string[]) => names.map((name, i) => ({ name, icon: null, costVp: [1275, 1775, 2475, 875][i], tier: tiers[i] }));
const shops = [
  { accountId: "a", label: "Nhat", state: "ok", readAt: now.toISOString(), offers: offers(["Judge Tuyết Rơi", "Bucky Aemondir", "Vandal Evori Dreamwings", "Dao Biệt Kích Phaseguard"]) },
  { accountId: "b", label: "Bạn A", state: "ok", readAt: now.toISOString(), offers: offers(["Phantom Kuronami", "Stinger Switchback", "Guardian Trinh Sát", "Stinger Storm Maw"]) },
  { accountId: "c", label: "Bạn B smurf", state: "needsRelogin", readAt: null, offers: [] },
];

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
    case "shop_list": return { nextReset, accounts: shops };
    case "plugin:event|listen": return 1;
    default: return null;
  }
}, { shouldMockEvents: true });
mockWindows("main");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
