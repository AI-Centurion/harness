import { type RefObject, useLayoutEffect, useRef, useState } from "react";

// The more-chats button's width until it is first drawn, about that of "+14".
const MORE_BUTTON_ESTIMATE = 40;

type Measured = { key: string; name: string; selected: boolean; unread: boolean };

// Which tabs of `row` fit on one line of `bar`, beside `more`, the more-chats button: the keys of those shown, or null
// for every tab. `measuring`: every tab is drawn at its natural width, to be measured before the browser paints. The
// widths are measured again when the tabs, their names, their dots or the open tab change, as the open tab is wider
// with its controls; a change of the bar's width only places the measured tabs again. The open tab is shown first, then
// the others in order while they fit. Without ResizeObserver, or with no width to measure (a test's DOM), every tab shows.
export function useTabOverflow(bar: RefObject<HTMLElement | null>, row: RefObject<HTMLElement | null>, more: RefObject<HTMLElement | null>, tabs: Measured[]) {
  const signature = tabs.map((t) => [t.key, t.name, t.selected, t.unread].join("\u0000")).join("\u0001");
  const [placed, setPlaced] = useState<{ signature: string; shown: string[] | null }>({ signature: "", shown: null });
  const measuring = placed.signature !== signature;
  const widths = useRef<number[]>([]);
  const latest = useRef({ tabs, signature });
  const someHidden = placed.shown !== null;

  function place() {
    const { tabs, signature } = latest.current;
    const shown = bar.current && row.current ? fit(tabs, widths.current, bar.current, row.current, more.current) : null;
    setPlaced((p) => (p.signature === signature && String(p.shown) === String(shown) ? p : { signature, shown }));
  }

  useLayoutEffect(() => {
    latest.current = { tabs, signature };
  });

  useLayoutEffect(() => {
    if (!measuring || !row.current) return;
    widths.current = [...row.current.children].map((c) => c.getBoundingClientRect().width);
    place();
  }, [signature, measuring]);

  // Once the button is drawn, its own width takes the estimate's place.
  useLayoutEffect(() => {
    if (someHidden) place();
  }, [someHidden]);

  useLayoutEffect(() => {
    if (typeof ResizeObserver === "undefined" || !bar.current) return;
    // The bar's width does not depend on which tabs it holds, so placing them again cannot resize it in a loop.
    let width = -1;
    const observer = new ResizeObserver(([entry]) => {
      if (entry.contentRect.width === width) return;
      width = entry.contentRect.width;
      place();
    });
    observer.observe(bar.current);
    return () => observer.disconnect();
  }, []);

  return { shown: measuring || placed.shown === null ? null : new Set(placed.shown), measuring };
}

const pixels = (value: string) => parseFloat(value) || 0;

// The keys of the tabs that fit, or null when all do or there is nothing to measure.
function fit(tabs: Measured[], widths: number[], bar: HTMLElement, row: HTMLElement, more: HTMLElement | null) {
  if (typeof ResizeObserver === "undefined" || widths.length !== tabs.length || widths.every((w) => w === 0)) return null;
  const barStyle = getComputedStyle(bar);
  const available = bar.clientWidth - pixels(barStyle.paddingLeft) - pixels(barStyle.paddingRight);
  const gap = pixels(getComputedStyle(row).columnGap);
  // Half a pixel spare, for widths rounded apart.
  const room = available + 0.5;
  if (available <= 0 || widths.reduce((sum, w) => sum + w + gap, -gap) <= room) return null;
  const open = tabs.findIndex((t) => t.selected);
  let used = (more?.offsetWidth ?? MORE_BUTTON_ESTIMATE) + pixels(barStyle.columnGap) + (open >= 0 ? widths[open] + gap : 0);
  const shown = new Set(open >= 0 ? [open] : []);
  for (const [i, width] of widths.entries()) {
    if (i === open) continue;
    if (used + width > room) break;
    used += width + gap;
    shown.add(i);
  }
  return tabs.filter((_, i) => shown.has(i)).map((t) => t.key);
}
