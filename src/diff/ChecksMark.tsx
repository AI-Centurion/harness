import { type PullRequest } from "../util";
import { ConflictMark } from "./ConflictMark";
import { FailedChecksMark } from "./FailedChecksMark";
import { PassedChecksMark } from "./PassedChecksMark";
import { BlockedMergeMark } from "./BlockedMergeMark";

export function ChecksMark({ checks, conflict, gap, locked = false }: { checks: PullRequest["checks"]; conflict: boolean; gap: boolean; locked?: boolean }) {
  if (conflict) return <ConflictMark checks={checks} />;
  if (checks.state === "pending" || checks.state === "none") return gap ? <span className="mark" /> : null;
  if (checks.state !== "passed") return <FailedChecksMark failing={checks.failing} />;
  return locked ? <BlockedMergeMark /> : <PassedChecksMark />;
}
