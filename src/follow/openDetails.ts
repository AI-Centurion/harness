// The page's folds that keep their own state (`<details>`): which are open, by the name of their heading.
import { elementNamed, nameOf } from "./anchors";
import { type ScreenState } from "./messages";

const KEY = "open-details";
const heading = (details: Element) => details.querySelector("summary");

export function detailsStates(): [string, ScreenState][] {
  const open = [...document.querySelectorAll("details[open]")].map(heading).flatMap((h) => (h && nameOf(h)?.name) ?? []);
  return [[KEY, { value: open }]];
}

export function applyDetails(states: Record<string, unknown>) {
  const names = states[KEY];
  if (!Array.isArray(names)) return;
  const open = new Set(names.map((name) => elementNamed(String(name))?.closest("details")));
  for (const details of document.querySelectorAll("details")) if (details.open !== open.has(details)) details.open = open.has(details);
}
