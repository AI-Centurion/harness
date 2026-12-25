import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { QueueColumn } from "../queue";
import { readOpen, useQueueState } from "../app/useQueueState";
import type { QueueItem } from "../util";
import { item, props, show, settle, li, btn, quiet, pandas } from "./QueueColumn.helpers";

// The column as the app runs it: its items, call and busy state from useQueueState, over the mocked back end.
function Connected() {
  const q = useQueueState({ wasOpen: readOpen(), savedBrief: null, dialog: null, settingsOpen: false, pairOpen: false, archivedOpen: false, queueOpen: false, view: null, selectedId: "proj", contextId: "proj" });
  return <QueueColumn {...props()} items={q.queueHere} error={q.queueError ?? q.queueListError} paused={q.queuePaused} limit={q.queueLimit} full={q.queueFull} call={q.queueCall} busy={q.queueBusy} onDelete={(i) => q.queueCall("delete_queue_item", { id: i.id })} />;
}

// A back end with `items` in the queue whose command `cmd` waits until the test settles it.
function slowBackend(items: QueueItem[], cmd: string) {
  const done: { resolve: (value: unknown) => void; reject: (reason: unknown) => void } = { resolve: () => {}, reject: () => {} };
  let listed = items;
  vi.mocked(invoke).mockImplementation((async (c: string) => {
    if (c === cmd) return new Promise((resolve, reject) => Object.assign(done, { resolve, reject }));
    if (c === "list_queue") return listed;
    if (c === "list_all_queue") return [];
    if (c === "queue_ahead") return null;
    if (c === "queue_working_limit") return [1, 3];
    if (c === "queue_full_limits") return { agents: null, wip: [1, 1], trees: null };
    if (c === "queue_paused") return false;
    return quiet(c);
  }) as typeof invoke);
  return { done, list: (next: QueueItem[]) => (listed = next) };
}

test("the Todo heading shows the pandas of the limits the queue's load says are full", async () => {
  slowBackend([item({ id: 95, project_id: "proj" })], "none");
  render(<Connected />);
  await settle();
  expect(pandas()).toEqual([["wip", "All 1 of this project's workers busy"]]);
});

test("Delete removes the row at once and the next load keeps it gone", async () => {
  const items = [item({ id: 91, project_id: "proj", state: "stopped" }), item({ id: 92, project_id: "proj" })];
  const back = slowBackend(items, "delete_queue_item");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Delete", li(91)));
  expect(li(91)).toBeNull();
  expect(li(92)).toBeTruthy();
  back.list([items[1]]);
  await act(async () => back.done.resolve(undefined));
  await settle();
  expect(li(91)).toBeNull();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a Delete the back end refuses brings the row back with the error", async () => {
  const back = slowBackend([item({ id: 93, project_id: "proj", state: "stopped" })], "delete_queue_item");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Delete", li(93)));
  expect(li(93)).toBeNull();
  await act(async () => back.done.reject("No such item"));
  expect(li(93)).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe("No such item");
});

test("a row's buttons are disabled while its command runs, and a second click sends nothing", async () => {
  const back = slowBackend([item({ id: 94, project_id: "proj", state: "work_failed" })], "retry_work");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Retry", li(94)));
  expect(li(94).getAttribute("aria-busy")).toBe("true");
  expect(btn("Retry", li(94)).disabled).toBe(true);
  expect(btn("Delete", li(94)).disabled).toBe(true);
  await act(async () => back.done.resolve(undefined));
  expect(li(94).hasAttribute("aria-busy")).toBe(false);
  expect(btn("Retry", li(94)).disabled).toBe(false);
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "retry_work")).toHaveLength(1);
});

test("Pause shows the queue paused at once and is disabled until the command ends", async () => {
  const back = slowBackend([], "set_queue_paused");
  render(<Connected />);
  await settle();
  fireEvent.click(btn("Pause the queue"));
  expect(btn("Resume the queue").disabled).toBe(true);
  expect(screen.getByText(/^Paused: /)).toBeTruthy();
  await act(async () => back.done.resolve(undefined));
  expect(btn(/the queue/).disabled).toBe(false);
});

test("a click on a list row outside its controls opens what the card opens; its controls do not", () => {
  const q = item({ state: "working" });
  const failed = item({ state: "failed" });
  const queued = item({ state: "queued" });
  const { p } = show({ items: [q, failed, queued] });
  fireEvent.click(li(q.id).querySelector(".queue-body")!);
  expect(p.onOpen).toHaveBeenLastCalledWith(q.id);
  expect(p.onOpen).toHaveBeenCalledTimes(1);
  fireEvent.click(li(q.id));
  expect(p.onOpen).toHaveBeenCalledTimes(2);
  fireEvent.click(btn("Ticket", li(q.id)));
  expect(p.onOpen).toHaveBeenLastCalledWith(q.id, true);
  expect(p.onOpen).toHaveBeenCalledTimes(3);
  fireEvent.click(btn("Retry", li(failed.id)));
  fireEvent.click(within(li(queued.id)).getByRole("combobox", { name: "Model" }));
  expect(p.onOpen).toHaveBeenCalledTimes(3);
});
