// The log page (log.tsx), rendered with Tauri's back end mocked: the diff an edit shows in the log (LogDiff), the Trail
// switch and where it is saved (useTrail), and the Assistant's page (AssistantView).
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { AssistantView, type Entry, LogView } from "./log";
import { logPage } from "./mock/ipc";
import { UNREACHABLE } from "./transport";
import { phoneLayout } from "./util";

type Handler = (args: any) => unknown;

// jsdom has no ResizeObserver; the transcript's height keeping does nothing here.
globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

// `transcript_log` answering from the transcript whose entries `entries()` gives, a page at a time.
const transcriptLog = (entries: () => unknown[]) => (a: { before?: number; after?: number }) => logPage(entries() as Entry[], a.before, a.after);
// Each command answers from `handlers`, and a transcript with no lines by default; a handler that throws rejects. Unlisted commands resolve to undefined.
let handlers: Record<string, Handler> = {};
function backend(over: Record<string, Handler> = {}) {
  handlers = { transcript_log: transcriptLog(() => []), ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const fail = (message: string) => () => {
  throw message;
};
// A promise the test settles by hand, for what happens to an answer that arrives after the page has gone.
function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}
// Lets the invokes settle and React re-render.
const settle = () => act(async () => {});

beforeEach(() => {
  localStorage.clear();
  backend();
});

type Hunk = { oldStart?: number; oldLines?: number; newStart?: number; newLines?: number; lines: string[] };
const edit = (key: string, diff?: Hunk[]) => ({ key, time: null, kind: "tool", name: "Edit", arg: "notes.md", diff });

// A worker's log, with Trail off so each tool call is written out, showing `entries`.
async function logOf(entries: unknown[]) {
  localStorage.setItem("trail:log:s1", "false");
  backend({ transcript_log: transcriptLog(() => entries) });
  const page = render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7" }} />);
  await settle();
  return page;
}
// Each row of the diffs shown: its kind, old line number, new line number and text.
const diffRows = () =>
  [...document.querySelectorAll(".log-diff tr")].map((tr) => [tr.className, ...[...tr.children].map((td) => td.textContent)].join("|"));

test("an edit's hunk shows its header and numbers each line on the side it is on", async () => {
  await logOf([edit("1", [{ oldStart: 3, oldLines: 2, newStart: 3, newLines: 3, lines: [" a", "-b", "+c", "+d"] }])]);
  expect(diffRows()).toEqual(["hunk|||@@ -3,2 +3,3 @@", "ctx|3|3| a", "del|4||-b", "add||4|+c", "add||5|+d"]);
  expect(document.querySelector(".log-diff-more")).toBeNull();
});

test("a hunk built from an edit's arguments has no header and no line numbers", async () => {
  await logOf([edit("1", [{ lines: ["+x", "-y", " z"] }])]);
  expect(diffRows()).toEqual(["add|||+x", "del|||-y", "ctx||| z"]);
});

test("a hunk with an old start only numbers the old side, with no header", async () => {
  await logOf([edit("1", [{ oldStart: 7, lines: [" a", "+b", "-c"] }])]);
  expect(diffRows()).toEqual(["ctx|7|| a", "add|||+b", "del|8||-c"]);
});

test("a hunk with a new start only numbers the new side, and its header shows what it has", async () => {
  await logOf([edit("1", [{ newStart: 2, newLines: 1, lines: [" a", "-b", "+c"] }])]);
  expect(diffRows()).toEqual(["hunk|||@@ -undefined,undefined +2,1 @@", "ctx||2| a", "del|||-b", "add||3|+c"]);
});

test("the hunks of one edit follow each other, each numbered from its own start", async () => {
  await logOf([edit("1", [{ oldStart: 1, oldLines: 1, newStart: 1, newLines: 1, lines: ["-a", "+b"] }, { oldStart: 9, oldLines: 1, newStart: 9, newLines: 1, lines: [" c"] }])]);
  expect(diffRows()).toEqual(["hunk|||@@ -1,1 +1,1 @@", "del|1||-a", "add||1|+b", "hunk|||@@ -9,1 +9,1 @@", "ctx|9|9| c"]);
});

test("a diff of 200 lines shows them all", async () => {
  await logOf([edit("1", [{ lines: Array.from({ length: 200 }, (_, i) => `+${i}`) }])]);
  expect(diffRows()).toHaveLength(200);
  expect(document.querySelector(".log-diff-more")).toBeNull();
});

test("a diff of more than 200 lines shows the first 200 and counts the rest", async () => {
  await logOf([edit("1", [{ newStart: 1, newLines: 202, lines: Array.from({ length: 202 }, (_, i) => `+${i}`) }])]);
  const rows = diffRows();
  expect(rows).toHaveLength(200);
  expect(rows[0]).toBe("hunk|||@@ -undefined,undefined +1,202 @@");
  expect(rows[199]).toBe("add||199|+198");
  expect(document.querySelector(".log-diff-more")!.textContent).toBe("… 3 more lines");
});

test("only the log's newest tool call shows its diff", async () => {
  await logOf([edit("1", [{ lines: ["+old"] }]), edit("2", [{ lines: ["+new"] }])]);
  expect(diffRows()).toEqual(["add|||+new"]);
});

test("a compaction shows as a divider between the turns before and after it, with nothing to copy", async () => {
  const said = (key: string, text: string) => ({ key, time: null, kind: "text", text });
  await logOf([said("a", "Before"), { key: "c", time: null, kind: "compacted" }, said("b", "After")]);
  const rows = [...document.querySelectorAll(".log-row")];
  expect(rows.map((r) => r.textContent)).toEqual([expect.stringContaining("Before"), "Conversation compacted", expect.stringContaining("After")]);
  expect(rows[1].querySelector(".log-gap.log-compacted")).not.toBeNull();
  expect(rows[1].querySelector("button")).toBeNull();
});

test("a message Harness wrote shows purple and says so; one the user typed does not", async () => {
  await logOf([
    { key: "t", time: null, kind: "task", text: "Do the task", auto: true },
    { key: "a", time: null, kind: "message", text: "Checks failed", auto: true },
    { key: "m", time: null, kind: "message", text: "Typed" },
  ]);
  const messages = [...document.querySelectorAll(".log-message")];
  expect(messages.map((m) => [m.className, m.querySelector(".log-from")!.textContent])).toEqual([
    ["log-message auto", "Task from Harness"],
    ["log-message auto", "Message from Harness"],
    ["log-message", "Message"],
  ]);
});

test("a named agent's replies show its name; an unnamed agent's show none", async () => {
  const reply = { key: "r", time: null, kind: "text", text: "Done." };
  localStorage.setItem("trail:log:s1", "false");
  backend({ transcript_log: transcriptLog(() => [reply]) });
  const page = render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", agentName: "pesky-lory", working: false, pane: "%7" }} />);
  await settle();
  expect(document.querySelector(".log-text .log-from")!.textContent).toBe("pesky-lory");
  page.unmount();
  await logOf([reply]);
  expect(document.querySelector(".log-text")!.textContent).toBe("Done.");
  expect(document.querySelector(".log-text .log-from")).toBeNull();
});

// The Trail switch, and whether the log's tool calls are one line of boxes.
const trailSwitch = () => screen.getByRole("switch", { name: "Trail" }) as HTMLInputElement;
const boxed = () => document.querySelector(".log-steps") !== null;

function trailLog(project: string | null, sessionId = "s1") {
  const page = (id: string) => <LogView sessionId={id} transcript={id} agent={{ name: "Fix it", working: false, pane: "%7" }} project={project} />;
  const { rerender, unmount } = render(page(sessionId));
  return { rerender: (id: string) => rerender(page(id)), unmount };
}

test("without a project, Trail is on until turned off, and turning it off is kept in localStorage", async () => {
  backend({ transcript_log: transcriptLog(() => [edit("1")]) });
  trailLog(null);
  await settle();
  expect(trailSwitch().checked).toBe(true);
  expect(boxed()).toBe(true);
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(false);
  expect(boxed()).toBe(false);
  expect(localStorage.getItem("trail:log:s1")).toBe("false");
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(true);
  expect(localStorage.getItem("trail:log:s1")).toBeNull();
  expect(calls("save_project_state")).toEqual([]);
});

test("without a project, Trail starts off when localStorage says so", () => {
  localStorage.setItem("trail:log:s1", "false");
  trailLog(null);
  expect(trailSwitch().checked).toBe(false);
});

test("without a project, a new log reads its own key", async () => {
  localStorage.setItem("trail:log:s2", "false");
  const { rerender } = trailLog(null);
  expect(trailSwitch().checked).toBe(true);
  rerender("s2");
  await settle();
  expect(trailSwitch().checked).toBe(false);
  rerender("s1");
  await settle();
  expect(trailSwitch().checked).toBe(true);
});

test("with a project, Trail is read from the project's state", async () => {
  backend({ get_project_state: () => ({ "trail:log:s1": false }) });
  trailLog("p1");
  expect(trailSwitch().checked).toBe(true);
  await settle();
  expect(calls("get_project_state")).toContainEqual({ id: "p1" });
  expect(trailSwitch().checked).toBe(false);
});

test("with a project, Trail stays on when the project's state has no setting", async () => {
  localStorage.setItem("trail:log:s1", "false");
  backend({ get_project_state: () => ({}) });
  trailLog("p1");
  await settle();
  expect(trailSwitch().checked).toBe(true);
});

test("with a project, turning Trail off saves false and turning it on clears the setting", async () => {
  backend({ get_project_state: () => ({}) });
  trailLog("p1");
  await settle();
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(false);
  fireEvent.click(trailSwitch());
  expect(trailSwitch().checked).toBe(true);
  expect(calls("save_project_state")).toEqual([
    { id: "p1", state: { "trail:log:s1": false } },
    { id: "p1", state: { "trail:log:s1": null } },
  ]);
  expect(localStorage.getItem("trail:log:s1")).toBeNull();
});

test("with a project, a failed read or save leaves Trail as it was", async () => {
  backend({ get_project_state: fail("no state"), save_project_state: fail("disk full") });
  trailLog("p1");
  await settle();
  expect(trailSwitch().checked).toBe(true);
  fireEvent.click(trailSwitch());
  await settle();
  expect(trailSwitch().checked).toBe(false);
});

test("with a project, a setting that arrives after the log has gone is dropped", async () => {
  const state = later<Record<string, unknown>>();
  backend({ get_project_state: () => state.promise });
  const { unmount } = trailLog("p1");
  unmount();
  state.resolve({ "trail:log:s1": false });
  await settle();
  expect(calls("get_project_state")).toContainEqual({ id: "p1" });
});

// The Assistant's page.
type State = { pane: string | null; transcript: string | null; working: boolean };
function assistant({ session = "s" as string | null, error = null as string | null, terminal = false, state = null as State | null | (() => unknown) } = {}) {
  backend({ assistant_state: typeof state === "function" ? state : () => state, transcript_log: transcriptLog(() => []) });
  const onRetry = vi.fn();
  const onTerminal = vi.fn();
  const page = (terminal: boolean) => <AssistantView session={session} error={error} onRetry={onRetry} terminal={terminal} onTerminal={onTerminal} />;
  const { rerender, unmount } = render(page(terminal));
  return { onRetry, onTerminal, unmount, setTerminal: (t: boolean) => rerender(page(t)) };
}
const box = () => document.querySelector<HTMLTextAreaElement>("textarea[aria-label=\"Message to Meta\"]")!;
const noticeText = () => document.querySelector(".log-send.error, p.log-send")?.textContent;

test("an error starting Meta shows with Try again, which retries", async () => {
  const { onRetry } = assistant({ error: "tmux is missing" });
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("Meta did not start: tmux is missing Try again");
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  expect(onRetry).toHaveBeenCalledTimes(1);
});

test("before its session exists, Meta is starting and nothing is polled", async () => {
  assistant({ session: null });
  await settle();
  expect(screen.getByRole("status").textContent).toBe(" Starting Meta…");
  expect(calls("assistant_state")).toEqual([]);
  expect(calls("transcript_log")).toEqual([]);
  expect(screen.queryByRole("button", { name: "Show terminal" })).toBeNull();
});

test("until its state arrives, Claude Code is starting and the terminal can be shown", async () => {
  const { onTerminal } = assistant({ state: null });
  await settle();
  expect(calls("assistant_state")).toEqual([{}]);
  expect(screen.getByRole("status").textContent).toMatch(/^Claude Code is starting\. If it asks something first/);
  expect(screen.getAllByRole("button", { name: "Show terminal" })).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Show terminal" }));
  expect(onTerminal).toHaveBeenCalledWith(true);
  // No transcript yet: the intro shows in place of the log.
  expect(screen.getByText(/Tell Harness what to do in your own words\./)).toBeTruthy();
});

test("while a choice shows in its terminal, Meta is waiting for an answer there", async () => {
  assistant({ state: { pane: null, transcript: "t1", working: true } });
  await settle();
  expect(screen.getByRole("status").textContent).toMatch(/^Meta is waiting for an answer in its terminal:/);
  expect(screen.getAllByRole("button", { name: "Show terminal" })).toHaveLength(1);
  expect(calls("transcript_log")).toEqual([{ sessionId: "t1", transcript: "t1", pane: null }]);
  // Working, from its state, with no pane to send to.
  expect(screen.getByRole("img", { name: "Working" })).toBeTruthy();
  expect((screen.getByRole("button", { name: "Send" }) as HTMLButtonElement).disabled).toBe(true);
});

test("with a pane, there is no notice and Show terminal is in the bar", async () => {
  const { onTerminal } = assistant({ state: { pane: "%3", transcript: "t1", working: false } });
  await settle();
  expect(noticeText()).toBeUndefined();
  expect(screen.queryByRole("status")).toBeNull();
  const show = screen.getByRole("button", { name: "Show terminal" });
  expect(show.parentElement!.className).toBe("log-bar");
  fireEvent.click(show);
  expect(onTerminal).toHaveBeenCalledWith(true);
  expect(calls("transcript_log")).toEqual([{ sessionId: "t1", transcript: "t1", pane: "%3" }]);
  expect(screen.queryByRole("img", { name: "Working" })).toBeNull();
});

test("a pane that runs in the background has no Show terminal", async () => {
  assistant({ state: { pane: "json:meta", transcript: "t1", working: false } });
  await settle();
  expect(screen.queryByRole("button", { name: "Show terminal" })).toBeNull();
});

test("a failed poll keeps the last state", async () => {
  vi.useFakeTimers();
  try {
    let answer: () => unknown = () => ({ pane: "%3", transcript: "t1", working: false });
    assistant({ state: () => answer() });
    await settle();
    expect(screen.getByRole("button", { name: "Show terminal" })).toBeTruthy();
    answer = fail("gone");
    await act(async () => void vi.advanceTimersByTime(1000));
    expect(calls("assistant_state")).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Show terminal" }).parentElement!.className).toBe("log-bar");
    expect(screen.queryByRole("status")).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

test("Meta's state is polled every second until the page goes", async () => {
  vi.useFakeTimers();
  try {
    const { unmount } = assistant({ state: { pane: "%3", transcript: "t1", working: false } });
    await settle();
    await act(async () => void vi.advanceTimersByTime(2000));
    expect(calls("assistant_state")).toHaveLength(3);
    unmount();
    await act(async () => void vi.advanceTimersByTime(2000));
    expect(calls("assistant_state")).toHaveLength(3);
  } finally {
    vi.useRealTimers();
  }
});

test("a state that arrives after the page has gone is dropped", async () => {
  const state = later();
  const { unmount } = assistant({ state: () => state.promise });
  unmount();
  state.resolve({ pane: "%3", transcript: "t1", working: false });
  await settle();
  expect(calls("transcript_log")).toEqual([]);
});

test("with its terminal shown, the conversation is hidden and Back to conversation returns to it", async () => {
  const { onTerminal, setTerminal } = assistant({ terminal: true, state: { pane: "%3", transcript: "t1", working: false } });
  await settle();
  expect(box().closest("[hidden]")).not.toBeNull();
  expect(document.activeElement).not.toBe(box());
  fireEvent.click(screen.getByRole("button", { name: "Back to conversation" }));
  expect(onTerminal).toHaveBeenCalledWith(false);
  setTerminal(false);
  expect(screen.queryByRole("button", { name: "Back to conversation" })).toBeNull();
  expect(box().closest("[hidden]")).toBeNull();
  expect(document.activeElement).toBe(box());
});

const asking = { time: "2026-12-09T10:00:00Z", questions: [{ question: "Ready?", header: "Next", options: [], multiSelect: false }] };
function lockedLog(asked: unknown) {
  return (
    <LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7", asked: asked as never }} />
  );
}

test("while a question is open the message box and Send are disabled, with the reason on the row, and the draft is kept", async () => {
  backend({ transcript_log: transcriptLog(() => []) });
  const page = render(lockedLog(null));
  await settle();
  const box = screen.getByLabelText("Message to Fix it") as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "my draft" } });
  page.rerender(lockedLog(asking));
  await settle();
  const row = document.querySelector(".log-send-row")!;
  expect(box.disabled).toBe(true);
  expect(screen.getByRole("button", { name: "Send" }).hasAttribute("disabled")).toBe(true);
  expect(row.getAttribute("title")).toBe("Answer or dismiss the question above before you continue.");
  expect(box.placeholder).toBe("Answer or dismiss the question above to continue");
  expect(document.getElementById(box.getAttribute("aria-describedby")!)?.textContent).toBe(row.getAttribute("title"));
  page.rerender(lockedLog(null));
  await settle();
  expect(box.disabled).toBe(false);
  expect(box.value).toBe("my draft");
  expect(row.hasAttribute("title")).toBe(false);
  expect(box.placeholder).toBe("");
  expect(box.getAttribute("aria-describedby")).toBeNull();
  expect(screen.getByRole("button", { name: "Send" }).hasAttribute("disabled")).toBe(false);
  expect(document.activeElement).toBe(box);
});

// The message box takes focus when an agent is shown, on the desktop.
const agentLog = (id: string, over: Record<string, unknown> = {}) => (
  <LogView sessionId={id} transcript={id} agent={{ name: `Agent ${id}`, working: false, pane: "%7", ...over }} />
);
const boxOf = (id: string) => screen.getByLabelText(`Message to Agent ${id}`);

test("showing an agent focuses its message box, and showing another agent focuses that one's", async () => {
  const page = render(agentLog("a"));
  await settle();
  expect(document.activeElement).toBe(boxOf("a"));
  (document.activeElement as HTMLElement).blur();
  page.rerender(agentLog("b"));
  await settle();
  expect(document.activeElement).toBe(boxOf("b"));
});

test("an agent that gets its terminal later gets the focus then", async () => {
  const page = render(agentLog("a", { pane: undefined }));
  await settle();
  page.rerender(agentLog("a"));
  await settle();
  expect(document.activeElement).toBe(boxOf("a"));
});

test("on a phone the message box does not take the focus, so the keyboard stays down", async () => {
  const phone = vi.spyOn(phoneLayout, "matches", "get").mockReturnValue(true);
  render(agentLog("a"));
  await settle();
  expect(document.activeElement).toBe(document.body);
  phone.mockRestore();
});

test("while a question is open the message box is left alone, and the Terminal tab keeps its focus", async () => {
  const page = render(agentLog("a", { asked: asking }));
  await settle();
  expect(document.activeElement).toBe(document.body);
  page.rerender(<LogView sessionId="a" transcript="a" terminal agent={{ name: "Agent a", working: false, pane: "%7" }} />);
  await settle();
  expect(document.activeElement).toBe(document.body);
});

// Following new lines in a conversation's transcript. jsdom lays nothing out: the log's heights are given by hand, and
// its scroll position is kept in a plain field.
const line = (key: string) => ({ key, time: null, kind: "text", text: `line ${key}` });
async function following() {
  let entries: unknown[] = [line("1")];
  backend({ transcript_log: transcriptLog(() => entries) });
  render(<LogView sessionId="c1" transcript="c1" conversation agent={{ name: "Chat", working: false, pane: "%4" }} />);
  const log = screen.getByLabelText("Agent transcript");
  let top = 0;
  let height = 1000;
  let view = 100;
  Object.defineProperty(log, "clientHeight", { configurable: true, get: () => view });
  Object.defineProperty(log, "scrollHeight", { configurable: true, get: () => height });
  Object.defineProperty(log, "scrollTop", { configurable: true, get: () => top, set: (v: number) => void (top = v) });
  await settle();
  // A scroll event at `to`, as the browser reports it after the position changed.
  const scroll = (to: number) => {
    top = to;
    fireEvent.scroll(log);
  };
  // The next poll brings a new line, which makes the log 1000 px taller.
  const more = async () => {
    entries = [...entries, line(String(entries.length + 1))];
    height += 1000;
    await act(async () => void vi.advanceTimersByTime(1000));
  };
  // The log's own height changing, as the message box grows or the log is hidden behind another tab.
  const resize = (to: number) => void (view = to);
  return { log, scroll, more, resize, top: () => top, height: () => height };
}

test("a scroll the page makes on its own, away from the end, does not stop the log following new lines", async () => {
  vi.useFakeTimers();
  try {
    const { scroll, more, top, height } = await following();
    scroll(200);
    await more();
    expect(top()).toBe(height());
  } finally {
    vi.useRealTimers();
  }
});

test("scrolling up with the wheel stops following, and scrolling back to the end follows again", async () => {
  vi.useFakeTimers();
  try {
    const { log, scroll, more, top, height } = await following();
    fireEvent.wheel(log);
    scroll(200);
    await more();
    expect(top()).toBe(200);
    scroll(height() - 100 - 5);
    await more();
    expect(top()).toBe(height());
  } finally {
    vi.useRealTimers();
  }
});

test("a scrolling key scrolls as the user, and another key does not", async () => {
  vi.useFakeTimers();
  try {
    const { log, scroll, more, top, height } = await following();
    fireEvent.keyDown(log, { key: "a" });
    scroll(200);
    await more();
    expect(top()).toBe(height());
    fireEvent.keyDown(log, { key: "PageUp" });
    scroll(300);
    await more();
    expect(top()).toBe(300);
  } finally {
    vi.useRealTimers();
  }
});

test("a finger scrolls as the user, until half a second after it last moved", async () => {
  vi.useFakeTimers();
  try {
    const { log, scroll, more, top, height } = await following();
    fireEvent.touchMove(log);
    await act(async () => void vi.advanceTimersByTime(500));
    scroll(200);
    await more();
    expect(top()).toBe(height());
    fireEvent.touchMove(log);
    scroll(200);
    await more();
    expect(top()).toBe(200);
  } finally {
    vi.useRealTimers();
  }
});

test("dragging the scrollbar scrolls as the user until the button is let go; pressing on a row does not", async () => {
  vi.useFakeTimers();
  try {
    const { log, scroll, more, top, height } = await following();
    fireEvent.pointerDown(log.querySelector(".log-row")!);
    scroll(200);
    await more();
    expect(top()).toBe(height());
    fireEvent.pointerDown(log);
    await act(async () => void vi.advanceTimersByTime(2000));
    scroll(200);
    await more();
    expect(top()).toBe(200);
    scroll(height());
    fireEvent.pointerUp(window);
    scroll(300);
    await more();
    expect(top()).toBe(height());
    fireEvent.pointerDown(log);
    fireEvent.pointerCancel(window);
    scroll(300);
    await more();
    expect(top()).toBe(height());
  } finally {
    vi.useRealTimers();
  }
});

test("a change in the log's size brings a following log to its end, and keeps one scrolled up in place", async () => {
  // Calls each observer's callback by hand, as the browser would when a watched element changes size.
  const observers: (() => void)[] = [];
  const watched: Element[] = [];
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(cb: () => void) {
        observers.push(cb);
      }
      observe(e: Element) {
        watched.push(e);
      }
      disconnect() {}
    },
  );
  vi.useFakeTimers();
  try {
    const { log, scroll, resize, top, height } = await following();
    expect(watched).toEqual(expect.arrayContaining([log, log.firstElementChild]));
    const observe = () => act(() => observers.forEach((cb) => cb()));
    scroll(200);
    observe();
    expect(top()).toBe(height());
    fireEvent.wheel(log);
    scroll(200);
    observe();
    expect(top()).toBe(200);
    // Scrolled up, the log keeps the lines above the field where they were as it shrinks, and stays put as it grows.
    resize(60);
    observe();
    expect(top()).toBe(240);
    resize(100);
    observe();
    expect(top()).toBe(240);
    // Hidden behind another tab, it has no height, and showing it again at the height it had does not move it.
    resize(0);
    observe();
    resize(100);
    observe();
    expect(top()).toBe(240);
  } finally {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
});

