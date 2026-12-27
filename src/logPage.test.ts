// How each `transcript_log` page joins the log a LogView has loaded (logPage.ts).
import { expect, test } from "vitest";
import type { Entry } from "./log";
import { appendPage, oneLineArgument, openLog, prependPage, shownEntries } from "./logPage";

const text = (key: string): Entry => ({ key, time: null, kind: "text", text: key });
const tool = (key: string, result?: string, name = "Read", arg = "a.rs"): Entry => ({ key, time: null, kind: "tool", name, arg, result });
const keys = (entries: Entry[]) => entries.map((e) => e.key);

test("an opened log keeps only its last call's result", () => {
  const log = openLog("s", { entries: [tool("a", "one"), text("t"), tool("b", "two")], start: 4, end: 9 });
  expect(log).toEqual({ source: "s", entries: [tool("a"), text("t"), tool("b", "two")], start: 4, end: 9, running: null, unknown: [] });
});

test("a refresh appends new entries, puts a late result in place of its call, and keeps the log's start", () => {
  const log = openLog("s", { entries: [text("t"), tool("a")], start: 4, end: 9 });
  const next = appendPage(log, { entries: [tool("a", "done"), text("u")], start: 9, end: 20, running: "npm test", unknown: [text("raw-0")] });
  expect(next).toEqual({ source: "s", entries: [text("t"), tool("a", "done"), text("u")], start: 4, end: 20, running: "npm test", unknown: [text("raw-0")] });
});

test("rows that do not change keep their objects, so they are not drawn again", () => {
  const first = text("t");
  const log = openLog("s", { entries: [first, tool("a", "one")], start: 0, end: 9 });
  const next = appendPage(log, { entries: [tool("b", "two")], start: 9, end: 20 });
  expect(next.entries[0]).toBe(first);
  // The call before the new last one loses its result once, then stays the same object.
  const cleared = next.entries[1];
  expect(cleared).toEqual(tool("a"));
  expect(appendPage(next, { entries: [], start: 20, end: 20 }).entries[1]).toBe(cleared);
});

test("an earlier page goes before the log, without entries the log has, and moves its start", () => {
  const log = openLog("s", { entries: [tool("b", "two"), text("u")], start: 40, end: 90, running: "ls", unknown: [text("raw-0")] });
  const next = prependPage(log, { entries: [text("t"), tool("a", "one"), tool("b", "two")], start: 0, end: 40 });
  expect(next).toEqual({ ...log, entries: [text("t"), tool("a"), tool("b", "two"), text("u")], start: 0 });
});

test("the pane's running command shows after the log's calls once the last has its result", () => {
  const shown = (entries: Entry[], running: string | null) => keys(shownEntries({ ...openLog("s", { entries, start: 0, end: 1 }), running, unknown: [text("raw-0")] }));
  const running = "running:npm test";
  expect(shown([], "npm test")).toEqual([running, "raw-0"]);
  expect(shown([text("t")], null)).toEqual(["t", "raw-0"]);
  expect(shown([tool("a", "ok"), text("t")], "npm test")).toEqual(["a", "t", running, "raw-0"]);
  // Not while the transcript's last call still runs.
  expect(shown([tool("a")], "npm test")).toEqual(["a", "raw-0"]);
  // Not while the pane still shows the Bash call just finished, cut short or whole.
  expect(shown([tool("a", "ok", "Bash", "npm test -- --run")], "npm test…")).toEqual(["a", "raw-0"]);
  expect(shown([tool("a", "ok", "Bash", "npm run lint")], "npm test")).toEqual(["a", running, "raw-0"]);
  // Nor one of several lines, starting with a `cd`, that the pane shows on one line or wrapped mid-command.
  const multiLine = tool("a", "ok", "Bash", "cd /w/x\n  git add -A\ngit commit -m x");
  expect(shown([multiLine], "cd /w/x")).toEqual(["a", "raw-0"]);
  expect(shown([multiLine], "cd /w/x git add -A git co…")).toEqual(["a", "raw-0"]);
  expect(shown([multiLine], "git add -A")).toEqual(["a", "running:git add -A", "raw-0"]);
  // Another tool's argument that starts the same is not the command.
  expect(shown([tool("a", "ok", "Read", "npm test")], "npm test")).toEqual(["a", running, "raw-0"]);
});

test("a Bash command on one line is its first line that is not only a cd, cut to 200 characters", () => {
  expect(oneLineArgument("Bash", "cd /w/x\n\n  git add -A\ngit commit")).toBe("git add -A");
  expect(oneLineArgument("Bash", "cd /w/x && make\nls")).toBe("cd /w/x && make");
  expect(oneLineArgument("Bash", "cd /w &&\nmake")).toBe("make");
  expect(oneLineArgument("Bash", "\n cd /w/x \n")).toBe("cd /w/x");
  expect(oneLineArgument("Bash", "")).toBe("");
  expect(oneLineArgument("Bash", `cd /w\n${"é".repeat(201)}`)).toBe(`${"é".repeat(200)}…`);
  expect(oneLineArgument("Bash", "é".repeat(200))).toBe("é".repeat(200));
  // Another tool's argument as the back end sent it.
  expect(oneLineArgument("Read", "cd x\ny")).toBe("cd x\ny");
});
