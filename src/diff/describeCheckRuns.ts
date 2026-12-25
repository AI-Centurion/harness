import { type Run } from "./types";
import { type RunResult } from "./RunMark";

export const resultOf = (run: Run): RunResult => run.result ?? run.state;

const countOf = (runs: Run[], result: RunResult) => runs.filter((r) => resultOf(r) === result).length;

// "11 of 13 checks passed, 2 running", or "All 13 checks passed".
export function describeCheckRuns(runs: Run[]) {
  const passed = countOf(runs, "passed");
  if (runs.length === 1 && passed === 1) return "1 check passed";
  if (passed === runs.length) return `All ${passed} checks passed`;
  const others = (["failed", "cancelled", "running"] as const).filter((r) => countOf(runs, r) > 0).map((r) => `${countOf(runs, r)} ${r}`);
  return [`${passed} of ${runs.length} ${runs.length === 1 ? "check" : "checks"} passed`, ...others].join(", ");
}

// The result that speaks for them all: the first of these that any run has.
export const overallResult = (runs: Run[]): RunResult => (["failed", "running", "cancelled"] as const).find((r) => countOf(runs, r) > 0) ?? "passed";
