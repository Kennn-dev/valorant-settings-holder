import { useState } from "react";
import { useT } from "../i18n";

type Props = {
  initial?: { label: string; username: string | null };
  hint?: string;
  onSave: (label: string, username: string | null, password: string | null) => void;
  onCancel: () => void;
};

/** Add / edit form. Username and password are optional (only for copying). */
export default function AccountForm({ initial, hint, onSave, onCancel }: Props) {
  const t = useT();
  const [label, setLabel] = useState(initial?.label ?? "");
  const [username, setUsername] = useState(initial?.username ?? "");
  const [password, setPassword] = useState("");
  const [error, setError] = useState(false);

  return (
    <form
      className="panel form"
      onSubmit={(e) => {
        e.preventDefault();
        if (!label.trim()) {
          setError(true);
          return;
        }
        onSave(label.trim(), username.trim() || null, password || null);
      }}
    >
      <label className="field">
        <span>{t("form.label")}</span>
        <input
          value={label}
          onChange={(e) => {
            setLabel(e.target.value);
            setError(false);
          }}
          aria-invalid={error}
          autoFocus
        />
      </label>
      {error && <p className="field-error">{t("form.labelRequired")}</p>}
      <label className="field">
        <span>{t("form.username")}</span>
        <input value={username} onChange={(e) => setUsername(e.target.value)} autoComplete="off" />
      </label>
      <label className="field">
        <span>{t("form.password")}</span>
        <input type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="new-password" />
      </label>
      {hint && <p className="muted">{hint}</p>}
      <div className="dialog-actions">
        <button type="button" className="btn btn-quiet btn-sm" onClick={onCancel}>
          {t("form.cancel")}
        </button>
        <button type="submit" className="btn btn-primary btn-sm">
          {t("form.save")}
        </button>
      </div>
    </form>
  );
}
