import { usePoll } from "../util";

// What a timer did on GitHub (github_actions/timers/results.rs): how many runs it had in the last 7 days, its last
// runs, newest first, and its open issues, which are its findings. `workflow_state` is GitHub's name for whether it
// still fires the timer, null while there is no workflow; `error` says why the results could not be read.
export type GitHubTimerResults = { timer: number; runs_this_week: number; runs: GitHubTimerRun[]; findings: TimerIssue[]; workflow_state: string | null; error: string | null };
// `conclusion` is GitHub's, such as "success" or "failure"; null until the run has ended.
export type GitHubTimerRun = { url: string; started: string; conclusion: string | null };
export type TimerIssue = { number: number; title: string; url: string; updated: string };

// The results of the project's timers on GitHub, asked again every 5 minutes while `open`, and at once when `reload`
// changes. An error message when none could be read, null until the first answer.
export function useGitHubTimerResults(project: string, open: boolean, reload?: number): GitHubTimerResults[] | string | null {
  const [results] = usePoll<GitHubTimerResults[]>("github_timer_results", "", open, 300_000, undefined, undefined, reload, project);
  return results;
}

// Timer `id`'s results among the answer of useGitHubTimerResults, when it has them.
export function resultsOfTimer(results: GitHubTimerResults[] | string | null, id: number): GitHubTimerResults | undefined {
  return Array.isArray(results) ? results.find((r) => r.timer === id) : undefined;
}

const counted = (n: number, one: string) => `${n} ${one}${n === 1 ? "" : "s"}`;

// Why the timer may not run or its results are missing, for a warning; null when all is well.
export function resultsWarning(r: GitHubTimerResults): string | null {
  if (r.error) return "Results could not be read";
  return r.workflow_state?.startsWith("disabled") ? "Switched off on GitHub" : null;
}

// The results in a few words, such as "24 runs, 1 open finding"; `period` follows the runs where no tooltip can say it.
export function resultsSummary(r: GitHubTimerResults, period = ""): string {
  const failed = r.runs.find((run) => run.conclusion !== null)?.conclusion === "failure";
  return `${counted(r.runs_this_week, "run")}${period}, ${counted(r.findings.length, "open finding")}${failed ? ", last run failed" : ""}`;
}
