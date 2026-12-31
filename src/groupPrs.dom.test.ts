import { expect, test } from "vitest";
import { groupPrs, type PrGrouping } from "./project";

type TestPr = { name: string; cwd: string; headRefName: string; baseRefName: string; files: string[] };
const pr = (name: string, head: string, cwd: string, base = "main", files: string[] = []): TestPr => ({ name, cwd, headRefName: head, baseRefName: base, files });
const cwds = ["/x/one", "/x/two"];
const one = ["/x/one"];
const prs = [
  pr("two-a", "a", "/x/two"),
  pr("one-b", "b", "/x/one"),
  pr("one-shared", "s", "/x/one"),
  pr("two-shared", "s", "/x/two"),
  pr("two-child", "c", "/x/two", "a"),
];
const group = (mode: PrGrouping, list = prs, folders = cwds) =>
  groupPrs(list, mode, folders, (p) => (p.name.includes("ready") ? "Merge" : p.name.includes("broken") ? "Fix" : "Wait"));
const rows = (mode: PrGrouping, list = prs, folders = cwds) => group(mode, list, folders).map((r) => `${r.heading ?? "-"} ${r.depth} ${r.pr.name}`);

test("repo: under each repository's name in folder order, also when there is one", () => {
  expect(rows("repo")).toEqual(["one 0 one-b", "one 0 one-shared", "two 0 two-a", "two 1 two-child", "two 0 two-shared"]);
  expect(rows("repo", [pr("solo", "a", "/x/one")], one)).toEqual(["one 0 solo"]);
});

test("branch: shared branches first under their name, the rest under In one repository only", () => {
  const rest = "In one repository only";
  expect(rows("branch")).toEqual(["s 0 one-shared", "s 0 two-shared", `${rest} 0 two-a`, `${rest} 1 two-child`, `${rest} 0 one-b`]);
  expect(rows("branch", prs.slice(0, 2))).toEqual(["- 0 two-a", "- 0 one-b"]);
});

test("files: overlapping ones of every repository first, each set with its own line, then the rest", () => {
  const list = [
    pr("one-alone", "l", "/x/one", "main", ["z.ts"]),
    pr("one-a", "a", "/x/one", "main", ["x.ts"]),
    pr("one-b", "b", "/x/one", "main", ["x.ts"]),
    pr("two-a", "a", "/x/two", "main", ["y.ts"]),
    pr("two-b", "b", "/x/two", "main", ["y.ts"]),
  ];
  const same = "Change the same file";
  expect(rows("files", list)).toEqual([`${same} 0 one-a`, `${same} 0 one-b`, `${same} 0 two-a`, `${same} 0 two-b`, "No overlap 0 one-alone"]);
  expect(group("files", list).map((r) => r.overlap).map((o, i, all) => o && all.indexOf(o) === i ? "first" : o ? "same" : undefined)).toEqual(["first", "same", "first", "same", undefined]);
});

test("files: the same file in two repositories is no overlap", () => {
  const list = [pr("two", "a", "/x/two", "main", ["x.ts"]), pr("one", "a", "/x/one", "main", ["x.ts"])];
  expect(rows("files", list)).toEqual(["No overlap 0 one", "No overlap 0 two"]);
});

test("files: a child stays under its parent, in the group of the whole chain", () => {
  const list = [
    pr("parent", "p", one[0], "main", ["a.ts"]),
    pr("other", "o", one[0], "main", ["b.ts"]),
    pr("child", "c", one[0], "p", ["b.ts"]),
    pr("alone", "l", one[0], "main", ["c.ts"]),
  ];
  expect(rows("files", list, one)).toEqual(["Change the same file 0 parent", "Change the same file 1 child", "Change the same file 0 other", "No overlap 0 alone"]);
});

test("next: Merge, Fix, Wait without empty groups, a child in its parent's group whatever its own step", () => {
  const list = [pr("waits", "w", "/x/one"), pr("broken", "b", "/x/two"), pr("ready", "r", "/x/one"), pr("broken-child", "c", "/x/one", "r")];
  expect(rows("next", list)).toEqual(["Merge 0 ready", "Merge 1 broken-child", "Fix 0 broken", "Wait 0 waits"]);
  expect(rows("next", list.slice(0, 1))).toEqual(["Wait 0 waits"]);
});

test("none: the list in its own order, nested, with no headings", () => {
  expect(rows("none")).toEqual(["- 0 two-a", "- 1 two-child", "- 0 one-b", "- 0 one-shared", "- 0 two-shared"]);
});

test("a row names its repository where the heading does not, with several repositories", () => {
  const places = (mode: PrGrouping, folders = cwds) => group(mode, prs, folders).map((r) => r.repoPlace);
  expect(places("branch")).toEqual(["name", "name", "underName", "underName", "underName"]);
  for (const mode of ["files", "next", "none"] as const) {
    expect(new Set(places(mode))).toEqual(new Set(["underName"]));
    expect(new Set(places(mode, one))).toEqual(new Set([undefined]));
  }
  expect(new Set(places("repo"))).toEqual(new Set([undefined]));
});

test("branch: a shared branch's rows are not nested, even one into the branch itself", () => {
  const list = [pr("one-shared", "s", "/x/one"), pr("one-into-s", "s", "/x/one", "s"), pr("two-shared", "s", "/x/two")];
  expect(rows("branch", list)).toEqual(["s 0 one-shared", "s 0 one-into-s", "s 0 two-shared"]);
});
