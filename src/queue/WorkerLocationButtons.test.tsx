import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import type { QueueItem } from "../util";
import { brief, item } from "./queue.helpers";

const choice = () => screen.queryByRole("radiogroup", { name: "Worker location" });
const button = (name: string) => screen.getByRole<HTMLButtonElement>("radio", { name });
const isChosen = (name: string) => button(name).getAttribute("aria-checked") === "true";

test("the worker location buttons show where the worker will run, and change it", async () => {
  const { p, rerender } = await brief();
  expect([isChosen("GitHub"), isChosen("Local Mac")]).toEqual([false, true]);
  fireEvent.click(button("Local Mac"));
  expect(p.call).not.toHaveBeenCalled();
  fireEvent.click(button("GitHub"));
  expect(p.call).toHaveBeenLastCalledWith("set_worker_location", { id: 7, location: "GitHub" });
  await rerender({ item: item({ text: "Do it\nWorker location: GitHub" }) });
  expect([isChosen("GitHub"), isChosen("Local Mac")]).toEqual([true, false]);
  expect(button("Local Mac").disabled).toBe(false);
  fireEvent.click(button("Local Mac"));
  expect(p.call).toHaveBeenLastCalledWith("set_worker_location", { id: 7, location: "Mac" });
  await rerender({ running: "set_worker_location" });
  expect([button("GitHub").disabled, button("Local Mac").disabled]).toEqual([true, true]);
});

test("GitHub cannot be chosen for an item that cannot run there, and says why", async () => {
  const { p } = await brief({ item: item({ github_blocker: "It needs Xcode" }) });
  expect(button("GitHub").getAttribute("aria-disabled")).toBe("true");
  expect(button("GitHub").title).toBe("It needs Xcode");
  expect(button("GitHub").disabled).toBe(false);
  fireEvent.click(button("GitHub"));
  expect(p.call).not.toHaveBeenCalled();
  expect(isChosen("Local Mac")).toBe(true);
  expect(button("Local Mac").hasAttribute("aria-disabled")).toBe(false);
});

test.each<Partial<QueueItem>>([
  { state: "triaging" },
  { state: "failed" },
  { state: "clarify" },
  { state: "hold" },
  { state: "queued", overnight: true },
  // Its worker could not start.
  { state: "work_failed" },
  // For a pull request, so it has its branch from the start.
  { state: "queued", kind: "conflict", branch: "b1" },
])("the worker location buttons show before a worker starts: %o", async (over) => {
  await brief({ item: item(over) });
  expect(choice()).not.toBeNull();
});

test.each<[Partial<QueueItem>, string]>([
  [{ state: "working", worker_started: true }, "A worker has already started"],
  [{ state: "checks", worker_started: true }, "A worker has already started"],
  [{ state: "review", worker_started: true }, "A worker has already started"],
  [{ state: "stopped", worker_started: true }, "A worker has already started"],
  [{ state: "queued", worker_started: true }, "A worker has already started"],
  [{ state: "work_failed", worker_started: true }, "A worker has already started"],
  [{ state: "queued", starting: true }, "A worker is starting"],
  [{ state: "queued", archived_at: "2026-12-01T12:00:00Z" }, "archived"],
  [{ state: "queued", kind: "merged" }, "Harness does this item itself"],
  [{ state: "queued", lead_id: 3 }, "nested under"],
  [{ state: "talking" }, "conversation"],
])("the worker location buttons are disabled, with the reason, once a worker started or when there is no choice: %o", async (over, reason) => {
  const { p } = await brief({ item: item(over) });
  expect(choice()).not.toBeNull();
  for (const name of ["GitHub", "Local Mac"]) {
    expect(button(name).getAttribute("aria-disabled")).toBe("true");
    expect(button(name).title).toContain(reason);
    fireEvent.click(button(name));
  }
  expect(p.call).not.toHaveBeenCalled();
});
