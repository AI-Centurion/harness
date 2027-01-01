//! An item's brief, history, name, notes, images, position and fields.

use super::*;

/// The brief's files and approach, in markdown.
#[tauri::command(async)]
pub(crate) fn queue_brief(app: AppHandle, id: i64) -> String {
    queue::brief(&app, id)
}

/// The item's notes and renames, oldest first (db::queue_history).
#[tauri::command(async)]
pub(crate) fn queue_history(db: State<Db>, id: i64) -> Result<Vec<db::HistoryEntry>, String> {
    with_db(&db, |c| db::queue_history(c, id))
}

/// Sets the item's title and records the old one in its history.
#[tauri::command(async)]
pub(crate) fn rename_queue_item(db: State<Db>, id: i64, name: String) -> Result<(), String> {
    with_db(&db, |c| db::rename_queue_item(c, id, &name))
}

/// Adds a note to the item's history.
#[tauri::command(async)]
pub(crate) fn add_queue_note(db: State<Db>, id: i64, text: String) -> Result<(), String> {
    with_db(&db, |c| db::add_queue_note(c, id, &text))
}

/// One of an item's images, as a `data:` URL.
#[tauri::command(async)]
pub(crate) fn queue_image(app: AppHandle, path: String) -> Result<String, String> {
    if !attachments::is_saved(&app, &path) {
        return Err("This image is no longer on the Mac.".into());
    }
    git::data_url(&std::fs::read(&path).map_err(|e| e.to_string())?)
}

/// Moves an item before `before`, or to the bottom when None.
#[tauri::command(async)]
pub(crate) fn move_queue_item(db: State<Db>, id: i64, before: Option<i64>) -> Result<(), String> {
    with_db(&db, |c| db::move_queue_item(c, id, before))?;
    queue::nudge();
    Ok(())
}

/// Pauses a queue item so it does not start (queue.rs `to_start`), or resumes it.
#[tauri::command(async)]
pub(crate) fn set_queue_item_paused(db: State<Db>, id: i64, on: bool) -> Result<(), String> {
    with_db(&db, |c| db::set_queue_paused(c, id, on))?;
    queue::nudge();
    Ok(())
}

/// Turns automerge on or off for an item: on, its pull request merges once its checks pass and its worker has finished.
#[tauri::command]
pub(crate) async fn set_automerge(db: State<'_, Db>, id: i64, on: bool) -> Result<(), String> {
    with_db(&db, |c| db::set_automerge(c, id, on))
}

/// Sets where an item's worker will run, `GitHub` or `Mac`, while no worker has started on it.
#[tauri::command]
pub(crate) async fn set_worker_location(app: AppHandle, id: i64, location: String) -> Result<(), String> {
    // It can wait seconds for a worker that is starting.
    tauri::async_runtime::spawn_blocking(move || queue::set_worker_location(&app, id, &location)).await.map_err(|e| e.to_string())?
}

/// Changes an item's `model` (one of tmux::MODELS), `size` (one of queue::SIZES) or `persona` (a persona's name, or empty for none).
#[tauri::command(async)]
pub(crate) fn set_queue_item(db: State<Db>, id: i64, field: String, value: String) -> Result<(), String> {
    with_db(&db, |c| {
        let known = match field.as_str() {
            "model" => tmux::MODELS.contains(&value.as_str()),
            "size" => queue::SIZES.contains(&value.as_str()),
            _ => value.is_empty() || personas::for_work(&personas::load(c)?.personas).any(|p| p.name == value),
        };
        if !known {
            return Err(format!("There is no {field} named {value}."));
        }
        db::set_queue_choice(c, id, &field, &value)?;
        // A worker running without a terminal changes model now; one in a terminal keeps it until its next start.
        if field == "model" && !value.is_empty() {
            if let Some(pane) = db::queue_item(c, id)?.worker_pane.filter(|p| switches_model_live(p)) {
                let _ = agent::set_model(&pane, &value);
            }
        }
        Ok(())
    })
}

/// Whether the agent in `pane` takes a new model at once: it runs on this Mac without a terminal. One in a terminal
/// changes it with `/model`, and one on GitHub keeps it until its next start.
pub(crate) fn switches_model_live(pane: &str) -> bool {
    agent::is_json(pane) && agent::remote_run(pane).is_none() && agent::alive(pane)
}
