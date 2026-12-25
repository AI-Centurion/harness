// The chime on a new red count: once for a new red item, twice when a project becomes blocked, never on open, on
// removal or for anything blue. And the knock on a new chat key.
import { renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { chimeKey, playChime, resetChimesForTest, setChimesOn, startQuietForTest, useChimes, useKnock } from "./useChimes";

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
    return { gain: { setValueAtTime: vi.fn(), linearRampToValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() }, connect: (n: unknown) => n };
  }
  createOscillator() {
    const osc = {
      type: "",
      frequency: { value: 0, setValueAtTime: (hz: number) => (osc.frequency.value = hz), exponentialRampToValueAtTime: vi.fn() },
      connect: (n: unknown) => n,
      start: (at: number) => started.push(osc.frequency.value, at),
      stop: vi.fn(),
    };
    return osc;
  }
}

beforeEach(() => {
  resetChimesForTest();
  setChimesOn(true);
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

test("a red key that drops out for one render and comes back plays nothing", async () => {
  const { rerender } = setup(["a"]);
  rerender({ red: [], blocked: [] });
  rerender({ red: ["a"], blocked: [] });
  await flush();
  expect(started).toEqual([]);
});

test("a project blocked again after it was unblocked plays nothing", async () => {
  const { rerender } = setup([], ["p"]);
  rerender({ red: [], blocked: [] });
  rerender({ red: [], blocked: ["p"] });
  await flush();
  expect(started).toEqual([]);
});

test("a key first seen after the first render still plays once, and not again when it comes back", async () => {
  const { rerender } = setup();
  rerender({ red: ["a"], blocked: [] });
  rerender({ red: [], blocked: [] });
  rerender({ red: ["a"], blocked: [] });
  await flush();
  expect(tones()).toEqual([880]);
});

test("a pull request whose fields change but whose number stays the same plays nothing", async () => {
  const before = { session: "project", pr: 7, cwd: "/repo" };
  const after = { ...before, label: "checks passed", from: "sweep" };
  const { rerender } = setup([chimeKey("p", before)]);
  rerender({ red: [chimeKey("p", after)], blocked: [] });
  await flush();
  expect(started).toEqual([]);
});

test("chimeKey tells items, pull requests and sessions apart, and projects too", () => {
  const keys = [
    chimeKey("p", 7),
    chimeKey("p", { session: "project", pr: 7, cwd: "/repo" }),
    chimeKey("p", { session: "project", pr: 7, cwd: "/other" }),
    chimeKey("p", { session: "7" }),
    chimeKey("q", 7),
  ];
  expect(new Set(keys).size).toBe(keys.length);
});

test("with chimes switched off, a new red key plays nothing", async () => {
  setChimesOn(false);
  const { rerender } = setup();
  rerender({ red: ["a"], blocked: ["p"] });
  await flush();
  expect(started).toEqual([]);
  expect(resume).not.toHaveBeenCalled();
});

describe("cooldown", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());
  const settle = () => vi.advanceTimersByTimeAsync(0);
  const elapse = (ms: number) => vi.advanceTimersByTimeAsync(ms);

  test("the first new thing chimes at once", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    await settle();
    expect(tones()).toEqual([880]);
  });

  test("new things inside 10 s are silent until 10 s, then play one chime", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    await settle();
    rerender({ red: ["a", "b"], blocked: [] });
    rerender({ red: ["a", "b", "c"], blocked: [] });
    await elapse(9_000);
    expect(tones()).toEqual([880]);
    await elapse(1_000);
    expect(tones()).toEqual([880, 880]);
  });

  test("the batch is two-tone when any held thing was a project becoming blocked", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    await settle();
    rerender({ red: ["a"], blocked: ["p"] });
    rerender({ red: ["a", "b"], blocked: ["p"] });
    await elapse(10_000);
    expect(tones()).toEqual([880, 880, 1175]);
  });

  test("a second cooldown follows the batched chime", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    rerender({ red: ["a", "b"], blocked: [] });
    await elapse(10_000);
    rerender({ red: ["a", "b", "c"], blocked: [] });
    await elapse(9_999);
    expect(tones()).toHaveLength(2);
    await elapse(1);
    expect(tones()).toHaveLength(3);
  });

  test("a cooldown with nothing new lapses silently, and the next new thing chimes at once", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    await elapse(10_000);
    expect(tones()).toHaveLength(1);
    rerender({ red: ["a", "b"], blocked: [] });
    await settle();
    expect(tones()).toHaveLength(2);
  });

  test("with the switch off nothing plays and nothing is held", async () => {
    setChimesOn(false);
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    setChimesOn(true);
    await elapse(10_000);
    expect(started).toEqual([]);
    rerender({ red: ["a", "b"], blocked: [] });
    await settle();
    expect(tones()).toEqual([880]);
  });

  test("turning the switch off during a cooldown drops the held chime", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    await settle();
    rerender({ red: ["a", "b"], blocked: [] });
    setChimesOn(false);
    setChimesOn(true);
    await elapse(10_000);
    expect(tones()).toEqual([880]);
  });

  test("a held chime is not played if the switch is off when the cooldown ends", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    rerender({ red: ["a", "b"], blocked: [] });
    setChimesOn(false);
    await elapse(10_000);
    expect(tones()).toEqual([880]);
  });
});

