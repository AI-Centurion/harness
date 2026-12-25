import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";
import { compare, drops, main, measure, run } from "./coverage-report.js";

const BASE = "0123456789abcdef";
const coverage = (files, commit = BASE) => ({
  commit,
  files: Object.fromEntries(Object.entries(files).map(([file, [covered, lines]]) => [file, { covered, lines }])),
});
const rows = (table) => table.split("\n").filter((line) => line.startsWith("| `"));

test("a line is covered when one of the runs ran it, and a file is named from the repository's root", () => {
  const app = "SF:/repo/src/a.rs\nFN:1,f\nDA:1,3\nDA:2,0\nDA:3,0\nend_of_record\nSF:/repo/src/b.rs\nDA:1,0\nend_of_record\n";
  const core = "TN:\nSF:/repo/src/a.rs\nDA:1,0\nDA:2,1\nDA:3,0\nend_of_record\nSF:src/c.ts\nDA:7,1\nend_of_record\n";
  expect(measure("abc", [app, core], "/repo")).toEqual(coverage({ "src/a.rs": [2, 3], "src/b.rs": [0, 1], "src/c.ts": [1, 1] }, "abc"));
});

test("each changed file with measured code gets its coverage on main, on the branch and the change", () => {
  const before = coverage({ up: [1, 2], down: [2, 3], same: [1, 1], untouched: [0, 1] });
  const after = coverage({ up: [3, 4], down: [1, 3], same: [2, 2], untouched: [1, 1], added: [1999, 2000], types: [0, 0] });
  const table = compare(before, after, BASE, ["up", "down", "same", "added", "types", "README.md", ""]);
  expect(rows(table)).toEqual([
    "| `up` | 50% | 75% | +25% |",
    "| `down` | 66.6% | 33.3% | −33.3% |",
    "| `same` | 100% | 100% | = |",
    "| `added` | — | 99.9% | — |",
  ]);
  expect(table).toContain("Before is main at 01234567, where the branch starts.");
});

test("a rise of less than one point still shows as a rise", () => {
  const table = compare(coverage({ a: [1, 2] }), coverage({ a: [101, 200] }), BASE, ["a"]);
  expect(rows(table)).toEqual(["| `a` | 50% | 50.5% | +0.5% |"]);
});

test("the table says when main's coverage is of another commit or missing", () => {
  const after = coverage({ a: [1, 1] });
  expect(compare(coverage({ a: [0, 1] }, "fedcba9876"), after, BASE, ["a"])).toContain("main at fedcba98: no coverage is saved for 01234567");
  const table = compare(null, after, BASE, ["a"]);
  expect(rows(table)).toEqual(["| `a` | — | 100% | — |"]);
  expect(table).toContain("Main has no coverage saved");
});

test("changes that hold no measured code get a sentence instead of a table", () => {
  expect(compare(null, coverage({ a: [1, 1] }), BASE, ["README.md"])).toBe("Coverage: none of the changed files holds code this command measures.\n");
});

test("the measure command's output is what the compare command reads, with no file for main's coverage when there is none", () => {
  const folder = mkdtempSync(join(tmpdir(), "coverage-report-"));
  const path = (name) => join(folder, name);
  writeFileSync(path("main.lcov"), "SF:a\nDA:1,0\nend_of_record\n");
  writeFileSync(path("branch.lcov"), "SF:a\nDA:1,1\nend_of_record\n");
  writeFileSync(path("main.json"), run(["measure", BASE, path("main.lcov")]));
  writeFileSync(path("branch.json"), run(["measure", "abc", path("branch.lcov")]));
  const table = (before) => rows(run(["compare", path(before), path("branch.json"), BASE], () => "a\n"));
  expect(table("main.json")).toEqual(["| `a` | 0% | 100% | +100% |"]);
  expect(table("missing.json")).toEqual(["| `a` | — | 100% | — |"]);
  expect(() => run(["measure", BASE])).toThrow("No LCOV file");
  rmSync(folder, { recursive: true });
});

test("a drop too small for one decimal is an error with enough decimals to show it, in the table too", () => {
  const before = coverage({ "a%.ts": [1999, 2000] });
  const after = coverage({ "a%.ts": [1998, 2000] });
  expect(drops(before, after, BASE, ["a%.ts"])).toBe(
    "::error title=Coverage fell::Coverage fell in these changed files:%0Aa%25.ts: 99.95%25 before, 99.9%25 after%0ABefore is main at 01234567, where the branch starts.\n",
  );
  expect(rows(compare(before, after, BASE, ["a%.ts"]))).toEqual(["| `a%.ts` | 99.95% | 99.9% | −0.05% |"]);
});

test("only changed files that main has and that still hold measured code can drop, also by losing covered lines", () => {
  const before = coverage({ shorter: [9, 10], up: [1, 2], same: [1, 2], emptied: [1, 1], deleted: [1, 1], untouched: [1, 1] }, "fedcba9876");
  const after = coverage({ shorter: [4, 5], up: [3, 4], same: [2, 4], emptied: [0, 0], untouched: [0, 1], added: [0, 1] });
  const error = drops(before, after, BASE, ["shorter", "up", "same", "emptied", "deleted", "added", ""]);
  expect(error.split("%0A").slice(1, -1)).toEqual(["shorter: 90%25 before, 80%25 after"]);
  expect(error).toContain("other pull requests' changes may show");
  expect(drops(null, after, BASE, ["shorter"])).toBe("");
});

test("the drops command exits 1 only when a file dropped, and the compare command never does", () => {
  const folder = mkdtempSync(join(tmpdir(), "coverage-report-"));
  const [before, after] = ["main.json", "branch.json"].map((name) => join(folder, name));
  writeFileSync(before, JSON.stringify(coverage({ down: [1, 1], up: [0, 1] })));
  writeFileSync(after, JSON.stringify(coverage({ down: [0, 1], up: [1, 1] })));
  const exitCode = (command, file) => {
    const process = { argv: ["node", "coverage-report.js", command, before, after, BASE], stdout: { write: () => {} } };
    main(process, () => `${file}\n`);
    return process.exitCode;
  };
  expect([exitCode("drops", "down"), exitCode("drops", "up"), exitCode("compare", "down")]).toEqual([1, undefined, undefined]);
  rmSync(folder, { recursive: true });
});
