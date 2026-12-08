import { useEffect, useState } from "react";
import { checkUpdate, getConfig, installUpdate, setConfig, type AppConfig } from "./api";
import { I18nProvider, useT } from "./i18n";
import AccountsTab from "./tabs/AccountsTab";
import SettingsTab from "./tabs/SettingsTab";
import "./theme.css";

const DEFAULT_CONFIG: AppConfig = { theme: "dark", lang: "vi", afterLogin: "none", applySettings: false };

type Tab = "accounts" | "settings";

function Frame({ config, onChange }: { config: AppConfig; onChange: (c: AppConfig) => void }) {
  const t = useT();
  const [tab, setTab] = useState<Tab>("accounts");
  const [update, setUpdate] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const tabs: Tab[] = ["accounts", "settings"];

  useEffect(() => {
    checkUpdate()
      .then((u) => u && setUpdate(u.version))
      .catch(() => {});
  }, []);
  return (
    <main className="app">
      <header className="app-head">
        <div>
          <p className="eyebrow">Bình Dân</p>
          <h1 className="wordmark">Manager</h1>
        </div>
        <div className="head-tools">
          <button
            type="button"
            className="icon-btn"
            aria-label={t("header.theme")}
            title={t("header.theme")}
            onClick={() => onChange({ ...config, theme: config.theme === "dark" ? "light" : "dark" })}
          >
            {config.theme === "dark" ? "☾" : "☀"}
          </button>
          <div className="seg" role="group" aria-label={t("header.lang")}>
            {(["vi", "en"] as const).map((l) => (
              <button
                key={l}
                type="button"
                className={config.lang === l ? "on" : ""}
                aria-pressed={config.lang === l}
                onClick={() => config.lang !== l && onChange({ ...config, lang: l })}
              >
                {l.toUpperCase()}
              </button>
            ))}
          </div>
        </div>
      </header>

      {update && (
        <div className="update-bar" role="status">
          <span>{t("update.available", { version: update })}</span>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={installing}
            onClick={() => {
              setInstalling(true);
              installUpdate().catch(() => setInstalling(false));
            }}
          >
            {installing ? t("update.installing") : t("update.install")}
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

      {tab === "accounts" ? <AccountsTab config={config} onConfig={onChange} /> : <SettingsTab />}
    </main>
  );
}

/** App frame: loads config, applies theme and language, hosts the two tabs. */
export default function Shell() {
  const [config, setLocal] = useState<AppConfig>(DEFAULT_CONFIG);

  useEffect(() => {
    getConfig().then(setLocal).catch(() => {});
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
