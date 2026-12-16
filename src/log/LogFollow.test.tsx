import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { LogView } from "../log";
import { transcriptLog, backend, settle, line } from "./log.helpers";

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
