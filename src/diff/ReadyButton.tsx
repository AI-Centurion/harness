import { type MergeFlow } from "./useMergeFlow";
import { runThenReload } from "./mergeActions";
import { type IdleButtons } from "./useIdleButtons";

export function ReadyButton({ flow, buttons }: { flow: MergeFlow; buttons: IdleButtons }) {
  return (
    <button disabled={buttons.readying} onClick={() => runThenReload(flow, "ready_pull_request", {}, buttons.setReadying)}>
      {buttons.readying ? "Marking ready…" : "Ready for review"}
    </button>
  );
}
