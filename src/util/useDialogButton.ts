import { useRef, useState } from "react";

// The state of a dialog opened from `button`, which gets the focus back when the dialog closes.
export function useDialogButton() {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const show = () => setOpen(true);
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  return { open, button, show, close };
}
