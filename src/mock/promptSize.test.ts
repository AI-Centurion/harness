// The mock's prompt size answers: green by default, amber and red by `promptSize`, a conversation's own sources, and
// production rules only for an item of a project on Production.
import { expect, test } from "vitest";
import { makeItem, makeProject } from "./fixtures";
import { promptSizeAnswers } from "./promptSize";
import { AMBER_CHARACTERS, FULL_CHARACTERS, totals } from "../log/promptSize";

const projects = () => [makeProject("on", "On", { production: true }), makeProject("off", "Off")];
const items = () => [makeItem({ id: 1, project_id: "on" }), makeItem({ id: 2, project_id: "off" }), makeItem({ id: 3, project_id: "off", state: "talking" })];
const sources = (search: string, itemId: number) => promptSizeAnswers(items, projects, search).prompt_size({ itemId }).sources;
const total = (search: string, itemId: number) => totals(sources(search, itemId)).characters;

test("each level lands in its colour's range, largest source first", () => {
  expect(total("", 2)).toBeLessThan(AMBER_CHARACTERS);
  expect(total("?promptSize=amber", 2)).toBeGreaterThanOrEqual(AMBER_CHARACTERS);
  expect(total("?promptSize=amber", 2)).toBeLessThan(FULL_CHARACTERS);
  expect(total("?promptSize=red", 2)).toBeGreaterThanOrEqual(FULL_CHARACTERS);
  const sizes = sources("?promptSize=red", 2).map((s) => s.characters);
  expect(sizes).toEqual([...sizes].sort((a, b) => b - a));
});

test("the production rules count only on a project set to Production, and a conversation lists its own", () => {
  const names = (itemId: number) => sources("", itemId).map((s) => s.name);
  expect(names(1)).toContain("Production rules");
  expect(names(2)).not.toContain("Production rules");
  expect(names(2)).toContain("Worker instructions");
  expect(names(3)).toContain("Conversation instructions");
});
