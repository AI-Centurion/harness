import { type PullRequestDiff, type SendRequest } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { type IdleButtons } from "./useIdleButtons";
import { AutoMergeOn } from "./AutoMergeOn";
import { IdleActions } from "./IdleActions";
import { MergeProgress } from "./MergeProgress";
import { ConfirmMerge } from "./ConfirmMerge";
import { ScreenshotHoldNote } from "./ScreenshotHold";

export type MergeControlsProps = { pr: PullRequestDiff; flow: MergeFlow; quality: number | null; request: SendRequest; buttons: IdleButtons };

export function MergeControls(props: MergeControlsProps) {
  if (props.pr.state !== "OPEN") return null;
  return (
    <>
      <MergeStep {...props} />
      {props.pr.lacksScreenshots && <ScreenshotHoldNote />}
    </>
  );
}

// The buttons or the progress of the step the merge is at.
function MergeStep(props: MergeControlsProps) {
  const { pr, flow } = props;
  if (pr.autoMergeRequest) return <AutoMergeOn flow={flow} />;
  if (flow.merge === "idle") return <IdleActions {...props} />;
  if (flow.merge === "updating" || flow.merge === "waiting") return <MergeProgress pr={pr} flow={flow} />;
  return <ConfirmMerge pr={pr} flow={flow} />;
}
