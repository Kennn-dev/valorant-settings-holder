import { useEffect, useState } from "react";
import { applySettings, getStatus, onStatus, restoreSettings, saveMine, type Status } from "./api";
import "./App.css";

type Notice = { kind: "ok" | "error"; text: string } | null;

/** "2026-11-25T21:40:00+07:00" → "25/11 21:40", using the wall clock it was saved with. */
export function formatSavedAt(iso: string): string {
  const m = /^\d{4}-(\d{2})-(\d{2})T(\d{2}):(\d{2})/.exec(iso);
  return m ? `${m[2]}/${m[1]} ${m[3]}:${m[4]}` : iso;
}

function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : "Có lỗi xảy ra";
}

export default function App() {
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice>(null);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let alive = true;
    getStatus().then((s) => alive && setStatus(s)).catch(() => {});
    onStatus((s) => setStatus(s))
      .then((u) => (alive ? (unlisten = u) : u()))
      .catch(() => {});
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  async function run(action: () => Promise<string>, done: (result: string) => string) {
    setBusy(true);
    setNotice(null);
    try {
      const result = await action();
      setNotice({ kind: "ok", text: done(result) });
    } catch (e) {
      setNotice({ kind: "error", text: errorText(e) });
    } finally {
      setBusy(false);
      getStatus().then(setStatus).catch(() => {});
    }
  }

  const s = status;
  const api = s?.apiAvailable ?? false;

  return (
    <main className="app">
      <header className="app-head">
        <p className="eyebrow">Valorant</p>
        <h1 className="wordmark">Settings Carrier</h1>
      </header>

      <section className="panel" aria-labelledby="mine-h">
        <div className="panel-row">
          <h2 id="mine-h" className="panel-title">Settings của tôi</h2>
          <span className="meta">
            {s?.mySavedAt ? `đã lưu ${formatSavedAt(s.mySavedAt)}` : "chưa lưu"}
          </span>
        </div>
        <button
          type="button"
          className="btn btn-quiet"
          disabled={busy || !s?.canSave}
          onClick={() => run(saveMine, (at) => `Đã lưu settings của bạn lúc ${formatSavedAt(at)}.`)}
        >
          Lưu settings từ acc hiện tại
        </button>
      </section>

      <section className="panel" aria-labelledby="acc-h">
        <div className="panel-row">
          <h2 id="acc-h" className="panel-title">Acc đang mở</h2>
          <span className={`chip ${api ? (s?.gameRunning ? "chip-live" : "") : "chip-off"}`}>
            {api ? (s?.gameRunning ? "game đang chạy" : "game đã tắt") : "chưa kết nối"}
          </span>
        </div>
        <p className="account">
          {api ? (
            <>
              {s?.account}
              {s?.isMyAccount && <span className="tag">acc của bạn</span>}
            </>
          ) : (
            <span className="muted">Mở Valorant để dùng</span>
          )}
        </p>
        <div className="actions">
          <button
            type="button"
            className="btn btn-primary"
            disabled={busy || !s?.canApply}
            onClick={() =>
              run(
                applySettings,
                (name) =>
                  `Đã áp settings của bạn cho ${name}. Nếu chưa thấy đổi, đóng rồi mở lại menu Settings trong game.`,
              )
            }
          >
            Áp settings của tôi
          </button>
          <button
            type="button"
            className="btn btn-quiet"
            disabled={busy || !s?.canRestore}
            onClick={() => run(restoreSettings, (name) => `Đã trả settings cho ${name}.`)}
          >
            Trả lại
          </button>
        </div>
      </section>

      {notice && (
        <p className={`notice notice-${notice.kind}`} role={notice.kind === "error" ? "alert" : "status"}>
          {notice.text}
        </p>
      )}

      {s && s.pending.length > 0 && (
        <ul className="pending" aria-label="Acc chưa được trả settings">
          {s.pending.map((p) => (
            <li key={p.puuid}>{`⚠ Acc "${p.name}" chưa được trả settings`}</li>
          ))}
        </ul>
      )}
    </main>
  );
}