describe("knock", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());
  const KNOCK = [480, 1500];
  const elapse = (ms: number) => vi.advanceTimersByTimeAsync(ms);
  const chat = (keys: string[]) => renderHook(({ keys }) => useKnock(keys), { initialProps: { keys } });

  test("a new chat key knocks once, both parts together, and the first render and a key that comes back do not", async () => {
    const { rerender } = chat(["a"]);
    await elapse(0);
    expect(started).toEqual([]);
    rerender({ keys: ["a", "b"] });
    await elapse(0);
    expect(tones()).toEqual(KNOCK);
    expect(started[1]).toBe(started[3]);
    rerender({ keys: ["a"] });
    rerender({ keys: ["a", "b"] });
    await elapse(10_000);
    expect(tones()).toEqual(KNOCK);
  });

  test("new chat keys inside 10 s are held and knock once", async () => {
    const { rerender } = chat([]);
    rerender({ keys: ["a"] });
    rerender({ keys: ["a", "b"] });
    rerender({ keys: ["a", "b", "c"] });
    await elapse(9_999);
    expect(tones()).toEqual(KNOCK);
    await elapse(1);
    expect(tones()).toEqual([...KNOCK, ...KNOCK]);
  });

  test("a chime's cooldown does not hold back a knock", async () => {
    const red = setup();
    const { rerender } = chat([]);
    red.rerender({ red: ["a"], blocked: [] });
    await elapse(0);
    rerender({ keys: ["a"] });
    await elapse(0);
    expect(tones()).toEqual([880, ...KNOCK]);
  });

  test("the switch off silences the knock and drops a held one", async () => {
    const { rerender } = chat([]);
    rerender({ keys: ["a"] });
    await elapse(0);
    rerender({ keys: ["a", "b"] });
    setChimesOn(false);
    rerender({ keys: ["a", "b", "c"] });
    setChimesOn(true);
    await elapse(10_000);
    expect(tones()).toEqual(KNOCK);
  });
});

describe("quiet start", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    startQuietForTest();
  });
  afterEach(() => vi.useRealTimers());
  const elapse = (ms: number) => vi.advanceTimersByTimeAsync(ms);

  test("a red key that appears before 15 s is silent", async () => {
    const { rerender } = setup();
    await elapse(14_000);
    rerender({ red: ["a"], blocked: ["p"] });
    await elapse(0);
    expect(started).toEqual([]);
  });

  test("the same key is still silent after 15 s", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    await elapse(16_000);
    rerender({ red: [], blocked: [] });
    rerender({ red: ["a"], blocked: [] });
    await elapse(0);
    expect(started).toEqual([]);
  });

  test("a key that first appears after 15 s chimes", async () => {
    const { rerender } = setup();
    rerender({ red: ["a"], blocked: [] });
    await elapse(15_000);
    rerender({ red: ["a", "b"], blocked: [] });
    await elapse(0);
    expect(tones()).toEqual([880]);
  });
});

test("playChime with the switch off plays nothing", async () => {
  setChimesOn(false);
  await playChime(2);
  expect(started).toEqual([]);
});
