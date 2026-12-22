import { useEffect, useState, type RefObject } from "react";

// Opens dialog as a modal with focus on `first`, when given, and gives focus back on close, as in SettingsForm.
export function useModal(dialog: RefObject<HTMLDialogElement | null>, first?: RefObject<HTMLElement | null>) {
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => {
    dialog.current?.showModal();
    // showModal() focuses the dialog's first control, which need not be the one wanted.
    first?.current?.focus();
    return () => before?.focus();
  }, [before]);
}
