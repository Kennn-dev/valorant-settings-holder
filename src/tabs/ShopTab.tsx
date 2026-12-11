import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
} from "react";
import {
  errorMessage,
  isUiError,
  onAccountsChanged,
  onStatus,
  shopList,
  shopRefresh,
  type ShopList,
  type ShopView,
  type UiError,
} from "../api";
import Countdown from "../components/Countdown";
import ErrorNotice from "../components/ErrorNotice";
import { IconVP } from "../components/icons";
import { useT } from "../i18n";

/** Not errors: states the user resolves (close Riot Client, finish the match). */
type Note = "clientRunning" | "gameRunning";
const NOTES: Record<string, Note | undefined> = {
  clientRunning: "clientRunning",
  gameRunningShop: "gameRunning",
};

/** Reads in flight, by account. Module-wide so a remount (switching tabs, or
 *  React's dev double effects) joins the running read instead of starting a
 *  second one — each read rotates the account's session. */
const pending = new Map<string, Promise<ShopView>>();

function readOnce(id: string, stopClient: boolean): Promise<ShopView> {
  let p = pending.get(id);
  if (!p) {
    p = shopRefresh(id, stopClient).finally(() => pending.delete(id));
    pending.set(id, p);
  }
  return p;
}

const readable = (v: ShopView) => v.state === "ok" || v.state === "stale";

