//! Editing, revising, holding, moving an item and setting it overnight.

use super::*;

/// Replaces the text of item `id`, which no worker has taken, with `text`, and keeps the old text in its history. A
/// clarify item is answered (`answer_clarify`); a queued or held one is triaged again, as its brief came from the old
/// text (`db::edit_queue_text`); a proposed one has no brief yet and only takes the new text.
#[tauri::command]
pub(crate) async fn edit_queue_text(app: AppHandle, id: i64, text: String) -> Result<(), String> {
    let old = with_db(&app.state::<Db>(), |c| db::queue_item(c, id))?;
    if old.state == "clarify" {
        return answer_clarify(app, id, text).await;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let text = text.trim();
        if text.is_empty() {
            return Err("Write the task's new text.".to_string());
        }
        let db = app.state::<Db>();
        let session = uuid::Uuid::new_v4().to_string();
        if !with_db(&db, |c| db::edit_queue_text(c, id, text, &session))? {
            return Err(format!("Task {id} has been taken by a worker, so its text can't change. Add a note instead."));
        }
        with_db(&db, |c| db::add_queue_note(c, id, &format!("Text before it was edited:\n\n{}", old.text)))?;
        with_db(&db, |c| db::add_event(c, id, "action", Some("edited")))?;
        if with_db(&db, |c| db::queue_item(c, id))?.state == "triaging" {
            return start_triager(&app, id, &session);
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Starts the worker again on an item whose worker failed or was ended, without a new brief.
#[tauri::command(async)]
pub(crate) fn retry_work(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::retry_work(c, id))?;
    with_db(&db, |c| db::add_event(c, id, "action", Some("restart")))?;
    queue::nudge();
    Ok(())
}

/// Sends a held item back to its triager with the user's note and the current brief, and keeps the note in its history.
/// The new brief puts the item at the bottom of the queue (db::finish_triage).
#[tauri::command]
pub(crate) async fn revise_queue_item(app: AppHandle, id: i64, note: String) -> Result<(), String> {
    write_then_triage(app, move |app| record_request_changes(&app.state::<Db>(), id, &note).map(|session| (id, session)), spawn_triager).await
}

/// Moves held item `id` back to Triaging with the user's `note`, kept in its history, and a "message" event; returns
/// its triager's session.
pub(super) fn record_request_changes(db: &Db, id: i64, note: &str) -> Result<String, String> {
    let note = note.trim();
    if note.is_empty() {
        return Err("Write what to change.".to_string());
    }
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| db::start_triage(c, id, &session, Some(note)))?;
    with_db(db, |c| db::add_queue_note(c, id, &format!("Requested changes:\n\n{note}")))?;
    with_db(db, |c| db::add_event(c, id, "action", Some("message")))?;
    Ok(session)
}

/// Puts a queued item on hold while the user writes what to change.
#[tauri::command(async)]
pub(crate) fn hold_queue_item(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::set_queue_state(c, id, "hold"))
}

/// Moves a queued or held item to the bottom of another project's queue and starts its triager there, as its brief was
/// written for the old project. Starting the triager nudges the queue, so the old project may start its next item.
#[tauri::command]
pub(crate) async fn move_queue_item_to_project(app: AppHandle, id: i64, project: String) -> Result<(), String> {
    write_then_triage(app, move |app| record_move(&app.state::<Db>(), id, &project).map(|session| (id, session)), spawn_triager).await
}

/// Moves item `id` to `project` and back to Triaging (`move_item`); returns its triager's session.
pub(super) fn record_move(db: &Db, id: i64, project: &str) -> Result<String, String> {
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| queue::move_item(c, id, project, Some(&session)))?;
    Ok(session)
}

/// Returns an item on hold to the queue, in the same place.
#[tauri::command(async)]
pub(crate) fn unhold_queue_item(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::set_queue_state(c, id, "queued"))?;
    queue::nudge();
    Ok(())
}

/// Marks an item to start overnight (queue.rs `to_start`), or clears the mark.
#[tauri::command(async)]
pub(crate) fn set_queue_item_overnight(db: State<Db>, id: i64, on: bool) -> Result<(), String> {
    with_db(&db, |c| {
        db::set_queue_overnight(c, id, on)?;
        // A stopped item never starts overnight, so marking it puts it back in the queue.
        if on { db::retry_work(c, id)?; }
        Ok(())
    })?;
    queue::nudge();
    Ok(())
}
