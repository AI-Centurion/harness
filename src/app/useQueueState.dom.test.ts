// The change each queue command should make before the queue loads again, and what each command marks busy.
import { invoke } from "@tauri-apps/api/core";
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { makeItem } from "../mock/fixtures";
import { type QueueItem, reportQueueError } from "../util";
import { UNREACHABLE } from "../transport";
import { busyKey, endWorkerChange, expectedChange, type QueueData, queueBusy, readOpen, useQueueState } from "./useQueueState";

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

test("Retry, Request changes and Cancel set the item's state", () => {
  expect(after("retry_queue_item", { id: 2 }).queue[1].state).toBe("triaging");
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

test("choosing a worker location writes it into the item's text, in both lists", () => {
  const d = after("set_worker_location", { id: 1, location: "GitHub" });
  expect(d.queue[0].text).toMatch(/\n\nWorker location: GitHub$/);
  expect(d.allQueue[0].text).toBe(d.queue[0].text);
  expect(d.queue[1].text).toBe(data().queue[1].text);
});

test("renaming a conversation sets the title it shows, in both lists", () => {
  const d = after("rename_queue_item", { id: 1, name: "Daily check" });
  expect(d.queue.map((i) => i.description)).toEqual(["Daily check", null, null]);
  expect(d.allQueue[0].description).toBe("Daily check");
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

test("Retry on a failed triage, Send to triage and saving an edited ticket put the item back in triage without its error, as the back end does", () => {
  const failed = { ...data(), queue: [makeItem({ id: 2, state: "failed", error: "no answer" })] };
  const held = { ...data(), queue: [makeItem({ id: 2, state: "hold" })] };
  for (const [cmd, from] of [["retry_queue_item", failed], ["revise_queue_item", held], ["edit_queue_brief", failed]] as const)
    expect(after(cmd, { id: 2, note: "x", brief: "y" }, from).queue[0]).toMatchObject({ state: "triaging", error: null });
});

test("Do it now puts a queued or held item under In progress as starting, as the back end marks it before it returns", () => {
  for (const state of ["queued", "hold"] as const) {
    const from = { ...data(), queue: [makeItem({ id: 2, state })], allQueue: [makeItem({ id: 2, state })] };
    const shown = after("start_queue_item_now", { id: 2 }, from);
    expect(shown.queue[0]).toMatchObject({ state: "queued", starting: true });
    expect(shown.allQueue[0]).toMatchObject({ state: "queued", starting: true });
  }
});

test("commands whose result shows only after the next load expect no change", () => {
  for (const cmd of ["start_queue_item", "retry_work", "leave_checks", "archive_item", "add_queue_item"])
    expect(expectedChange(cmd, { id: 1 })).toBeUndefined();
});

test("ending a worker archives a conversation, stops a working item, and closes the worker of an item on its checks", () => {
  const items = [makeItem({ id: 1, state: "talking", worker_pane: "%1" }), makeItem({ id: 2, state: "working", worker_pane: "%2" }), makeItem({ id: 3, state: "checks", worker_pane: "%3" })];
  const d = { ...data(), queue: items, allQueue: items };
  expect(ids(endWorkerChange(items[0])(d).allQueue)).toEqual([2, 3]);
  expect(endWorkerChange(items[1])(d).allQueue.map((i) => [i.state, i.worker_pane])).toEqual([["talking", "%1"], ["stopped", null], ["checks", "%3"]]);
  expect(endWorkerChange(items[2])(d).queue.map((i) => [i.state, i.worker_pane])).toEqual([["talking", "%1"], ["working", "%2"], ["checks", null]]);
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

const open = (): Parameters<typeof useQueueState>[0] => ({ wasOpen: readOpen(), savedBrief: null, dialog: null, settingsOpen: false, pairOpen: false, archivedOpen: false, queueOpen: false, view: null, selectedId: "proj", contextId: "proj" });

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
  const pending: { resolve: (value: unknown) => void; reject: (reason: unknown) => void; promise: Promise<unknown> } = { resolve: () => {}, reject: () => {}, promise: new Promise(() => {}) };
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

// --- what the main pane shows ---

// A back end whose queue holds `items` in project "proj" and every project's queue `all`; `pane_dialog` answers `asked`.
function backend(items: QueueItem[], all: QueueItem[] = items, asked: (pane: string) => Promise<unknown> = async () => null) {
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: { pane: string }) => {
    if (cmd === "list_queue") return items;
    if (cmd === "list_all_queue") return all;
    if (cmd === "pane_dialog") return asked(args!.pane);
    return cmd === "queue_paused" ? false : null;
  }) as typeof invoke);
}
const loadedWith = async (over: Partial<ReturnType<typeof open>> = {}) => {
  const hook = renderHook((props: Partial<ReturnType<typeof open>>) => useQueueState({ ...open(), ...props }), { initialProps: over });
  await act(async () => {});
  return hook;
};

test("the open panels are still kept when they cannot be saved", async () => {
  backend([]);
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("quota");
  });
  const { result } = await loadedWith({ queueOpen: true });
  act(() => result.current.openNewItem());
  expect(result.current.newItemOpen).toBe("item");
  vi.restoreAllMocks();
});

test("Metrics show until a brief or an archived item takes the main pane", async () => {
  backend([]);
  const { result } = await loadedWith({ view: { session: "", metrics: true } });
  expect(result.current.metricsShown).toBe(true);
  act(() => result.current.setBriefId(5));
  expect(result.current.metricsShown).toBe(false);
  act(() => result.current.openArchived({ id: 6 } as never));
  expect([result.current.briefId, result.current.metricsShown]).toEqual([null, false]);
  const { result: plain } = await loadedWith();
  expect(plain.current.metricsShown).toBe(false);
});

test("the open worker is the opened item's worker, its clarify conversation, or the item itself while it works", async () => {
  const talk = makeItem({ id: 20, project_id: "proj", state: "talking", parent_id: 10, spawn_kind: "clarify" } as Partial<QueueItem>);
  const other = makeItem({ id: 21, project_id: "proj", state: "talking", parent_id: 99, spawn_kind: "clarify" } as Partial<QueueItem>);
  const items = [makeItem({ id: 10, project_id: "proj", state: "clarify" }), makeItem({ id: 11, project_id: "proj", state: "working" }), makeItem({ id: 12, project_id: "proj", state: "queued" }), makeItem({ id: 13, project_id: "proj", state: "clarify" }), makeItem({ id: 14, project_id: "proj", state: "checks" })];
  backend(items, [other, talk, items[1]]);
  const { result } = await loadedWith();
  const opened = (id: number | null) => (act(() => result.current.setBriefId(id)), result.current.openWorker?.id);
  expect(opened(20)).toBe(20);
  expect([opened(10), result.current.clarifyTalk?.id]).toEqual([20, 20]);
  expect([opened(13), result.current.clarifyTalk]).toEqual([undefined, undefined]);
  expect(opened(11)).toBe(11);
  expect(opened(12)).toBeUndefined();
  // Not in every project's list yet.
  expect(opened(14)).toBe(14);
  expect(opened(null)).toBeUndefined();
  act(() => result.current.setShowBrief(true));
  expect(opened(11)).toBeUndefined();
});

test("the open worker's pane is asked for a dialog every 2 seconds, and an answer after it closed is dropped", async () => {
  vi.useFakeTimers();
  const asked = { time: "t", questions: [] };
  const answers: Record<string, () => Promise<unknown>> = { a: async () => asked, b: () => Promise.reject("gone") };
  const late: { resolve: (value: unknown) => void } = { resolve: () => {} };
  const worker = (id: number, pane: string) => makeItem({ id, project_id: "proj", state: "working", worker_pane: pane } as Partial<QueueItem>);
  backend([], [worker(30, "a"), worker(31, "b"), worker(32, "c")], (pane) => answers[pane]?.() ?? new Promise((resolve) => (late.resolve = resolve)));
  const { result, unmount } = await loadedWith();
  act(() => result.current.setBriefId(30));
  await act(async () => {});
  expect(result.current.workerAsked).toEqual(asked);
  act(() => result.current.setBriefId(31));
  await act(async () => void (await vi.advanceTimersByTimeAsync(2000)));
  expect(result.current.workerAsked).toBeNull();
  expect(vi.mocked(invoke).mock.calls.filter(([c, a]) => c === "pane_dialog" && (a as { pane: string }).pane === "b")).toHaveLength(2);
  act(() => result.current.setBriefId(32));
  unmount();
  await act(async () => late.resolve(asked));
  expect(result.current.workerAsked).toBeNull();
  vi.useRealTimers();
});

test("an error reported from outside the queue column shows in the queue's error line until the hook closes", async () => {
  backend([]);
  const { result, unmount } = await loadedWith();
  act(() => reportQueueError("no queue"));
  expect(result.current.queueError).toBe("no queue");
  unmount();
  act(() => reportQueueError("after"));
  expect(result.current.queueError).toBe("no queue");
});

test("each project's agent count holds its workers and conversations that have a pane, and no other", async () => {
  const pane = (id: number, project_id: string, state: QueueItem["state"], worker_pane: string | null) => makeItem({ id, project_id, state, worker_pane } as Partial<QueueItem>);
  backend([], [pane(1, "a", "working", "%1"), pane(2, "a", "talking", "%2"), pane(3, "a", "checks", null), pane(4, "b", "review", "%4"), pane(5, "c", "queued", "%5")]);
  const { result } = await loadedWith();
  expect([...result.current.agentCounts]).toEqual([
    ["a", { workers: 1, conversations: 1 }],
    ["b", { workers: 1, conversations: 0 }],
  ]);
});
