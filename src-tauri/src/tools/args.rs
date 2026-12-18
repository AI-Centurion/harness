//! Reading a tool's arguments: text, project, task, status and repository.

use super::*;

/// A string argument, trimmed; refused when missing, empty, longer than `max` bytes or holding control characters
/// other than line breaks and tabs.
pub(super) fn text<'a>(args: &'a Value, key: &str, max: usize) -> Result<&'a str, String> {
    let t = args[key]
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .ok_or(format!("{key} is missing."))?;
    if t.len() > max {
        return Err(format!("{key} is longer than {max} bytes."));
    }
    if t.chars().any(|c| c.is_control() && !"\n\t".contains(c)) {
        return Err(format!("{key} holds control characters."));
    }
    Ok(t)
}

/// The `id` argument, refused unless it names a project.
pub(super) fn project(app: &AppHandle, args: &Value) -> Result<db::Project, String> {
    let id = args["id"].as_str().unwrap_or_default();
    uuid::Uuid::parse_str(id).map_err(|_| format!("No project with id {id}."))?;
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, true))?;
    projects
        .into_iter()
        .find(|p| p.id == id)
        .ok_or(format!("No project with id {id}."))
}

/// The `task` argument as a number; whether it names a task is for the database to say.
pub(super) fn task_number(args: &Value) -> Result<i64, String> {
    args["task"]
        .as_i64()
        .filter(|n| *n > 0)
        .ok_or("task must be a task's number, from list_tasks.".into())
}

/// The `task` argument, refused unless it names a task in a queue (a conversation is not one).
pub(super) fn task(app: &AppHandle, args: &Value) -> Result<db::QueueItem, String> {
    let n = task_number(args)?;
    let item = with_db(&app.state::<Db>(), |c| db::queue_item(c, n))
        .map_err(|_| format!("No task {n}."))?;
    if item.state == "talking" {
        return Err(format!("No task {n}."));
    }
    Ok(item)
}

/// The `status` argument, one of `STATUSES`, and the states a task must be in to take it.
pub(super) fn status(args: &Value) -> Result<(&'static str, &'static [&'static str]), String> {
    match args["status"].as_str() {
        Some("hold") => Ok(("hold", &["queued"])),
        Some("queued") => Ok(("queued", &["hold", "checks"])),
        Some("done") => Ok(("done", &["checks"])),
        Some("failed") => Ok(("failed", &["checks"])),
        _ => Err(format!("status must be one of {}.", STATUSES.join(", "))),
    }
}

/// A GitHub `owner/name`, never a URL.
pub(super) fn github_repo<'a>(args: &'a Value) -> Result<&'a str, String> {
    let repo = text(args, "repository", 200)?;
    if repo.contains(':') || git::repo_name(repo).is_err() {
        return Err(format!(
            "Give the repository as owner/name, not \"{repo}\"."
        ));
    }
    Ok(repo)
}
