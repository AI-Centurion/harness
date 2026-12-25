// The mock's prompt size answers: green by default, amber and red by `promptSize`, production rules only on Production.
import { expect, test } from "vitest";
import { makeProject } from "./fixtures";
import { promptSizeAnswers } from "./promptSize";
import { AMBER_BYTES, FULL_BYTES, totals } from "../app/MainPane/promptSize";

const projects = () => [makeProject("on", "On", { production: true }), makeProject("off", "Off")];
const total = (search: string, id: string) => totals(promptSizeAnswers(projects, search).prompt_size({ id })).bytes;

test("each level lands in its colour's range, largest source first", () => {
  expect(total("", "off")).toBeLessThan(AMBER_BYTES);
  expect(total("?promptSize=amber", "off")).toBeGreaterThanOrEqual(AMBER_BYTES);
  expect(total("?promptSize=amber", "off")).toBeLessThan(FULL_BYTES);
  expect(total("?promptSize=red", "off")).toBeGreaterThanOrEqual(FULL_BYTES);
  const sizes = promptSizeAnswers(projects, "?promptSize=red").prompt_size({ id: "off" }).map((s) => s.bytes);
  expect(sizes).toEqual([...sizes].sort((a, b) => b - a));
});

test("the production rules count only on a project set to Production", () => {
  const names = (id: string) => promptSizeAnswers(projects, "").prompt_size({ id }).map((s) => s.name);
  expect(names("on")).toContain("Production rules");
  expect(names("off")).not.toContain("Production rules");
});
