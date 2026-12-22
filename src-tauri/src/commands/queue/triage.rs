//! Adding, confirming and retrying items, each followed by a triager run.

use super::*;

/// Starts a triager on an item already marked Triaging under `session`; a triager that cannot start marks it failed.
pub(crate) fn start_triager(app: &AppHandle, id: i64, session: &str) -> Result<(), String> {
    let started = start_or_fail(&app.state::<Db>(), id, session, || {
        queue::start(app, id, session)
    });
    // A Triaging item holds back the projects below its own.
    queue::nudge();
    started
}

/// Runs `start`; if it fails, marks item `id` failed with its error, unless a later run has taken the item from
/// `session` (`db::fail_triage`).
pub(super) fn start_or_fail(
    db: &Db,
    id: i64,
    session: &str,
    start: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    start().or_else(|e| with_db(db, |c| db::fail_triage(c, id, session, &e)))
}

/// `start_triager` on a thread of its own, so the button that asked returns at once: the start waits on a git fetch
/// behind a lock the whole app shares. The item shows as Triaging meanwhile.
pub(crate) fn spawn_triager(app: &AppHandle, id: i64, session: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(line) = describe_failed_start(id, start_triager(&app, id, &session)) {
            eprintln!("{line}");
        }
    });
}

/// The log line for item `id`'s triager start, when even marking it failed did not work.
pub(super) fn describe_failed_start(id: i64, started: Result<(), String>) -> Option<String> {
    started.err().map(|e| format!("queue: item {id}: {e}"))
}

/// What Add, Accept, Retry and Request changes share: runs `write`, the button's checks and database writes, off the
/// async runtime, then `start`s the triager of the item and session it returns (`spawn_triager`, which returns at
/// once). An error from `write` reaches the button, and no triager starts.
pub(crate) async fn write_then_triage<H: Send + 'static>(
    app: H,
    write: impl FnOnce(&H) -> Result<(i64, String), String> + Send + 'static,
    start: impl FnOnce(&H, i64, String) + Send + 'static,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (id, session) = write(&app)?;
        start(&app, id, session);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Adds an item at the bottom of the project's queue and starts its triager. `images` are paths `save_attachment`
/// returned; `agent_written` is set by the orchestrator's `add_task`.
#[tauri::command]
pub(crate) async fn add_queue_item(
    app: AppHandle,
    project: String,
    text: String,
    images: Vec<String>,
    agent_written: Option<bool>,
) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| {
            if !images.iter().all(|i| attachments::is_saved(app, i)) {
                return Err(
                    "An image of this item is no longer on the Mac. Remove it and add it again."
                        .into(),
                );
            }
            record_add(
                &app.state::<Db>(),
                &project,
                &text,
                &images,
                agent_written.unwrap_or(false),
            )
        },
        spawn_triager,
    )
    .await
}

/// Writes a new Triaging item with the trimmed `text` and its "add" event; returns its number and its triager's session.
pub(crate) fn record_add(
    db: &Db,
    project: &str,
    text: &str,
    images: &[String],
    agent_written: bool,
) -> Result<(i64, String), String> {
    let text = text.trim();
    if text.is_empty() && images.is_empty() {
        return Err("Write what the work is, or add an image.".to_string());
    }
    let session = uuid::Uuid::new_v4().to_string();
    let item = with_db(db, |c| {
        db::add_queue_item(c, project, text, images, &session, agent_written)
    })?;
    with_db(db, |c| db::add_event(c, item.id, "action", Some("add")))?;
    Ok((item.id, session))
}

/// Adds an item a conversation proposed: Triaging, with its triager started. Refused unless it is still proposed.
#[tauri::command]
pub(crate) async fn confirm_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| record_accept(&app.state::<Db>(), id).map(|session| (id, session)),
        spawn_triager,
    )
    .await
}

/// Moves proposed item `id` to Triaging with its "accept" event; returns its triager's session.
pub(super) fn record_accept(db: &Db, id: i64) -> Result<String, String> {
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| db::confirm_proposed(c, id, &session))?;
    with_db(db, |c| db::add_event(c, id, "action", Some("accept")))?;
    Ok(session)
}

/// Runs the triager again on an item whose triager failed.
#[tauri::command]
pub(crate) async fn retry_queue_item(app: AppHandle, id: i64) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| record_retry(&app.state::<Db>(), id).map(|session| (id, session)),
        spawn_triager,
    )
    .await
}

/// Moves failed item `id` back to Triaging with its "restart" event; returns its triager's session.
pub(super) fn record_retry(db: &Db, id: i64) -> Result<String, String> {
    let session = uuid::Uuid::new_v4().to_string();
    with_db(db, |c| db::start_triage(c, id, &session, None))?;
    with_db(db, |c| db::add_event(c, id, "action", Some("restart")))?;
    Ok(session)
}
