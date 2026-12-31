import { type MergeBlock } from "../util";
import { MarkIcon } from "./MarkIcon";
import { WORKFLOW_SCOPE_COMMAND } from "./describeMergeBlock";

// Why GitHub blocks the merge, after the checks passed; a missing reason (an older list) counts as unknown.
export const describeChecksPassedBlock = (reason: MergeBlock | null | undefined) => {
  if (reason === "rule") return "Checks passed. Merge blocked by a required review or branch rule";
  if (reason === "workflow_scope") return `Checks passed. The GitHub login may lack permission to merge workflow changes; run ${WORKFLOW_SCOPE_COMMAND}`;
  return "Checks passed. GitHub reports the merge as blocked";
};

// Checks passed, but GitHub blocks the merge: a padlock with a tick on it.
export function BlockedMergeMark({ reason }: { reason: MergeBlock | null | undefined }) {
  const label = describeChecksPassedBlock(reason);
  return <MarkIcon tone="passed" label={label} tooltip={label} path="M1.5 5.5h9v5.5h-9zM3.5 5.5V3.5a2.5 2.5 0 0 1 5 0v2M4 8.3l1.4 1.4L8 7" />;
}
