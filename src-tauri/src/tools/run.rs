//! Running a tool by name, through the window's own commands.

use super::*;

/// Runs a window command by name, as the owner, and gives back its answer, or its own error message.
pub(super) async fn command(app: &AppHandle, cmd: &str, mut args: Value) -> Result<Value, String> {
    // Only the phone server names a caller; none means the owner.
    if let Some(map) = args.as_object_mut() {
        map.remove("caller");
    }
    match remote::invoke(app, cmd.to_string(), args).await {
        Ok(InvokeResponse::Ok(InvokeResponseBody::Json(j))) => serde_json::from_str(&j).map_err(|e| e.to_string()),
        Ok(InvokeResponse::Ok(InvokeResponseBody::Raw(_))) => Ok(Value::Null),
        Ok(InvokeResponse::Err(e)) => Err(e.0.as_str().map_or_else(|| e.0.to_string(), String::from)),
        Err((_, e)) => Err(e),
    }
}

/// Runs `f` off the async runtime, as `git`, `gh` and tmux block.
pub(super) async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

pub(super) async fn run(app: &AppHandle, name: &str, args: &Value) -> Result<String, String> {
    match name {
        "list_projects" => list_projects(app).await,
        "list_tasks" => list_tasks(app, args),
        "move_task" => move_task(app, args).await,
        "set_task_status" => set_task_status(app, args).await,
        "rename_task" => rename_task(app, args).await,
        "add_task_note" => add_task_note(app, args).await,
        "answer_task_questions" => answer_task_questions(app, args).await,
        "edit_task" => edit_task(app, args).await,
        "set_queue_paused" => set_queue_paused(app, args).await,
        "create_project" => create_project(app, args).await,
        "rename_project" => rename_project(app, args).await,
        "set_project_production" => set_project_production(app, args),
        "add_project_context" => add_project_context(app, args).await,
        "add_task" | "start_conversation" => send_text(app, name, args).await,
        "unarchive_project" | "archive_project" => set_archived(app, name, args).await,
        "create_repository" => create_repository(app, args).await,
        "request_feature" => request_feature(app, args).await,
        "build_feature" => build_feature(app, args).await,
        "open_feature_pr" => open_feature_pr(app, args).await,
        _ => Err(no_such_tool(name)),
    }
}

pub(super) fn no_such_tool(name: &str) -> String {
    format!("There is no tool named {name}.")
}
