import { useEffect, useState } from "react";
import {
  applySettings,
  errorMessage,
  getStatus,
  onStatus,
  reloadMine,
  restoreSettings,
  saveMine,
  type Status,
} from "../api";
import ConfirmDialog from "../components/ConfirmDialog";
import { useT } from "../i18n";

type Notice = { kind: "ok" | "error"; text: string } | null;

/** "2026-11-25T21:40:00+07:00" → "25/11 21:40", using the wall clock it was saved with. */
export function formatSavedAt(iso: string): string {
  const m = /^\d{4}-(\d{2})-(\d{2})T(\d{2}):(\d{2})/.exec(iso);
  return m ? `${m[2]}/${m[1]} ${m[3]}:${m[4]}` : iso;
}

/** Tab "Settings Valorant": the v1 carrier (save / apply / give back). */
export default function SettingsTab() {
  const t = useT();
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>(null);
  const [confirmReload, setConfirmReload] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let alive = true;
    getStatus()
      .then((s) => alive && setStatus(s))
      .catch(() => {});
    onStatus((s) => setStatus(s))
      .then((u) => (alive ? (unlisten = u) : u()))
      .catch(() => {});
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  async function run(
    action: () => Promise<string>,
    done: (result: string) => string,
  ) {
    setBusy(true);
    setNotice(null);
    try {
      const result = await action();
      setNotice({ kind: "ok", text: done(result) });
    } catch (e) {
      setNotice({ kind: "error", text: errorMessage(e, t("error.generic")) });
    } finally {
      setBusy(false);
      getStatus()
        .then(setStatus)
        .catch(() => {});
    }
  }

  const s = status;
  const api = s?.apiAvailable ?? false;

  return (
    <div className="tab-body">
      <div className="settings-grid">
        <section className="panel" aria-labelledby="mine-h">
          <div className="panel-row">
            <h2 id="mine-h" className="panel-title">
              {t("settings.mine")}
            </h2>
            <span className="meta">
              {s?.mySavedAt
                ? t("settings.savedAt", { time: formatSavedAt(s.mySavedAt) })
                : t("settings.notSaved")}
            </span>
          </div>
          <button
            type="button"
            className="btn btn-quiet"
            disabled={busy || !s?.canSave}
            onClick={() =>
              run(saveMine, (at) =>
                t("settings.savedOk", { time: formatSavedAt(at) }),
              )
            }
          >
            {t("settings.save")}
          </button>
          {s?.isMyAccount && (
            <button
              type="button"
              className="btn btn-quiet"
              disabled={busy || !s?.canReload}
              onClick={() => setConfirmReload(true)}
            >
              {t("settings.reload")}
            </button>
          )}
        </section>

        <section className="panel" aria-labelledby="acc-h">
          <div className="panel-row">
            <h2 id="acc-h" className="panel-title">
              {t("settings.current")}
            </h2>
            <span
              className={`chip ${api ? (s?.gameRunning ? "chip-live" : "") : "chip-off"}`}
            >
              {api
                ? s?.gameRunning
                  ? t("settings.gameRunning")
                  : t("settings.gameClosed")
                : t("settings.offline")}
            </span>
          </div>
          <p className="account">
            {api ? (
              <>
                {s?.account}
                {s?.isMyAccount && (
                  <span className="tag">{t("settings.yours")}</span>
                )}
              </>
            ) : (
              <span className="muted">{t("settings.openValorant")}</span>
            )}
          </p>
          <div className="actions">
            <button
              type="button"
              className="btn btn-primary"
              disabled={busy || !s?.canApply}
              onClick={() =>
                run(applySettings, (name) => t("settings.applyOk", { name }))
              }
            >
              {t("settings.apply")}
            </button>
            <button
              type="button"
              className="btn btn-quiet"
              disabled={busy || !s?.canRestore}
              onClick={() =>
                run(restoreSettings, (name) =>
                  t("settings.restoreOk", { name }),
                )
              }
            >
              {t("settings.restore")}
            </button>
          </div>
        </section>
      </div>

      {notice && (
        <p
          className={`notice notice-${notice.kind}`}
          role={notice.kind === "error" ? "alert" : "status"}
        >
          {notice.text}
        </p>
      )}

      {confirmReload && s?.mySavedAt && (
        <ConfirmDialog
          message={t("settings.reloadConfirm", {
            time: formatSavedAt(s.mySavedAt),
          })}
          confirm={t("settings.reload")}
          cancel={t("form.cancel")}
          onCancel={() => setConfirmReload(false)}
          onConfirm={() => {
            setConfirmReload(false);
            run(reloadMine, (name) => t("settings.reloadOk", { name }));
          }}
        />
      )}

      {s && s.pending.length > 0 && (
        <ul className="pending" aria-label={t("settings.pendingList")}>
          {s.pending.map((p) => (
            <li key={p.puuid}>{t("settings.pendingItem", { name: p.name })}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
