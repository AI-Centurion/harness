// The more-chats button's width until it is first drawn, about that of "+14".
const MORE_BUTTON_ESTIMATE = 40;

export type MeasuredTab = { key: string; name: string; selected: boolean; unread: boolean };

// The keys of the tabs shown, in order, with `openCut` when the open tab alone is wider than the row and its name is cut
// short; null when every tab shows.
export type Fit = { shown: string[]; openCut: boolean } | null;

const pixels = (value: string) => parseFloat(value) || 0;

// The tabs of `row` that fit on one line of `bar`, measured at `widths`, with `more`, the more-chats button, at its end:
// the open tab first, then the others in order while they fit. Every tab shows when all fit, or with nothing to
// measure: no ResizeObserver, no width, or a tab not measured.
export function fitTabs(tabs: MeasuredTab[], widths: Map<string, number>, bar: HTMLElement, row: HTMLElement, more: HTMLElement | null): Fit {
  const tabWidths = tabs.map((t) => widths.get(t.key) ?? 0);
  if (typeof ResizeObserver === "undefined" || tabWidths.some((w) => w === 0)) return null;
  const barStyle = getComputedStyle(bar);
  const available = bar.clientWidth - pixels(barStyle.paddingLeft) - pixels(barStyle.paddingRight);
  const gap = pixels(getComputedStyle(row).columnGap);
  // Half a pixel spare, for widths rounded apart.
  const room = available + 0.5;
  if (available <= 0 || tabWidths.reduce((sum, w) => sum + w + gap, -gap) <= room) return null;
  const open = tabs.findIndex((t) => t.selected);
  const button = (more?.offsetWidth ?? MORE_BUTTON_ESTIMATE) + pixels(barStyle.columnGap);
  let used = button + (open >= 0 ? tabWidths[open] + gap : 0);
  const shown = new Set(open >= 0 ? [open] : []);
  for (const [i, width] of tabWidths.entries()) {
    if (i === open) continue;
    if (used + width > room) break;
    used += width + gap;
    shown.add(i);
  }
  return { shown: tabs.filter((_, i) => shown.has(i)).map((t) => t.key), openCut: open >= 0 && button + tabWidths[open] > room };
}
