//! The task tools: list, move, rename, note, answer, edit, and adding a task or conversation.

use super::*;

pub(super) fn list_tasks(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let items = with_db(&app.state::<Db>(), |c| db::queue_items(c, &p.id))?;
    let list: Vec<Value> = items
        .iter()
        .map(|i| json!({ "task": i.id, "state": i.state, "title": i.description, "first_line": i.text.lines().next().unwrap_or_default() }))
        .collect();
    Ok(Value::from(list).to_string())
}

pub(super) async fn move_task(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let p = project(app, args)?;
    // The Move menu's command, which refuses a bad move (queue.rs `move_item`).
    command(
        app,
        "move_queue_item_to_project",
        json!({ "id": item.id, "project": p.id }),
    )
    .await?;
    Ok(format!(
        "Moved task {} to the bottom of {}'s queue; it is being triaged again there.",
        item.id, p.name
    ))
}

pub(super) async fn set_task_status(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let (to, from) = status(args)?;
    let Some(cmd) = status_command(item.id, &item.state, to, from)? else {
        return Ok(format!("Task {} is already {to}.", item.id));
    };
    let args = if cmd == "leave_checks" {
        json!({ "id": item.id, "to": to })
    } else {
        json!({ "id": item.id })
    };
    command(app, cmd, args).await?;
    Ok(format!("Task {} is now {to}.", item.id))
}

pub(super) async fn rename_task(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let name = text(args, "name", MAX_TITLE)?;
    if name.contains('\n') {
        return Err("name must be one line.".into());
    }
    command(
        app,
        "rename_queue_item",
        json!({ "id": item.id, "name": name }),
    )
    .await?;
    Ok(format!("Task {} is now titled {name}.", item.id))
}

pub(super) async fn add_task_note(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let note = text(args, "text", MAX_TEXT)?;
    command(
        app,
        "add_queue_note",
        json!({ "id": item.id, "text": note }),
    )
    .await?;
    Ok(format!("Added the note to task {}.", item.id))
}

pub(super) async fn answer_task_questions(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let new = text(args, "text", MAX_TEXT)?;
    command(app, "answer_clarify", json!({ "id": item.id, "text": new })).await?;
    Ok(format!(
        "Task {} has its new text and is being triaged again.",
        item.id
    ))
}

pub(super) async fn edit_task(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let new = text(args, "text", MAX_TEXT)?;
    refuse_edit(item.id, &item.state)?;
    command(
        app,
        "edit_queue_text",
        json!({ "id": item.id, "text": new }),
    )
    .await?;
    Ok(edited_reply(item.id, &item.state))
}

/// `add_task` or `start_conversation`: sends the `text` argument to a project's queue or to a new conversation.
pub(super) async fn send_text(app: &AppHandle, name: &str, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let task = text(args, "text", MAX_TEXT)?;
    let (cmd, reply) = send_text_command(name);
    command(
        app,
        cmd,
        json!({ "project": p.id, "text": task, "images": [], "agentWritten": true }),
    )
    .await?;
    Ok(String::from(reply))
}

/// The window command for `add_task` or `start_conversation`, and the reply once it has run.
pub(super) fn send_text_command(name: &str) -> (&'static str, &'static str) {
    if name == "add_task" {
        ("add_queue_item", "Added to the queue.")
    } else {
        ("start_conversation", "Started the conversation.")
    }
}
