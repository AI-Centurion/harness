//! Reading a triager's output into the item's brief, or a question, or a move.

use super::*;

/// Saves the brief from the triager's output, or returns why there is none.
pub(super) fn finish(app: &AppHandle, id: i64, triager_session_id: &str, stdout: &[u8], stderr: &[u8]) -> Result<(), String> {
    let out: Value = serde_json::from_slice(stdout).map_err(|_| {
        let err = String::from_utf8_lossy(stderr);
        let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("it gave no answer");
        format!("The triager stopped: {last}")
    })?;
    let b = &out["structured_output"];
    if out["is_error"] == true || !b.is_object() {
        let why = out["result"].as_str().filter(|r| !r.is_empty()).unwrap_or("it returned no brief");
        return Err(format!("The triager failed: {why}"));
    }
    // An item for another project goes there without a word, and its triager there writes the brief.
    if let Some(session) = with_db(&app.state::<Db>(), |c| triage_move(c, id, triager_session_id, b))? {
        return crate::commands::queue::start_triager(app, id, &session);
    }
    let text = |k: &str| b[k].as_str().unwrap_or_default().trim().to_string();
    let files: Vec<String> = b["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(|f| format!("- {f}\n")).collect();
    let md = format!("## Files\n{}\n## Approach\n{}\n", files.concat(), text("approach"));
    let dir = brief_dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not save the ticket: {e}"))?;
    // Under a new name and renamed only once the row takes it, so a dropped run never replaces a kept brief.
    let tmp = dir.join(format!("{id}-{triager_session_id}.md"));
    std::fs::write(&tmp, md).map_err(|e| format!("Could not save the ticket: {e}"))?;
    // The user decides whether it merges by itself and where it runs: until their answer is in its text, the item asks
    // them. When the triager is very sure of GitHub and automerge, Harness writes both answers itself.
    let item = with_db(&app.state::<Db>(), |c| db::queue_item(c, id))?;
    let answered_automatically = answers_automatically(&item, b);
    let item = if answered_automatically { QueueItem { text: with_automatic_answers(&item.text), ..item } } else { item };
    let recommend = b["automerge"].as_bool().unwrap_or(false);
    let (automerge, clarify) = settle_automerge(&item, recommend, &text("automerge_reason"), sessions::Ask::list(&b["clarify"]));
    let clarify = settle_worker_location(&item.text, b, clarify);
    let brief = db::Brief {
        name: &text("name"),
        description: &text("description"),
        persona: &text("persona"),
        model: &text("model"),
        model_reason: &text("model_reason"),
        size: &text("size"),
        category: &text("category"),
        automerge,
        automerge_reason: &text("automerge_reason"),
        github_blocker: &text("github_blocker"),
        clarify: &clarify,
    };
    let db = app.state::<Db>();
    let kept = with_db(&db, |c| {
        let kept = db::finish_triage(c, id, triager_session_id, &brief)?;
        // Inside the lock, so the list never shows the new brief's row with the old file.
        if kept {
            if answered_automatically {
                // Read again, so a place the user picked while it was triaged stays.
                db::set_queue_text(c, id, &with_automatic_answers(&db::queue_item(c, id)?.text))?;
            }
            if !brief.github_blocker.is_empty() {
                keep_off_github(c, id)?;
            }
            triage_nest(c, id, b);
            std::fs::rename(&tmp, brief_path(app, id)?).map_err(|e| format!("Could not save the ticket: {e}"))?;
        }
        Ok(kept)
    });
    if !matches!(kept, Ok(true)) {
        let _ = std::fs::remove_file(&tmp);
    } else {
        push_ticket_to_issue(app, id);
        if !brief.clarify.is_empty() {
            // The item waits in Clarify; its conversation puts the questions to the user.
            crate::commands::queue::start_clarify_talk(app, id);
        }
        nudge();
    }
    kept.map(|_| ())
}
