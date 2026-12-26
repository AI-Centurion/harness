import { type PullRequestDiff } from "./types";
import { runThenReload } from "./mergeActions";
import { describeBlockedMerge, describeMergeBlock } from "./describeMergeBlock";
import { type MergeControlsProps } from "./MergeControls";
import { AutoMergeButton } from "./AutoMergeButton";
import { ReadyButton } from "./ReadyButton";
import { CodeQualityMenu } from "./CodeQualityMenu";
import { ConflictActions } from "./ConflictActions";

// Branch rules that require the branch to be up to date with the base make GitHub refuse the merge until it is.
// GitHub's auto-merge waits only on a base branch rule's requirements (BLOCKED); without one, `gh` merges at once.
// A branch that is behind gets auto-merge from "Update and merge". Only BLOCKED itself is what blocks it: not a code
// quality ticket, a draft or conflicts, whatever the reason GitHub's state has. While Harness holds the pull request for its
// screenshots it would turn auto-merge off again.
const offersAutoMerge = (pr: PullRequestDiff, blocked: string | null) =>
  pr.autoMergeAllowed && !pr.lacksScreenshots && pr.mergeStateStatus === "BLOCKED" && blocked === describeBlockedMerge(pr.mergeBlock) && pr.checks.state === "pending";

export function IdleActions({ pr, flow, quality, request, buttons }: MergeControlsProps) {
  const blocked = describeMergeBlock(pr, quality);
  const shownByStatusLabel = blocked === "Draft" || blocked === "Has conflicts";
  const behind = pr.mergeStateStatus === "BEHIND";
  return (
    <>
      <button ref={flow.mergeFocus.ref} className="primary" disabled={blocked !== null} onClick={() => flow.setMerge("confirm")}>
        {behind ? "Update and merge" : "Merge"}
      </button>
      {offersAutoMerge(pr, blocked) && <AutoMergeButton pr={pr} flow={flow} buttons={buttons} />}
      {/* "updating" hides both buttons until this returns. */}
      {behind && <button onClick={() => runThenReload(flow, "update_pull_request_branch", {}, (on) => flow.setMerge(on ? "updating" : "idle"))}>Update branch</button>}
      {pr.isDraft && <ReadyButton flow={flow} buttons={buttons} />}
      {blocked && !shownByStatusLabel && <span className="muted">{blocked}</span>}
      <CodeQualityMenu pr={pr} flow={flow} quality={quality} buttons={buttons} />
      {blocked === "Has conflicts" && <ConflictActions pr={pr} flow={flow} request={request} buttons={buttons} />}
    </>
  );
}
