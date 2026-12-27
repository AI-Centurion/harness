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
// still running, or is the pane's command just finished: the pane shows a command on one screen line, cut where that
// line ends, so the two are compared with whitespace collapsed.
function runningRow(last: Tool | undefined, command: string | null): Entry[] {
  if (!command) return [];
  const shown = collapseWhitespace(command.replace(/…+$/, ""));
  if (last && (last.result === undefined || (last.name === "Bash" && collapseWhitespace(last.arg).startsWith(shown)))) return [];
  return [{ key: `running:${command}`, time: null, kind: "tool", name: "Bash", arg: command }];
}

// `text` with each run of whitespace, line breaks included, as one space, and none at its ends.
const collapseWhitespace = (text: string) => text.replace(/\s+/g, " ").trim();

// The longest argument a one-line tool call shows.
const ARGUMENT_LENGTH = 200;

// Tool `name`'s argument `arg` on one line, for where Trail draws a call in one line: a Bash command's first line that is
// neither blank nor only a `cd` (else its first non-blank line), cut to ARGUMENT_LENGTH characters; any other tool's
// argument as it is, as the back end has already cut it (harness-core sessions `short_argument`).
export function oneLineArgument(name: string, arg: string): string {
  if (name !== "Bash") return arg;
  const lines = arg.split("\n").map((l) => l.trim()).filter((l) => l);
  const line = [...(lines.find((l) => !isOnlyCd(l)) ?? lines[0] ?? "")];
  return line.length > ARGUMENT_LENGTH ? `${line.slice(0, ARGUMENT_LENGTH).join("")}…` : line.join("");
}

// Whether every part of shell `line` between its `&`, `;` and `|` is a `cd`.
const isOnlyCd = (line: string) =>
  line.split(/[&;|]/).map((p) => p.trim()).filter((p) => p).every((p) => p.split(/\s/)[0] === "cd");
