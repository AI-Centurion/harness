import { expect, test } from "vitest";
import { queueSections } from "../queue/queueSections";
import { SCENARIOS, scenarioFrom } from "./scenarios";

test("?scenario= picks each scenario by name", () => {
  for (const name of SCENARIOS) expect(scenarioFrom(`?scenario=${name}`).name).toBe(name);
});

test("no scenario, or an unknown one, gives busy-queue", () => {
  expect(scenarioFrom("").name).toBe("busy-queue");
  expect(scenarioFrom("?scenario=nope").name).toBe("busy-queue");
});

test("busy-queue opens on a project it has, and its queue items have distinct ids", () => {
  const s = scenarioFrom("");
  expect(s.projects.map((p) => p.id)).toContain(s.selected);
  expect(new Set(s.items.map((i) => i.id)).size).toBe(s.items.length);
});

test("busy-queue's queue counts match its items under Todo, Clarify and Overnight", () => {
  const s = scenarioFrom("");
  for (const p of s.projects) {
    const { next, clarify, overnight } = queueSections(s.items.filter((i) => i.project_id === p.id && i.state !== "talking"));
    expect([p.id, p.queue]).toEqual([p.id, next.length + clarify.length + overnight.length]);
  }
});

test("offline is empty and fails every command; empty selects no project", () => {
  expect(scenarioFrom("?scenario=offline")).toMatchObject({ offline: true, projects: [], selected: null });
  expect(scenarioFrom("?scenario=empty")).toMatchObject({ offline: false, projects: [], selected: null });
});

test("guest is busy-queue as someone invited to two chats sees it: only those chats' projects and their items", () => {
  const guest = scenarioFrom("?scenario=guest");
  const busy = scenarioFrom("");
  expect(guest.projects.map((p) => p.id)).toEqual(["harness", "api"]);
  expect(guest.items.length).toBeGreaterThan(0);
  expect(guest.items.every((i) => ["harness", "api"].includes(i.project_id))).toBe(true);
  expect(guest.items.length).toBeLessThan(busy.items.length);
  expect(guest.shared.me.access).toBe("guest");
  expect(busy.shared.me.access).toBe("full");
});