/** Tab "Shop" (spec v3): today's 4 skins for every saved account. */
export default function ShopTab({
  onGoAccounts,
}: {
  onGoAccounts: (add: boolean) => void;
}) {
  const t = useT();
  const [list, setList] = useState<ShopList | null>(null);
  const [loading, setLoading] = useState<ReadonlySet<string>>(new Set());
  const [errors, setErrors] = useState<Record<string, UiError>>({});
  const [listError, setListError] = useState<UiError | null>(null);
  const [notes, setNotes] = useState<Record<string, Note>>({});

  const toError = useCallback(
    (e: unknown): UiError => {
      if (!isUiError(e))
        return {
          kind: "other",
          message: errorMessage(e, t("error.generic")),
          details: "",
        };
      return e;
    },
    [t],
  );

  // One account at a time: each read rotates that account's session.
  const refresh = useCallback(
    async (ids: string[], stopClient = false) => {
      for (const id of ids) {
        setLoading((s) => new Set(s).add(id));
        try {
          const v = await readOnce(id, stopClient);
          setList(
            (l) =>
              l && {
                ...l,
                accounts: l.accounts.map((a) => (a.accountId === id ? v : a)),
              },
          );
          setErrors(({ [id]: _, ...rest }) => rest);
          setNotes(({ [id]: _, ...rest }) => rest);
        } catch (e) {
          const note = isUiError(e) ? NOTES[e.kind] : undefined;
          if (note) setNotes((m) => ({ ...m, [id]: note }));
          else setErrors((m) => ({ ...m, [id]: toError(e) }));
        } finally {
          setLoading((s) => {
            const n = new Set(s);
            n.delete(id);
            return n;
          });
        }
      }
    },
    [toError],
  );

  /** Loads the list, then reads stale accounts. False when the list failed. */
  const load = useCallback(async (): Promise<boolean> => {
    let l: ShopList;
    try {
      l = await shopList();
    } catch (e) {
      setListError(toError(e));
      return false;
    }
    setListError(null);
    setList(l);
    await refresh(
      l.accounts.filter((a) => a.state === "stale").map((a) => a.accountId),
    );
    return true;
  }, [refresh, toError]);

  // At the daily reset: reload, and keep retrying every minute if offline.
  const retry = useRef<number | undefined>(undefined);
  const reloadAtReset = useCallback(() => {
    window.clearTimeout(retry.current);
    load()
      .then((ok) => {
        if (!ok) retry.current = window.setTimeout(reloadAtReset, 60_000);
      })
      .catch(() => {});
  }, [load]);
  useEffect(() => () => window.clearTimeout(retry.current), []);

  // "Will be read after the game closes": do it when the game stops.
  const notesRef = useRef(notes);
  notesRef.current = notes;
  useEffect(() => {
    let wasRunning = false;
    let off: (() => void) | undefined;
    let alive = true;
    onStatus((s) => {
      if (wasRunning && !s.gameRunning) {
        const waiting = Object.entries(notesRef.current)
          .filter(([, n]) => n === "gameRunning")
          .map(([id]) => id);
        if (waiting.length) void refresh(waiting);
      }
      wasRunning = s.gameRunning;
    })
      .then((u) => (alive ? (off = u) : u()))
      .catch(() => {});
    return () => {
      alive = false;
      off?.();
    };
  }, [refresh]);

  useEffect(() => {
    load().catch(() => {});
    const un = onAccountsChanged(() => {
      shopList()
        .then(setList)
        .catch(() => {});
    });
    return () => {
      un.then((f) => f()).catch(() => {});
    };
  }, [load]);

  if (listError && !list)
    return (
      <div className="tab-body">
        <ErrorNotice error={listError} />
      </div>
    );
  if (!list)
    return (
      <div className="tab-body">
        <p className="muted">{t("shop.loading")}</p>
      </div>
    );

  if (list.accounts.length === 0) {
    return (
      <div className="tab-body">
        <div className="panel shop-empty">
          <p>{t("shop.empty")}</p>
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={() => onGoAccounts(true)}
          >
            {t("acc.add")}
          </button>
        </div>
      </div>
    );
  }

  const time = (iso: string) =>
    new Date(iso).toLocaleString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
      day: "2-digit",
      month: "2-digit",
    });

  return (
    <div className="tab-layout shop">
      <div className="shop-head">
        <div>
          <span className="panel-title">{t("shop.reset")}</span>
          <Countdown target={list.nextReset} onDone={reloadAtReset} />
        </div>
        <button
          type="button"
          className="btn btn-quiet btn-sm"
          disabled={loading.size > 0}
          onClick={() =>
            void refresh(list.accounts.filter(readable).map((a) => a.accountId))
          }
        >
          {t("shop.refreshAll")}
        </button>
      </div>
      <div className="tab-body shop-list">
        <p className="muted">{t("shop.note")}</p>
        {list.accounts.map((a) => {
          const busy = loading.has(a.accountId);
          return (
            <article key={a.accountId} className="shop-card" aria-busy={busy}>
              <header className="shop-card-head">
                <strong className="shop-label">{a.label}</strong>
                {a.readAt && (
                  <span className="muted">
                    {t("shop.readAt", { time: time(a.readAt) })}
                  </span>
                )}
                {readable(a) && (
                  <button
                    type="button"
                    className="btn btn-quiet btn-sm shop-refresh"
                    disabled={busy}
                    onClick={() => void refresh([a.accountId])}
                  >
                    {busy ? t("shop.loading") : t("shop.refresh")}
                  </button>
                )}
              </header>

              {errors[a.accountId] && (
                <ErrorNotice error={errors[a.accountId]} />
              )}

              {notes[a.accountId] && (
                <div className="shop-msg">
                  <span className="muted">
                    {t(
                      notes[a.accountId] === "clientRunning"
                        ? "shop.clientRunning"
                        : "shop.gameRunning",
                    )}
                  </span>
                  {notes[a.accountId] === "clientRunning" && (
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      disabled={busy}
                      onClick={() => void refresh([a.accountId], true)}
                    >
                      {t("shop.closeAndRead")}
                    </button>
                  )}
                </div>
              )}

              {(a.state === "never" || a.state === "needsRelogin") && (
                <div className="shop-msg">
                  <span className="muted">
                    {t(a.state === "never" ? "shop.never" : "shop.relogin")}
                  </span>
                  <button
                    type="button"
                    className="btn btn-quiet btn-sm"
                    onClick={() => onGoAccounts(false)}
                  >
                    {t("shop.reloginBtn")}
                  </button>
                </div>
              )}

              {a.offers.length > 0 && (
                <ul
                  className={
                    a.state === "stale" ? "skins skins-stale" : "skins"
                  }
                >
                  {a.offers.map((o, i) => (
                    <li
                      key={i}
                      className={o.tier ? "skin skin-tiered" : "skin"}
                      style={
                        o.tier
                          ? ({ "--tier": o.tier.color } as CSSProperties)
                          : undefined
                      }
                    >
                      {o.tier?.icon && (
                        <img
                          className="skin-watermark"
                          src={o.tier.icon}
                          alt=""
                          aria-hidden="true"
                        />
                      )}
                      <div className="skin-top">
                        <span className="skin-cost">
                          <IconVP />
                          {o.costVp.toLocaleString()}
                        </span>
                        {o.tier?.icon && (
                          <span className="skin-tier">
                            <img
                              src={o.tier.icon}
                              alt={o.tier.name}
                              title={o.tier.name}
                            />
                          </span>
                        )}
                      </div>
                      <div className="skin-img">
                        {o.icon ? (
                          <img src={o.icon} alt="" loading="lazy" />
                        ) : null}
                      </div>
                      <span className="skin-name">{o.name}</span>
                    </li>
                  ))}
                </ul>
              )}
            </article>
          );
        })}
      </div>
    </div>
  );
}
