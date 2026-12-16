import { type PullRequestDiff } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { cancelMerge, mergeAtHead, startWaiting, updateAndMerge } from "./mergeActions";

const describeChecksForMerge = (state: string, behind: boolean) =>
  state === "failed" ? " Checks are failing." : state === "pending" && behind ? " Checks are still running." : "";

function labelConfirmButton(pr: PullRequestDiff, merging: boolean, behind: boolean, waitForChecks: boolean) {
  if (merging) return "Merging…";
  if (behind) return "Update, then squash and merge";
  return `Squash and merge into ${pr.baseRefName}${waitForChecks ? " when checks pass" : ""}`;
}

export function ConfirmMerge({ pr, flow }: { pr: PullRequestDiff; flow: MergeFlow }) {
  const behind = pr.mergeStateStatus === "BEHIND";
  const waitForChecks = !behind && pr.checks.state === "pending";
  const note = describeChecksForMerge(pr.checks.state, behind);
  const merging = flow.merge === "merging";
  const confirm = behind ? () => updateAndMerge(flow, pr.headRefOid) : waitForChecks ? () => startWaiting(flow) : () => mergeAtHead(flow, pr.headRefOid);
  return (
    <div
      className="confirm"
      onKeyDown={(e) => {
        if (e.key === "Escape" && flow.merge === "confirm") cancelMerge(flow);
      }}
    >
      {note && <span>{note}</span>}
      <button className="primary" disabled={merging} onClick={confirm}>
        {labelConfirmButton(pr, merging, behind, waitForChecks)}
      </button>
      <button autoFocus disabled={merging} onClick={() => cancelMerge(flow)}>
        Cancel
      </button>
    </div>
  );
}
