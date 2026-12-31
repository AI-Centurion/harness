import { type PullRequestDiff } from "./types";
import { describeMergeBlock, hasConflicts } from "./describeMergeBlock";

export type PrStatus = { label: string; tone: "quiet" | "ready" | "warning" | "merged" | "checking" };

// Shown, shimmering, while GitHub has not yet said where a saved pull request stands.
export const CHECKING: PrStatus = { label: "Checking…", tone: "checking" };

// Where the pull request stands, in a word or two: the first of these that holds. `quality` is the code quality ticket
// it waits for, if any.
export function describePrStatus(pr: PullRequestDiff, quality: number | null): PrStatus {
  if (pr.state === "MERGED") return { label: `Merged into ${pr.baseRefName}`, tone: "merged" };
  if (pr.state !== "OPEN") return { label: "Closed", tone: "quiet" };
  if (pr.isDraft) return { label: "Draft", tone: "quiet" };
  if (hasConflicts(pr)) return { label: "Has conflicts", tone: "warning" };
  if (pr.checks.state === "failed") return { label: "Checks failed", tone: "warning" };
  if (pr.checks.state === "pending") return { label: "Checks running", tone: "quiet" };
  if (describeMergeBlock(pr, quality)) return { label: "Blocked", tone: "warning" };
  if (pr.mergeStateStatus === "BEHIND") return { label: `Behind ${pr.baseRefName}`, tone: "warning" };
  // GitHub is still working out whether it can merge.
  if (pr.mergeable === "UNKNOWN") return { label: "Open", tone: "quiet" };
  return { label: "Ready to merge", tone: "ready" };
}
