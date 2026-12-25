import { type MergeBlock, type PullRequest } from "../util";
import { ConflictMark } from "./ConflictMark";
import { FailedChecksMark } from "./FailedChecksMark";
import { PassedChecksMark } from "./PassedChecksMark";
import { BlockedMergeMark } from "./BlockedMergeMark";

// `mergeBlock`, when set, is why GitHub blocks the merge (mergeStateStatus BLOCKED).
export function ChecksMark({ checks, conflict, gap, mergeBlock }: { checks: PullRequest["checks"]; conflict: boolean; gap?: boolean; mergeBlock?: MergeBlock }) {
  if (conflict) return <ConflictMark checks={checks} />;
  if (checks.state === "pending" || checks.state === "none") return gap ? <span className="mark" /> : null;
  if (checks.state !== "passed") return <FailedChecksMark failing={checks.failing} />;
  return mergeBlock ? <BlockedMergeMark reason={mergeBlock} /> : <PassedChecksMark />;
}
