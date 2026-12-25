import { type PullRequestDiff } from "./types";
import { describeMergeBlock, hasConflicts } from "./describeMergeBlock";

export type PrStatus = { label: string; tone: "quiet" | "ready" | "warning" | "merged" };

// Where the pull request stands, in a word or two: the first of these that holds. `quality` is the code quality ticket
// it waits for, if any.
export function describePrStatus(pr: PullRequestDiff, quality: number | null): PrStatus {
  if (pr.state !== "OPEN") return describeShutStatus(pr);
  return describeHeldStatus(pr, quality) || describeMergeableStatus(pr);
}

const describeShutStatus = (pr: PullRequestDiff): PrStatus => (pr.state === "MERGED" ? { label: `Merged into ${pr.baseRefName}`, tone: "merged" } : { label: "Closed", tone: "quiet" });

// What holds an open pull request back, or null.
function describeHeldStatus(pr: PullRequestDiff, quality: number | null): PrStatus | null {
  if (pr.isDraft) return { label: "Draft", tone: "quiet" };
  if (hasConflicts(pr)) return { label: "Has conflicts", tone: "warning" };
  if (pr.checks.state === "failed") return { label: "Checks failed", tone: "warning" };
  if (pr.checks.state === "pending") return { label: "Checks running", tone: "quiet" };
  if (describeMergeBlock(pr, quality)) return { label: "Blocked", tone: "warning" };
  return null;
}

function describeMergeableStatus(pr: PullRequestDiff): PrStatus {
  if (pr.mergeStateStatus === "BEHIND") return { label: `Behind ${pr.baseRefName}`, tone: "warning" };
  // GitHub is still working out whether it can merge.
  if (pr.mergeable === "UNKNOWN") return { label: "Open", tone: "quiet" };
  return { label: "Ready to merge", tone: "ready" };
}
