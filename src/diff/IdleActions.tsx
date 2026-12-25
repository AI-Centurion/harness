import { type PullRequestDiff } from "./types";
import { runThenReload } from "./mergeActions";
import { describeBlockedMerge, describeMergeBlock } from "./describeMergeBlock";
import { type MergeControlsProps } from "./MergeControls";
import { type MergeFlow } from "./useMergeFlow";
import { AutoMergeButton } from "./AutoMergeButton";
import { ReadyButton } from "./ReadyButton";
import { CodeQualityMenu } from "./CodeQualityMenu";
import { ConflictActions } from "./ConflictActions";

// Branch rules that require the branch to be up to date with the base make GitHub refuse the merge until it is.
// GitHub's auto-merge waits only on a base branch rule's requirements (BLOCKED); without one, `gh` merges at once.
// A branch that is behind gets auto-merge from "Update and merge". Only BLOCKED itself is what blocks it: not a code
// quality ticket, a draft or conflicts, whatever the reason GitHub's state has.
const offersAutoMerge = (pr: PullRequestDiff, blocked: string | null) =>
  pr.autoMergeAllowed && pr.mergeStateStatus === "BLOCKED" && blocked === describeBlockedMerge(pr.mergeBlock) && pr.checks.state === "pending";

export function IdleActions({ pr, flow, quality, request, buttons }: MergeControlsProps) {
  const blocked = describeMergeBlock(pr, quality);
  const behind = pr.mergeStateStatus === "BEHIND";
  return (
    <>
      <MergeButton flow={flow} blocked={blocked} behind={behind} />
      {offersAutoMerge(pr, blocked) && <AutoMergeButton pr={pr} flow={flow} buttons={buttons} />}
      {behind && <UpdateBranchButton flow={flow} />}
      {pr.isDraft && <ReadyButton flow={flow} buttons={buttons} />}
      <BlockedReason blocked={blocked} />
      <CodeQualityMenu pr={pr} flow={flow} quality={quality} buttons={buttons} />
      {blocked === "Has conflicts" && <ConflictActions pr={pr} flow={flow} request={request} buttons={buttons} />}
    </>
  );
}

const MergeButton = ({ flow, blocked, behind }: { flow: MergeFlow; blocked: string | null; behind: boolean }) => (
  <button ref={flow.mergeFocus.ref} className="primary" disabled={blocked !== null} onClick={() => flow.setMerge("confirm")}>
    {behind ? "Update and merge" : "Merge"}
  </button>
);

// "updating" hides both buttons until this returns.
const UpdateBranchButton = ({ flow }: { flow: MergeFlow }) => (
  <button onClick={() => runThenReload(flow, "update_pull_request_branch", {}, (on) => flow.setMerge(on ? "updating" : "idle"))}>Update branch</button>
);

// Why it cannot merge, unless the status label at the top already says so.
const BlockedReason = ({ blocked }: { blocked: string | null }) => {
  const shownByStatusLabel = blocked === "Draft" || blocked === "Has conflicts";
  return blocked && !shownByStatusLabel && <span className="muted">{blocked}</span>;
};
