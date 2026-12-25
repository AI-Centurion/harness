import { expect, test } from "vitest";
import { queueSections } from "../queue/queueSections";
import { scenarioFrom } from "./scenarios";

test("busy-queue's queue counts match its items under Todo, Clarify and Overnight", () => {
  const s = scenarioFrom("");
  for (const p of s.projects) {
    const { next, clarify, overnight } = queueSections(s.items.filter((i) => i.project_id === p.id && i.state !== "talking"));
    expect([p.id, p.queue]).toEqual([p.id, next.length + clarify.length + overnight.length]);
  }
});
