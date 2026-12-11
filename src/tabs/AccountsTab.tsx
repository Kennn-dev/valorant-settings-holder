import { useCallback, useEffect, useState } from "react";
import {
  addAccount,
  copySecret,
  errorMessage,
  getStatus,
  importCurrent,
  isUiError,
  listAccounts,
  logoutRiot,
  markNeedsRelogin,
  onAccountsChanged,
  removeAccount,
  setMain,
  startupInfo,
  switchAccount,
  updateAccount,
  type AccountView,
  type AfterLogin,
  type AppConfig,
  type StartupInfo,
  type UiError,
} from "../api";
import AccountForm from "../components/AccountForm";
import AccountRow from "../components/AccountRow";
import ConfirmDialog from "../components/ConfirmDialog";
import ErrorNotice from "../components/ErrorNotice";
import FirstLoginPanel from "../components/FirstLoginPanel";
import { useT } from "../i18n";

type Notice =
  { kind: "ok"; text: string } | { kind: "error"; error: UiError } | null;
type Dialog =
  | { type: "game"; game: string; retry: () => void }
  | { type: "restore"; name: string; force: () => void }
  | { type: "delete"; a: AccountView }
  | null;
type Form = { mode: "add" } | { mode: "edit"; a: AccountView } | null;

/** Tab "Tài khoản": saved Riot accounts, switching by session swap (spec v2 §5.1–5.3). */
export default function AccountsTab({
  config,
  onConfig,
  autoAdd = false,
}: {
  config: AppConfig;
  onConfig: (c: AppConfig) => void;
  /** Open the add form right away (from the Shop tab's empty state). */
  autoAdd?: boolean;
}) {
  const t = useT();
  const [accounts, setAccounts] = useState<AccountView[]>([]);
  const [startup, setStartup] = useState<StartupInfo | null>(null);
  const [mySavedAt, setMySavedAt] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  const [form, setForm] = useState<Form>(autoAdd ? { mode: "add" } : null);
  const [importLabel, setImportLabel] = useState("");

  const toError = useCallback(
    (e: unknown): UiError =>
      isUiError(e)
        ? e
        : {
            kind: "other",
            message: errorMessage(e, t("error.generic")),
            details: "",
          },
    [t],
  );

  const reload = useCallback(() => {
    listAccounts()
      .then(setAccounts)
      .catch(() => {});
  }, []);

  useEffect(() => {
    let alive = true;
    const offs: Array<() => void> = [];
    reload();
    startupInfo()
      .then((s) => alive && setStartup(s))
      .catch(() => {});
    getStatus()
      .then((s) => alive && setMySavedAt(s?.mySavedAt ?? null))
      .catch(() => {});
    onAccountsChanged(reload)
      .then((u) => (alive ? offs.push(u) : u()))
      .catch(() => {});
    return () => {
      alive = false;
      offs.forEach((u) => u());
    };
  }, [reload, t]);

  /** Runs a Riot-touching action; game-running and restore-failed become dialogs. */
  async function guarded(
    action: () => Promise<unknown>,
    ok: string,
    onRestoreFailed?: () => void,
  ) {
    setBusy(true);
    setNotice(null);
    try {
      await action();
      setNotice({ kind: "ok", text: ok });
    } catch (e) {
      const err = toError(e);
      if (err.kind === "gameRunning") {
        setDialog({
          type: "game",
          game: err.message,
          retry: () => void guarded(action, ok, onRestoreFailed),
        });
      } else if (err.kind === "restoreFailed" && onRestoreFailed) {
        setDialog({
          type: "restore",
          name: err.message,
          force: onRestoreFailed,
        });
      } else {
        setNotice({ kind: "error", error: err });
      }
    } finally {
      setBusy(false);
      reload();
    }
  }

  function login(a: AccountView, force = false) {
    void guarded(
      () => switchAccount(a.id, force),
      t("acc.switched", { label: a.label }),
      () => login(a, true),
    );
  }

  async function simple(action: () => Promise<unknown>) {
    try {
      await action();
    } catch (e) {
      setNotice({ kind: "error", error: toError(e) });
    } finally {
      reload();
    }
  }

  function copy(a: AccountView, field: "username" | "password") {
    void simple(async () => {
      await copySecret(a.id, field);
      setNotice({
        kind: "ok",
        text: field === "password" ? t("acc.copiedPass") : t("acc.copied"),
      });
    });
  }

  const active = accounts.find((a) => a.isActive);
  const showImport =
    startup?.hasLiveSession && startup.accountsEmpty && accounts.length === 0;
  const setAfter = (afterLogin: AfterLogin) =>
    onConfig({ ...config, afterLogin });

  return (
    <div className="tab-split">
      <div className="tab-body">
        {startup?.unreadable && (
          <p className="notice notice-error">{t("acc.unreadable")}</p>
        )}

        {showImport && (
          <form
            className="panel"
            onSubmit={(e) => {
              e.preventDefault();
              if (!importLabel.trim() || busy) return;
              setBusy(true);
              void simple(() =>
                importCurrent(importLabel.trim()).then((id) => {
                  if (id) {
                    setStartup({ ...startup!, accountsEmpty: false });
                  } else {
                    // Riot's file had no "Stay signed in" session after all.
                    setStartup({ ...startup!, hasLiveSession: false });
                    setNotice({
                      kind: "error",
                      error: {
                        kind: "other",
                        message: t("import.none"),
                        details: "",
                      },
                    });
                  }
                }),
              ).finally(() => setBusy(false));
            }}
          >
            <p>{t("import.ask")}</p>
            <label className="field">
              <span>{t("form.label")}</span>
              <input
                value={importLabel}
                onChange={(e) => setImportLabel(e.target.value)}
              />
            </label>
            <div className="dialog-actions">
              <button
                type="submit"
                className="btn btn-primary btn-sm"
                disabled={busy}
              >
                {t("form.save")}
              </button>
            </div>
          </form>
        )}

        {active && active.session !== "ready" && (
          <FirstLoginPanel account={active} onCopy={(f) => copy(active, f)} />
        )}

        {form ? (
          <AccountForm
            initial={
              form.mode === "edit"
                ? { label: form.a.label, username: form.a.username }
                : undefined
            }
            hint={form.mode === "add" ? t("form.addHint") : undefined}
            onCancel={() => setForm(null)}
            onSave={(label, username, password) => {
              const f = form;
              setForm(null);
              if (f.mode === "add")
                void guarded(
                  () => addAccount(label, username, password),
                  t("acc.switched", { label }),
                );
              else
                void simple(() =>
                  updateAccount(f.a.id, label, username, password),
                );
            }}
          />
        ) : (
          active?.session === "ready" && (
            <div className="list-head">
              <button
                type="button"
                className="link-btn"
                onClick={() => void simple(() => markNeedsRelogin(active.id))}
              >
                {t("acc.reloginAsk")}
              </button>
            </div>
          )
        )}

        {notice?.kind === "ok" && (
          <p className="notice notice-ok" role="status">
            {notice.text}
          </p>
        )}
        {notice?.kind === "error" && <ErrorNotice error={notice.error} />}

        {accounts.length === 0 && !showImport ? (
          <p className="muted">{t("acc.empty")}</p>
        ) : (
          <ul className="acc-list">
            {accounts.map((a) => (
              <AccountRow
                key={a.id}
                a={a}
                busy={busy}
                onLogin={() => login(a)}
                onEdit={() => setForm({ mode: "edit", a })}
                onDelete={() => setDialog({ type: "delete", a })}
                onToggleMain={() => void simple(() => setMain(a.id, !a.isMain))}
                onCopy={(f) => copy(a, f)}
              />
            ))}
          </ul>
        )}
      </div>

      <aside className="tab-side">
        <button
          type="button"
          className="btn btn-primary btn-sm side-add"
          disabled={busy || form !== null}
          onClick={() => setForm({ mode: "add" })}
        >
          {t("acc.add")}
        </button>
        <fieldset className="after">
          <legend>{t("after.title")}</legend>
          <div className="after-opts">
            {(["none", "valorant", "league"] as const).map((k) => (
              <label
                key={k}
                className={config.afterLogin === k ? "opt on" : "opt"}
              >
                <input
                  type="radio"
                  name="after-login"
                  checked={config.afterLogin === k}
                  onChange={() => setAfter(k)}
                />
                <span>{t(`after.${k}`)}</span>
              </label>
            ))}
          </div>
          {config.afterLogin === "valorant" && mySavedAt && (
            <label className="radio check">
              <input
                type="checkbox"
                checked={config.applySettings}
                onChange={(e) =>
                  onConfig({ ...config, applySettings: e.target.checked })
                }
              />
              <span>{t("after.apply")}</span>
            </label>
          )}
        </fieldset>
        <div className="foot">
          <p className="muted">{t("acc.signOutNote")}</p>
          <button
            type="button"
            className="btn btn-quiet btn-sm"
            disabled={busy}
            onClick={() => void guarded(logoutRiot, t("acc.loggedOut"))}
          >
            {t("acc.logout")}
          </button>
        </div>
      </aside>

      {dialog?.type === "game" && (
        <ConfirmDialog
          message={t("dlg.gameRunning", { game: dialog.game })}
          confirm={t("dlg.continue")}
          cancel={t("form.cancel")}
          onCancel={() => setDialog(null)}
          onConfirm={() => {
            const d = dialog;
            setDialog(null);
            d.retry();
          }}
        />
      )}
      {dialog?.type === "restore" && (
        <ConfirmDialog
          message={t("dlg.restoreFailed", { name: dialog.name })}
          confirm={t("dlg.switchAnyway")}
          cancel={t("form.cancel")}
          onCancel={() => setDialog(null)}
          onConfirm={() => {
            const d = dialog;
            setDialog(null);
            d.force();
          }}
        />
      )}
      {dialog?.type === "delete" && (
        <ConfirmDialog
          danger
          message={t("dlg.delete", { label: dialog.a.label })}
          confirm={t("acc.delete")}
          cancel={t("form.cancel")}
          onCancel={() => setDialog(null)}
          onConfirm={() => {
            const id = dialog.a.id;
            setDialog(null);
            void simple(() => removeAccount(id));
          }}
        />
      )}
    </div>
  );
}
