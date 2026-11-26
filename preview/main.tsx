// Dev-only visual preview: mocks the Tauri backend so the window can be
// screenshotted in a normal browser. Not part of the app bundle.
import { mockIPC } from "@tauri-apps/api/mocks";
import React from "react";
import ReactDOM from "react-dom/client";
import "@fontsource-variable/anybody/wdth.css";
import "@fontsource-variable/onest";
import "@fontsource/martian-mono/400.css";
import "@fontsource/martian-mono/500.css";
import App from "../src/App";

const state = new URLSearchParams(location.search).get("state") ?? "friend";
const base = {
  apiAvailable: true, account: "Bạn_A#VN2", accountPuuid: "fr", isMyAccount: false, gameRunning: true,
  mySavedAt: "2026-11-25T21:40:00+07:00", pending: [] as { puuid: string; name: string }[],
  canSave: true, canApply: true, canRestore: false,
};
const states: Record<string, typeof base> = {
  friend: base,
  pending: { ...base, pending: [{ puuid: "fr", name: "Bạn_A#VN2" }], canRestore: true },
  off: { ...base, apiAvailable: false, account: null as unknown as string, gameRunning: false, canSave: false, canApply: false },
  mine: { ...base, account: "Nhat#VN1", isMyAccount: true, canApply: false },
};
mockIPC((cmd) => {
  if (cmd === "get_status") return states[state];
  if (cmd === "plugin:event|listen") return 1;
  return null;
});
ReactDOM.createRoot(document.getElementById("root")!).render(<React.StrictMode><App /></React.StrictMode>);
