import { type PullRequestDiff } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { runThenReload } from "./mergeActions";
import { type IdleButtons } from "./useIdleButtons";

export function AutoMergeButton({ pr, flow, buttons }: { pr: PullRequestDiff; flow: MergeFlow; buttons: IdleButtons }) {
  return (
    <button disabled={buttons.scheduling} onClick={() => runThenReload(flow, "enable_auto_merge", { head: pr.headRefOid }, buttons.setScheduling)}>
      {buttons.scheduling ? "Turning on auto-merge…" : "Merge when checks pass"}
    </button>
  );
}
