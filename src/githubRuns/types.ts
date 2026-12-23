// src-tauri/src/commands/github_runs.rs `ListedRun`: a command an item's agent started on GitHub. `conclusion` is
// GitHub's word for how it ended; null while it goes on.
export type GithubRun = { run_id: number; command: string; url: string; started_at: string; conclusion: string | null; finished_at: string | null };

// harness-core/src/run_on_github/steps.rs `RunJob` and `JobStep`. `status` is "completed" once it ended.
export type JobStep = { number: number; name: string; status: string; conclusion: string | null; started_at: string | null; completed_at: string | null };
export type RunJob = { id: number; name: string; status: string; conclusion: string | null; steps: JobStep[] };
