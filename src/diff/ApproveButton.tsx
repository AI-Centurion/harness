import { type PullRequestDiff } from "./types";
import { useApproval } from "./useApproval";

// Without a request, offer to add yourself first; GitHub refuses reviews of your own pull request.
export function ApproveButton({ pr, approval }: { pr: PullRequestDiff; approval: ReturnType<typeof useApproval> }) {
  if (!pr.reviewRequested && pr.mine) return null;
  if (approval.approve === "approved") return <span className="muted">Approved</span>;
  return (
    <button className="open" disabled={approval.approve === "approving"} onClick={() => approval.start(pr.reviewRequested)}>
      {approval.approve === "approving" ? "Approving…" : pr.reviewRequested ? "LGTM" : "Add me as reviewer and LGTM"}
    </button>
  );
}
