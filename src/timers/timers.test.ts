import { expect, test, vi } from "vitest";
import { answerLine, needsAttention, plainCron, subscribeTimers, type Timer, timerName, type TimerRun, timersChanged, timersVersion } from "./timers";

test("plainCron says a cron string in words, and null for one it cannot read", () => {
  expect(plainCron("0 * * * *")).toBe("Every hour");
  expect(plainCron("* * * * *")).toBe("Every minute");
  expect(plainCron("hourly")).toBeNull();
});

test("a timer is named by its prompt's first sentence or clause, at most six words, marked when paused", () => {
  const t = { prompt: "  Check the logs\nthen the database", paused: false } as Timer;
  expect(timerName(t)).toBe("Check the logs");
  expect(timerName({ ...t, paused: true })).toBe("Check the logs (paused)");
  expect(timerName({ ...t, prompt: "Hourly CRM health check. Read-only: run only cpln logs" })).toBe("Hourly CRM health check");
  expect(timerName({ ...t, prompt: "Read-only: run only cpln" })).toBe("Read-only");
  expect(timerName({ ...t, prompt: "Look at api.example.com; then stop" })).toBe("Look at api.example.com");
  expect(timerName({ ...t, prompt: "Look for slow queries from the night's batch jobs" })).toBe("Look for slow queries from the…");
});

test("a run needs attention when its answer starts with the marker or a finding became a ticket", () => {
  const run: TimerRun = { id: 1, started: "", queue_item: null, answer: "no issues", findings: [], seen: false };
  expect(needsAttention(run)).toBe(false);
  expect(needsAttention({ ...run, answer: null })).toBe(false);
  expect(needsAttention({ ...run, answer: "\nNEEDS ATTENTION\n1. Disk" })).toBe(true);
  expect(needsAttention({ ...run, findings: [{ id: 1, run: 1, text: "x", created: "", ticket: null }] })).toBe(false);
  expect(needsAttention({ ...run, findings: [{ id: 1, run: 1, text: "x", created: "", ticket: 7 }] })).toBe(true);
});

test("a run's answer line is its first line with words, past the attention marker", () => {
  expect(answerLine("\n  11:00 no issues\nmore")).toBe("11:00 no issues");
  expect(answerLine("NEEDS ATTENTION: disk on api-1 is full\n\nmore")).toBe("disk on api-1 is full");
  expect(answerLine("NEEDS ATTENTION\n\n1. Disk")).toBe("1. Disk");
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
