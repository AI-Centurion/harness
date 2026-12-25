import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { type QueueItem } from "../util";
import { backend, calls, worker, panel, settle, queued } from "./SessionPanel.helpers";

test("a worker or conversation Claude Code is compacting shows Compacting… in place of its step", async () => {
  panel({ workers: [worker(1, { agent_working: true, agent_compacting: true, step: "Editing files" }), worker(2, { state: "talking", agent_working: true, agent_compacting: true })] });
  await settle();
  expect(screen.getAllByText("Compacting…")).toHaveLength(2);
  expect(screen.queryByText("Editing files")).toBeNull();
});

test("Agents lists running workers with their state, marks and end buttons", async () => {
  const { onWorker, onEndWorker } = panel({
    workers: [
      worker(1, { agent_working: true, step: "Editing files" }),
      worker(2, { state: "talking" }),
      worker(7, { state: "talking", agent_name: "calm-lynx" }),
      worker(3, { state: "checks" }),
      worker(4, { agent_asking: true, waiting: "all 4 are in use" }),
      worker(5),
      worker(6, { worker_pane: null }),
    ],
    openTicketRow: { worker: 3 },
    unread: new Set(["w\n5"]),
  });
  await settle();
  const line = (label: string) => screen.getByText(label).closest("button")!;
  const lineMarks = (label: string) => [...line(label).querySelectorAll("[aria-label]")].map((e) => e.getAttribute("aria-label"));
  expect(screen.queryByText("Worker 6")).toBeNull();
  expect(lineMarks("Worker 1")).toEqual(["Worker", "Working"]);
  expect(screen.getByText("Editing files")).toBeTruthy();
  expect(lineMarks("Worker 2")).toEqual(["Chat", "Waiting for your reply"]);
  // A conversation's agent is named as a queue worker's is.
  expect(lineMarks("Worker 7")).toEqual(["Chat, calm-lynx", "Waiting for your reply"]);
  expect(lineMarks("Worker 3")).toEqual(["Worker", "Waiting for checks"]);
  expect(lineMarks("Worker 4")).toEqual(["Waiting for you", "Worker", "Waiting for your reply"]);
  expect(lineMarks("Worker 5")).toEqual(["Unread", "Worker", "Waiting"]);
  expect(line("Worker 3").getAttribute("aria-current")).toBe("true");
  expect(line("Worker 1").getAttribute("aria-current")).toBeNull();
  fireEvent.click(line("Worker 5"));
  expect(onWorker).toHaveBeenCalledWith(5);
  const end2 = screen.getByRole("button", { name: "End the conversation Worker 2" });
  expect(end2.title).toBe("End this conversation");
  const end1 = screen.getByRole("button", { name: "End the worker on Worker 1" });
  expect(end1.title).toBe("End this worker; its item goes to Stopped");
  fireEvent.click(end1);
  fireEvent.click(end2);
  expect(onEndWorker.mock.calls.map(([w]) => w.id)).toEqual([1, 2]);
});

const endButton = (label: string) => screen.queryByRole("button", { name: `End the worker on ${label}` });

test("End worker takes the worker off Agents at once, while end_agent runs", async () => {
  backend({ list_all_queue: () => [queued(1), queued(2)], end_agent: () => new Promise(() => {}) });
  panel({ queue: true });
  fireEvent.click(await screen.findByRole("button", { name: "End the worker on item 1" }));
  expect(endButton("item 1")).toBeNull();
  expect(screen.queryByText("item 1")).toBeNull();
  expect(endButton("item 2")).toBeTruthy();
  expect(calls("end_agent")).toEqual([{ pane: "%1" }]);
});

test("End worker that fails puts the worker back and shows why in the queue's error line", async () => {
  let ending!: { reject: (e: unknown) => void };
  backend({ list_all_queue: () => [queued(1)], end_agent: () => new Promise((_, reject) => (ending = { reject })) });
  panel({ queue: true });
  fireEvent.click(await screen.findByRole("button", { name: "End the worker on item 1" }));
  expect(endButton("item 1")).toBeNull();
  await act(async () => ending.reject("That pane is not an agent's."));
  expect(endButton("item 1")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe("That pane is not an agent's.");
});

test("End worker that succeeds keeps the worker off Agents until a later load shows it gone", async () => {
  let load: Promise<QueueItem[]> | QueueItem[] = [queued(1, { state: "checks" })];
  let landed!: (items: QueueItem[]) => void;
  backend({
    list_all_queue: () => load,
    end_agent: () => void (load = new Promise((resolve) => (landed = resolve))),
  });
  panel({ queue: true });
  fireEvent.click(await screen.findByRole("button", { name: "End the worker on item 1" }));
  await settle();
  // The load after the command is still out: the worker stays off.
  expect(calls("end_agent")).toHaveLength(1);
  expect(screen.queryByText("item 1")).toBeNull();
  await act(async () => landed([queued(1, { state: "checks", worker_pane: null })]));
  expect(screen.queryByText("item 1")).toBeNull();
  expect(screen.getByRole("alert").textContent).toBe("");
});
