import type { ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useT } from "../i18n";

/** Custom window title bar (window has no OS decorations). Drag anywhere on it. */
export default function TitleBar({ children }: { children?: ReactNode }) {
  const t = useT();
  return (
    <header className="titlebar" data-tauri-drag-region data-testid="titlebar">
      <span className="tb-brand" data-tauri-drag-region>
        {/* Placeholder logo — thay bằng <img className="tb-logo" src=… /> khi có logo */}
        <span className="tb-logo" aria-hidden="true">B</span>
        <span className="tb-name">
          <span className="tb-app">Bình Dân</span>
          <span className="tb-sub">Manager</span>
        </span>
      </span>
      <div className="tb-tools">
        {children}
        <button type="button" className="tb-btn" aria-label={t("window.minimize")} title={t("window.minimize")} onClick={() => void getCurrentWindow().minimize()}>
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 5h8" stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </button>
        <button type="button" className="tb-btn tb-close" aria-label={t("window.hide")} title={t("window.hide")} onClick={() => void getCurrentWindow().hide()}>
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 1l8 8M9 1l-8 8" stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </button>
      </div>
    </header>
  );
}