test("the log stops listening for the button being let go once it has gone", async () => {
  vi.useFakeTimers();
  try {
    const remove = vi.spyOn(window, "removeEventListener");
    const { log } = await following();
    fireEvent.pointerDown(log);
    cleanup();
    expect(remove.mock.calls.map(([type]) => type)).toEqual(expect.arrayContaining(["pointerup", "pointercancel"]));
    remove.mockRestore();
  } finally {
    vi.useRealTimers();
  }
});

// Paging through a long transcript. jsdom lays nothing out: each row is 50 px tall and the log shows 100 px of them.
const lines = (n: number) => Array.from({ length: n }, (_, i) => line(String(i + 1)));
const rowTexts = () => [...document.querySelectorAll(".log-row")].map((r) => r.textContent);
// `research`: a research agent's log, not a conversation's, whose transcript starts with its question; `view`: the
// log's height.
function paging(over: Record<string, Handler> = {}, { research = false, view = 100 } = {}) {
  let entries: unknown[] = research ? [{ key: "q", time: null, kind: "task", text: "Why?" }, ...lines(69)] : lines(70);
  backend({ transcript_log: transcriptLog(() => entries), ...over });
  const page = (id: string) => <LogView sessionId={id} transcript={id} conversation={!research} agent={{ name: research ? "research-dark-mode" : "Chat", working: false, pane: "%4" }} />;
  const { rerender } = render(page("c1"));
  const log = screen.getByLabelText("Agent transcript");
  let top = 0;
  Object.defineProperty(log, "clientHeight", { configurable: true, get: () => view });
  Object.defineProperty(log, "scrollHeight", { configurable: true, get: () => log.querySelectorAll(".log-row").length * 50 });
  Object.defineProperty(log, "scrollTop", { configurable: true, get: () => top, set: (v: number) => void (top = v) });
  // The user scrolling the log to `to`.
  const scroll = (to: number) => {
    fireEvent.wheel(log);
    top = to;
    fireEvent.scroll(log);
  };
  const write = (more: unknown[]) => void (entries = more);
  return { scroll, write, top: () => top, show: (id: string) => rerender(page(id)) };
}
const pages = () => calls("transcript_log").filter((a) => "before" in (a as object));

