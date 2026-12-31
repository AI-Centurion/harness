// The mock back end's timer commands, as the browser mock (npm run mock) answers them.
import { expect, test } from "vitest";
import { timerAnswers } from "./timers";

test("busy-queue has five timers that the pane can add to, change, pause and delete", async () => {
  const t = timerAnswers(true);
  expect(t.list_timers().map((x) => x.id)).toEqual([1, 2, 3, 4, 5]);
  expect(t.timer_runs({ id: 1 }).map((r) => r.id)).toEqual([3, 2, 1]);
  expect(t.timer_runs({ id: 2 }).map((r) => r.id)).toEqual([5, 4]);
  t.ticket_timer_finding({ project: "harness", id: 3 });
  expect(t.timer_runs({ id: 1 })[0].findings[0].ticket).toBe(90);
  const added = t.add_timer({ project: "harness", cron: "* * * * *", prompt: "Ping" });
  expect(added).toMatchObject({ id: 6, cron: "* * * * *", prompt: "Ping", paused: false });
  expect(await t.update_timer({ id: 6, cron: "5 * * * *", prompt: "Pong" })).toMatchObject({ cron: "5 * * * *", prompt: "Pong" });
  expect(await t.pause_timer({ id: 6, paused: true })).toMatchObject({ paused: true, next_fire: null });
  t.delete_timer({ id: 6 });
  expect(t.list_timers().map((x) => x.id)).toEqual([1, 2, 3, 4, 5]);
  await expect(t.update_timer({ id: 6, cron: "", prompt: "" })).rejects.toBe("There is no timer 6.");
});

test("busy-queue's flagged and findings-only runs are unread until each is clicked", () => {
  const t = timerAnswers(true);
  expect(t.list_timers().map((x) => x.unread)).toEqual([2, 1, 0, 0, 0]);
  t.see_timer_run({ id: 3 });
  expect(t.list_timers().map((x) => x.unread)).toEqual([1, 1, 0, 0, 0]);
  t.see_timer_run({ id: 2 });
  expect(t.list_timers().map((x) => x.unread)).toEqual([0, 1, 0, 0, 0]);
  expect(t.timer_runs({ id: 1 })[0].seen).toBe(true);
});

test("a timer on GitHub waits for a pull request after each change, also after it is deleted", async () => {
  const t = timerAnswers(true);
  expect(await t.update_timer({ id: 1, cron: "0 * * * *", prompt: "Ping", repository: "me/harness", secrets: ["LOGS_TOKEN"] })).toMatchObject({ repository: "me/harness", secrets: ["LOGS_TOKEN"], pull_request: expect.any(String) });
  expect(await t.delete_timer({ id: 3 })).toMatchObject({ id: 3, removed: true });
  expect(t.list_timers().map((x) => x.id)).toEqual([1, 2, 3, 4, 5]);
  expect(t.github_timer_results().map((r) => r.timer)).toEqual([3, 4, 5]);
  expect(t.github_timer_options().repositories).toContain("me/harness");
  expect([t.timer_secret_names({ repository: "me/harness" }), t.timer_secret_names({ repository: "me/other" })]).toEqual([["BACKUP_READ_KEY", "LOGS_TOKEN"], []]);
});

test("other scenarios have no timers", () => {
  expect(timerAnswers(false).list_timers()).toEqual([]);
});
