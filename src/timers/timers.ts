import cronstrue from "cronstrue";

// A project's timer (db/timers.rs): each time `cron` matches, Harness starts a conversation in the project with
// `prompt`. Times are ISO strings in UTC; `next_fire` is null while paused. `unread` counts its unread
// runs (`isUnread`).
export type Timer = TimerSettings & { id: number; project: string; paused: boolean; created: string; last_fired: string | null; next_fire: string | null; unread: number } & GitHubTimerState;
// What the form sets. With `repository`, as "owner/name", the timer runs on GitHub there, and its commands get that
// repository's `secrets`, by name.
export type TimerSettings = { cron: string; prompt: string; repository: string | null; secrets: string[] };
// How far GitHub is with the timer: the zone its cron string is read in there, the repository that may still fire it
// after it moved away, whether it is deleted but still fired, and what its last change waits for.
export type GitHubTimerState = { timezone: string | null; leaving_repository: string | null; removed: boolean; unpublished_changes: number; pull_request: string | null; publish_error: string | null };
// One issue a timer's run recorded with `harness-command timer finding`; `ticket` is the queue item its Create ticket made.
export type TimerFinding = { id: number; run: number; text: string; created: string; ticket: number | null };
// One fire of a timer (db/timer_runs.rs): `queue_item` is its conversation, `answer` its agent's last answer once
// the agent finished, `findings` what it recorded, oldest first, and `seen` whether the user has clicked it.
export type TimerRun = { id: number; started: string; queue_item: number | null; answer: string | null; findings: TimerFinding[]; seen: boolean };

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

// The most words a timer's name keeps.
const NAME_WORDS = 6;

// A timer's name: its prompt's first sentence or clause (up to a newline, or a ".", ":" or ";" ending a word), at most
// NAME_WORDS words with "…" when cut, marked when paused.
export function timerName(t: Timer) {
  const words = t.prompt.trim().split(/[.:;](?=\s|$)|\n/)[0].split(/\s+/);
  const name = words.length > NAME_WORDS ? `${words.slice(0, NAME_WORDS).join(" ")}…` : words.join(" ");
  return t.paused ? `${name} (paused)` : name;
}

// What the last change of timer `t` still waits for on GitHub, in a few words for its row; null when it is in effect.
export function waitingFor(t: Timer): string | null {
  const change = t.removed ? "Deletion" : "Change";
  if (t.publish_error) return `${change} not on GitHub yet`;
  if (t.pull_request) return `${change} waits for merge`;
  return t.unpublished_changes > 0 ? `${change} on its way to GitHub` : null;
}

// The words that open a run's answer when it has an important error (db/timer_runs.rs `ATTENTION`).
const ATTENTION = "NEEDS ATTENTION";

// Whether run `r` has an important error: its agent's answer starts with ATTENTION.
export const needsAttention = (r: TimerRun) => !!r.answer?.trimStart().startsWith(ATTENTION);

// Whether run `r` has something to see, an important error or a finding, and the user has not clicked it yet.
// db/timer_runs.rs `unread_sql` counts the same runs.
export const isUnread = (r: TimerRun) => !r.seen && (needsAttention(r) || r.findings.length > 0);

// A run's answer as one line for its folded row: the first line with words, past the ATTENTION marker.
export function answerLine(answer: string) {
  const text = answer.trimStart().startsWith(ATTENTION) ? answer.trimStart().slice(ATTENTION.length).replace(/^[\s:.,—-]+/, "") : answer;
  return text.split("\n").find((l) => l.trim())?.trim() ?? "";
}

// Bumped after the pane adds, changes or deletes a timer, or the user clicks an unread run, so the sidebar's Timers group asks again at once.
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
