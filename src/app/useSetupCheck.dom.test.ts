// The first-start setup check: no page when everything is found at once, a retry 2 seconds after each answer or error,
// the lock and its end, and the timer stopped on unmount. AppSetup.test.tsx covers the page itself.
import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { type SetupCheck } from "../util";
import { useSetupCheck } from "./useSetupCheck";

const check = (...found: boolean[]): SetupCheck => ({ items: found.map((f, i) => ({ name: `tool ${i}`, found: f })), restart: false });

// The answers to `setup_check`, in order; an Error is a failed check. The last one repeats.
let answers: (SetupCheck | Error)[];
beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd !== "setup_check") return undefined;
    const next = answers.length > 1 ? answers.shift()! : answers[0];
    if (next instanceof Error) throw next;
    return next;
  });
});
afterEach(() => vi.useRealTimers());

const checks = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "setup_check").length;

function setup(selectedId: string | null = null) {
  const setSettingsOpen = vi.fn();
  const hook = renderHook(({ id }) => useSetupCheck({ selectedId: id, setSettingsOpen }), { initialProps: { id: selectedId } });
  return { ...hook, setSettingsOpen };
}

test("with everything found at the first check, there is no setup page and no second check", async () => {
  answers = [check(true, true)];
  const { result } = setup();
  await act(async () => {});
  expect(result.current.setup).toBeNull();
  expect(result.current.setupLocked).toBe(false);
  await act(async () => vi.advanceTimersByTime(10_000));
  expect(checks()).toBe(1);
});

test("while something is missing the window is locked, Settings close, and it checks again 2 seconds after each answer", async () => {
  answers = [check(true, false), check(true, false), check(true, true)];
  const { result, setSettingsOpen } = setup();
  await act(async () => {});
  expect(result.current.setup).toEqual({ check: check(true, false), done: false });
  expect(result.current.setupLocked).toBe(true);
  expect(setSettingsOpen).toHaveBeenCalledWith(false);
  await act(async () => vi.advanceTimersByTime(1999));
  expect(checks()).toBe(1);
  await act(async () => vi.advanceTimersByTime(1));
  expect(checks()).toBe(2);
  await act(async () => vi.advanceTimersByTime(2000));
  expect(checks()).toBe(3);
  // All found now: the page stays, locked, until its last step, and checks stop.
  expect(result.current.setup).toEqual({ check: check(true, true), done: false });
  expect(result.current.setupLocked).toBe(true);
  await act(async () => vi.advanceTimersByTime(10_000));
  expect(checks()).toBe(3);
});

test("a failed check is tried again 2 seconds later", async () => {
  answers = [new Error("down"), check(false)];
  const { result } = setup();
  await act(async () => {});
  expect(result.current.setup).toBeNull();
  await act(async () => vi.advanceTimersByTime(2000));
  expect(checks()).toBe(2);
  expect(result.current.setupLocked).toBe(true);
});

test("ending setup unlocks the window and tells the back end; the message goes when the selection changes", async () => {
  answers = [check(false), check(true)];
  const { result, rerender } = setup();
  await act(async () => {});
  await act(async () => vi.advanceTimersByTime(2000));
  act(() => result.current.endSetup());
  expect(invoke).toHaveBeenCalledWith("end_setup");
  expect(result.current.setup).toEqual({ check: check(true), done: true });
  expect(result.current.setupLocked).toBe(false);
  rerender({ id: "p1" });
  expect(result.current.setup).toBeNull();
});

test("a selection change leaves a setup still running alone", async () => {
  answers = [check(false)];
  const { result, rerender } = setup();
  await act(async () => {});
  rerender({ id: "p1" });
  expect(result.current.setupLocked).toBe(true);
});

test("unmounting stops the checks", async () => {
  answers = [check(false)];
  const { unmount } = setup();
  await act(async () => {});
  unmount();
  await act(async () => vi.advanceTimersByTime(10_000));
  expect(checks()).toBe(1);
});

test("on the phone there is no check", async () => {
  answers = [check(false)];
  vi.resetModules();
  vi.doMock("../transport", async (original) => ({ ...(await original<typeof import("../transport")>()), isRemote: true }));
  const { useSetupCheck: onPhone } = await import("./useSetupCheck");
  const { result } = renderHook(() => onPhone({ selectedId: null, setSettingsOpen: vi.fn() }));
  await act(async () => vi.advanceTimersByTime(10_000));
  expect(checks()).toBe(0);
  expect(result.current.setup).toBeNull();
  vi.doUnmock("../transport");
});
