//! The GitHub issues labelled `triage` that the sidebar lists, and the issue pane's Triage and Won't fix buttons.

use std::path::Path;

use serde_json::Value;
use tauri::{AppHandle, Manager, State};

use crate::commands::queue::{record_add, spawn_triager, write_then_triage};
use crate::queue::QUEUE_LINK;
use crate::{db, git, with_db, Db};

/// The open issues labelled `triage` of the repository at `cwd`: `[{number, title, url}]` (git.rs `triage_issues`).
#[tauri::command]
pub(crate) async fn list_issues(cwd: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || git::triage_issues(Path::new(&cwd)))
        .await
        .map_err(|e| e.to_string())?
}

/// Issue `number` of the repository at `cwd`, with its labels and comments (git.rs `issue_detail`), saved for
/// `saved_issue`.
#[tauri::command(async)]
pub(crate) fn issue_detail(db: State<Db>, cwd: String, number: u32) -> Result<Value, String> {
    let issue = git::issue_detail(Path::new(&cwd), number)?;
    save_view(&db, &issue)?;
    Ok(issue)
}

/// The issue `issue_detail` last fetched for `number`, for the pane to show at once; None when it never was.
#[tauri::command(async)]
pub(crate) fn saved_issue(
    db: State<Db>,
    cwd: String,
    number: u32,
) -> Result<Option<Value>, String> {
    let Some(repository) = git::origin_owner_name(Path::new(&cwd)) else {
        return Ok(None);
    };
    saved_view(
        &db,
        &format!("https://github.com/{repository}/issues/{number}"),
    )
}

/// The GitHub issue ticket `id` was made from, as `issue_detail` gives it.
#[tauri::command(async)]
pub(crate) fn ticket_issue(db: State<Db>, id: i64) -> Result<Value, String> {
    let issue = git::issue_at(&ticket_issue_url(&db, id)?)?;
    save_view(&db, &issue)?;
    Ok(issue)
}

/// The issue `ticket_issue` last fetched for ticket `id`; None when it never was.
#[tauri::command(async)]
pub(crate) fn saved_ticket_issue(db: State<Db>, id: i64) -> Result<Option<Value>, String> {
    saved_view(&db, &ticket_issue_url(&db, id)?)
}

fn ticket_issue_url(db: &Db, id: i64) -> Result<String, String> {
    with_db(db, |c| db::issue_url(c, id))?
        .ok_or_else(|| format!("T{id} was not made from a GitHub issue."))
}

/// Saves a fetched GitHub or Jira issue under its address.
pub(super) fn save_view(db: &Db, issue: &Value) -> Result<(), String> {
    with_db(db, |c| {
        db::save_issue_view(
            c,
            issue["url"].as_str().unwrap_or_default(),
            &issue.to_string(),
        )
    })
}

pub(super) fn saved_view(db: &Db, url: &str) -> Result<Option<Value>, String> {
    Ok(with_db(db, |c| db::issue_view(c, url))?.and_then(|data| serde_json::from_str(&data).ok()))
}

/// The completed tickets of `project` whose GitHub or Jira issue could not be marked done, until dismissed.
#[tauri::command(async)]
pub(crate) fn issue_errors(db: State<Db>, project: String) -> Result<Vec<db::IssueError>, String> {
    with_db(&db, |c| db::issue_errors(c, &project))
}

#[tauri::command(async)]
pub(crate) fn dismiss_issue_error(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::clear_issue_error(c, id))
}

/// Adds issue `number` of the repository at `cwd` to `project`'s queue as a task linked to the issue, and starts its
/// triager. On GitHub the issue swaps `triage` for `in progress` and gets a comment linking the ticket; a GitHub
/// failure there goes to the log, as the task is already in the queue.
#[tauri::command]
pub(crate) async fn triage_issue(
    app: AppHandle,
    project: String,
    cwd: String,
    number: u32,
) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| {
            let folder = Path::new(&cwd);
            let issue = git::issue_detail(folder, number)?;
            let db = app.state::<Db>();
            save_view(&db, &issue)?;
            let (id, session) = record_add(
                &db,
                &project,
                issue["text"].as_str().unwrap_or_default(),
                &[],
                false,
            )?;
            with_db(&db, |c| {
                db::set_issue_url(c, id, issue["url"].as_str().unwrap_or_default())
            })?;
            let comment =
                format!("Harness ticket [T{id}]({QUEUE_LINK}{id}) now tracks this issue.");
            if let Err(e) = git::take_on_issue(folder, number, &comment) {
                eprintln!("issues: #{number} in {cwd}: {e}");
            }
            Ok((id, session))
        },
        spawn_triager,
    )
    .await
}

/// Closes issue `number` of the repository at `cwd` as not planned, with `reason` as its comment.
#[tauri::command]
pub(crate) async fn wont_fix_issue(cwd: String, number: u32, reason: String) -> Result<(), String> {
    let reason = reason.trim().to_string();
    if reason.is_empty() {
        return Err("Write why it won't be fixed.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        git::close_issue(Path::new(&cwd), &number.to_string(), Some(&reason), true)
    })
    .await
    .map_err(|e| e.to_string())?
}
