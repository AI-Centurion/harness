import { invoke } from "../transport";
import { openLink, QUEUE_LINK } from "../util";
import { type PullRequestDiff } from "./types";
import { type MergeFlow } from "./useMergeFlow";
import { type MergeControlsProps } from "./MergeControls";

export function DeklonkActions({ pr, flow, deklonk, production, buttons }: Omit<MergeControlsProps, "request">) {
  return (
    <>
      {deklonk && (
        <button className="open" onClick={() => openLink(`${QUEUE_LINK}${deklonk}`)}>
          Open #{deklonk}
        </button>
      )}
      {!production && !deklonk && (
        <button className="open" onClick={() => startDeklonk(flow, pr, buttons.setDeklonkSent)}>
          Deklonk
        </button>
      )}
      {buttons.deklonkSent && (
        <span className="muted" role="status">
          {buttons.deklonkSent}
        </span>
      )}
    </>
  );
}

function startDeklonk(flow: MergeFlow, pr: PullRequestDiff, setSent: (text: string) => void) {
  flow.setMergeError(null);
  invoke<string>("add_finishing_item", { cwd: flow.cwd, kind: "deklonk", number: flow.number, title: pr.title, branch: pr.headRefName, note: "", manual: true })
    .then((r) => setSent(r === "skipped" ? "This pull request already has a deklonk item." : "Started a deklonk worker."))
    .catch((e) => flow.setMergeError(String(e)));
}
