import { expect, test } from "vitest";
import { type Chain, findOverlaps } from "./overlaps";

type TestPr = { cwd: string; headRefName: string; files?: string[]; state?: string };
const chain = (name: string, files: string[], ...nested: TestPr[]): Chain<TestPr> =>
  [{ cwd: "/r", headRefName: name, files }, ...nested].map((pr, i) => ({ pr, depth: i ? 1 : 0 }));
const describe = (...chains: Chain<TestPr>[]) => {
  const { alone, sets } = findOverlaps(chains);
  const names = (list: Chain<TestPr>[]) => list.map((c) => c[0].pr.headRefName).join(" ");
  return { alone: names(alone), sets: sets.map((s) => `${names(s.chains)}: ${s.overlap.text} (${s.overlap.files.join(", ")})`) };
};

test("two that change one file, and two others that change another, are separate sets", () => {
  expect(describe(chain("a", ["x/app.ts", "own.ts"]), chain("b", ["y.ts"]), chain("c", ["x/app.ts"]), chain("d", ["y.ts"]), chain("e", ["z.ts"]))).toEqual({
    alone: "e",
    sets: ["a c: Both change app.ts (x/app.ts)", "b d: Both change y.ts (y.ts)"],
  });
});

test("the line counts pull requests and files", () => {
  expect(describe(chain("a", ["x", "y"]), chain("b", ["x", "y"])).sets).toEqual(["a b: Both change x and 1 more file (x, y)"]);
  expect(describe(chain("a", ["x", "y", "z"]), chain("b", ["x", "y", "z"]), chain("c", ["x", "y", "z"])).sets).toEqual(["a b c: All 3 change x and 2 more files (x, y, z)"]);
});

test("ones joined only through another are one set, in list order, whose line claims no file for all of them", () => {
  expect(describe(chain("a", ["x"]), chain("c", ["y"]), chain("b", ["x", "y"])).sets).toEqual(["a c b: Overlap in x and 1 more file (x, y)"]);
});

test("a nested pull request's files count for its chain; a merged one is not counted in the line", () => {
  const nested = { cwd: "/r", headRefName: "child", files: ["x"] };
  expect(describe(chain("a", ["y"], nested), chain("b", ["x"])).sets).toEqual(["a b: Overlap in x (x)"]);
  expect(describe(chain("a", ["x"], { cwd: "/r", headRefName: "done", state: "MERGED" }), chain("b", ["x"])).sets).toEqual(["a b: Both change x (x)"]);
  expect(describe(chain("a", ["x"], nested))).toEqual({ alone: "a", sets: [] });
});

test("an open nested pull request with no files makes the line claim no file for all", () => {
  expect(describe(chain("a", ["x"], { cwd: "/r", headRefName: "child" }), chain("b", ["x"])).sets).toEqual(["a b: Overlap in x (x)"]);
});

test("a set's files are only those two of its chains share, not one chain's own", () => {
  expect(describe(chain("a", ["x", "y"]), chain("b", ["y", "z"])).sets).toEqual(["a b: Both change y (y)"]);
});
