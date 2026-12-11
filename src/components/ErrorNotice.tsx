import { useState } from "react";
import type { UiError } from "../api";
import { useT } from "../i18n";

/** Text for an error that only carries a kind; generic when the kind is unknown. */
function kindText(t: ReturnType<typeof useT>, kind: string): string {
  const key = `error.kind.${kind}`;
  const text = t(key);
  return text === key ? t("error.generic") : text;
}

/** Error line with a "copy details" button the user can paste into a message. */
export default function ErrorNotice({ error }: { error: UiError }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  return (
    <div className="notice notice-error" role="alert">
      <span>{error.message || kindText(t, error.kind)}</span>
      {error.details && (
        <button
          type="button"
          className="link-btn"
          onClick={() => navigator.clipboard?.writeText(error.details).then(() => setCopied(true), () => {})}
        >
          {copied ? t("error.copied") : t("error.copy")}
        </button>
      )}
    </div>
  );
}
