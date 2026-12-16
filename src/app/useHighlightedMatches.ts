import { useEffect, useRef, useState, type RefObject } from "react";
import { clearMarks, findRanges, markRanges, watchPageText } from "./findRanges";

// The on-screen matches of `query`, highlighted, and found again while the bar is open as the page's text changes.
export function useHighlightedMatches(query: string, bar: RefObject<HTMLElement | null>): Range[] {
  const [ranges, setRanges] = useState<Range[]>([]);
  const highlight = useRef<Highlight | null>(null);
  useEffect(() => {
    if (!query) {
      clearMarks(highlight);
      setRanges([]);
      return;
    }
    let stopped = false;
    const run = () => {
      if (stopped) return;
      clearMarks(highlight);
      const found = findRanges(query, bar.current!);
      markRanges(highlight, found);
      setRanges(found);
    };
    run();
    const stopWatching = watchPageText(bar, run);
    return () => {
      stopped = true;
      stopWatching();
    };
  }, [query]);
  useEffect(() => () => clearMarks(highlight), []);
  return ranges;
}
