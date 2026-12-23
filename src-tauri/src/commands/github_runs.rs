//! The commands an item's agent started on GitHub, for the list of runs above its transcript.

use harness_core::run_on_github::{read_jobs, read_step_log, RunJob};
use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::db::{self, GithubRun};
use crate::{home, with_db, Db};

/// A run as the list shows it.
#[derive(Serialize)]
pub(crate) struct ListedRun {
    run_id: i64,
    command: String,
    url: String,
    started_at: String,
    /// How it ended, in GitHub's word; None while it goes on.
    conclusion: Option<String>,
    finished_at: Option<String>,
}

impl From<GithubRun> for ListedRun {
    fn from(run: GithubRun) -> Self {
        let (conclusion, finished_at) = run.result.map_or((None, None), |r| (Some(r.conclusion), r.finished_at));
        ListedRun { run_id: run.started.run_id, command: run.started.command, url: run.started.url, started_at: run.started_at, conclusion, finished_at }
    }
}

/// Item `item_id`'s runs that go on or ended a few minutes ago.
#[tauri::command(async)]
pub(crate) fn item_github_runs(app: AppHandle, item_id: i64) -> Result<Vec<ListedRun>, String> {
    let runs = with_db(&app.state::<Db>(), |c| db::recent_github_runs(c, item_id))?;
    Ok(runs.into_iter().map(ListedRun::from).collect())
}

/// The jobs and steps of run `run_id`, one of item `item_id`'s.
#[tauri::command(async)]
pub(crate) fn github_run_jobs(app: AppHandle, item_id: i64, run_id: i64) -> Result<Vec<RunJob>, String> {
    let run = with_db(&app.state::<Db>(), |c| db::item_github_run(c, item_id, run_id))?;
    read_jobs(&home(&app)?, &run)
}

/// The log of step `step` of job `job_id` of that run; None until GitHub has it.
#[tauri::command(async)]
pub(crate) fn github_step_log(app: AppHandle, item_id: i64, run_id: i64, job_id: i64, step: i64) -> Result<Option<String>, String> {
    let run = with_db(&app.state::<Db>(), |c| db::item_github_run(c, item_id, run_id))?;
    read_step_log(&home(&app)?, &run, job_id, step)
}
