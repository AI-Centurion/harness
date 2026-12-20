import cronstrue from "cronstrue";

// A project's timer (db/timers.rs): each time `cron` matches, Harness starts a conversation in the project with
// `prompt`. Times are ISO strings in UTC; `next_fire` is null while paused.
export type Timer = { id: number; project: string; cron: string; prompt: string; paused: boolean; created: string; last_fired: string | null; next_fire: string | null };
// One issue a timer's run recorded with `harness-command timer finding`; `queue_item` is the run's conversation.
export type TimerFinding = { id: number; run: number; text: string; created: string; run_started: string; queue_item: number | null };

// The cron string in plain words, such as "Every hour"; null when it is not one.
export function plainCron(cron: string): string | null {
  try {
    return cronstrue.toString(cron, { throwExceptionOnParseError: true, use24HourTimeFormat: true });
  } catch {
    return null;
  }
}

// A time the database wrote, as the pane shows it, such as "Dec 1, 2026 at 10:00 AM"; "never" for none.
export const shortTime = (iso: string | null) => (iso ? new Date(iso).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }) : "never");

// A timer's row label: its prompt's first line, marked when paused.
export function timerName(t: Timer) {
  const line = t.prompt.trim().split("\n")[0];
  return t.paused ? `${line} (paused)` : line;
}

// Bumped after the pane adds, changes or deletes a timer, so the sidebar's Timers group asks again at once.
const listeners = new Set<() => void>();
let version = 0;

export function timersChanged() {
  version++;
  listeners.forEach((l) => l());
}
export const timersVersion = () => version;
export function subscribeTimers(l: () => void) {
  listeners.add(l);
  return () => void listeners.delete(l);
}
