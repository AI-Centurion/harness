//! The timer pane: a project's timers (db/timers.rs), changing them, and their runs (db/timer_runs.rs). A finding's
//! Chat button uses start_conversation. Prompts, answers and findings may hold production details, so reads are
//! Private and changes Write in access.rs.

use std::collections::BTreeMap;

use harness_core::timers::local_timezone;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::commands::queue::{record_add, spawn_triager, write_then_triage};
use crate::db::{self, Timer, TimerRun, TimerSettings};
use crate::github_actions::{timer_results, GitHubTimerResults};
use crate::{home, with_db, Db};

/// Every timer, of every project, oldest first.
#[tauri::command(async)]
pub(crate) fn list_timers(db: State<Db>) -> Result<Vec<Timer>, String> {
    with_db(&db, |c| db::list_timers(c, None))
}

/// Adds a timer to `project` that starts a conversation with `prompt` each time `cron` matches, or with `repository`
/// (`owner/name`) a run on GitHub there, whose commands get that repository's `secrets`.
#[tauri::command(async)]
pub(crate) fn add_timer(app: AppHandle, project: String, cron: String, prompt: String, repository: Option<String>, secrets: Vec<String>) -> Result<Timer, String> {
    let added = with_db(&app.state::<Db>(), |c| db::add_timer(c, &project, TimerSettings { cron, prompt, repository, secrets }))?;
    published(&app, added)
}

/// Changes timer `id`'s settings, which are `add_timer`'s.
#[tauri::command(async)]
pub(crate) fn update_timer(app: AppHandle, id: i64, cron: String, prompt: String, repository: Option<String>, secrets: Vec<String>) -> Result<Timer, String> {
    let updated = with_db(&app.state::<Db>(), |c| db::update_timer(c, id, TimerSettings { cron, prompt, repository, secrets }))?;
    published(&app, updated)
}

/// Pauses or resumes timer `id`.
#[tauri::command(async)]
pub(crate) fn pause_timer(app: AppHandle, id: i64, paused: bool) -> Result<Timer, String> {
    let changed = with_db(&app.state::<Db>(), |c| db::set_timer_paused(c, id, paused))?;
    published(&app, changed)
}

/// Deletes timer `id` with its runs and findings. Returns it when a repository's workflow may still fire it, as it then
/// stays until its pull request is merged.
#[tauri::command(async)]
pub(crate) fn delete_timer(app: AppHandle, id: i64) -> Result<Option<Timer>, String> {
    let db = app.state::<Db>();
    let kept = || with_db(&db, |c| Ok(db::list_timers(c, None)?.into_iter().find(|t| t.id == id)));
    with_db(&db, |c| db::remove_timer(c, id))?;
    if kept()?.is_some() {
        crate::timers::publish_waiting(&app);
    }
    kept()
}

/// `timer` as it is once its change is in a pull request, which it waits for only on GitHub. What went wrong is in its
/// `publish_error`: the change is kept, and tried again.
fn published(app: &AppHandle, timer: Timer) -> Result<Timer, String> {
    if timer.runs_on_mac() {
        return Ok(timer);
    }
    crate::timers::publish_waiting(app);
    with_db(&app.state::<Db>(), |c| db::timer(c, timer.id))
}

/// Where `project`'s timers can run on GitHub.
#[derive(Serialize)]
pub(crate) struct GitHubTimerOptions {
    /// Its GitHub repositories, as `owner/name`.
    repositories: Vec<String>,
    /// The time zone GitHub will read their cron strings in: this Mac's, as `Europe/Amsterdam`.
    timezone: Option<String>,
}

#[tauri::command(async)]
pub(crate) fn github_timer_options(db: State<Db>, project: String) -> Result<GitHubTimerOptions, String> {
    let repositories = with_db(&db, |c| crate::timers::project_repositories(c, &project))?.into_iter().map(|(name, _)| name).collect();
    Ok(GitHubTimerOptions { repositories, timezone: local_timezone() })
}

/// The names of the secrets `repository`, one of `project`'s, has for a timer; never their values.
#[tauri::command(async)]
pub(crate) fn timer_secret_names(app: AppHandle, project: String, repository: String) -> Result<Vec<String>, String> {
    if !github_timer_options(app.state::<Db>(), project)?.repositories.contains(&repository) {
        return Err(format!("{repository} is not a repository of this project."));
    }
    crate::github_actions::secret_names(&home(&app)?, &repository)
}

/// The results of the timers of project `id` that run on GitHub, read there now.
#[tauri::command(async)]
pub(crate) fn github_timer_results(app: AppHandle, id: String) -> Result<Vec<GitHubTimerResults>, String> {
    let home = home(&app)?;
    let mut by_repository: BTreeMap<String, Vec<Timer>> = BTreeMap::new();
    for timer in with_db(&app.state::<Db>(), |c| db::list_timers(c, Some(&id)))? {
        if let Some(repository) = timer.repository.clone() {
            by_repository.entry(repository).or_default().push(timer);
        }
    }
    Ok(by_repository.iter().flat_map(|(repository, timers)| timer_results(&home, repository, timers)).collect())
}

/// Timer `id`'s runs, newest first, each with its findings and its agent's last answer: saved once its conversation
/// ended, else read from the transcript once the agent has finished its turn.
#[tauri::command(async)]
pub(crate) fn timer_runs(app: AppHandle, id: i64) -> Result<Vec<TimerRun>, String> {
    let mut runs = with_db(&app.state::<Db>(), |c| db::timer_runs(c, id))?;
    for run in runs.iter_mut().filter(|r| r.answer.is_none()) {
        run.answer = crate::timers::unsaved_answer(&app, run);
    }
    Ok(runs)
}

/// Records that the user opened run `id`, so it no longer counts in its timer's unread mark.
#[tauri::command(async)]
pub(crate) fn see_timer_run(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::set_run_seen(c, id))
}

/// Adds finding `id` to `project`'s queue as an item and starts its triager, as Add does, and records the item with
/// the finding, so its run shows that it made a ticket.
#[tauri::command]
pub(crate) async fn ticket_timer_finding(app: AppHandle, project: String, id: i64) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| {
            let db = app.state::<Db>();
            let finding = with_db(&db, |c| db::timer_finding(c, id))?;
            let (item, session) = record_add(&db, &project, &finding.text, &[], false)?;
            with_db(&db, |c| db::set_finding_ticket(c, id, item))?;
            Ok((item, session))
        },
        spawn_triager,
    )
    .await
}
