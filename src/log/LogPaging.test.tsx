import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { type Entry, LogView } from "../log";
import { logPage } from "../mock/ipc";
import { UNREACHABLE } from "../transport";
import { Handler, transcriptLog, backend, calls, fail, later, settle, line, lines } from "./log.helpers";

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
