// Scrolls a follower's lists to where the presenter's are: by the row at the top of each, as windows differ in size.
import { elementNamed, nameByClass, OWNER_ONLY, positionAt, SCROLL_AREAS } from "./anchors";
import { type ScreenState } from "./messages";

// `down`: how far down the whole list that is, for when this window's list does not have the row.
type ScrollPlace = "top" | "end" | { anchor: string; y: number; down: number };

// Each scroll area with its key, numbered among those of its name.
function areas(): [string, HTMLElement][] {
  const count = new Map<string, number>();
  return [...document.querySelectorAll<HTMLElement>(SCROLL_AREAS)].map((area) => {
    const name = nameByClass(area);
    const n = count.get(name) ?? 0;
    count.set(name, n + 1);
    return [`scroll:${name}:${n}`, area];
  });
}
const canScroll = (area: HTMLElement) => area.scrollHeight - area.clientHeight;

function placeOf(area: HTMLElement): ScrollPlace {
  const room = canScroll(area);
  if (area.scrollTop < 2) return "top";
  if (room - area.scrollTop < 8) return "end";
  const down = Math.round((area.scrollTop / room) * 1000) / 1000;
  const box = area.getBoundingClientRect();
  const x = box.left + box.width / 2;
  const at = document.elementsFromPoint(x, box.top + 2).find((e) => e !== area && area.contains(e));
  const position = at && positionAt(x, box.top + 2, at);
  return position ? { anchor: position.anchor, y: position.y, down } : { anchor: "", y: 0, down };
}

export function scrollStates(): [string, ScreenState][] {
  return areas()
    .filter(([, area]) => area.clientHeight > 0 && canScroll(area) > 0)
    .map(([key, area]) => [key, { value: placeOf(area), ...(area.closest(OWNER_ONLY) && { project: "" }) }]);
}

function topFor(area: HTMLElement, place: ScrollPlace) {
  if (place === "top") return 0;
  if (place === "end") return canScroll(area);
  const row = elementNamed(place.anchor);
  if (row && row !== area && area.contains(row)) {
    const box = row.getBoundingClientRect();
    return area.scrollTop + box.top + place.y * box.height - area.getBoundingClientRect().top - 2;
  }
  // A list that loads older rows at its top loads them until the row is there.
  return area.dataset.loadsOlder === undefined ? place.down * canScroll(area) : 0;
}

export function applyScroll(states: Record<string, unknown>) {
  for (const [key, area] of areas()) {
    const place = states[key] as ScrollPlace | undefined;
    const top = Math.max(0, Math.min(canScroll(area), topFor(area, place ?? "top")));
    if (Math.abs(area.scrollTop - top) > 1) area.scrollTop = top;
  }
}
