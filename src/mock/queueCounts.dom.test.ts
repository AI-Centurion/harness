import { expect, test } from "vitest";
import { queueSections } from "../queue/queueSections";
import type { QueueItem } from "../util/queueTypes";
import { mockBackEnd } from "./ipc";
import { scenarioFrom } from "./scenarios";

test("busy-queue's queue counts match the items its queue lists under Todo, Clarify and Overnight", async () => {
  const busy = scenarioFrom("");
  const send = mockBackEnd(busy);
  for (const p of busy.projects) {
    const { next, clarify, overnight } = queueSections((await send("list_queue", { project: p.id })) as QueueItem[]);
    expect([p.id, p.queue]).toEqual([p.id, next.length + clarify.length + overnight.length]);
  }
});

test("the mock lists a queue without its conversations, as the back end does", async () => {
  const send = mockBackEnd(scenarioFrom(""));
  const items = (await send("list_queue", { project: "harness" })) as QueueItem[];
  expect(items.some((i) => i.state === "talking")).toBe(false);
});
