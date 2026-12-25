import { type RefObject, useLayoutEffect, useRef, useState } from "react";
import { fitTabs, type Fit, type MeasuredTab } from "./fitTabs";

// Which tabs of `row` fit on one line of `bar`, beside `more`, the more-chats button: the keys of those shown, or null
// for every tab. `measuring`: every tab is drawn at its own width, to be measured before the browser paints. The tabs
// are measured again when they, their names, their dots or the open tab change, as the open tab is wider with its
// controls, and when a shown tab changes width by itself, as one does into the field that renames it; a change of the
// bar's width only places the measured tabs again. Without ResizeObserver, or with no width to measure (a test's
// DOM), every tab shows.
export function useTabOverflow(bar: RefObject<HTMLElement | null>, row: RefObject<HTMLElement | null>, more: RefObject<HTMLElement | null>, tabs: MeasuredTab[]) {
  const [measureCount, setMeasureCount] = useState(0);
  const signature = [measureCount, ...tabs.map((t) => [t.key, t.name, t.selected, t.unread].join("\u0000"))].join("\u0001");
  const [placed, setPlaced] = useState<{ signature: string; fit: Fit }>({ signature: "", fit: null });
  const measuring = placed.signature !== signature;
  const widths = useRef(new Map<string, number>());
  const latest = useRef({ tabs, signature, measuring, fit: placed.fit });
  const someHidden = placed.fit !== null;

  function place() {
    const { tabs, signature } = latest.current;
    const fit = bar.current && row.current ? fitTabs(tabs, widths.current, bar.current, row.current, more.current) : null;
    setPlaced((p) => (p.signature === signature && JSON.stringify(p.fit) === JSON.stringify(fit) ? p : { signature, fit }));
  }

  // A shown tab drawn at another width than measured, apart from the open tab cut to fit the row alone.
  function resized(tab: Element) {
    const { tabs, measuring, fit } = latest.current;
    if (measuring || !row.current) return false;
    const key = (fit?.shown ?? tabs.map((t) => t.key))[[...row.current.children].indexOf(tab)];
    const measured = widths.current.get(key);
    const cut = fit?.openCut && tabs.find((t) => t.key === key)?.selected;
    return measured !== undefined && !cut && Math.abs(tab.getBoundingClientRect().width - measured) > 1;
  }

  useLayoutEffect(() => {
    latest.current = { tabs, signature, measuring, fit: placed.fit };
  });

  useLayoutEffect(() => {
    if (!measuring || !row.current) return;
    const children = [...row.current.children];
    widths.current = new Map(children.length === tabs.length ? tabs.map((t, i) => [t.key, children[i].getBoundingClientRect().width]) : []);
    place();
  }, [signature, measuring]);

  // Once the button is drawn, its own width takes the estimate's place.
  useLayoutEffect(() => {
    if (someHidden) place();
  }, [someHidden]);

  // The bar's width does not depend on which tabs it holds, so placing them again cannot resize it in a loop.
  const observer = useRef<ResizeObserver | null>(null);
  useLayoutEffect(() => {
    if (typeof ResizeObserver === "undefined" || !bar.current) return;
    let width = -1;
    observer.current = new ResizeObserver((entries) => {
      if (entries.some((e) => e.target !== bar.current && resized(e.target))) setMeasureCount((n) => n + 1);
      const barEntry = entries.find((e) => e.target === bar.current);
      if (!barEntry || barEntry.contentRect.width === width) return;
      width = barEntry.contentRect.width;
      place();
    });
    observer.current.observe(bar.current);
    return () => observer.current?.disconnect();
  }, []);

  // Each tab drawn, observed once, as observing it again reports its width again.
  const observed = useRef(new Set<Element>());
  useLayoutEffect(() => {
    if (!observer.current || !row.current) return;
    for (const tab of observed.current) {
      if (tab.parentElement === row.current) continue;
      observer.current.unobserve(tab);
      observed.current.delete(tab);
    }
    for (const tab of row.current.children) {
      if (observed.current.has(tab)) continue;
      observer.current.observe(tab);
      observed.current.add(tab);
    }
  });

  return { shown: measuring || placed.fit === null ? null : new Set(placed.fit.shown), measuring };
}
