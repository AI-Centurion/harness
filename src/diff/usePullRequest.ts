import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { usePoll } from "../util";
import { type PullRequestDiff } from "./types";
import { layQuickStatus, useQuickStatus } from "./quickStatus";

// The pull request polled every 30 seconds (5 while `waiting` to merge) and at once when `reload` changes. Until the first
// fetch answers, the view saved by the last one (src-tauri/src/db.rs `pr_views`), with the state and checks of one quick
// `gh pr view` laid over it once that answers; after a failed fetch, the last good view, with the error in `refreshError`.
// `firstLoad`: the saved view is shown and neither has answered. `headMoved`: the quick answer has another head commit than
// the saved view, whose files, commits, reviewers and merge block are then out of date; its headRefOid is kept, so the
// files kept for it (useKeptFiles) give way to the full fetch's.
export function usePullRequest(cwd: string, number: number, waiting: boolean, reload: number) {
  const [fetched] = usePoll<PullRequestDiff>("pull_request_diff", cwd, true, waiting ? 5000 : 30000, number, undefined, reload);
  const [saved, setSaved] = useState<PullRequestDiff | null>(null);
  useEffect(() => {
    invoke<PullRequestDiff | null>("saved_pull_request_diff", { cwd, number }).then(setSaved, () => {});
  }, [cwd, number]);
  const quick = useQuickStatus(cwd, number);
  const lastGood = useRef<PullRequestDiff | null>(null);
  if (fetched !== null && typeof fetched === "object") lastGood.current = fetched;
  const { pr, headMoved, firstLoad } = layQuickStatus(lastGood.current ?? saved ?? fetched, quick, fetched === null);
  const refreshError = typeof fetched === "string" && pr !== fetched ? fetched : null;
  return { fetched, pr, refreshError, firstLoad, headMoved };
}
