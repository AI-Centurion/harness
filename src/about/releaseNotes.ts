import { type ReleaseNotes } from "./types";
import { type ReleaseHistory } from "./useReleaseHistory";

// One entry per major.minor, newest first in and out; items are newest patch first.
export function byMinor(notes: ReleaseNotes[]): ReleaseNotes[] {
  const groups = new Map<string, ReleaseNotes>();
  for (const n of notes) {
    const key = n.version.split(".").slice(0, 2).join(".");
    const g = groups.get(key);
    if (!g) groups.set(key, { version: `${key}.0`, items: [...n.items], published: n.published, latest: n.version });
    else {
      g.items.push(...n.items);
      // Oldest release in the group, or the .0 release, which is the oldest.
      g.published = n.published ?? g.published;
    }
  }
  return [...groups.values()];
}

// Positive when version a is newer than b.
const compareVersions = (a: string, b: string) => {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  return x.map((n, i) => n - (y[i] ?? 0)).find((d) => d !== 0) ?? 0;
};

// For "New since you last looked", newest first: the releases newer than the version running when the dialog was last opened, up to the running one. Empty with no such version.
function sinceSeen(notes: ReleaseNotes[], seen: string | null, running: string): ReleaseNotes[] {
  return seen ? notes.filter((n) => compareVersions(n.version, seen) > 0 && compareVersions(n.version, running) <= 0) : [];
}

// The releases with notes, split into those new since the version last seen and the rest, which leaves them out.
// rest is undefined until the history arrives.
export function splitReleases(history: ReleaseHistory | null, running: string) {
  if (!history) return { since: [], rest: undefined };
  const shown = history.notes.filter((n) => n.items.length > 0);
  const since = sinceSeen(shown, history.seen, running);
  return { since, rest: shown.filter((n) => !since.some((s) => s.version === n.version)) };
}
