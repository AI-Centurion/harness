//! Recording each session's token usage, and the questions workers ask.

use super::*;

/// Records when a running worker or conversation starts and stops waiting on a question to the user.
pub(super) fn note_question(
    app: &AppHandle,
    claude: &Path,
    projects: &[db::Project],
    item: &QueueItem,
) -> Result<(), String> {
    let (true, Some(s), Some(p)) = (
        matches!(item.state.as_str(), "working" | "checks" | "talking"),
        &item.worker_session_id,
        projects.iter().find(|p| p.id == item.project_id),
    ) else {
        return Ok(());
    };
    let asking = sessions::turn(&sessions::records_dir(claude, &main_folder(app, p)?), s).1;
    let db = app.state::<Db>();
    let asked = with_db(&db, |c| db::last_event(c, item.id, &["asked", "answered"]))?.as_deref()
        == Some("asked");
    if asking != asked {
        with_db(&db, |c| {
            db::add_event(c, item.id, if asking { "asked" } else { "answered" }, None)
        })?;
    }
    Ok(())
}

/// Saves what the session whose transcript is `transcript` (`<session>.jsonl`) used for item `id`, as `role`. A failure
/// is only logged: usage is a record of the work, not part of it.
pub(super) fn save_usage(app: &AppHandle, id: i64, role: &str, transcript: &Path) {
    let (true, Some(dir), Some(session)) = (
        transcript.exists(),
        transcript.parent(),
        transcript.file_stem().and_then(|s| s.to_str()),
    ) else {
        return;
    };
    let u = sessions::usage(dir, session);
    if let Err(e) = with_db(&app.state::<Db>(), |c| {
        db::save_usage(c, id, role, session, &u)
    }) {
        eprintln!("queue: item {id}: usage: {e}");
    }
}

/// Saves what the worker or conversation of `item` has used so far; called as each of its sessions ends.
// shortcut: a conversation that fell back to another model keeps only its last session; save each if that matters.
pub fn record_usage(app: &AppHandle, item: &QueueItem) {
    let Some(transcript) = transcript_path(app, item) else {
        return;
    };
    let role = if item.kind.as_deref() == Some("conversation") {
        "conversation"
    } else {
        "worker"
    };
    save_usage(app, item.id, role, &transcript);
}

/// Where the transcript of `item`'s worker or conversation is: under its project's main folder, where it started.
/// None without a session, or when the project or the home folder cannot be found.
pub fn transcript_path(app: &AppHandle, item: &QueueItem) -> Option<PathBuf> {
    let session = item.worker_session_id.as_ref()?;
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, true)).ok()?;
    let folder = main_folder(app, projects.iter().find(|p| p.id == item.project_id)?).ok()?;
    Some(
        sessions::records_dir(&home(app).ok()?.join(".claude"), &folder)
            .join(format!("{session}.jsonl")),
    )
}
