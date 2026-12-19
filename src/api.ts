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
  canReload: boolean;
};

export type Theme = "dark" | "light";
export type Lang = "vi" | "en";
export type AfterLogin = "none" | "valorant" | "league";
export type Tab = "shop" | "accounts" | "settings";
export type AppConfig = { theme: Theme; lang: Lang; afterLogin: AfterLogin; applySettings: boolean; lastTab?: Tab };

export type SessionState = "ready" | "never" | "needsRelogin";
export type AccountView = {
  id: string;
  label: string;
  username: string | null;
  hasPassword: boolean;
  isMain: boolean;
  isActive: boolean;
  session: SessionState;
};

/** Every command rejects with this shape (or a plain string from older paths). */
export type UiError = {
  kind: "gameRunning" | "restoreFailed" | "unreadableAccounts" | "clientRunning" | "other";
  message: string;
  details: string;
};

export type StartupInfo = { hasLiveSession: boolean; accountsEmpty: boolean; unreadable: boolean };
export type ApplyResult = { ok: boolean; name?: string | null; error?: UiError | null };

// v1 Valorant settings
export const getStatus = () => invoke<Status>("get_status");
export const saveMine = () => invoke<string>("save_mine");
export const applySettings = () => invoke<string>("apply");
export const restoreSettings = () => invoke<string>("restore");
export const reloadMine = () => invoke<string>("reload_mine");
export const onStatus = (cb: (s: Status) => void) => listen<Status>("status", (e) => cb(e.payload));

// accounts
export const listAccounts = () => invoke<AccountView[]>("list_accounts");
export const addAccount = (label: string, username: string | null, password: string | null) =>
  invoke<string>("add_account", { label, username, password });
export const updateAccount = (id: string, label: string, username: string | null, password: string | null) =>
  invoke<void>("update_account", { id, label, username, password });
export const removeAccount = (id: string) => invoke<void>("remove_account", { id });
export const setMain = (id: string, main: boolean) => invoke<void>("set_main", { id, main });
export const revealPassword = (id: string) => invoke<string | null>("reveal_password", { id });
export const copySecret = (id: string, field: "username" | "password") => invoke<void>("copy_secret", { id, field });
export const startupInfo = () => invoke<StartupInfo>("startup_info");
export const importCurrent = (label: string) => invoke<string | null>("import_current", { label });
export const markNeedsRelogin = (id: string) => invoke<void>("mark_needs_relogin", { id });
export const switchAccount = (id: string, forceWithoutRestore: boolean) =>
  invoke<void>("switch_account", { id, forceWithoutRestore });
export const logoutRiot = () => invoke<void>("logout_riot");
export const onAccountsChanged = (cb: () => void) => listen("accounts-changed", () => cb());
export const onApplyResult = (cb: (r: ApplyResult) => void) => listen<ApplyResult>("apply-result", (e) => cb(e.payload));

// updates
export const checkUpdate = () => invoke<{ version: string } | null>("check_update");
export const installUpdate = () => invoke<void>("install_update");

// config
export const getConfig = () => invoke<AppConfig>("get_config");
export const setConfig = (config: AppConfig) => invoke<void>("set_config", { config });

/** Text for any rejection value. */
export function errorMessage(e: unknown, fallback: string): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e && typeof (e as { message: unknown }).message === "string")
    return (e as { message: string }).message;
  return fallback;
}

export function isUiError(e: unknown): e is UiError {
  return !!e && typeof e === "object" && "kind" in e && "message" in e;
}

// v3 Shop
export type ShopState = "ok" | "stale" | "never" | "needsRelogin";
export type TierView = { name: string; color: string; icon: string | null };
export type OfferView = { name: string; icon: string | null; costVp: number; tier: TierView | null };
export type ShopView = { accountId: string; label: string; state: ShopState; readAt: string | null; offers: OfferView[] };
export type ShopList = { nextReset: string; accounts: ShopView[] };
export const shopList = () => invoke<ShopList>("shop_list");
export const shopRefresh = (id: string, stopClient = false) => invoke<ShopView>("shop_refresh", { id, stopClient });
