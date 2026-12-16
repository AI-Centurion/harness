import { useEffect } from "react";
import { invoke } from "../transport";
import { joinNotes, type MergeFlow } from "./useMergeFlow";

type PendingMerge = { state: "waiting" | "merged" | "failed"; reviewer?: string; note?: string; error?: string };

// A merge waiting for checks runs in the back end (prs.rs `wait_to_merge`), so it goes on when this view closes.
// On opening, a wait still going shows as waiting; each 5 s reload while waiting asks how it ended.
function askPendingMerge(flow: MergeFlow, opening: boolean) {
  return invoke<PendingMerge | null>("pending_merge", { cwd: flow.cwd, number: flow.number }).then(
    (r) => showPendingMerge(flow, r, opening),
    () => {},
  );
}

function showPendingMerge(flow: MergeFlow, r: PendingMerge | null, opening: boolean) {
  if (!r) return;
  if (r.state === "waiting") {
    if (opening) flow.setMerge((m) => (m === "idle" ? "waiting" : m));
  } else if (r.state === "merged") {
    flow.finish(joinNotes(r.reviewer, r.note));
  } else if (r.state === "failed") {
    flow.fail(r.error ?? "");
  }
}

export function usePendingMerge(flow: MergeFlow, fetched: unknown) {
  useEffect(() => void askPendingMerge(flow, true), [flow.cwd, flow.number]);
  useEffect(() => {
    if (flow.merge === "waiting") void askPendingMerge(flow, false);
  }, [fetched]);
}
