import { afterEach, beforeEach, expect, test, vi } from "vitest";

const KEY = "harness-connection-log";

// A fresh module for each test: the log, whether it is on and its listeners are module state.
async function load() {
  vi.resetModules();
  return import("./connlog");
}

beforeEach(() => {
  localStorage.clear();
  vi.stubGlobal("matchMedia", () => ({ matches: false }));
  vi.spyOn(Date, "now").mockReturnValue(1_000);
  vi.spyOn(performance, "now").mockReturnValue(41.6);
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

test("nothing is recorded or saved before the log starts", async () => {
  const log = await load();
  const heard = vi.fn();
  log.connectionLog.subscribe(heard);
  log.record("check failed", "timeout");
  expect(log.connectionLog.entries()).toEqual([]);
  expect(localStorage.getItem(KEY)).toBeNull();
  expect(heard).not.toHaveBeenCalled();
});

test("an entry is kept with its time, its uptime rounded and what came with it, saved, and told to listeners", async () => {
  const log = await load();
  log.startLog();
  const heard = vi.fn();
  log.connectionLog.subscribe(heard);
  log.record("check failed", "timeout", { fail: "timeout", since: 500 });
  log.record("reload");
  const [, failed, reload] = log.connectionLog.entries();
  expect(failed).toEqual({ at: 1_000, up: 42, kind: "check failed", text: "timeout", fail: "timeout", since: 500 });
  expect(reload).toEqual({ at: 1_000, up: 42, kind: "reload", text: "" });
  expect(JSON.parse(localStorage.getItem(KEY)!)).toEqual(log.connectionLog.entries());
  expect(heard).toHaveBeenCalledTimes(2);
});

test("only the last 200 entries are kept", async () => {
  const log = await load();
  log.startLog();
  for (let i = 0; i < 205; i++) log.record("n", String(i));
  const entries = log.connectionLog.entries();
  expect(entries).toHaveLength(200);
  expect(entries[0].text).toBe("5");
  expect(entries[199].text).toBe("204");
});

test("past 64 KiB of text the oldest tenth is dropped, again until it fits, keeping at least one entry", async () => {
  const log = await load();
  log.startLog();
  const k = "x".repeat(1_000);
  let n = 0;
  // Grows until a record drops entries: the one before still fitted.
  while (log.connectionLog.entries().length === n + 1) log.record("n", `${n++} ${k}`);
  const kept = log.connectionLog.entries();
  // The page load and n - 1 entries fitted; the nth made n + 1 entries, too many.
  expect(n).toBe(63);
  expect(kept).toHaveLength(57);
  expect(kept.at(-1)?.text).toBe(`${n - 1} ${k}`);
  expect(kept[0].text).toBe(`6 ${k}`);
  expect(JSON.stringify(kept).length).toBeLessThanOrEqual(64 * 1024);
  expect(localStorage.getItem(KEY)).toBe(JSON.stringify(kept));
  // An entry of 20 kB needs three drops of a tenth each.
  const left = kept.length;
  expect(left).toBe(57);
  log.record("n", "z".repeat(20_000));
  const drops = (count: number, times: number): number => (times ? drops(count - Math.ceil(count / 10), times - 1) : count);
  expect(log.connectionLog.entries()).toHaveLength(drops(left + 1, 3));
  expect(log.connectionLog.entries().at(-1)?.text).toBe("z".repeat(20_000));
  log.record("big", "y".repeat(70 * 1024));
  expect(log.connectionLog.entries().map((e) => e.kind)).toEqual(["big"]);
});

test("a full localStorage keeps the entry in memory and still tells the listeners", async () => {
  const log = await load();
  log.startLog();
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new DOMException("full", "QuotaExceededError");
  });
  const heard = vi.fn();
  log.connectionLog.subscribe(heard);
  log.record("reload");
  expect(log.connectionLog.entries().at(-1)?.kind).toBe("reload");
  expect(heard).toHaveBeenCalledOnce();
});


test("a log of exactly 64 KiB of text is kept whole", async () => {
  const log = await load();
  log.startLog();
  const entry = (text: string) => ({ at: 1_000, up: 42, kind: "n", text });
  const room = 64 * 1024 - JSON.stringify([...log.connectionLog.entries(), entry("")]).length;
  log.record("n", "x".repeat(room));
  expect(JSON.stringify(log.connectionLog.entries()).length).toBe(64 * 1024);
  expect(log.connectionLog.entries()).toHaveLength(2);
  log.record("n");
  expect(log.connectionLog.entries().map((e) => e.text.length)).toEqual([room, 0]);
});
