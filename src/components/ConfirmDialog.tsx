import type { ReactNode } from "react";

type Props = {
  message: ReactNode;
  confirm: string;
  cancel: string;
  onConfirm: () => void;
  onCancel: () => void;
  danger?: boolean;
};

/** In-window modal (no OS dialog) so it follows the app theme and language. */
export default function ConfirmDialog({ message, confirm, cancel, onConfirm, onCancel, danger }: Props) {
  return (
    <div className="overlay">
      <div className="dialog panel" role="dialog" aria-modal="true">
        <p>{message}</p>
        <div className="dialog-actions">
          <button type="button" className="btn btn-quiet btn-sm" onClick={onCancel}>
            {cancel}
          </button>
          <button type="button" className={danger ? "btn btn-danger btn-sm" : "btn btn-primary btn-sm"} onClick={onConfirm} autoFocus>
            {confirm}
          </button>
        </div>
      </div>
    </div>
  );
}
