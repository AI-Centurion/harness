import { expect, test, vi } from "vitest";
import { plainCron, subscribeTimers, type Timer, timerName, timersChanged, timersVersion } from "./timers";

test("plainCron says a cron string in words, and null for one it cannot read", () => {
  expect(plainCron("0 * * * *")).toBe("Every hour");
  expect(plainCron("* * * * *")).toBe("Every minute");
  expect(plainCron("hourly")).toBeNull();
});

test("a timer is named by its prompt's first line, marked when paused", () => {
  const t = { prompt: "  Check the logs\nthen the database", paused: false } as Timer;
  expect(timerName(t)).toBe("Check the logs");
  expect(timerName({ ...t, paused: true })).toBe("Check the logs (paused)");
});

test("timersChanged tells each listener and bumps the version", () => {
  const heard = vi.fn();
  const stop = subscribeTimers(heard);
  const before = timersVersion();
  timersChanged();
  expect(timersVersion()).toBe(before + 1);
  stop();
  timersChanged();
  expect(heard).toHaveBeenCalledTimes(1);
});
