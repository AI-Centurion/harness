import { act, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { AssistantView } from "../log";
import { transcriptLog, backend, calls, fail, later, settle, State, box } from "./log.helpers";

function assistant({ session = "s" as string | null, error = null as string | null, terminal = false, state = null as State | null | (() => unknown) } = {}) {
  backend({ assistant_state: typeof state === "function" ? state : () => state, transcript_log: transcriptLog(() => []) });
  const onRetry = vi.fn();
  const onTerminal = vi.fn();
  const page = (terminal: boolean) => <AssistantView session={session} error={error} onRetry={onRetry} terminal={terminal} onTerminal={onTerminal} />;
  const { rerender, unmount } = render(page(terminal));
  return { onRetry, onTerminal, unmount, setTerminal: (t: boolean) => rerender(page(t)) };
}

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
