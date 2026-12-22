//! The message a triager gets for an item, and moving an item to another project.

use super::*;

/// What a triager's message adds after the item: a worker's report on the current brief, the user's note on it, that
/// the user edited it by hand, or that Harness wrote it for follow-up work on an open pull request.
pub(super) const TRIAGE_REPORT: &str =
    prompts::text(include_str!("../../../prompts/messages/triage-report.md"));
pub(super) const TRIAGE_NOTE: &str =
    prompts::text(include_str!("../../../prompts/messages/triage-note.md"));
pub(super) const TRIAGE_FOLLOW_UP: &str = prompts::text(include_str!(
    "../../../prompts/messages/triage-follow-up.md"
));
pub(super) const TRIAGE_EDITED: &str =
    prompts::text(include_str!("../../../prompts/messages/triage-edited.md"));
pub(super) const TRIAGE_AGENT_WRITTEN: &str = prompts::text(include_str!(
    "../../../prompts/messages/triage-agent-written.md"
));

/// What varies from run to run, after the fixed opening: the item, its images, and on a revision the note and the
/// current brief. The rest of the queue is left out, so no brief copies what blocks it; `to_start` works that out.
pub(super) fn message(app: &AppHandle, item: &QueueItem) -> String {
    let mut m = format!("The item to triage:\n\n{}\n", item.text.trim());
    if !item.images.is_empty() {
        m.push_str("\nImages that come with it; Read each one:\n");
        item.images
            .iter()
            .for_each(|i| m.push_str(&format!("- {i}\n")));
    }
    m.push_str(&latest_change(
        item,
        &current_brief(item, &brief(app, item.id)),
    ));
    if item.agent_written {
        m.push('\n');
        m.push_str(TRIAGE_AGENT_WRITTEN);
    }
    let (projects, nest) = with_db(&app.state::<Db>(), |c| {
        Ok((db::visible_projects(c, false)?, nest_message(c, item)))
    })
    .unwrap_or_default();
    m.push_str(&other_projects_section(&other_projects(
        projects,
        &item.project_id,
    )));
    m.push_str(&nest);
    m
}

/// The current brief as the triager reads it: the item's fields, then `brief`, the text of its brief file.
pub(super) fn current_brief(item: &QueueItem, brief: &str) -> String {
    format!(
        "The current brief:\n\nDescription: {}\nPersona: {}\nModel: {} ({})\nSize: {}\nCategory: {}\nAuto-merge: {} ({})\n\n{}\n",
        item.description.as_deref().unwrap_or_default(),
        item.persona.as_deref().filter(|p| !p.is_empty()).unwrap_or("none"),
        item.model.as_deref().unwrap_or_default(),
        item.model_reason.as_deref().unwrap_or_default(),
        item.size.as_deref().unwrap_or_default(),
        item.category.as_deref().unwrap_or_default(),
        if item.automerge { "yes" } else { "no" },
        item.automerge_reason.as_deref().unwrap_or_default(),
        brief.trim(),
    )
}

/// What the message says about the item's latest change, with the `current` brief (`current_brief`): the user's own
/// edit to the brief comes first, as it is the newest, then a worker's report, the user's note, or follow-up work
/// Harness added; empty for an item triaged for the first time.
pub(super) fn latest_change(item: &QueueItem, current: &str) -> String {
    let fill = |message: &str, more: &[(&str, &str)]| {
        format!(
            "\n{}",
            prompts::fill(message, &[more, &[("current", current)]].concat())
        )
    };
    if item.brief_edited {
        fill(TRIAGE_EDITED, &[])
    } else if let Some(report) = &item.worker_report {
        fill(TRIAGE_REPORT, &[("report", report.trim())])
    } else if let Some(note) = &item.note {
        fill(TRIAGE_NOTE, &[("note", note.trim())])
    } else if item.kind.is_some() {
        fill(TRIAGE_FOLLOW_UP, &[])
    } else {
        String::new()
    }
}

/// The projects among `projects` that are not archived and not `own`: those a triager's `move_to` may name.
pub(super) fn other_projects(projects: Vec<db::Project>, own: &str) -> Vec<db::Project> {
    projects
        .into_iter()
        .filter(|p| !p.archived && p.id != own)
        .collect()
}

/// What a triager's message ends with: the projects its `move_to` may name, with their ids, names and the paths of
/// their project contexts; empty when there are none.
pub(super) fn other_projects_section(others: &[db::Project]) -> String {
    if others.is_empty() {
        return String::new();
    }
    let mut s = String::from("\nThe other projects, which move_to may name (id: name, then the paths of its project contexts):\n");
    for p in others {
        let paths = p.context_paths();
        let paths = if paths.is_empty() {
            "no project contexts".to_string()
        } else {
            paths.join(", ")
        };
        s.push_str(&format!("- {}: {} ({paths})\n", p.id, p.name));
    }
    s
}

/// The project among `others` (`other_projects`) whose id is `move_to`, the triager's output.
pub(super) fn move_target<'a>(move_to: &str, others: &'a [db::Project]) -> Option<&'a db::Project> {
    others.iter().find(|p| p.id == move_to.trim())
}

/// When the triager's output `b` names another project in `move_to`, moves item `id` there (`record_triage_move`) and
/// returns the new triager session; None when it names none, its own project or an unknown one, or another run has
/// taken the item.
pub(super) fn triage_move(
    c: &rusqlite::Connection,
    id: i64,
    triager_session_id: &str,
    b: &Value,
) -> Result<Option<String>, String> {
    let Some(move_to) = b["move_to"].as_str() else {
        return Ok(None);
    };
    let Ok(item) = db::queue_item(c, id) else {
        return Ok(None);
    };
    let others = other_projects(db::visible_projects(c, false)?, &item.project_id);
    match move_target(move_to, &others) {
        Some(to) => record_triage_move(c, id, triager_session_id, &to.id),
        None => Ok(None),
    }
}

/// Moves item `id`, Triaging under `triager_session_id`, to the bottom of project `to`'s queue, Triaging again under a
/// new session (`move_item`), which it returns; None when another run has taken the item. All or nothing.
pub(super) fn record_triage_move(
    c: &rusqlite::Connection,
    id: i64,
    triager_session_id: &str,
    to: &str,
) -> Result<Option<String>, String> {
    let tx = c.unchecked_transaction().map_err(|e| e.to_string())?;
    if !db::hold_triaging(&tx, id, triager_session_id)? {
        return Ok(None);
    }
    let session = uuid::Uuid::new_v4().to_string();
    move_item(&tx, id, to, Some(&session))?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(Some(session))
}
