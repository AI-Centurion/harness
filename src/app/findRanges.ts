import { type RefObject } from "react";

// Ranges for every case-insensitive match of `query` in the page's visible text, skipping the find bar itself.
// shortcut: text inside xterm terminals is drawn on a canvas and is not found; covering it needs @xterm/addon-search,
// a new dependency, once terminal text needs finding.
export function findRanges(query: string, bar: HTMLElement): Range[] {
  const q = query.toLowerCase();
  const ranges: Range[] = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
    acceptNode: (n) => {
      const el = n.parentElement;
      if (!el || bar.contains(el) || el.closest("script, style, .xterm-helpers, .xterm-accessibility")) return NodeFilter.FILTER_REJECT;
      return el.checkVisibility() ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
    },
  });
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const text = n.textContent!.toLowerCase();
    for (let i = text.indexOf(q); i >= 0; i = text.indexOf(q, i + q.length)) {
      const r = new Range();
      r.setStart(n, i);
      r.setEnd(n, i + q.length);
      ranges.push(r);
    }
  }
  return ranges;
}

// Empties the Highlight before removing it, so the yellow goes even if WebKit misses the removal alone.
export function clearMarks(highlight: RefObject<Highlight | null>) {
  highlight.current?.clear();
  highlight.current = null;
  CSS.highlights.delete("find");
}

export function markRanges(highlight: RefObject<Highlight | null>, found: Range[]) {
  highlight.current = new Highlight(...found);
  CSS.highlights.set("find", highlight.current);
}

// Calls `run` 150 ms after the page's text last changed outside `bar`, as new transcript text settles; returns a
// function that stops watching.
export function watchPageText(bar: RefObject<HTMLElement | null>, run: () => void): () => void {
  let timer = 0;
  const observer = new MutationObserver((records) => {
    // The bar's own count changing is not new text.
    if (records.every((r) => bar.current?.contains(r.target))) return;
    clearTimeout(timer);
    timer = window.setTimeout(run, 150);
  });
  observer.observe(document.body, { childList: true, subtree: true, characterData: true });
  return () => {
    observer.disconnect();
    clearTimeout(timer);
  };
}
