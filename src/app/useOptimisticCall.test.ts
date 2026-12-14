// The shared helper that shows a command's expected change at once: the change on top of the loaded data, the busy
// keys, a double call, an error that rolls the change back, and the load that replaces it.
import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { useOptimisticCall } from "./useOptimisticCall";

// A promise the test settles by hand, for what shows while a command is still running.
function later() {
  let resolve!: (v: unknown) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

let pending: ReturnType<typeof later>;
beforeEach(() => {
  pending = later();
  vi.mocked(invoke).mockImplementation(() => pending.promise as never);
});

const add = (n: number) => (data: number[]) => [...data, n];

function setup(loaded: number[] = [1]) {
  const opts = { onSuccess: vi.fn(), onError: vi.fn(), reload: vi.fn() };
  const hook = renderHook(({ data }) => useOptimisticCall(data, opts), { initialProps: { data: loaded } });
  return { ...hook, ...opts };
}

test("with no command run, the loaded data shows and nothing is busy", () => {
  const { result } = setup();
  expect(result.current.shown).toEqual([1]);
  expect(result.current.busy.size).toBe(0);
});

test("the expected change shows at once and its key is busy until the command ends", async () => {
  const { result, onSuccess, onError, reload } = setup();
  let ok!: Promise<boolean>;
  act(() => void (ok = result.current.run({ cmd: "do", args: { id: 2 }, key: "2", expect: add(2) })));
  expect(invoke).toHaveBeenCalledWith("do", { id: 2 });
  expect(result.current.shown).toEqual([1, 2]);
  expect([...result.current.busy]).toEqual([["2", "do"]]);
  expect(reload).not.toHaveBeenCalled();
  await act(async () => pending.resolve(undefined));
  expect(await ok).toBe(true);
  expect(onSuccess).toHaveBeenCalledTimes(1);
  expect(onError).not.toHaveBeenCalled();
  expect(reload).toHaveBeenCalledTimes(1);
  expect(result.current.busy.size).toBe(0);
  // Kept until a load shows it.
  expect(result.current.shown).toEqual([1, 2]);
});

test("a load that started before the command ended keeps the change; the next one replaces it", async () => {
  const { result, rerender } = setup();
  const before = result.current.loadStarted();
  act(() => void result.current.run({ cmd: "do", args: {}, key: "k", expect: add(2) }));
  // Lands while the command runs: the change stays.
  act(() => (rerender({ data: [1] }), result.current.loadLanded(before)));
  expect(result.current.shown).toEqual([1, 2]);
  await act(async () => pending.resolve(undefined));
  act(() => result.current.loadLanded(before));
  expect(result.current.shown).toEqual([1, 2]);
  const after = result.current.loadStarted();
  act(() => (rerender({ data: [1, 2, 3] }), result.current.loadLanded(after)));
  expect(result.current.shown).toEqual([1, 2, 3]);
});

test("a command that fails drops its change, reports the message and returns false", async () => {
  const { result, onSuccess, onError, reload } = setup();
  let ok!: Promise<boolean>;
  act(() => void (ok = result.current.run({ cmd: "do", args: {}, key: "k", expect: add(2) })));
  expect(result.current.shown).toEqual([1, 2]);
  await act(async () => pending.reject("No such item"));
  expect(await ok).toBe(false);
  expect(result.current.shown).toEqual([1]);
  expect(onError).toHaveBeenCalledWith("No such item");
  expect(onSuccess).not.toHaveBeenCalled();
  expect(reload).toHaveBeenCalledTimes(1);
  expect(result.current.busy.size).toBe(0);
});

test("a command's own onError gets its error in place of the hook's", async () => {
  const { result, onError } = setup();
  const own = vi.fn();
  let ok!: Promise<boolean>;
  act(() => void (ok = result.current.run({ cmd: "do", args: {}, key: "k", expect: add(2), onError: own })));
  await act(async () => pending.reject("Refused"));
  expect(await ok).toBe(false);
  expect(own).toHaveBeenCalledWith("Refused");
  expect(onError).not.toHaveBeenCalled();
  expect(result.current.shown).toEqual([1]);
});

test("a second command on a busy key does nothing; another key runs", async () => {
  const { result } = setup();
  act(() => void result.current.run({ cmd: "do", args: {}, key: "k", expect: add(2) }));
  let again!: Promise<boolean>;
  act(() => void (again = result.current.run({ cmd: "do", args: {}, key: "k", expect: add(3) })));
  expect(await again).toBe(false);
  expect(invoke).toHaveBeenCalledTimes(1);
  expect(result.current.shown).toEqual([1, 2]);
  act(() => void result.current.run({ cmd: "other", args: {}, key: "j" }));
  expect(invoke).toHaveBeenCalledTimes(2);
  expect([...result.current.busy]).toEqual([["k", "do"], ["j", "other"]]);
  // With no expected change, the data stays as loaded.
  expect(result.current.shown).toEqual([1, 2]);
  await act(async () => pending.resolve(undefined));
  expect(result.current.busy.size).toBe(0);
});
