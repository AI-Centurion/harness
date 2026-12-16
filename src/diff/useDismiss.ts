import { type RefObject, useEffect } from "react";

// While `open`, Escape or a click outside `box` calls `close`.
export function useDismiss(open: boolean, close: () => void, box: RefObject<HTMLElement | null>) {
  useEffect(() => {
    if (!open) return;
    const escape = (e: globalThis.KeyboardEvent) => e.key === "Escape" && close();
    const outside = (e: PointerEvent) => box.current?.contains(e.target as Node) || close();
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside);
    return () => (document.removeEventListener("keydown", escape), document.removeEventListener("pointerdown", outside));
  }, [open]);
}
