import { type Run } from "./types";

// First start to last finish of the runs, or to `now` while one is going (`now` null when none is); empty before any has started.
export function formatChecksElapsed(runs: Run[], now: number | null) {
  const starts = runs.flatMap((r) => (r.startedAt ? [Date.parse(r.startedAt)] : []));
  if (!starts.length) return "";
  const ends = runs.flatMap((r) => (r.completedAt ? [Date.parse(r.completedAt)] : []));
  const secs = Math.max(0, Math.round(((now ?? Math.max(...ends, ...starts)) - Math.min(...starts)) / 1000));
  return formatClock(secs);
}

// M:SS, or H:MM:SS from an hour.
function formatClock(secs: number) {
  const hours = secs >= 3600;
  return `${hours ? `${Math.floor(secs / 3600)}:` : ""}${String(Math.floor((secs % 3600) / 60)).padStart(hours ? 2 : 1, "0")}:${String(secs % 60).padStart(2, "0")}`;
}
