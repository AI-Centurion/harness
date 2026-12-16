import { useEffect, type RefObject } from "react";

// While open, Escape anywhere or a press outside box closes it; also while only hovered, when focus is elsewhere.
export function useCloseOnEscapeOrOutside(open: boolean, box: RefObject<HTMLElement | null>, setOpen: (open: boolean) => void) {
  useEffect(() => {
    if (!open) return;
    const escape = (e: globalThis.KeyboardEvent) => e.key === "Escape" && setOpen(false);
    const outside = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside);
    return () => (document.removeEventListener("keydown", escape), document.removeEventListener("pointerdown", outside));
  }, [open]);
}