test("the log opens on its last 30 messages, and each refresh asks only for the lines after the last read", async () => {
  vi.useFakeTimers();
  try {
    const { write } = paging();
    await settle();
    expect(rowTexts()).toEqual(lines(70).slice(40).map((l) => l.text));
    write(lines(71));
    await act(async () => void vi.advanceTimersByTime(1000));
    expect(calls("transcript_log")).toEqual([{ sessionId: "c1", transcript: "c1", pane: "%4" }, { sessionId: "c1", transcript: "c1", pane: "%4", after: 70 }]);
    expect(rowTexts().slice(-2)).toEqual(["line 70", "line 71"]);
    // A transcript written over is shorter than the last read: the next refresh opens it again.
    write([line("new")]);
    await act(async () => void vi.advanceTimersByTime(1000));
    expect(rowTexts()).toEqual(["line new"]);
  } finally {
    vi.useRealTimers();
  }
});

test("scrolling to the top loads the 30 messages before, keeps the rows shown in place, and stops at the first", async () => {
  const { scroll, top } = paging();
  await settle();
  expect(top()).toBe(30 * 50);
  scroll(0);
  await settle();
  expect(pages()).toEqual([{ sessionId: "c1", transcript: "c1", before: 40 }]);
  expect(rowTexts()).toHaveLength(60);
  expect(rowTexts()[0]).toBe("line 11");
  // The 30 rows put above push the ones shown down by their height.
  expect(top()).toBe(30 * 50);
  scroll(0);
  await settle();
  expect(rowTexts()).toEqual(lines(70).map((l) => l.text));
  scroll(0);
  await settle();
  expect(pages()).toHaveLength(2);
});

