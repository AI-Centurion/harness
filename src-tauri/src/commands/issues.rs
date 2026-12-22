//! The GitHub issues labelled `triage` that the sidebar lists, and the issue pane's Triage and Won't fix buttons.

use std::path::Path;

use tauri::{AppHandle, Manager};

use crate::commands::queue::{record_add, spawn_triager, write_then_triage};
use crate::queue::QUEUE_LINK;
use crate::{db, git, with_db, Db};

/// The open issues labelled `triage` of the repository at `cwd`: `[{number, title, url}]` (git.rs `triage_issues`).
#[tauri::command]
pub(crate) async fn list_issues(cwd: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || git::triage_issues(Path::new(&cwd)))
        .await
        .map_err(|e| e.to_string())?
}

/// Issue `number` of the repository at `cwd`, with its labels and comments (git.rs `issue_detail`).
#[tauri::command]
pub(crate) async fn issue_detail(cwd: String, number: u32) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || git::issue_detail(Path::new(&cwd), number))
        .await
        .map_err(|e| e.to_string())?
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
