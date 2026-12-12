import { expect, it } from "vitest";
import { parseDiff } from "./diff";

const j = (...l: string[]) => l.join("\n");

it("ignores text before the first diff --git line", () => {
  expect(parseDiff("+stray\n@@ -1 +1 @@\n x")).toEqual([]);
});

it("reads paths, line numbers and counts across add, delete and context lines", () => {
  const [f] = parseDiff(j("diff --git a/x.ts b/x.ts", "index 1..2 100644", "--- a/x.ts", "+++ b/x.ts", "@@ -3,4 +5,5 @@ fn", " c", "-d", "+a", "+b", " e", "\\ No newline at end of file", ""));
  expect(f).toMatchObject({ path: "x.ts", from: "x.ts", status: "", binary: false, add: 2, del: 1, left: 0 });
  expect(f.lines).toEqual([
    { kind: "hunk", text: "@@ -3,4 +5,5 @@ fn" },
    { kind: "ctx", text: " c", old: 3, new: 5 },
    { kind: "del", text: "-d", old: 4 },
    { kind: "add", text: "+a", new: 6 },
    { kind: "add", text: "+b", new: 7 },
    { kind: "ctx", text: " e", old: 5, new: 8 },
  ]);
});

it("reads a hunk header without counts", () => {
  const [f] = parseDiff(j("diff --git a/x b/x", "@@ -7 +9 @@", "-a", "+b"));
  expect(f.lines.map((l) => [l.old, l.new])).toEqual([[undefined, undefined], [7, undefined], [undefined, 9]]);
});

it("marks added and deleted files", () => {
  const files = parseDiff(j("diff --git a/n b/n", "new file mode 100644", "diff --git a/d b/d", "deleted file mode 100644"));
  expect(files.map((f) => f.status)).toEqual(["added", "deleted"]);
});

it("marks a rename with both paths", () => {
  const [f] = parseDiff(j("diff --git a/old b/new", "similarity index 90%", "rename from old", "rename to new"));
  expect(f).toMatchObject({ status: "renamed", from: "old", path: "new" });
});

it("marks binary files", () => {
  const files = parseDiff(j("diff --git a/a.png b/a.png", "Binary files a/a.png and b/a.png differ", "diff --git a/b b/b", "GIT binary patch", "literal 3"));
  expect(files.map((f) => f.binary)).toEqual([true, true]);
});

it("falls back to the whole line when the diff --git line has no a/ b/ paths", () => {
  expect(parseDiff("diff --git weird")[0]).toMatchObject({ path: "diff --git weird", from: "diff --git weird" });
});

it("treats header-looking lines inside a hunk as body, and resets per file", () => {
  const [a, b] = parseDiff(j("diff --git a/a b/a", "@@ -1 +1 @@", "-new file", "diff --git a/b b/b", "new file mode 1"));
  expect(a).toMatchObject({ status: "", del: 1 });
  expect(b).toMatchObject({ status: "added", lines: [] });
});

it("draws 500 lines per file and counts the rest into left", () => {
  const [f] = parseDiff(j("diff --git a/a b/a", "@@ -0,0 +1,600 @@", ...Array.from({ length: 600 }, () => "+x")));
  expect(f.lines).toHaveLength(500);
  expect(f).toMatchObject({ add: 600, left: 101 });
});

it("draws 3000 lines in all", () => {
  const body = Array.from({ length: 400 }, () => "+x");
  const files = parseDiff(j(...Array.from({ length: 10 }, (_, i) => j(`diff --git a/${i} b/${i}`, "@@ -0,0 +1 @@", ...body))));
  expect(files.reduce((n, f) => n + f.lines.length, 0)).toBe(3000);
  expect(files.reduce((n, f) => n + f.left, 0)).toBe(10 * 401 - 3000);
});
