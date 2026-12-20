import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { usePoll } from "../util";
import { type PullRequestDiff } from "./types";

// The pull request polled every 30 seconds (5 while `waiting` to merge) and at once when `reload` changes. Until the first
// fetch answers, the view saved by the last one (src-tauri/src/db.rs `pr_views`); after a failed fetch, the last good view,
// with the error in `refreshError`.
export function usePullRequest(cwd: string, number: number, waiting: boolean, reload: number) {
  const [fetched] = usePoll<PullRequestDiff>("pull_request_diff", cwd, true, waiting ? 5000 : 30000, number, undefined, reload);
  const [saved, setSaved] = useState<PullRequestDiff | null>(null);
  useEffect(() => {
    invoke<PullRequestDiff | null>("saved_pull_request_diff", { cwd, number }).then(setSaved, () => {});
  }, [cwd, number]);
  const lastGood = useRef<PullRequestDiff | null>(null);
  if (fetched !== null && typeof fetched === "object") lastGood.current = fetched;
  const pr = lastGood.current ?? saved ?? fetched;
  const refreshError = typeof fetched === "string" && pr !== fetched ? fetched : null;
  // True while the saved view is shown and the first fetch has not answered; polls and reloads never set `fetched` back to null.
  const firstLoad = fetched === null && pr !== null;
  return { fetched, pr, refreshError, firstLoad };
}
