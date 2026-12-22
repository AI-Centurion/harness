import { fireEvent } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { openTerminal, proposeDimensions, callsOf, typed } from "./terminal.helpers";

const NEW_LINE = "\x1b\x1b[1;5F\r"; // ESC CR, with the Ctrl+End every Enter gets

test("Shift+Enter types a new line for Claude Code, once per press", async () => {
  const t = await openTerminal();
  const key = { key: "Enter", keyCode: 13, shiftKey: true };
  expect(t.keyHandler(new KeyboardEvent("keydown", key))).toBe(false);
  expect(t.keyHandler(new KeyboardEvent("keypress", key))).toBe(false);
  expect(t.keyHandler(new KeyboardEvent("keyup", key))).toBe(false);
  expect(typed()).toEqual([NEW_LINE]);
});

test.each([
  ["Enter", { key: "Enter" }],
  ["Shift+A", { key: "A", shiftKey: true }],
  ["Ctrl+Shift+Enter", { key: "Enter", shiftKey: true, ctrlKey: true }],
  ["Alt+Shift+Enter", { key: "Enter", shiftKey: true, altKey: true }],
  ["Cmd+Shift+Enter", { key: "Enter", shiftKey: true, metaKey: true }],
  ["Shift+Enter while composing", { key: "Enter", shiftKey: true, isComposing: true }],
])("%s stays xterm's", async (_name, key) => {
  const t = await openTerminal();
  expect(t.keyHandler(new KeyboardEvent("keydown", key))).toBe(true);
  expect(typed()).toEqual([]);
});

const touch = (type: string, ...points: [x: number, y: number][]) =>
  Object.assign(new Event(type, { bubbles: true, cancelable: true }), { touches: points.map(([clientX, clientY]) => ({ clientX, clientY })) });

// A terminal with rows 20 pixels high, and the wheel events it gets.
async function openTouchTerminal() {
  const t = await openTerminal();
  Object.defineProperty(t.host, "clientHeight", { value: 20 * t.term.rows });
  const wheels: Partial<WheelEvent>[] = [];
  t.term.element!.addEventListener("wheel", ({ deltaY, deltaMode, clientX, clientY }) => wheels.push({ deltaY, deltaMode, clientX, clientY }));
  return { ...t, wheels };
}

test("dragging a finger scrolls a line per row, the way the finger moves", async () => {
  const t = await openTouchTerminal();
  fireEvent(t.host, touch("touchstart", [5, 100]));
  const move = touch("touchmove", [6, 145]);
  fireEvent(t.host, move);
  expect(move.defaultPrevented).toBe(true);
  const back = { deltaY: -1, deltaMode: 1, clientX: 6, clientY: 145 };
  expect(t.wheels).toEqual([back, back]);
  t.wheels.length = 0;
  // Five pixels of the last move are left over, so 25 the other way are one row, counted from 140.
  fireEvent(t.host, touch("touchmove", [6, 121]));
  expect(t.wheels).toEqual([]);
  fireEvent(t.host, touch("touchmove", [6, 120]));
  expect(t.wheels).toEqual([{ deltaY: 1, deltaMode: 1, clientX: 6, clientY: 120 }]);
});

test("a move whose start was not seen counts from the top of the page", async () => {
  const t = await openTouchTerminal();
  fireEvent(t.host, touch("touchmove", [5, 20]));
  expect(t.wheels).toHaveLength(1);
});

test("two fingers do not scroll the terminal, and stay the page's", async () => {
  const t = await openTouchTerminal();
  fireEvent(t.host, touch("touchstart", [5, 100]));
  const move = touch("touchmove", [5, 300], [50, 300]);
  fireEvent(t.host, move);
  expect(move.defaultPrevented).toBe(false);
  expect(t.wheels).toEqual([]);
});

test("a touch never waits for the terminal: its start is listened to passively", async () => {
  const listen = vi.spyOn(HTMLElement.prototype, "addEventListener");
  const t = await openTerminal();
  const options = listen.mock.calls.filter((_, i) => listen.mock.contexts[i] === t.host).filter(([type]) => type === "touchstart").map((c) => c[2]);
  listen.mockRestore();
  expect(options).toMatchObject([{ passive: true }]);
});

test("a closed terminal no longer listens for touches or size changes, and is disposed", async () => {
  const disconnect = vi.spyOn(ResizeObserver.prototype, "disconnect");
  const t = await openTouchTerminal();
  const dispose = vi.spyOn(t.term, "dispose");
  t.unmount();
  expect(disconnect).toHaveBeenCalledOnce();
  expect(dispose).toHaveBeenCalledOnce();
  const move = touch("touchmove", [5, 300]);
  fireEvent(t.host, move);
  expect(move.defaultPrevented).toBe(false);
  disconnect.mockRestore();
});

test("the terminal takes the size that fits its box, and tells the back end", async () => {
  const observe = vi.spyOn(ResizeObserver.prototype, "observe");
  const RealObserver = globalThis.ResizeObserver;
  let resized = () => {};
  globalThis.ResizeObserver = class extends RealObserver {
    constructor(callback: ResizeObserverCallback) {
      super(callback);
      resized = () => callback([], this);
    }
  };
  const t = await openTerminal();
  globalThis.ResizeObserver = RealObserver;
  expect(observe.mock.calls).toEqual([[t.host]]);
  observe.mockRestore();
  let width = 0;
  Object.defineProperty(t.host, "offsetWidth", { get: () => width });
  proposeDimensions.mockReturnValue({ rows: 30, cols: 100 });
  resized(); // hidden: no width
  expect(callsOf("resize_terminal")).toEqual([]);
  width = 1;
  resized();
  expect([t.term.rows, t.term.cols]).toEqual([30, 100]);
  expect(callsOf("resize_terminal")).toEqual([{ id: expect.any(String), rows: 30, cols: 100 }]);
  proposeDimensions.mockReturnValue(undefined);
  resized(); // not measured yet
  expect([t.term.rows, t.term.cols]).toEqual([30, 100]);
});
