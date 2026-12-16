import { type RefObject } from "react";

// Closes a dialog, which fires its `close` event and so its onClose.
export function closeDialog(dialog: RefObject<HTMLDialogElement | null>) {
  dialog.current?.close();
}

// The Cancel button at the foot of a dialog, off while the dialog's work runs.
export function CancelButton({ dialog, disabled }: { dialog: RefObject<HTMLDialogElement | null>; disabled: boolean }) {
  return (
    <button type="button" className="close" disabled={disabled} onClick={() => closeDialog(dialog)}>
      Cancel
    </button>
  );
}
