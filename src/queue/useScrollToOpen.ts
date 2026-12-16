import { useEffect } from "react";

// On the phone, the drawer scrolls to the item the middle pane opens, so a link to T103 (from the chat) lands on its tile.
export function useScrollToOpen(listEl: { current: HTMLElement | null }, open: number | null) {
  useEffect(() => {
    listEl.current?.querySelector(`.queue-item[data-id="${open}"]`)?.scrollIntoView({ block: "center" });
  }, [open]);
}
