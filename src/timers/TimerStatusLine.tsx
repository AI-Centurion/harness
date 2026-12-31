import { type GitHubTimerResults, resultsSummary, resultsWarning } from "./githubResults";
import { type Timer, waitingFor } from "./timers";

// The line under a GitHub timer's row: a warning when it may not run, else what its last change waits for, else its
// results. Nothing for a timer on the Mac.
export function TimerStatusLine({ timer, results }: { timer: Timer; results: GitHubTimerResults | undefined }) {
  const warning = results && resultsWarning(results);
  if (warning) return <div className="timer-status warning" title={results.error as string | undefined}>{warning}</div>;
  const waiting = waitingFor(timer);
  if (waiting) return <div className="timer-status">{waiting}</div>;
  if (!results?.workflow_state) return null;
  return <div className="timer-status" title="Runs in the last 7 days">{resultsSummary(results)}</div>;
}
