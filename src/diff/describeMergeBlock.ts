import { type MergeBlock } from "../util";
import { type PullRequestDiff } from "./types";

// What gives the `gh` login the `workflow` scope, without which GitHub may block merging workflow changes.
export const WORKFLOW_SCOPE_COMMAND = "gh auth refresh -h github.com -s workflow";

// Why GitHub blocks the merge (mergeStateStatus BLOCKED), for its `mergeBlock`; missing from older views counts as unknown.
export function describeBlockedMerge(reason: MergeBlock | null | undefined) {
  if (reason === "rule") return "Blocked by branch rules";
  if (reason === "workflow_scope") return `The GitHub login may lack permission to merge workflow changes. Run ${WORKFLOW_SCOPE_COMMAND}`;
  return "GitHub reports the merge as blocked";
}

export const hasConflicts = (pr: PullRequestDiff) => pr.mergeable === "CONFLICTING" || pr.mergeStateStatus === "DIRTY";

// Why the pull request cannot merge yet, or null. UNKNOWN mergeability (GitHub still computing it after a push) does not block.
export function describeMergeBlock(pr: PullRequestDiff, quality: number | null) {
  if (quality) return "Waiting for its code quality ticket";
  if (pr.isDraft) return "Draft";
  if (hasConflicts(pr)) return "Has conflicts";
  if (pr.mergeStateStatus === "BLOCKED") return describeBlockedMerge(pr.mergeBlock);
  return null;
}
