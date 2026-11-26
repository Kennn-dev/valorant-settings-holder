import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type PendingItem = { puuid: string; name: string };

/** Mirrors carrier_core::carrier::Status (camelCase). */
export type Status = {
  apiAvailable: boolean;
  account: string | null;
  accountPuuid: string | null;
  isMyAccount: boolean;
  gameRunning: boolean;
  mySavedAt: string | null;
  pending: PendingItem[];
  canSave: boolean;
  canApply: boolean;
  canRestore: boolean;
};

export const getStatus = () => invoke<Status>("get_status");
/** Resolves to saved_at (RFC3339). */
export const saveMine = () => invoke<string>("save_mine");
/** Resolves to the account name. */
export const applySettings = () => invoke<string>("apply");
/** Resolves to the account name. */
export const restoreSettings = () => invoke<string>("restore");
/** Subscribes to the 2-second status push; resolves to an unsubscribe function. */
export const onStatus = (cb: (s: Status) => void) => listen<Status>("status", (e) => cb(e.payload));
