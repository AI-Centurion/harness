import { useEffect, useRef } from "react";
import { autoScrollBehavior } from "../util/motion";

// Scrolls the queue's list to row `id` each time `id` changes, not on each queue poll, so it keeps the user's own scrolling:
// centred (`block` "center": the phone's drawer, so a link to T103 from the chat lands on its tile), or only when the row
// is outside the list's visible part ("nearest"). The open Archive folds the list away, so it is closed first.
export function useScrollToOpen(
  listEl: { current: HTMLElement | null },
  id: number | null,
  block: ScrollLogicalPosition,
  archive: boolean,
  closeArchive: () => void,
) {
  const pending = useRef<number | null>(null);
  useEffect(() => {
    pending.current = id;
    if (id !== null && archive) closeArchive();
  }, [id]);
  useEffect(() => {
    if (pending.current === null || archive) return;
    listEl.current?.querySelector(`.queue-item[data-id="${pending.current}"]`)?.scrollIntoView({ block, behavior: autoScrollBehavior() });
    pending.current = null;
  }, [id, archive]);
}
