import { useEffect, useState, type RefObject } from "react";

// Below this heading width, "Work in Progress Limit" and its select no longer fit on one line beside "In progress".
export const WORKING_LIMIT_MIN_WIDTH = 300;

// True while the element is narrower than `min` pixels. Stays false where there is no ResizeObserver.
export function useNarrow(el: RefObject<HTMLElement | null>, min: number) {
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(([entry]) => setNarrow(entry.contentRect.width < min));
    observer.observe(el.current!);
    return () => observer.disconnect();
  }, [min]);
  return narrow;
}
