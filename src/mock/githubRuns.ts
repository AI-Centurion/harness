// The commands agents started on GitHub: in busy-queue, the worker of dark-mode-toggle (item 100) has a run going on,
// one that failed and one that passed. The other items and scenarios have none.
import type { GithubRun, JobStep, RunJob } from "../githubRuns/types";

type Args = Record<string, unknown>;

export const ITEM_WITH_RUNS = 100;

const run = (run_id: number, command: string, started_at: string, over: Partial<GithubRun> = {}): GithubRun => ({
  run_id,
  command,
  url: `https://github.com/me/harness/actions/runs/${run_id}`,
  started_at,
  conclusion: null,
  finished_at: null,
  ...over,
});

const RUNS = [
  run(9001, "cargo test --workspace", "2026-12-01T11:56:25Z"),
  run(9002, "npm test", "2026-12-01T11:56:25Z", { conclusion: "failure", finished_at: "2026-12-01T11:58:12Z" }),
  run(9003, "npm run lint", "2026-12-01T11:56:25Z", { conclusion: "success", finished_at: "2026-12-01T11:57:08Z" }),
];

const step = (number: number, name: string, started_at: string, completed_at: string | null, conclusion: string | null = "success"): JobStep => ({
  number,
  name,
  status: completed_at ? "completed" : "in_progress",
  conclusion: completed_at && conclusion,
  started_at,
  completed_at,
});

const SETUP = [
  step(1, "Set up job", "2026-12-01T11:56:27Z", "2026-12-01T11:56:29Z"),
  step(2, "Run actions/checkout@v7", "2026-12-01T11:56:29Z", "2026-12-01T11:56:32Z"),
];

// Each run's one job, whose id is the run's.
const STEPS: Record<number, JobStep[]> = {
  9001: [...SETUP, step(3, "Install the packages a build of Harness needs on Linux", "2026-12-01T11:56:32Z", "2026-12-01T11:56:51Z"), step(4, "Run the command", "2026-12-01T11:56:51Z", null)],
  9002: [...SETUP, step(3, "Run the command", "2026-12-01T11:56:32Z", "2026-12-01T11:58:10Z", "failure")],
  9003: [...SETUP, step(3, "Run the command", "2026-12-01T11:56:32Z", "2026-12-01T11:57:06Z")],
};

const FAILED_LOG = [
  "##[group]Run npm test",
  "npm test",
  "##[endgroup]",
  " ✓ src/settings/Theme.test.tsx (6 tests) 212ms",
  " ✗ src/settings/DarkMode.test.tsx (4 tests | 1 failed) 187ms",
  "   → expected \"light\" to be \"dark\"",
  " Tests  1 failed | 1481 passed (1482)",
  "##[error]Process completed with exit code 1.",
].join("\n");

export function githubRunAnswers(busy: boolean) {
  return {
    item_github_runs: (a: Args) => (busy && a.itemId === ITEM_WITH_RUNS ? RUNS : []),
    github_run_jobs: (a: Args): RunJob[] => {
      const { run_id, conclusion } = RUNS.find((r) => r.run_id === a.runId)!;
      return [{ id: run_id, name: "command", status: conclusion ? "completed" : "in_progress", conclusion, steps: STEPS[run_id] }];
    },
    github_step_log: (a: Args) => (a.runId === 9002 && a.step === 3 ? FAILED_LOG : "##[group]Runner Image\nImage: ubuntu-24.04\n##[endgroup]\nDone."),
  };
}
