import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { usePoll } from "../util";
import { type PullRequestDiff, type PullRequestStatus } from "./types";

// The pull request polled every 30 seconds (5 while `waiting` to merge) and at once when `reload` changes. Until the first
// fetch answers, the view saved by the last one (src-tauri/src/db.rs `pr_views`), with the state and checks of one quick
// `gh pr view` laid over it once that answers; after a failed fetch, the last good view, with the error in `refreshError`.
// `firstLoad`: the saved view is shown and neither has answered. `headMoved`: the quick answer has another head commit than
// the saved view, whose files, commits, reviewers and merge block are then out of date; its headRefOid is kept, so the
// files kept for it (useKeptFiles) give way to the full fetch's.
export function usePullRequest(cwd: string, number: number, waiting: boolean, reload: number) {
  const [fetched] = usePoll<PullRequestDiff>("pull_request_diff", cwd, true, waiting ? 5000 : 30000, number, undefined, reload);
  const [saved, setSaved] = useState<PullRequestDiff | null>(null);
  const [status, setStatus] = useState<{ cwd: string; status: PullRequestStatus } | null>(null);
  useEffect(() => {
    invoke<PullRequestDiff | null>("saved_pull_request_diff", { cwd, number }).then(setSaved, () => {});
    // A failed quick call changes nothing: the full fetch still answers.
    invoke<PullRequestStatus | null>("pull_request_status", { cwd, number }).then((s) => s && setStatus({ cwd, status: s }), () => {});
  }, [cwd, number]);
  const lastGood = useRef<PullRequestDiff | null>(null);
  if (fetched !== null && typeof fetched === "object") lastGood.current = fetched;
  const shown = lastGood.current ?? saved ?? fetched;
  const quick = fetched === null && status?.cwd === cwd && status.status.number === number ? status.status : null;
  const base = typeof shown === "object" ? shown : null;
  const headMoved = quick !== null && base !== null && quick.headRefOid !== base.headRefOid;
  const pr = quick && base ? laidOver(base, quick, headMoved) : shown;
  const refreshError = typeof fetched === "string" && pr !== fetched ? fetched : null;
  // Polls and reloads never set `fetched` back to null.
  const firstLoad = fetched === null && pr !== null && quick === null;
  return { fetched, pr, refreshError, firstLoad, headMoved };
}

// `quick` laid over the saved view `saved`; when `headMoved`, without the saved head commit's merge block and screenshot
// hold, and with its headRefOid.
function laidOver(saved: PullRequestDiff, quick: PullRequestStatus, headMoved: boolean): PullRequestDiff {
  if (!headMoved) return { ...saved, ...quick };
  return { ...saved, ...quick, headRefOid: saved.headRefOid, mergeBlock: undefined, lacksScreenshots: undefined };
}
