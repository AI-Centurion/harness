import { type PullRequest } from "../util";
import { MarkIcon, WARNING_PATH } from "./MarkIcon";

export function ConflictMark({ checks }: { checks: PullRequest["checks"] }) {
  const tooltip = checks.state === "failed" ? `Has conflicts. Checks failed: ${checks.failing.join(", ")}` : "Has conflicts";
  return <MarkIcon tone="failed" label="Has conflicts" tooltip={tooltip} path={WARNING_PATH} />;
}
