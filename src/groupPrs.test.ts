import { expect, test } from "vitest";
import { groupPrs } from "./project";

const pr = (name: string, head: string, cwd: string, ready = false, base = "main") => ({ name, cwd, headRefName: head, baseRefName: base, ready });
const cwds = ["/x/one", "/x/two"];
const prs = [
  pr("two-a", "a", "/x/two"),
  pr("one-b", "b", "/x/one", true),
  pr("one-shared", "s", "/x/one"),
  pr("two-shared", "s", "/x/two", true),
  pr("two-child", "c", "/x/two", false, "a"),
];
const rows = (mode: "mergeable" | "repo" | "branch", list = prs, folders = cwds) =>
  groupPrs(list, mode, folders, (p) => p.ready).map((r) => `${r.heading ?? "-"} ${r.depth} ${r.pr.name}`);

test("mergeable: ready to merge first, a nested one under its parent's heading", () => {
  expect(rows("mergeable")).toEqual(["Ready to merge 0 one-b", "Ready to merge 0 two-shared", "Not ready 0 two-a", "Not ready 1 two-child", "Not ready 0 one-shared"]);
  expect(rows("mergeable", prs.slice(0, 1))).toEqual(["- 0 two-a"]);
});

test("repo: by repo in folder order", () => {
  expect(rows("repo")).toEqual(["one 0 one-b", "one 0 one-shared", "two 0 two-a", "two 1 two-child", "two 0 two-shared"]);
  expect(rows("repo", [pr("solo", "a", "/x/one")], ["/x/one"])).toEqual(["- 0 solo"]);
});

test("branch: shared branches first under their name, the rest under Not grouped", () => {
  expect(rows("branch")).toEqual(["s 0 one-shared", "s 0 two-shared", "Not grouped 0 two-a", "Not grouped 1 two-child", "Not grouped 0 one-b"]);
  expect(rows("branch", prs.slice(0, 2))).toEqual(["- 0 two-a", "- 0 one-b"]);
});
