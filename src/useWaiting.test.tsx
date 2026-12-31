import { renderHook, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { UNOPENED, useWaiting } from "./app/useWaiting";
import { itemRank } from "./queue";
import type { Project, QueueItem } from "./util";

const project = { id: "p", project_contexts: [] } as unknown as Project;
const item = (id: number, state: QueueItem["state"]) => ({ id, project_id: "p", state }) as QueueItem;

let stored: Record<string, number>;
beforeEach(() => {
  stored = {};
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "get_seen") return { ...stored };
    if (cmd === "save_seen") Object.assign(stored, (args as { changed: Record<string, number> }).changed);
    return null;
  });
});

test("only clarify items have a rank", () => {
  const ranks = (["triaging", "queued", "hold", "failed", "working", "checks", "review", "work_failed", "stopped", "talking", "clarify"] as const).map((s) => [s, itemRank(item(1, s))]);
  expect(ranks).toEqual([
    ["triaging", 0], ["queued", 0], ["hold", 0], ["failed", 0], ["working", 0], ["checks", 0], ["review", 0],
    ["work_failed", 0], ["stopped", 0], ["talking", 0], ["clarify", 1],
  ]);
});

const mount = (items: QueueItem[], briefId: number | null = null) =>
  renderHook((p: { items: QueueItem[]; briefId: number | null }) =>
    useWaiting({ projects: [project], projectRows: () => [], selectedId: null, swept: {}, allQueue: p.items, workers: [], active: [project], briefId: p.briefId, view: null }),
  { initialProps: { items, briefId } });

test("a new clarify item is unread, a queued or review item is not", async () => {
  const { result } = mount([item(1, "clarify"), item(2, "queued"), item(3, "review")]);
  await waitFor(() => expect(stored).toEqual({ "q\n1": 0, "q\n2": 0, "q\n3": 0 }));
  await waitFor(() => expect([...result.current.unread(project)]).toEqual(["q\n1"]));
});

test("opening the item clears its dot", async () => {
  const items = [item(1, "clarify")];
  const { result, rerender } = mount(items);
  await waitFor(() => expect(result.current.unread(project).size).toBe(1));
  rerender({ items, briefId: 1 });
  await waitFor(() => expect(result.current.unread(project).size).toBe(0));
  expect(stored["q\n1"]).toBe(1);
});

test("clarify, then queued, then clarify turns the item blue again", async () => {
  const { result, rerender } = mount([item(1, "clarify")], 1);
  await waitFor(() => expect(stored["q\n1"]).toBe(1));
  rerender({ items: [item(1, "queued")], briefId: null });
  await waitFor(() => expect(stored["q\n1"]).toBe(0));
  expect(result.current.unread(project).size).toBe(0);
  rerender({ items: [item(1, "clarify")], briefId: null });
  await waitFor(() => expect(result.current.unread(project).size).toBe(1));
});

test("an unread item that leaves Clarify stays blue until it is opened", async () => {
  const { result, rerender } = mount([item(1, "clarify")]);
  await waitFor(() => expect(result.current.unread(project).size).toBe(1));
  rerender({ items: [item(1, "queued")], briefId: null });
  await waitFor(() => expect(stored["q\n1"]).toBe(UNOPENED));
  expect([...result.current.unread(project)]).toEqual(["q\n1"]);
  rerender({ items: [item(1, "clarify")], briefId: null });
  rerender({ items: [item(1, "queued")], briefId: null });
  expect([...result.current.unread(project)]).toEqual(["q\n1"]);
  rerender({ items: [item(1, "queued")], briefId: 1 });
  await waitFor(() => expect(stored["q\n1"]).toBe(0));
  expect(result.current.unread(project).size).toBe(0);
});

test("a key stored as unopened is blue after a restart, whatever its rank", async () => {
  stored = { "q\n1": UNOPENED };
  const { result } = mount([item(1, "queued")]);
  await waitFor(() => expect([...result.current.unread(project)]).toEqual(["q\n1"]));
  expect(stored["q\n1"]).toBe(UNOPENED);
});

test("an item in Clarify counts as a question whose dot is in the queue pane", () => {
  const { result } = mount([item(1, "clarify"), item(2, "queued")]);
  expect(result.current.waiting(project)).toEqual({ questions: 1, clarifyItems: 1, prs: 0, blocked: false });
});
