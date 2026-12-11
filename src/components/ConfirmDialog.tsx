import { useEffect, useRef, type ReactNode } from "react";

type Props = {
  message: ReactNode;
  confirm: string;
  cancel: string;
  onConfirm: () => void;
  onCancel: () => void;
  danger?: boolean;
};

/** Esc cancels; Tab and Shift+Tab cycle inside the dialog. */
function onKey(
  e: KeyboardEvent,
  box: HTMLDivElement | null,
  cancel: () => void,
) {
  if (e.key === "Escape") {
    e.preventDefault();
    cancel();
    return;
  }
  if (e.key !== "Tab" || !box) return;
  const items = Array.from(
    box.querySelectorAll<HTMLElement>("button:not([disabled])"),
  );
  if (items.length === 0) return;
  const i = items.indexOf(document.activeElement as HTMLElement);
  const next = e.shiftKey
    ? i <= 0
      ? items.length - 1
      : i - 1
    : i === -1 || i === items.length - 1
      ? 0
      : i + 1;
  e.preventDefault();
  items[next].focus();
}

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
  const cancelRef = useRef(onCancel);
  cancelRef.current = onCancel;

  // Focus the main action; give focus back to whatever opened the dialog.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    box.current?.querySelector<HTMLButtonElement>("[data-primary]")?.focus();
    return () => opener?.focus?.();
  }, []);

  // On the document, so keys still work after a click on the backdrop.
  useEffect(() => {
    const handler = (e: KeyboardEvent) =>
      onKey(e, box.current, () => cancelRef.current());
    document.addEventListener("keydown", handler);
    return () => document.removeEventListener("keydown", handler);
  }, []);

  return (
    <div className="overlay">
      <div className="dialog panel" role="dialog" aria-modal="true" ref={box}>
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
