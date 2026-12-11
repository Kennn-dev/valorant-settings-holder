import { useEffect, useRef, useState } from "react";
import { revealPassword } from "../api";
import { useT } from "../i18n";
import { IconEye } from "./icons";

/** Password stays hidden; it is fetched and shown only while the eye is held down. */
export default function HoldToReveal({ id }: { id: string }) {
  const t = useT();
  const [pw, setPw] = useState<string | null>(null);
  const held = useRef(false);

  const hide = () => {
    held.current = false;
    setPw(null);
  };

  useEffect(() => {
    window.addEventListener("blur", hide);
    return () => window.removeEventListener("blur", hide);
  }, []);

  return (
    <span className="reveal">
      <span className="secret-dots">••••••••</span>
      {pw !== null && <span className="secret-shown">{pw === "" ? t("acc.emptyPassword") : pw}</span>}
      <button
        type="button"
        className="icon-btn"
        aria-label={t("acc.reveal")}
        title={t("acc.reveal")}
        onPointerDown={() => {
          held.current = true;
          revealPassword(id)
            .then((p) => held.current && setPw(p ?? ""))
            .catch(() => {});
        }}
        onPointerUp={hide}
        onPointerLeave={hide}
        onPointerCancel={hide}
        onContextMenu={(e) => e.preventDefault()}
      >
        <IconEye />
      </button>
    </span>
  );
}
