import { expect, test } from "vitest";
import { describeCheckRuns, overallResult, resultOf } from "./describeCheckRuns";
import { type Run } from "./types";

const run = (state: Run["state"], result?: Run["result"]): Run => ({ name: "lint", state, result, step: "" });

test("a run's result wins over its state", () => expect(resultOf(run("failed", "cancelled"))).toBe("cancelled"));

test("a run without a result reads as its state", () => expect(resultOf(run("running"))).toBe("running"));

test.each([
  [[run("passed")], "1 check passed"],
  [[run("passed"), run("passed")], "All 2 checks passed"],
  [[], "All 0 checks passed"],
  [[run("failed")], "0 of 1 check passed, 1 failed"],
  [[run("running")], "0 of 1 check passed, 1 running"],
  [[run("passed"), run("passed"), run("running"), run("running"), run("failed"), run("failed", "cancelled")], "2 of 6 checks passed, 1 failed, 1 cancelled, 2 running"],
  [[run("passed"), run("failed", "skipped")], "1 of 2 checks passed"],
])("%o reads %s", (runs, expected) => expect(describeCheckRuns(runs)).toBe(expected));

test.each([
  [[run("running"), run("failed", "cancelled"), run("failed")], "failed"],
  [[run("failed", "cancelled"), run("running")], "running"],
  [[run("passed"), run("failed", "cancelled")], "cancelled"],
  [[run("passed")], "passed"],
  [[], "passed"],
])("the overall result of %o is %s", (runs, expected) => expect(overallResult(runs)).toBe(expected));
