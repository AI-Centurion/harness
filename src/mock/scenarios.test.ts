import { expect, test } from "vitest";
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

test("offline is empty and fails every command; empty selects no project", () => {
  expect(scenarioFrom("?scenario=offline")).toMatchObject({ offline: true, projects: [], selected: null });
  expect(scenarioFrom("?scenario=empty")).toMatchObject({ offline: false, projects: [], selected: null });
});

test("guest is busy-queue seen by someone invited to read it", () => {
  const guest = scenarioFrom("?scenario=guest");
  expect(guest.items).toBe(scenarioFrom("").items);
  expect(guest.shared.me.access).toBe("read");
  expect(scenarioFrom("").shared.me.access).toBe("full");
});
