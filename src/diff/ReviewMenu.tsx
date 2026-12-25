import { type RefObject } from "react";
import { type PullRequestDiff } from "./types";
import { type useApproval } from "./useApproval";
import { ActionMenu } from "./ActionMenu";

type Props = {
  pr: PullRequestDiff;
  approval: ReturnType<typeof useApproval>;
  // Gets the focus back when the request dialog closes.
  requestButton: RefObject<HTMLButtonElement | null>;
  onRequestChanges: () => void;
};

// "Review": approve, or ask for changes. Without a review request, approving offers to add yourself first. GitHub
// refuses reviews of your own pull request, so there, and once you approved, Request changes is a button of its own.
export function ReviewMenu({ pr, approval, requestButton, onRequestChanges }: Props) {
  const approved = approval.approve === "approved";
  if (approved || (pr.mine && !pr.reviewRequested))
    return (
      <>
        {approved && <span className="muted">Approved</span>}
        <button ref={requestButton} className="open" onClick={onRequestChanges}>
          Request changes
        </button>
      </>
    );
  if (approval.approve === "approving")
    return (
      <button className="open" disabled>
        Approving…
      </button>
    );
  return (
    <ActionMenu label="Review" stateKey="review" button={requestButton}>
      {(close) => (
        <>
          <li role="none">
            <button role="menuitem" onClick={() => (close(), approval.start(pr.reviewRequested))}>
              {pr.reviewRequested ? "LGTM" : "Add me as reviewer and LGTM"}
            </button>
          </li>
          <li role="none">
            <button role="menuitem" onClick={() => (close(), onRequestChanges())}>
              Request changes
            </button>
          </li>
        </>
      )}
    </ActionMenu>
  );
}
