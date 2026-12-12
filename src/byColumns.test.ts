import { expect, it } from "vitest";
import { byColumns } from "./about";

const release = (version: string, items: string[]) => ({ version, items });
const many = (prefix: string, n: number) => Array.from({ length: n }, (_, i) => `${prefix}: ${i}`);

it("merges small releases until a column reaches 10", () => {
  const out = byColumns([
    release("0.5.3", [...many("feat", 4), "fix: a"]),
    release("0.5.2", [...many("feat", 4), "no prefix"]),
    release("0.5.1", many("feat", 3)),
    release("0.5.0", ["chore: z"]),
  ]);
  expect(out.map((g) => g.versions)).toEqual([["0.5.3", "0.5.2", "0.5.1"], ["0.5.0"]]);
  expect(out[0].feature).toHaveLength(11);
  expect(out[0].bug).toEqual(["fix: a"]);
  expect(out[0]).not.toHaveProperty("chore");
});

it("drops chores and unprefixed items but keeps the version of a chore-only release", () => {
  const out = byColumns([release("0.5.1", ["chore: z", "no prefix"]), release("0.5.0", ["fix: a"])]);
  expect(out).toEqual([{ versions: ["0.5.1", "0.5.0"], feature: [], bug: ["fix: a"] }]);
});

it("gives a release with 12 features a group of its own", () => {
  const out = byColumns([release("0.6.0", many("feat", 12)), release("0.5.9", ["fix: a"])]);
  expect(out.map((g) => g.versions)).toEqual([["0.6.0"], ["0.5.9"]]);
});

it("starts a new group at a breaking release and records it", () => {
  const out = byColumns([
    release("0.7.1", ["fix: a"]),
    release("0.7.0", ["feat(ui)!: drop the old view", "fix: b"]),
    release("0.6.3", ["chore: c"]),
    release("0.6.2", ["fix: d", "feat: BREAKING CHANGE in the config"]),
  ]);
  expect(out.map((g) => [g.versions, g.breaking])).toEqual([
    [["0.7.1"], undefined],
    [["0.7.0", "0.6.3"], "0.7.0"],
    [["0.6.2"], "0.6.2"],
  ]);
});

it("records a breaking chore", () => {
  const out = byColumns([release("0.8.0", ["refactor!: new layout"])]);
  expect(out).toEqual([{ versions: ["0.8.0"], breaking: "0.8.0", feature: [], bug: [] }]);
});
