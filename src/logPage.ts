// The part of an agent's transcript a LogView has loaded, and how each `transcript_log` response joins it.
import type { Entry } from "./log";

// What `transcript_log` (commands/terminals.rs) answers: the entries between byte offsets `start` and `end` of the
// transcript (`start` 0: from its first line). `running`: the Bash command the agent's pane shows running; `unknown`:
// messages Claude Code sent that Harness has no reading for. Neither comes with an earlier page.
export type LogPage = { entries: Entry[]; start: number; end: number; running?: string | null; unknown?: Entry[] };

// The loaded log of transcript `source`, with `start` and `end` as LogPage's over every page loaded. Only its last
// call keeps its result; an entry is a new object only when its row changes, so a row draws again only then.
export type LoadedLog = { source: string; entries: Entry[]; start: number; end: number; running: string | null; unknown: Entry[] };

// The log opened at `page`.
export const openLog = (source: string, page: LogPage): LoadedLog => ({
  source,
  entries: keepLastResult(page.entries),
  start: page.start,
  end: page.end,
  running: page.running ?? null,
  unknown: page.unknown ?? [],
});

// `log` with the lines written after it, from `page`: an entry under a key the log has (a call whose result came
// late) takes its place, and the rest go after it.
export function appendPage(log: LoadedLog, page: LogPage): LoadedLog {
  const fresh = new Map(page.entries.map((e) => [e.key, e]));
  const known = new Set(log.entries.map((e) => e.key));
  const entries = log.entries.map((e) => fresh.get(e.key) ?? e).concat(page.entries.filter((e) => !known.has(e.key)));
  return { ...openLog(log.source, { ...page, entries }), start: log.start };
}

// `log` with the earlier `page` before it.
export function prependPage(log: LoadedLog, page: LogPage): LoadedLog {
  const known = new Set(log.entries.map((e) => e.key));
  return { ...log, entries: keepLastResult(page.entries.filter((e) => !known.has(e.key)).concat(log.entries)), start: page.start };
}

type Tool = Extract<Entry, { kind: "tool" }>;

const lastTool = (entries: Entry[]) => entries.filter((e): e is Tool => e.kind === "tool").pop();

// `entries` with every tool result cleared but the last call's: the log keeps only what it shows.
function keepLastResult(entries: Entry[]): Entry[] {
  const last = lastTool(entries);
  return entries.map((e) => (e.kind === "tool" && e !== last && e.result !== undefined ? { ...e, result: undefined } : e));
}

// The log's entries as shown: its own, then the command the pane shows running, then the messages Harness has no
// reading for.
export const shownEntries = (log: LoadedLog): Entry[] => log.entries.concat(runningRow(lastTool(log.entries), log.running), log.unknown);

// The Bash call for `command`, running in the pane, while the transcript does not have it: Claude Code writes a call
// up to seconds after it starts, so a short one would show only once done. None while the transcript's `last` call is
// still running, or is the pane's command just finished.
function runningRow(last: Tool | undefined, command: string | null): Entry[] {
  if (!command) return [];
  const shown = command.replace(/…+$/, "");
  if (last && (last.result === undefined || (last.name === "Bash" && last.arg.startsWith(shown)))) return [];
  return [{ key: `running:${command}`, time: null, kind: "tool", name: "Bash", arg: command }];
}
