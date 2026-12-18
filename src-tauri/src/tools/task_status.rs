//! Setting a task's status, the replies to edits, and pausing the queue.

use super::*;

/// Refuses to edit task `id`'s text unless it is in `state` proposed, queued, hold or clarify, with the reason.
pub(super) fn refuse_edit(id: i64, state: &str) -> Result<(), String> {
    match state {
        "proposed" | "queued" | "hold" | "clarify" => Ok(()),
        "working" | "checks" => Err(format!("Task {id} is {state}: a worker has taken it, so its text can't change. Add a note instead.")),
        "triaging" => Err(format!("Task {id} is triaging: its brief is being written from its text. Edit it once it is queued.")),
        _ => Err(format!("Task {id} is {state}: only a proposed, queued, held or clarify task's text can change. Add a note instead.")),
    }
}

/// What `edit_task` did to task `id`, which was in `state`.
pub(super) fn edited_reply(id: i64, state: &str) -> String {
    match state {
        "proposed" => format!("Task {id} has its new text."),
        "hold" => format!(
            "Task {id} has its new text and is being triaged again; it goes back on hold after."
        ),
        _ => format!("Task {id} has its new text and is being triaged again."),
    }
}

/// The window command that takes task `id` from `state` to `to`: none when it is `to` already, an error unless it is
/// one of `from`.
pub(super) fn status_command(
    id: i64,
    state: &str,
    to: &str,
    from: &[&str],
) -> Result<Option<&'static str>, String> {
    if state == to {
        return Ok(None);
    }
    if !from.contains(&state) {
        return Err(format!(
            "Task {id} is {state}: only a {} task can be set to {to}.",
            from.join(" or ")
        ));
    }
    Ok(Some(match (state, to) {
        ("checks", _) => "leave_checks",
        (_, "hold") => "hold_queue_item",
        _ => "unhold_queue_item",
    }))
}

pub(super) async fn set_queue_paused(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let paused = args["paused"]
        .as_bool()
        .ok_or("paused must be true or false.")?;
    command(
        app,
        "set_queue_paused",
        json!({ "project": p.id, "on": paused }),
    )
    .await?;
    Ok(paused_reply(paused))
}

pub(super) fn paused_reply(paused: bool) -> String {
    String::from(if paused {
        "Paused the queue."
    } else {
        "Resumed the queue."
    })
}
