import { expect, test } from "vitest";
import { type Chain, findOverlaps } from "./overlaps";

type TestPr = { cwd: string; headRefName: string; files?: string[]; state?: string };
const chain = (name: string, files: string[], ...nested: TestPr[]): Chain<TestPr> =>
  [{ cwd: "/r", headRefName: name, files }, ...nested].map((pr, i) => ({ pr, depth: i ? 1 : 0 }));
const describe = (...chains: Chain<TestPr>[]) => {
  const { alone, sets } = findOverlaps(chains);
  const names = (list: Chain<TestPr>[]) => list.map((c) => c[0].pr.headRefName).join(" ");
  return { alone: names(alone), sets: sets.map((s) => names(s.chains)) };
};

test("two that change one file, and two others that change another, are separate sets", () => {
  expect(describe(chain("a", ["x/app.ts", "own.ts"]), chain("b", ["y.ts"]), chain("c", ["x/app.ts"]), chain("d", ["y.ts"]), chain("e", ["z.ts"]))).toEqual({
    alone: "e",
    sets: ["a c", "b d"],
  });
});

test("ones joined only through another are one set, in list order", () => {
  expect(describe(chain("a", ["x"]), chain("c", ["y"]), chain("b", ["x", "y"])).sets).toEqual(["a c b"]);
});

test("a nested pull request's files count for its chain", () => {
  const nested = { cwd: "/r", headRefName: "child", files: ["x"] };
  expect(describe(chain("a", ["y"], nested), chain("b", ["x"])).sets).toEqual(["a b"]);
  expect(describe(chain("a", ["x"], nested))).toEqual({ alone: "a", sets: [] });
});

test("each set has its own marker", () => {
  const { sets } = findOverlaps([chain("a", ["x"]), chain("b", ["x"]), chain("c", ["y"]), chain("d", ["y"])]);
  expect(sets[0].overlap).not.toBe(sets[1].overlap);
});