test("the top asks for the page before once, while it loads", async () => {
  const answer = later();
  const { scroll } = paging({ transcript_log: (a) => ("before" in a ? answer.promise : logPage(lines(70) as Entry[], undefined, a.after)) });
  await settle();
  scroll(0);
  scroll(0);
  expect(pages()).toHaveLength(1);
  answer.resolve(logPage(lines(70) as Entry[], 40, undefined));
  await settle();
  expect(rowTexts()).toHaveLength(60);
});

test("rows too few to fill the log load the page before them on their own", async () => {
  paging({}, { view: 5000 });
  await settle();
  expect(pages()).toEqual([{ sessionId: "c1", transcript: "c1", before: 40 }, { sessionId: "c1", transcript: "c1", before: 10 }]);
  expect(rowTexts()).toHaveLength(70);
});

test("an earlier page that fails shows why, and one for a log no longer shown is dropped", async () => {
  const answer = later();
  const { scroll, show } = paging({ transcript_log: (a) => ("before" in a ? answer.promise : logPage(lines(70) as Entry[], undefined, a.after)) });
  await settle();
  scroll(0);
  show("c2");
  await settle();
  answer.resolve(logPage(lines(70) as Entry[], 40, undefined));
  await settle();
  expect(rowTexts()).toHaveLength(30);
  backend({ transcript_log: (a) => ("before" in a ? fail("The transcript could not be read.")() : logPage(lines(70) as Entry[], undefined, a.after)) });
  scroll(0);
  await settle();
  expect(screen.getByText("The transcript could not be read.")).toBeTruthy();
});

