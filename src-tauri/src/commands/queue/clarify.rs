//! Clarify: the conversation that asks the user about an item, and their answer.

use super::*;

pub(super) const CLARIFY: &str =
    crate::prompts::text(include_str!("../../../../prompts/messages/clarify.md"));
pub(super) const CLARIFY_AGAIN: &str = crate::prompts::text(include_str!(
    "../../../../prompts/messages/clarify-again.md"
));
pub(super) const BRIEF_WRONG: &str =
    crate::prompts::text(include_str!("../../../../prompts/messages/brief-wrong.md"));

/// The conversation that resolves `clarify` item `id` with the user: the one already open, or a new Opus conversation
/// seeded with the item and the triager's questions, which it puts to the user; or, when a worker found its brief wrong,
/// with the brief and the report. It answers through the `answer_task_questions` tool.
#[tauri::command]
pub(crate) async fn open_clarify(app: AppHandle, id: i64) -> Result<db::QueueItem, String> {
    tauri::async_runtime::spawn_blocking(move || clarify_talk(&app, id, false))
        .await
        .map_err(|e| e.to_string())?
}

/// Starts the conversation for `clarify` item `id` in the background, as soon as the triager asked or a worker found
/// its brief wrong (`clarify_talk` with `asked`). If it cannot start, the item stays in Clarify with a note saying
/// why, and opening the item tries again.
pub(crate) fn start_clarify_talk(app: &AppHandle, id: i64) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = clarify_talk(&app, id, true) {
            eprintln!("queue: item {id}: {e}");
            let note = format!("The conversation about its questions could not start: {e}\n\nOpen the item to try again.");
            let _ = with_db(&app.state::<Db>(), |c| db::add_queue_note(c, id, &note));
        }
    });
}

/// One at a time, so the start after triage and the user opening the item cannot both start a conversation.
pub(super) static CLARIFY_TALK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The open conversation about `clarify` item `id`'s questions, if any.
pub(super) fn clarify_conversation(
    app: &AppHandle,
    id: i64,
) -> Result<Option<db::QueueItem>, String> {
    Ok(with_db(&app.state::<Db>(), db::all_queue_items)?
        .into_iter()
        .find(|i| {
            i.state == "talking"
                && i.parent_id == Some(id)
                && i.spawn_kind.as_deref() == Some("clarify")
        }))
}

/// The conversation about `clarify` item `id`: the open one, or a new one (`open_clarify`). `asked`: the triager has
/// just asked its questions, so an open conversation gets them as a message.
pub(crate) fn clarify_talk(app: &AppHandle, id: i64, asked: bool) -> Result<db::QueueItem, String> {
    let _one = CLARIFY_TALK.lock().unwrap_or_else(|e| e.into_inner());
    if app.try_state::<tools::Tools>().is_none() {
        return Err("The Harness tools are not running, so a conversation could not send the answers back. Restart Harness.".into());
    }
    let db = app.state::<Db>();
    let item = with_db(&db, |c| db::queue_item(c, id))?;
    if item.state != "clarify" {
        return Err("This item has no open questions.".into());
    }
    let task = id.to_string();
    // As AskUserQuestion takes them: question, header, options and multiSelect.
    let questions = serde_json::to_string_pretty(&item.clarify).map_err(|e| e.to_string())?;
    if let Some(open) = clarify_conversation(app, id)? {
        // The triager asked again after this conversation sent the text back: it gets the new questions.
        if asked && !item.clarify.is_empty() {
            let pane = open
                .worker_pane
                .as_deref()
                .ok_or("Its conversation is not running. End it, then open the item again.")?;
            let text = crate::prompts::fill(
                CLARIFY_AGAIN,
                &[
                    ("task", &task),
                    ("text", &item.text),
                    ("questions", &questions),
                ],
            );
            tmux::send_auto(pane, &[], &text)?;
            with_db(&db, |c| {
                db::add_event(c, open.id, "action", Some("message"))
            })?;
            with_db(&db, |c| db::add_event(c, id, "action", Some("clarify")))?;
        }
        return Ok(open);
    }
    let text = match (&item.worker_report, item.clarify.is_empty()) {
        (Some(report), true) => {
            let brief = format!(
                "Description: {}\n\n{}",
                item.description.as_deref().unwrap_or_default(),
                queue::brief(app, id).trim()
            );
            crate::prompts::fill(
                BRIEF_WRONG,
                &[
                    ("task", &task),
                    ("text", &item.text),
                    ("brief", &brief),
                    ("report", report),
                ],
            )
        }
        _ => crate::prompts::fill(
            CLARIFY,
            &[
                ("task", &task),
                ("text", &item.text),
                ("questions", &questions),
            ],
        ),
    };
    let talk = queue::start_conversation(
        app,
        &item.project_id,
        &text,
        &item.images,
        Some("opus"),
        None,
    )?;
    with_db(&db, |c| db::set_spawn(c, talk.id, id, "clarify"))?;
    with_db(&db, |c| db::add_event(c, id, "action", Some("clarify")))?;
    with_db(&db, |c| db::queue_item(c, talk.id))
}

/// Replaces `clarify` item `id`'s text with `text`, which answers its questions, keeps the old text in its history,
/// ends the conversation that settled it, and starts its triager again.
#[tauri::command]
pub(crate) async fn answer_clarify(app: AppHandle, id: i64, text: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let text = text.trim();
        if text.is_empty() {
            return Err("Write the task's new text.".to_string());
        }
        let db = app.state::<Db>();
        let old = with_db(&db, |c| db::queue_item(c, id))?.text;
        let session = uuid::Uuid::new_v4().to_string();
        if !with_db(&db, |c| db::answer_clarify(c, id, text, &session))? {
            return Err(format!("Task {id} has no open questions."));
        }
        with_db(&db, |c| {
            db::add_queue_note(
                c,
                id,
                &format!("Text before the answers to its questions:\n\n{old}"),
            )
        })?;
        with_db(&db, |c| db::add_event(c, id, "action", Some("answered")))?;
        // The user chose to create the ticket and close: the conversation that settled it ends.
        if let Some(talk) = clarify_conversation(&app, id)? {
            crate::commands::terminals::end_conversation(&app, &talk)?;
        }
        start_triager(&app, id, &session)
    })
    .await
    .map_err(|e| e.to_string())?
}
