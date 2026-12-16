import { type PullRequestDiff, type SendRequest } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { type IdleButtons } from "./useIdleButtons";
import { AutoMergeOn } from "./AutoMergeOn";
import { IdleActions } from "./IdleActions";
import { MergeProgress } from "./MergeProgress";
import { ConfirmMerge } from "./ConfirmMerge";

export type MergeControlsProps = { pr: PullRequestDiff; flow: MergeFlow; deklonk: number | null; production: boolean; request: SendRequest; buttons: IdleButtons };

export function MergeControls(props: MergeControlsProps) {
  const { pr, flow } = props;
  if (pr.state !== "OPEN")
    return (
      <span className="muted" role="status">
        {pr.state === "MERGED" ? `Merged into ${pr.baseRefName}` : "Closed"}
      </span>
    );
  if (pr.autoMergeRequest) return <AutoMergeOn flow={flow} />;
  if (flow.merge === "idle") return <IdleActions {...props} />;
  if (flow.merge === "updating" || flow.merge === "waiting") return <MergeProgress pr={pr} flow={flow} />;
  return <ConfirmMerge pr={pr} flow={flow} />;
}
