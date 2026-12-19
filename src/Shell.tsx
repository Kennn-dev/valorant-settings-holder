import { useEffect, useState } from "react";
import {
  checkUpdate,
  errorMessage,
  getConfig,
  installUpdate,
  isUiError,
  onApplyResult,
  setConfig,
  type AppConfig,
  type Tab,
  type UiError,
} from "./api";
import ErrorNotice from "./components/ErrorNotice";
import TitleBar from "./components/TitleBar";
import { IconMoon, IconSun } from "./components/icons";
import { I18nProvider, useT } from "./i18n";
import AccountsTab from "./tabs/AccountsTab";
import SettingsTab from "./tabs/SettingsTab";
import ShopTab from "./tabs/ShopTab";
import "./theme.css";

/** Re-check for an update at most this often (on window focus). */
export const UPDATE_RECHECK_MS = 30 * 60 * 1000;
/** Background re-check while the app sits in the tray. */
export const UPDATE_POLL_MS = 6 * 60 * 60 * 1000;

const DEFAULT_CONFIG: AppConfig = {
  theme: "dark",
  lang: "vi",
  afterLogin: "none",
  applySettings: false,
};

function Frame({
  config,
  onChange,
}: {
  config: AppConfig;
  onChange: (c: AppConfig) => void;
}) {
  const t = useT();
  const tab: Tab = config.lastTab ?? "shop";
  const [autoAdd, setAutoAdd] = useState(false);
  const setTab = (k: Tab) => {
    setAutoAdd(false);
    if (k !== tab) onChange({ ...config, lastTab: k });
  };
  const [update, setUpdate] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const [updateError, setUpdateError] = useState<UiError | null>(null);
  // "Apply my settings after login" finishes up to 2 min later, on any tab.
  const [applied, setApplied] = useState<
    { ok: string } | { error: UiError } | null
  >(null);

  useEffect(() => {
    let alive = true;
    let off: (() => void) | undefined;
    onApplyResult((r) => {
      if (r.ok) setApplied({ ok: r.name ?? "" });
      else if (r.error) setApplied({ error: r.error });
    })
      .then((u) => (alive ? (off = u) : u()))
      .catch(() => {});
    return () => {
      alive = false;
      off?.();
    };
  }, []);
  const tabs: Tab[] = ["shop", "accounts", "settings"];

  // The app lives in the tray for days, so checking only at startup misses
  // releases: check again every few hours and when the window comes back.
  useEffect(() => {
    let last: number | null = null;
    const check = () => {
      if (last !== null && Date.now() - last < UPDATE_RECHECK_MS) return;
      last = Date.now();
      checkUpdate()
        .then((u) => u && setUpdate(u.version))
        .catch(() => {});
    };
    check();
    const timer = window.setInterval(check, UPDATE_POLL_MS);
    window.addEventListener("focus", check);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", check);
    };
  }, []);
  return (
    <main className="app">
      <TitleBar>
        <button
          type="button"
          className="icon-btn"
          aria-label={t("header.theme")}
          title={t("header.theme")}
          onClick={() =>
            onChange({
              ...config,
              theme: config.theme === "dark" ? "light" : "dark",
            })
          }
        >
          {config.theme === "dark" ? <IconMoon /> : <IconSun />}
        </button>
        <div className="seg" role="group" aria-label={t("header.lang")}>
          {(["vi", "en"] as const).map((l) => (
            <button
              key={l}
              type="button"
              className={config.lang === l ? "on" : ""}
              aria-pressed={config.lang === l}
              onClick={() =>
                config.lang !== l && onChange({ ...config, lang: l })
              }
            >
              {l.toUpperCase()}
            </button>
          ))}
        </div>
      </TitleBar>

      {update && (
        <div className="update-bar" role="status">
          <span>{t("update.available", { version: update })}</span>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={installing}
            onClick={() => {
              setInstalling(true);
              setUpdateError(null);
              installUpdate().catch((e: unknown) => {
                setInstalling(false);
                setUpdateError(
                  isUiError(e)
                    ? e
                    : {
                        kind: "other",
                        message: errorMessage(e, t("error.generic")),
                        details: "",
                      },
                );
              });
            }}
          >
            {installing ? t("update.installing") : t("update.install")}
          </button>
        </div>
      )}
      {updateError && <ErrorNotice error={updateError} />}
      {applied && (
        <div className="apply-toast">
          {"ok" in applied ? (
            <p className="notice notice-ok" role="status">
              {t("settings.applyOk", { name: applied.ok })}
            </p>
          ) : (
            <ErrorNotice error={applied.error} />
          )}
          <button
            type="button"
            className="icon-btn"
            aria-label={t("common.close")}
            onClick={() => setApplied(null)}
          >
            ×
          </button>
        </div>
      )}

      <nav className="tabs" role="tablist">
        {tabs.map((k) => (
          <button
            key={k}
            type="button"
            role="tab"
            aria-selected={tab === k}
            className={tab === k ? "tab on" : "tab"}
            onClick={() => setTab(k)}
          >
            {t(`tabs.${k}`)}
          </button>
        ))}
      </nav>

      <section className="tab-area">
        {tab === "shop" && (
          <ShopTab
            onGoAccounts={(add) => {
              onChange({ ...config, lastTab: "accounts" });
              setAutoAdd(add);
            }}
          />
        )}
        {tab === "accounts" && (
          <AccountsTab config={config} onConfig={onChange} autoAdd={autoAdd} />
        )}
        {tab === "settings" && <SettingsTab />}
      </section>
    </main>
  );
}

/** App frame: loads config, applies theme and language, hosts the tabs. */
export default function Shell() {
  const [config, setLocal] = useState<AppConfig>(DEFAULT_CONFIG);

  useEffect(() => {
    getConfig()
      .then(setLocal)
      .catch(() => {});
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = config.theme;
    document.documentElement.lang = config.lang;
  }, [config.theme, config.lang]);

  function change(next: AppConfig) {
    setLocal(next);
    setConfig(next).catch(() => {});
  }

  return (
    <I18nProvider lang={config.lang}>
      <Frame config={config} onChange={change} />
    </I18nProvider>
  );
}
