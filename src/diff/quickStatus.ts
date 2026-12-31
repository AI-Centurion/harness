import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { type PullRequestDiff, type PullRequestStatus } from "./types";

// Pull request `number`'s quick status (`pull_request_status`), asked once on opening; null until it answers, when it
// fails or answers nothing, and when it was asked for another pull request.
export function useQuickStatus(cwd: string, number: number): PullRequestStatus | null {
  const [answer, setAnswer] = useState<{ cwd: string; status: PullRequestStatus } | null>(null);
  useEffect(() => {
    // A failed quick call changes nothing: the full fetch still answers.
    invoke<PullRequestStatus | null>("pull_request_status", { cwd, number }).then((s) => s && setAnswer({ cwd, status: s }), () => {});
  }, [cwd, number]);
  return answer?.cwd === cwd && answer.status.number === number ? answer.status : null;
}

// The view to show: `shown`, with `quick` laid over it while the full fetch is still out (`fetching`). `headMoved` and
// `firstLoad` as usePullRequest gives them.
export function layQuickStatus(shown: PullRequestDiff | string | null, quick: PullRequestStatus | null, fetching: boolean) {
  const current = fetching ? quick : null;
  const base = typeof shown === "object" ? shown : null;
  const headMoved = current !== null && base !== null && current.headRefOid !== base.headRefOid;
  const pr = current && base ? laidOver(base, current, headMoved) : shown;
  // Polls and reloads never set the full fetch back to null.
  return { pr, headMoved, firstLoad: fetching && pr !== null && current === null };
}

// `quick` laid over the saved view `saved`; when `headMoved`, without the saved head commit's merge block and screenshot
// hold, and with its headRefOid.
function laidOver(saved: PullRequestDiff, quick: PullRequestStatus, headMoved: boolean): PullRequestDiff {
  if (!headMoved) return { ...saved, ...quick };
  return { ...saved, ...quick, headRefOid: saved.headRefOid, mergeBlock: undefined, lacksScreenshots: undefined };
}
