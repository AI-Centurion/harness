//! Starting conversations and queue items.

use super::*;

/// Starts a conversation in the project, outside the queue, whose first message is `text` with `images` (paths
/// `save_attachment` returned), as the chat persona (`persona` may be None); returns its row, which list_all_queue lists.
#[tauri::command]
pub(crate) async fn start_conversation(
    app: AppHandle,
    project: String,
    text: String,
    images: Vec<String>,
    model: Option<String>,
    persona: Option<String>,
) -> Result<db::QueueItem, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if text.trim().is_empty() && images.is_empty() {
            return Err("Write what you want to talk about, or add an image.".to_string());
        }
        if !images.iter().all(|i| attachments::is_saved(&app, i)) {
            return Err("An image is no longer on the Mac. Remove it and add it again.".into());
        }
        queue::start_conversation(
            &app,
            &project,
            text.trim(),
            &images,
            model.as_deref(),
            persona.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// "Do it now": starts a queued or held item's worker at once, past its project's pause, the agent limit and the
/// project order (queue::force_start). Returns once the item is queued; the worker starts in the background.
#[tauri::command(async)]
pub(crate) fn start_queue_item_now(app: AppHandle, id: i64) -> Result<(), String> {
    // A held item goes back to the queue first: `db::start_work` takes only queued items.
    with_db(&app.state::<Db>(), |c| db::set_queue_state(c, id, "queued"))?;
    queue::force_start(&app, id);
    Ok(())
}

/// Ends a queue item's hold and its wait after its brief, so it starts as soon as a place is free (queue::start_now).
#[tauri::command(async)]
pub(crate) fn start_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    queue::start_now(&app, id)
}
