import type { AccountView } from "../api";
import { useT } from "../i18n";
import HoldToReveal from "./HoldToReveal";
import { IconCopy, IconEdit, IconStar, IconTrash } from "./icons";

type Props = {
  a: AccountView;
  busy: boolean;
  onLogin: () => void;
  onEdit: () => void;
  onDelete: () => void;
  onToggleMain: () => void;
  onCopy: (field: "username" | "password") => void;
};

export default function AccountRow({ a, busy, onLogin, onEdit, onDelete, onToggleMain, onCopy }: Props) {
  const t = useT();
  return (
    <li className={a.isActive ? "acc-row active" : "acc-row"}>
      <div className="acc-main">
        <button
          type="button"
          className={a.isMain ? "star on" : "star"}
          aria-label={t("acc.toggleMain")}
          aria-pressed={a.isMain}
          title={t("acc.toggleMain")}
          onClick={onToggleMain}
        >
          <IconStar filled={a.isMain} />
        </button>
        <div className="acc-text">
          <div className="acc-name">
            <span>{a.label}</span>
            {a.isMain && <span className="tag tag-muted">{t("acc.main")}</span>}
            {a.isActive && <span className="tag tag-live">{t("acc.active")}</span>}
          </div>
          <div className={`acc-state state-${a.session}`}>{t(`acc.state.${a.session}`)}</div>
        </div>
        {!a.isActive && (
          <button type="button" className="btn btn-primary btn-sm" disabled={busy} onClick={onLogin}>
            {t("acc.login")}
          </button>
        )}
      </div>
      <div className="acc-creds">
        <span className="cred">
          <span className="cred-text">{a.username ?? "—"}</span>
          {a.username && (
            <button type="button" className="icon-btn" aria-label={t("acc.copyUser")} title={t("acc.copyUser")} onClick={() => onCopy("username")}>
              <IconCopy />
            </button>
          )}
        </span>
        {a.hasPassword ? (
          <span className="cred">
            <HoldToReveal id={a.id} />
            <button type="button" className="icon-btn" aria-label={t("acc.copyPass")} title={t("acc.copyPass")} onClick={() => onCopy("password")}>
              <IconCopy />
            </button>
          </span>
        ) : (
          <span className="cred muted">{t("acc.noPassword")}</span>
        )}
        <span className="row-tools">
          <button type="button" className="icon-btn" aria-label={t("acc.edit")} title={t("acc.edit")} onClick={onEdit}>
            <IconEdit />
          </button>
          <button type="button" className="icon-btn danger" aria-label={t("acc.delete")} title={t("acc.delete")} onClick={onDelete}>
            <IconTrash />
          </button>
        </span>
      </div>
    </li>
  );
}
