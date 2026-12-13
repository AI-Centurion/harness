// The change each queue command should make before the queue loads again, and what each command marks busy.
import { invoke } from "@tauri-apps/api/core";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { makeItem } from "../mock/fixtures";
import { UNREACHABLE } from "../transport";
import { busyKey, expectedChange, type QueueData, queueBusy, readOpen, useQueueState } from "./useQueueState";

const data = (): QueueData => ({
  queue: [makeItem({ id: 1 }), makeItem({ id: 2 }), makeItem({ id: 3 })],
  allQueue: [makeItem({ id: 1 }), makeItem({ id: 9, project_id: "other" })],
  paused: false,
  limit: [2, 4],
});
const after = (cmd: string, args: Record<string, unknown>, from = data()) => expectedChange(cmd, args)!(from);
const ids = (items: { id: number }[]) => items.map((i) => i.id);

test("deleting an item takes it out of this project's queue and every project's", () => {
  const d = after("delete_queue_item", { id: 1 });
  expect(ids(d.queue)).toEqual([2, 3]);
  expect(ids(d.allQueue)).toEqual([9]);
});

test("Add, Request changes and Cancel set the item's state", () => {
  expect(after("confirm_queue_item", { id: 2 }).queue[1].state).toBe("queued");
  expect(after("hold_queue_item", { id: 2 }).queue[1].state).toBe("hold");
  const held = { ...data(), queue: [makeItem({ id: 2, state: "hold" })] };
  expect(after("unhold_queue_item", { id: 2 }, held).queue[0].state).toBe("queued");
});

test("Overnight, Pause and the menus set the item's field, in both lists, and leave the others alone", () => {
  const d = after("set_queue_item_overnight", { id: 1, on: true });
  expect(d.queue.map((i) => i.overnight)).toEqual([true, false, false]);
  expect(d.allQueue.map((i) => i.overnight)).toEqual([true, false]);
  expect(after("set_queue_item_paused", { id: 3, on: true }).queue[2].paused).toBe(true);
  expect(after("set_queue_item", { id: 2, field: "model", value: "opus" }).queue[1].model).toBe("opus");
});

test("a move puts the item before another, or at the end", () => {
  expect(ids(after("move_queue_item", { id: 3, before: 1 }).queue)).toEqual([3, 1, 2]);
  expect(ids(after("move_queue_item", { id: 1, before: null }).queue)).toEqual([2, 3, 1]);
  expect(ids(after("move_queue_item", { id: 1, before: 99 }).queue)).toEqual([2, 3, 1]);
  // An item not in the list changes nothing.
  expect(ids(after("move_queue_item", { id: 99, before: 1 }).queue)).toEqual([1, 2, 3]);
});

test("moving an item to another project takes it out of this queue and gives it the other project", () => {
  const d = after("move_queue_item_to_project", { id: 1, project: "other" });
  expect(ids(d.queue)).toEqual([2, 3]);
  expect(d.allQueue.map((i) => i.project_id)).toEqual(["other", "other"]);
});

test("the queue's pause and working limit change in place", () => {
  expect(after("set_queue_paused", { project: "p", on: true }).paused).toBe(true);
  expect(after("set_queue_working_limit", { project: "p", n: 3 }).limit).toEqual([3, 4]);
  // Before the limit has loaded there is none to change.
  expect(after("set_queue_working_limit", { project: "p", n: 3 }, { ...data(), limit: null }).limit).toBeNull();
});

test("commands whose result shows only after the next load expect no change", () => {
  for (const cmd of ["start_queue_item_now", "start_queue_item", "retry_queue_item", "retry_work", "leave_checks", "revise_queue_item", "archive_item", "add_queue_item"])
    expect(expectedChange(cmd, { id: 1 })).toBeUndefined();
});

test("a command is busy on its item, else on its project", () => {
  expect(busyKey({ id: 7 })).toBe("7");
  expect(busyKey({ id: 7, project: "p" })).toBe("7");
  expect(busyKey({ project: "p" })).toBe("project:p");
});

test("the busy keys split into items, by id, and whether this project is busy", () => {
  const busy = new Map([
    ["7", "hold_queue_item"],
    ["project:p", "set_queue_paused"],
  ]);
  expect(queueBusy(busy, "p")).toEqual({ items: new Map([[7, "hold_queue_item"]]), project: true });
  expect(queueBusy(busy, "q").project).toBe(false);
});

// --- loading the queue ---

const open = () => ({ wasOpen: readOpen(), dialog: null, settingsOpen: false, pairOpen: false, archivedOpen: false, queueOpen: false, view: null, selectedId: "proj", contextId: "proj" });

test("a queue that fails to load says why, and an unreachable Mac says nothing here", async () => {
  let failure: unknown = "disk full";
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd === "list_queue") throw failure;
    return cmd === "queue_paused" ? false : [];
  }) as typeof invoke);
  const { result } = renderHook(() => useQueueState(open()));
  await waitFor(() => expect(result.current.queueListError).toBe("The queue could not be loaded: disk full"));
  failure = UNREACHABLE;
  const loads = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "list_queue").length;
  const before = loads();
  await act(async () => void (await result.current.queueCall("set_queue_paused", { project: "proj", on: true })));
  await waitFor(() => expect(loads()).toBe(before + 1));
  await act(async () => {});
  expect(result.current.queueListError).toBe("The queue could not be loaded: disk full");
});

test.each(["lands", "fails"])("a load that %s after the queue closed changes nothing and does not load again", async (end) => {
  vi.useFakeTimers();
  const pending = { resolve: (_: unknown) => {}, reject: (_: unknown) => {}, promise: new Promise(() => {}) };
  pending.promise = new Promise((resolve, reject) => Object.assign(pending, { resolve, reject }));
  let loads = 0;
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "list_queue" ? (loads++, pending.promise) : [])) as typeof invoke);
  const { result, unmount } = renderHook(() => useQueueState(open()));
  await act(async () => {});
  expect(loads).toBe(1);
  unmount();
  await act(async () => (end === "lands" ? pending.resolve([makeItem({ id: 1, project_id: "proj" })]) : pending.reject("closed"), await vi.advanceTimersByTimeAsync(5000)));
  expect(loads).toBe(1);
  expect([result.current.queueListError, result.current.queueHere]).toEqual([null, []]);
  vi.useRealTimers();
});
