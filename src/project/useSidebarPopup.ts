import { useLayoutEffect, type RefObject } from "react";

// Fixes a popup to the right of the sidebar at the top of its trigger's row, kept inside the window: the sidebar's list
// scrolls and so clips. It is placed once on opening, with focus on its first button; scrolling the sidebar or resizing
// the window calls `onClose`.
export function useSidebarPopup(popup: RefObject<HTMLDivElement | null>, trigger: RefObject<HTMLButtonElement | null>, onClose: () => void) {
  useLayoutEffect(() => {
    const p = popup.current!;
    const sidebar = trigger.current!.closest(".sidebar")!;
    const top = trigger.current!.parentElement!.getBoundingClientRect().top;
    p.style.left = `${sidebar.getBoundingClientRect().right}px`;
    p.style.top = `${Math.max(0, Math.min(top, window.innerHeight - p.offsetHeight))}px`;
    p.querySelector("button")?.focus();
    sidebar.addEventListener("scroll", onClose, true);
    window.addEventListener("resize", onClose);
    return () => {
      sidebar.removeEventListener("scroll", onClose, true);
      window.removeEventListener("resize", onClose);
    };
    // Placed once, on opening.
  }, []);
}
