// Names the things on the screen the same way in every window, whatever its size, so a cursor lands on the same button,
// row or line everywhere. A place is an element's nearest anchor (a row, tab, panel or dialog), the part of it pointed
// at, and how far across and down that part. Names are sent hashed, as they are made from titles and labels.
import { type Position } from "./messages";

// The lists and pages that scroll, except the chat's messages, which each person scrolls for themselves.
export const SCROLL_AREAS = ".sidebar, .sidebar > .list, .sidebar .archived, .main, .log, .diff, .brief, .metrics, .github-runs-panel, .github-log, .switcher ul, .staged, .folder-options, .settings-window > nav, .settings-window-main, .queue-tickets, .queue-archive-tickets";
const ANCHORS = `[data-anchor], [data-id], dialog, .app, .pane, #queue, #chat, ${SCROLL_AREAS}`;
// What only the owner's windows have, so nothing about it goes to invited people.
export const OWNER_ONLY = ".sidebar, .chat-tabs";
const CONTROLS = "button, a, summary, input, select, textarea, label, [role=tab], [role=menuitem], h1, h2, h3, h4";
const TEXT = "p, li, td, tr, pre, dt, dd, img";
const PARTS = `${CONTROLS}, ${TEXT}`;

// FNV-1a.
const hashes = new Map<string, string>();
function hash(text: string) {
  let known = hashes.get(text);
  if (known === undefined) {
    let h = 0x811c9dc5;
    for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
    if (hashes.size > 20_000) hashes.clear();
    hashes.set(text, (known = (h >>> 0).toString(36)));
  }
  return known;
}

export const nameByClass = (e: Element) => `${e.tagName}.${e.classList[0] ?? e.id}`;
const anchorName = (e: Element) => e.getAttribute("data-anchor") ?? e.getAttribute("data-id") ?? nameByClass(e);
// A control by its label, which stays while others come and go beside it; other text by its kind.
function partName(e: Element) {
  if (!e.matches(CONTROLS)) return e.tagName;
  return `${e.tagName} ${e.getAttribute("aria-label") ?? e.getAttribute("name") ?? e.textContent?.trim().slice(0, 80)}`;
}

const partsOf = (anchor: Element) => [...anchor.querySelectorAll(PARTS)].filter((p) => p.closest(ANCHORS) === anchor);
const numberAmong = (e: Element, all: Element[], name: (e: Element) => string) => all.filter((x) => name(x) === name(e)).indexOf(e);

// `anchor.number` or `anchor.number.part.number`, or null when nothing at the point has a name.
export function nameOf(e: Element): { name: string; element: Element } | null {
  const anchor = e.closest(ANCHORS);
  if (!anchor) return null;
  const name = `${hash(anchorName(anchor))}.${numberAmong(anchor, [...document.querySelectorAll(ANCHORS)], anchorName)}`;
  const part = e.closest(PARTS);
  if (!part || part.closest(ANCHORS) !== anchor || part === anchor) return { name, element: anchor };
  return { name: `${name}.${hash(partName(part))}.${numberAmong(part, partsOf(anchor), partName)}`, element: part };
}

// How far above and below a point between two rows of a list to look for one of them.
const ROW_GAPS = [6, -6, 12, -12, 24, -24];

// What is at the point. Between two rows of a list, the one next to it: how far down the list a point is says nothing
// in a window of another height.
function namedAt(x: number, y: number, at: Element | null) {
  const named = at && nameOf(at);
  if (!named?.element.matches(SCROLL_AREAS)) return named;
  for (const gap of ROW_GAPS) {
    const near = document.elementFromPoint(x, y + gap);
    const row = near && named.element.contains(near) ? nameOf(near) : null;
    if (row && row.element !== named.element) return row;
  }
  return named;
}

export function positionAt(x: number, y: number, at = document.elementFromPoint(x, y)): Position | null {
  const named = namedAt(x, y, at);
  if (!named) return null;
  const box = named.element.getBoundingClientRect();
  if (!box.width || !box.height) return null;
  const share = (n: number) => Math.round(n * 10_000) / 10_000;
  return {
    anchor: named.name,
    x: share((x - box.left) / box.width),
    y: share((y - box.top) / box.height),
    ...(named.element.closest(OWNER_ONLY) && { project: "" }),
  };
}

export function elementNamed(name: string): Element | null {
  const [anchorHash, anchorNumber, partHash, partNumber] = name.split(".");
  const anchor = [...document.querySelectorAll(ANCHORS)].filter((e) => hash(anchorName(e)) === anchorHash)[Number(anchorNumber)];
  if (!anchor || partHash === undefined) return anchor ?? null;
  return partsOf(anchor).filter((e) => hash(partName(e)) === partHash)[Number(partNumber)] ?? null;
}

// Where `position` is in this window, or null when what it is on is not on the screen here.
export function pointOf(position: Position, find = elementNamed): { x: number; y: number; element: Element } | null {
  const element = find(position.anchor);
  const box = element?.getBoundingClientRect();
  if (!element || !box?.width || !box.height) return null;
  return { x: box.left + position.x * box.width, y: box.top + position.y * box.height, element };
}
