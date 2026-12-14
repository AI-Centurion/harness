// The chime on a new red count: once for a new red item, twice when a project becomes blocked, never on open, on
// removal or for anything blue.
import { renderHook } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { playChime, useChimes } from "./useChimes";

const started: number[] = [];
const resume = vi.fn(() => Promise.resolve());
let fail = false;

class FakeContext {
  currentTime = 1;
  destination = {};
  constructor() {
    if (fail) throw new Error("no audio");
  }
  resume = resume;
  createGain() {
    return { gain: { setValueAtTime: vi.fn(), linearRampToValueAtTime: vi.fn() }, connect: (n: unknown) => n };
  }
  createOscillator() {
    const osc = {
      type: "",
      frequency: { value: 0 },
      connect: (n: unknown) => n,
      start: (at: number) => started.push(osc.frequency.value, at),
      stop: vi.fn(),
    };
    return osc;
  }
}

beforeEach(() => {
  started.length = 0;
  resume.mockClear();
  vi.stubGlobal("AudioContext", FakeContext);
});

const tones = () => started.filter((_, i) => i % 2 === 0);
const flush = () => new Promise((r) => setTimeout(r, 0));

function setup(red: string[] = [], blocked: string[] = []) {
  return renderHook(({ red, blocked }) => useChimes(red, blocked), { initialProps: { red, blocked } });
}

test("the first render plays nothing, even with red items", async () => {
  setup(["a"], ["p"]);
  await flush();
  expect(started).toEqual([]);
});

test("a new red key plays one tone", async () => {
  const { rerender } = setup(["a"]);
  rerender({ red: ["a", "b"], blocked: [] });
  await flush();
  expect(tones()).toEqual([880]);
});

test("a project becoming blocked plays two tones", async () => {
  const { rerender } = setup(["a"]);
  rerender({ red: ["a"], blocked: ["p"] });
  await flush();
  expect(tones()).toEqual([880, 1175]);
  expect(started[3] - started[1]).toBeCloseTo(0.18);
});

test("a change that is both red and blocked plays only the double chime", async () => {
  const { rerender } = setup();
  rerender({ red: ["a"], blocked: ["p"] });
  await flush();
  expect(tones()).toEqual([880, 1175]);
});

test("a key leaving the set plays nothing", async () => {
  const { rerender } = setup(["a", "b"], ["p"]);
  rerender({ red: ["a"], blocked: [] });
  await flush();
  expect(started).toEqual([]);
});

test("a project that stays blocked plays nothing again", async () => {
  const { rerender } = setup(["a"], ["p"]);
  rerender({ red: ["a"], blocked: ["p"] });
  await flush();
  expect(started).toEqual([]);
});

test("a blue-only change, which leaves the red and blocked sets as they were, plays nothing", async () => {
  const { rerender } = setup(["a"]);
  rerender({ red: ["a"], blocked: [] });
  await flush();
  expect(started).toEqual([]);
});

test("a context that cannot be made is silent", async () => {
  vi.resetModules();
  fail = true;
  const fresh = await import("./useChimes");
  await expect(fresh.playChime(1)).resolves.toBeUndefined();
  fail = false;
  expect(started).toEqual([]);
});

test("playChime resumes the shared context before playing", async () => {
  await playChime(1);
  expect(resume).toHaveBeenCalled();
});
