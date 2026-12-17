import { type PullRequestDiff } from "./types";

// Why the pull request cannot merge yet, or null. UNKNOWN mergeability (GitHub still computing it after a push) does not block.
export function describeMergeBlock(pr: PullRequestDiff, quality: number | null) {
  if (quality) return "Waiting for its code quality ticket";
  if (pr.isDraft) return "Draft";
  if (pr.mergeable === "CONFLICTING" || pr.mergeStateStatus === "DIRTY") return "Has conflicts";
  if (pr.mergeStateStatus === "BLOCKED") return "Blocked by branch rules";
  return null;
}
