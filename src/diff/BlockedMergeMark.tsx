import { MarkIcon } from "./MarkIcon";

// Checks passed, but GitHub blocks the merge: a padlock with a tick on it.
export function BlockedMergeMark() {
  const label = "Checks passed. Merge blocked by a required review or branch rule";
  return <MarkIcon tone="passed" label={label} tooltip={label} path="M1.5 5.5h9v5.5h-9zM3.5 5.5V3.5a2.5 2.5 0 0 1 5 0v2M4 8.3l1.4 1.4L8 7" />;
}
