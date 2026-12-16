import { type PullRequestDiff } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { cancelMerge } from "./mergeActions";

export function MergeProgress({ pr, flow }: { pr: PullRequestDiff; flow: MergeFlow }) {
  return (
    <>
      <span className="muted" role="status">
        {flow.merge === "updating" || pr.headRefOid === flow.updatedFrom ? "Updating the branch…" : "Waiting for checks…"}
      </span>
      {flow.merge === "waiting" && <button onClick={() => cancelMerge(flow)}>Cancel</button>}
    </>
  );
}
