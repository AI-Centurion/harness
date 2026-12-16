import { type MergeFlow } from "./useMergeFlow";
import { runThenReload } from "./mergeActions";

export function AutoMergeOn({ flow }: { flow: MergeFlow }) {
  return (
    <>
      <span className="muted" role="status">
        GitHub will merge this when its checks pass.
      </span>
      <button disabled={flow.merge === "cancelling"} onClick={() => runThenReload(flow, "disable_auto_merge", {}, (on) => flow.setMerge(on ? "cancelling" : "idle"))}>
        Cancel
      </button>
    </>
  );
}
