import { fireEvent } from "@testing-library/react";
import { expect, test } from "vitest";
import type { QueueItem } from "../util";
import { brief, item, menu, options } from "./queue.helpers";

test("the worker location menu shows where the worker will run, and changes it", async () => {
  const { p, rerender } = await brief();
  expect(options("Worker location")).toEqual([["GitHub", "GitHub"], ["Mac", "Local Mac"]]);
  expect(menu("Worker location")!.value).toBe("Mac");
  fireEvent.change(menu("Worker location")!, { target: { value: "GitHub" } });
  expect(p.call).toHaveBeenLastCalledWith("set_worker_location", { id: 7, location: "GitHub" });
  await rerender({ item: item({ text: "Do it\nWorker location: GitHub" }) });
  expect(menu("Worker location")!.value).toBe("GitHub");
  expect(menu("Worker location")!.disabled).toBe(false);
  await rerender({ running: "set_worker_location" });
  expect(menu("Worker location")!.disabled).toBe(true);
});

test.each<Partial<QueueItem>>([
  { state: "proposed" },
  { state: "triaging" },
  { state: "failed" },
  { state: "clarify" },
  { state: "hold" },
  { state: "queued", overnight: true },
  // Its worker could not start.
  { state: "work_failed" },
  // For a pull request, so it has its branch from the start.
  { state: "queued", kind: "conflict", branch: "b1" },
])("the worker location menu shows before a worker starts: %o", async (over) => {
  await brief({ item: item(over) });
  expect(menu("Worker location")).not.toBeNull();
});

test.each<Partial<QueueItem>>([
  { state: "working", worker_started: true },
  { state: "checks", worker_started: true },
  { state: "review", worker_started: true },
  { state: "stopped", worker_started: true },
  { state: "queued", worker_started: true },
  { state: "work_failed", worker_started: true },
  { state: "queued", starting: true },
  { state: "queued", archived_at: "2026-12-01T12:00:00Z" },
  { state: "queued", kind: "merged" },
  { state: "queued", lead_id: 3 },
])("the worker location menu is hidden once a worker started, or when there is no choice: %o", async (over) => {
  await brief({ item: item(over) });
  expect(menu("Worker location")).toBeNull();
});
