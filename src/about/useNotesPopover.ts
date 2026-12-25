import { useRef, useState, type FocusEvent, type KeyboardEvent } from "react";
import { useCloseOnEscapeOrOutside } from "./useCloseOnEscapeOrOutside";

// For a pointer handler that only a mouse triggers, since a phone has no hover.
const requireMouse = (act: () => void) => (e: { pointerType: string }) => e.pointerType === "mouse" && act();

// The notes popover's open state and the handlers on the box around the upgrade button that open and close it:
// hovering with a mouse, keyboard focus on the button, Escape, and focus leaving the box.
export function useNotesPopover(hasNotes: boolean) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  useCloseOnEscapeOrOutside(open, box, setOpen);
  const boxProps = {
    ref: box,
    onPointerEnter: requireMouse(() => setOpen(true)),
    onPointerLeave: requireMouse(() => setOpen(false)),
    onKeyDown: (e: KeyboardEvent) => {
      // Prevented, so the phone's sidebar drawer stays open (see closeNav).
      if (open && hasNotes && e.key === "Escape") {
        e.preventDefault();
        setOpen(false);
      }
    },
    onBlur: (e: FocusEvent) => box.current?.contains(e.relatedTarget as Node) || setOpen(false),
  };
  const openOnKeyboardFocus = (e: FocusEvent<HTMLButtonElement>) => e.currentTarget.matches(":focus-visible") && setOpen(true);
  return { open, toggle: () => setOpen((o) => !o), boxProps, openOnKeyboardFocus };
}