test("a log that cannot be read shows why, one the Mac cannot reach for keeps quiet, and a failure after the page has gone is dropped", async () => {
  backend({ transcript_log: fail("The transcript could not be read.") });
  const { unmount } = render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7" }} />);
  await settle();
  expect(screen.getByText("The transcript could not be read.")).toBeTruthy();
  unmount();
  backend({ transcript_log: fail(UNREACHABLE) });
  render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7" }} />);
  await settle();
  expect(screen.queryByText(UNREACHABLE)).toBeNull();
  cleanup();
  const answer = later();
  backend({ transcript_log: () => answer.promise });
  render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", working: false, pane: "%7" }} />).unmount();
  answer.reject("The transcript could not be read.");
  await settle();
  expect(screen.queryByText("The transcript could not be read.")).toBeNull();
});

test("a research agent's question is its first row only once the log reaches the transcript's start", async () => {
  const { scroll } = paging({}, { research: true });
  await settle();
  expect(document.querySelector(".log-row .log-text")).not.toBeNull();
  expect(document.querySelectorAll(".log-row .log-message")).toHaveLength(0);
  scroll(0);
  await settle();
  scroll(0);
  await settle();
  expect(document.querySelector(".log-row")!.querySelector(".log-message")).not.toBeNull();
});

test("Escape hides the spinner until a message comes after the stop, also once earlier rows are loaded above", async () => {
  vi.useFakeTimers();
  try {
    let entries: unknown[] = [{ key: "m0", time: null, kind: "message", text: "Start" }, ...lines(40)];
    backend({ transcript_log: transcriptLog(() => entries), interrupt_pane: () => null });
    render(<LogView sessionId="w1" transcript="w1" agent={{ name: "Fix it", working: true, pane: "%7" }} />);
    const log = screen.getByLabelText("Agent transcript");
    Object.defineProperty(log, "clientHeight", { configurable: true, get: () => 100 });
    Object.defineProperty(log, "scrollHeight", { configurable: true, get: () => 5000 });
    let top = 0;
    Object.defineProperty(log, "scrollTop", { configurable: true, get: () => top, set: (v: number) => void (top = v) });
    await settle();
    const spinning = () => screen.queryByRole("img", { name: "Working" }) !== null;
    expect(spinning()).toBe(true);
    fireEvent.keyDown(log, { key: "Escape" });
    await settle();
    expect(calls("interrupt_pane")).toEqual([{ pane: "%7" }]);
    expect(spinning()).toBe(false);
    // The earlier page holds a message, from before the stop.
    top = 0;
    fireEvent.scroll(log);
    await settle();
    expect(rowTexts()[0]).toBe("MessageStart");
    expect(spinning()).toBe(false);
    entries = [...entries, { key: "m1", time: null, kind: "message", text: "Go on" }];
    await act(async () => void vi.advanceTimersByTime(1000));
    expect(spinning()).toBe(true);
  } finally {
    vi.useRealTimers();
  }
});

test("Escape on an empty log hides the spinner, and a stop that fails shows it again", async () => {
  backend({ interrupt_pane: fail("No such pane.") });
  render(<LogView sessionId="w1" transcript="w1" agent={{ name: "Fix it", working: true, pane: "%7" }} />);
  await settle();
  fireEvent.keyDown(screen.getByLabelText("Agent transcript"), { key: "Escape" });
  await settle();
  expect(screen.getByText("Not stopped: No such pane.")).toBeTruthy();
  expect(screen.getByRole("img", { name: "Working" })).toBeTruthy();
});
