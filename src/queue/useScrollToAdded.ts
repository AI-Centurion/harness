import { useEffect, useRef } from "react";
import { autoScrollBehavior } from "../util/motion";

// Scrolls `listEl` to the bottom once the item the user added (`added` bumped) arrives in a list of `length` items.
export function useScrollToAdded(listEl: { current: HTMLElement | null }, added: number, length: number) {
  const seenAdded = useRef(added);
  // The list length when an add happened, until the new item arrives and the list has scrolled to it.
  const pendingLen = useRef<number | null>(null);
  useEffect(() => {
    if (seenAdded.current !== added) {
      seenAdded.current = added;
      pendingLen.current = length;
    }
    if (pendingLen.current !== null && length > pendingLen.current && listEl.current) {
      listEl.current.scrollTo({ top: listEl.current.scrollHeight, behavior: autoScrollBehavior() });
      pendingLen.current = null;
    }
  }, [added, length]);
}
