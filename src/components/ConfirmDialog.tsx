import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";

type Props = {
  message: ReactNode;
  confirm: string;
  cancel: string;
  onConfirm: () => void;
  onCancel: () => void;
  danger?: boolean;
};

/** In-window modal (no OS dialog) so it follows the app theme and language. */
export default function ConfirmDialog({
  message,
  confirm,
  cancel,
  onConfirm,
  onCancel,
  danger,
}: Props) {
  const box = useRef<HTMLDivElement>(null);
  // Focus the main action even when the dialog opens after the first render.
  useEffect(() => {
    box.current?.querySelector<HTMLButtonElement>("[data-primary]")?.focus();
  }, []);

  // Esc cancels; Tab and Shift+Tab cycle inside the dialog.
  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
      return;
    }
    if (e.key !== "Tab" || !box.current) return;
    const items = Array.from(
      box.current.querySelectorAll<HTMLElement>("button:not([disabled])"),
    );
    if (items.length === 0) return;
    const i = items.indexOf(document.activeElement as HTMLElement);
    const next = e.shiftKey
      ? i <= 0
        ? items.length - 1
        : i - 1
      : i === items.length - 1
        ? 0
        : i + 1;
    e.preventDefault();
    items[next].focus();
  }

  return (
    <div className="overlay">
      <div
        className="dialog panel"
        role="dialog"
        aria-modal="true"
        ref={box}
        onKeyDown={onKeyDown}
      >
        <p>{message}</p>
        <div className="dialog-actions">
          <button
            type="button"
            className="btn btn-quiet btn-sm"
            onClick={onCancel}
          >
            {cancel}
          </button>
          <button
            type="button"
            className={
              danger ? "btn btn-danger btn-sm" : "btn btn-primary btn-sm"
            }
            onClick={onConfirm}
            data-primary
          >
            {confirm}
          </button>
        </div>
      </div>
    </div>
  );
}
