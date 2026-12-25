//! Adding finishing items, and deleting, archiving or ending items.

use super::*;

/// Adds an item at the front of a project's queue for pull request `number` in folder `cwd`: `kind` `checks` fixes its
/// failed checks, `conflict` resolves its conflicts, `change` makes the change `note` asks for, and a code-quality
/// kind (queue.rs `CODE_QUALITY`) runs that step on it; `manual` when the user pressed the Code quality menu or Resolve conflicts (queue.rs `add_finishing`). Returns `added`, `started`, `joined` or `skipped`.
#[tauri::command]
#[allow(clippy::too_many_arguments, reason = "the page sends each field as an argument of its own")]
pub(crate) async fn add_finishing_item(app: AppHandle, cwd: String, kind: String, number: i64, title: String, branch: String, note: String, manual: Option<bool>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let pr = db::MergedPr { number, title, branch, note, into_branch: None, worktree: None, waits_for_user: false };
        let done = queue::add_finishing(&app, queue::Finishing { folder: &cwd, kind: &kind, pr, manual: manual.unwrap_or(false) })?;
        // A requested change, a checks fix or a conflict fix touches the item that opened the pull request.
        pr_action(&app, &cwd, number, if kind == "change" { "request change" } else { &kind });
        Ok(done.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Discards an item: archives it as deleted, closing its worker if it has one. The name stays for older phone clients.
#[tauri::command(async)]
pub(crate) fn delete_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    end_item(&app, id, true, "discard")
}

/// Archives an item in any state, closing its worker if it has one; with `close_pr`, closes its open pull request first.
/// Archived, it holds no working tree, and the pool takes the tree back.
#[tauri::command]
pub(crate) async fn archive_item(app: AppHandle, id: i64, close_pr: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let item = with_db(&app.state::<Db>(), |c| db::queue_item(c, id))?;
        if let (true, Some(n), Some(folder)) = (close_pr, item.pr_number, item.pr_folder.as_deref()) {
            let n = n.to_string();
            let state = git::run("gh", Path::new(folder), &["pr", "view", &n, "--json", "state", "--jq", ".state"])?;
            if state.trim() == "OPEN" {
                git::run("gh", Path::new(folder), &["pr", "close", &n])?;
            }
        }
        end_item(&app, id, false, "archive")
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Moves an item waiting on its checks out of them, by the user's say: `done` archives it, `failed` sets it to Work
/// failed, `queued` puts it back in the queue in the same place for a new worker. Its worker is closed if it still runs,
/// and its working tree is given back to the pool.
#[tauri::command]
pub(crate) async fn leave_checks(app: AppHandle, id: i64, to: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let db = app.state::<Db>();
        let item = with_db(&db, |c| db::queue_item(c, id))?;
        if item.state != "checks" {
            return Err(format!("Task {id} is {}: only a task waiting on its checks can be moved out of them.", item.state));
        }
        let state = match to.as_str() {
            "done" => return end_item(&app, id, false, "archive"),
            "failed" => "work_failed",
            "queued" => "queued",
            _ => return Err(format!("A task waiting on its checks can be set to done, failed or queued, not {to}.")),
        };
        if !with_db(&db, |c| db::leave_checks_by_hand(c, id, state))? {
            return Err(format!("Task {id} is no longer waiting on its checks."));
        }
        with_db(&db, |c| db::add_event(c, id, "action", Some(if state == "queued" { "requeue" } else { "fail" })))?;
        if let Some(p) = &item.worker_pane {
            let _ = tmux::kill_pane(p);
            queue::record_usage(&app, &item);
        }
        queue::remove_worker_files(&app, id);
        queue::give_back_slot(&app, &item)?;
        queue::nudge();
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Archives item `id` (`deleted`: discarded), recording `action`, and closes its worker.
pub(super) fn end_item(app: &AppHandle, id: i64, deleted: bool, action: &str) -> Result<(), String> {
    end_item_if(app, id, deleted, action, |_| true).map(drop)
}

/// Discards item `id` as `delete_queue_item` does, but only if `discard` holds for the item as the database has it at
/// that moment, read under the same lock that archives it. Returns whether it was discarded.
pub(crate) fn discard_item_if(app: &AppHandle, id: i64, discard: impl FnOnce(&db::QueueItem) -> bool) -> Result<bool, String> {
    end_item_if(app, id, true, "discard", discard)
}

/// `end_item` when `end` holds for the item read under the lock that archives it; returns whether it ended.
fn end_item_if(app: &AppHandle, id: i64, deleted: bool, action: &str, end: impl FnOnce(&db::QueueItem) -> bool) -> Result<bool, String> {
    let db = app.state::<Db>();
    let ended = with_db(&db, |c| {
        let item = db::queue_item(c, id)?;
        if !end(&item) {
            return Ok(None);
        }
        db::add_event(c, id, "action", Some(action))?;
        db::archive_queue_item(c, id, deleted)?;
        Ok(Some(item))
    })?;
    let Some(item) = ended else { return Ok(false) };
    queue::close_linked_issue(app, id, deleted);
    if let Some(p) = &item.worker_pane {
        let _ = tmux::kill_pane(p);
        queue::record_usage(app, &item);
    }
    queue::remove_worker_files(app, id);
    queue::remove_brief(app, id);
    queue::nudge();
    Ok(true)
}
