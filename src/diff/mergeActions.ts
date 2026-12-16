import { invoke } from "../transport";
import { type Conflict, queueConflicts } from "../util";
import { joinNotes, type MergeFlow } from "./useMergeFlow";

export function mergeAtHead(flow: MergeFlow, head: string) {
  flow.setMerge("merging");
  flow.setMergeError(null);
  invoke<{ reviewer: string; note: string; conflicts: Conflict[] }>("merge_pull_request", { cwd: flow.cwd, number: flow.number, head }).then(({ reviewer, note, conflicts }) => {
    queueConflicts(flow.cwd, conflicts);
    flow.finish(joinNotes(reviewer, note));
  }, flow.fail);
}

// `afterHead`: the head commit before "Update and merge", so the wait holds back until GitHub shows the update.
function waitToMerge(flow: MergeFlow, afterHead: string) {
  return invoke("wait_to_merge", { cwd: flow.cwd, number: flow.number, afterHead }).then(() => flow.setMerge("waiting"), flow.fail);
}

export function startWaiting(flow: MergeFlow) {
  flow.setMergeError(null);
  flow.setUpdatedFrom("");
  void waitToMerge(flow, "");
}

export function cancelMerge(flow: MergeFlow) {
  if (flow.merge === "waiting") void invoke("cancel_wait_to_merge", { cwd: flow.cwd, number: flow.number }).catch(() => {});
  flow.mergeFocus.arm();
  flow.setMerge("idle");
}

type UpdateAndMerge = { state: "merged" | "scheduled" | "wait"; note?: string; conflicts?: Conflict[] };

export function updateAndMerge(flow: MergeFlow, head: string) {
  flow.setMerge("updating");
  flow.setMergeError(null);
  flow.setUpdatedFrom(head);
  invoke<UpdateAndMerge>("update_and_merge", { cwd: flow.cwd, number: flow.number, head }).then((r) => applyUpdateResult(flow, r, head), flow.fail);
}

function applyUpdateResult(flow: MergeFlow, r: UpdateAndMerge, head: string) {
  if (r.state === "merged") {
    queueConflicts(flow.cwd, r.conflicts);
    flow.finish(r.note ?? "");
  } else if (r.state === "wait") {
    void waitToMerge(flow, head);
  } else {
    flow.setMerge("idle");
    flow.reloadNow();
  }
}

// Runs `cmd` with `busy` on, shows its error with the merge's, then reloads the pull request.
export function runThenReload(flow: MergeFlow, cmd: string, args: Record<string, unknown>, busy: (on: boolean) => void) {
  busy(true);
  flow.setMergeError(null);
  invoke(cmd, { cwd: flow.cwd, number: flow.number, ...args })
    .catch((e) => flow.setMergeError(String(e)))
    .finally(() => {
      busy(false);
      flow.reloadNow();
    });
}
