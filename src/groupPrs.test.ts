import { expect, test } from "vitest";
import { groupPrs, type PrGrouping } from "./project";

const pr = (name: string, head: string, cwd: string, base = "main", files: string[] = []) => ({ name, cwd, headRefName: head, baseRefName: base, files });
const cwds = ["/x/one", "/x/two"];
const prs = [
  pr("two-a", "a", "/x/two"),
  pr("one-b", "b", "/x/one"),
  pr("one-shared", "s", "/x/one"),
  pr("two-shared", "s", "/x/two"),
  pr("two-child", "c", "/x/two", "a"),
];
type Row = { heading?: string; repo?: string; depth: number; pr: { name: string } };
const show = (r: Row[]) => r.map((r) => `${r.repo ? `${r.repo}/` : ""}${r.heading ?? "-"} ${r.depth} ${r.pr.name}`);
const rows = (mode: PrGrouping, list = prs, folders = cwds) => show(groupPrs(list, mode, folders));

test("repo: by repo in folder order", () => {
  expect(rows("repo")).toEqual(["one 0 one-b", "one 0 one-shared", "two 0 two-a", "two 1 two-child", "two 0 two-shared"]);
  expect(rows("repo", [pr("solo", "a", "/x/one")], ["/x/one"])).toEqual(["- 0 solo"]);
});

test("branch: shared branches first under their name, the rest under Not grouped", () => {
  expect(rows("branch")).toEqual(["s 0 one-shared", "s 0 two-shared", "Not grouped 0 two-a", "Not grouped 1 two-child", "Not grouped 0 one-b"]);
  expect(rows("branch", prs.slice(0, 2))).toEqual(["- 0 two-a", "- 0 one-b"]);
});

test("files: two that share a file under Shared, the third under No shared, no repo heading for one repo", () => {
  const one = ["/x/one"];
  const list = [pr("a", "a", one[0], "main", ["x.ts", "y.ts"]), pr("b", "b", one[0], "main", ["z.ts"]), pr("c", "c", one[0], "main", ["y.ts"])];
  expect(rows("files", list, one)).toEqual(["No shared files 0 b", "Shared files 0 a", "Shared files 0 c"]);
  // An empty group has no rows, so no heading.
  expect(rows("files", list.slice(0, 2), one)).toEqual(["No shared files 0 a", "No shared files 0 b"]);
});

test("files: the same file in two repos is not shared, and repos come in folder order under their headings", () => {
  const list = [pr("two", "a", "/x/two", "main", ["x.ts"]), pr("one", "a", "/x/one", "main", ["x.ts"])];
  expect(rows("files", list)).toEqual(["one/No shared files 0 one", "two/No shared files 0 two"]);
});

test("files: a child stays under its parent, in the group of the whole chain", () => {
  const one = ["/x/one"];
  const list = [
    pr("parent", "p", one[0], "main", ["a.ts"]),
    pr("other", "o", one[0], "main", ["b.ts"]),
    pr("child", "c", one[0], "p", ["b.ts"]),
    pr("alone", "l", one[0], "main", ["c.ts"]),
  ];
  expect(rows("files", list, one)).toEqual(["No shared files 0 alone", "Shared files 0 parent", "Shared files 1 child", "Shared files 0 other"]);
  // A chain's own pull requests sharing a file with each other does not make it shared.
  expect(rows("files", [list[0], pr("child", "c", one[0], "p", ["a.ts"])], one)).toEqual(["No shared files 0 parent", "No shared files 1 child"]);
});

test("files: a pull request the list does not show makes no file shared", () => {
  const one = ["/x/one"];
  const hidden = pr("hidden", "h", one[0], "main", ["a.ts"]);
  const shown = [pr("a", "a", one[0], "main", ["a.ts"]), pr("b", "b", one[0], "main", ["b.ts"])];
  expect(rows("files", [...shown, hidden], one)).toContain("Shared files 0 hidden");
  expect(rows("files", shown, one)).toEqual(["No shared files 0 a", "No shared files 0 b"]);
});
