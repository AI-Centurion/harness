import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useHighlightedMatches } from "./useHighlightedMatches";

// The bar's count: nothing without a query, the match stepped to once there is one, otherwise how many match.
function describeMatches(query: string, current: number, count: number): string {
  if (!query) return "";
  if (current >= 0) return `${current + 1} of ${count}`;
  return `${count} ${count === 1 ? "match" : "matches"}`;
}

// The match `by` steps from `current`, wrapping at either end.
const stepIndex = (current: number, by: number, count: number) => (current + by + count) % count;

// Cmd/Ctrl+F: highlights matching on-screen text in yellow with the CSS Custom Highlight API, which leaves the DOM alone.
// `focus` changes each time the shortcut is pressed, to focus the input again.
export function FindBar({ focus, onClose }: { focus: number; onClose: () => void }) {
  const barRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [current, setCurrent] = useState(-1);
  useEffect(() => {
    inputRef.current?.focus();
    inputRef.current?.select();
  }, [focus]);
  const ranges = useHighlightedMatches(query, barRef);
  const step = (by: number) => {
    if (!ranges.length) return;
    const i = stepIndex(current, by, ranges.length);
    setCurrent(i);
    ranges[i].startContainer.parentElement?.scrollIntoView({ block: "center" });
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape") onClose();
    else if (e.key === "Enter") step(e.shiftKey ? -1 : 1);
  };
  return (
    <div ref={barRef} className="find-bar" role="search">
      <input
        ref={inputRef}
        aria-label="Find on screen"
        placeholder="Find on screen"
        value={query}
        onChange={(e) => (setQuery(e.target.value), setCurrent(-1))}
        onKeyDown={onKeyDown}
      />
      <span className="muted" aria-live="polite">
        {describeMatches(query, current, ranges.length)}
      </span>
      <button aria-label="Close find" onClick={onClose}>✕</button>
    </div>
  );
}
