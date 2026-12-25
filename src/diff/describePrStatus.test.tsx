import { expect, test } from "vitest";
import { describePrStatus } from "./describePrStatus";
import { type PullRequestDiff } from "./types";
import { prd } from "./DiffView.helpers";

const label = (over: Record<string, unknown>, quality: number | null = null) => describePrStatus(prd(over) as PullRequestDiff, quality).label;

test.each([
  [{ state: "MERGED", isDraft: true }, "Merged into main"],
  [{ state: "CLOSED" }, "Closed"],
  [{ isDraft: true, checks: { state: "failed", failing: ["lint"] } }, "Draft"],
  [{ mergeable: "CONFLICTING" }, "Has conflicts"],
  [{ checks: { state: "failed", failing: ["lint"] }, mergeStateStatus: "BLOCKED" }, "Checks failed"],
  [{ checks: { state: "pending", failing: [] }, mergeStateStatus: "BLOCKED" }, "Checks running"],
  [{ mergeStateStatus: "BLOCKED" }, "Blocked"],
  [{ mergeStateStatus: "BEHIND" }, "Behind main"],
  [{ mergeable: "UNKNOWN" }, "Open"],
  [{}, "Ready to merge"],
  [{ checks: { state: "none", failing: [] } }, "Ready to merge"],
])("%o reads %s", (over, expected) => expect(label(over)).toBe(expected));

test("a code quality ticket blocks it", () => expect(label({}, 12)).toBe("Blocked"));
