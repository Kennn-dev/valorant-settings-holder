import type { AccountView } from "../api";
import { useT } from "../i18n";

/** Shown while the active account has no usable session yet. */
export default function FirstLoginPanel({ account, onCopy }: { account: AccountView; onCopy: (field: "username" | "password") => void }) {
  const t = useT();
  return (
    <section className="panel first-login" aria-labelledby="first-h">
      <h2 id="first-h" className="panel-title">{t("first.title")}</h2>
      <p>{t("first.body", { label: account.label })}</p>
      <p className="warn-line">{t("first.tick")}</p>
      <div className="dialog-actions start">
        {account.username && (
          <button type="button" className="btn btn-quiet btn-sm" onClick={() => onCopy("username")}>
            {t("acc.copyUser")}
          </button>
        )}
        {account.hasPassword && (
          <button type="button" className="btn btn-quiet btn-sm" onClick={() => onCopy("password")}>
            {t("acc.copyPass")}
          </button>
        )}
      </div>
      <p className="muted">{t("first.noTick")}</p>
    </section>
  );
}
