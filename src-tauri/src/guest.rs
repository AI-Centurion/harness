//! What a guest (an invited login, access.rs `Access::Guest`) may run over the phone server: a command about one of
//! their chats, or about a project in the context of one of those chats, and nothing else. remote.rs `call` checks
//! each call against the database as it is at that moment, so a project taken out of a chat, or a chat ended, is out
//! of reach at the guest's next call. The owner's own devices with Read access are not limited by any of this.

use std::path::{Component, Path};

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;

use crate::access::{label, Label};
use crate::db::{err, shared};

/// What a guest's call to a command must be about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// About no project: who they are, the app's version.
    Open,
    /// An image saved by Harness, named by a random id nobody can guess without having been shown it.
    Image,
    /// One of the guest's chats, named by the `chat` argument.
    Chat,
    /// A project named by this argument.
    Project(&'static str),
    /// A queue item named by this argument, of a project they may read.
    Item(&'static str),
    /// A queue item named by this argument that is no conversation, of a project they may read: a conversation's
    /// prompt stays private.
    Task(&'static str),
    /// A Claude Code session named by this argument, of a project they may read.
    Session(&'static str),
    /// A folder named by the `cwd` argument, inside a folder of a project they may read or one of its working trees.
    Cwd,
    /// A list: the answer keeps only what they may read (`filter`).
    List,
    /// Never for a guest.
    Refuse,
}

use Scope::*;

/// The rule for every command labelled Read or Chat (access.rs `LABELS`); a command labelled anything else is
/// refused to guests by its label. The tests fail when a Read or Chat command is missing here.
pub const GUEST: &[(&str, Scope)] = &[
    ("app_version", Open),
    ("whoami", Open),
    ("queue_image", Image),
    ("read_attachment", Image),
    // Saves an image a guest adds to a chat message; it names no project.
    ("save_attachment", Open),
    ("chat_messages", Chat),
    ("post_chat", Chat),
    ("start_vote", Chat),
    ("cast_vote", Chat),
    ("list_chats", List),
    ("list_projects", List),
    ("list_all_queue", List),
    ("list_archived_queue", Project("project")),
    ("list_queue", Project("project")),
    ("metric_items", Project("project")),
    ("project_metrics", Project("project")),
    ("queue_ahead", Project("project")),
    ("queue_paused", Project("project")),
    ("queue_tool_counts", Project("project")),
    ("queue_working_limit", Project("project")),
    ("queue_full_limits", Project("project")),
    ("queue_brief", Item("id")),
    ("queue_history", Item("id")),
    ("raw_prompt", Task("item_id")),
    ("prompt_size", Task("item_id")),
    ("item_github_runs", Item("item_id")),
    ("github_run_jobs", Item("item_id")),
    ("github_step_log", Item("item_id")),
    ("transcript_log", Session("session_id")),
    ("background_commands", Session("session_id")),
    ("background_command_output", Session("session_id")),
    // Its `cwd` is the session id (commands/terminals.rs).
    ("session_artifacts", Session("cwd")),
    ("branch_changes", Cwd),
    ("branch_file_diff", Cwd),
    ("commented_pull_requests", Cwd),
    ("git_repo", Cwd),
    ("origin_url", Cwd),
    ("pending_merge", Cwd),
    ("code_quality_status", Cwd),
    ("pull_request_diff", Cwd),
    ("pull_request_status", Cwd),
    ("pull_request_file_diff", Cwd),
    ("pull_request_file_image", Cwd),
    ("pull_request_image", Cwd),
    ("pull_request_text", Cwd),
    ("pull_request_tokens", Cwd),
    ("pull_request_url", Cwd),
    ("pull_requests", Cwd),
    ("list_issues", Cwd),
    ("issue_detail", Cwd),
    ("saved_issue", Cwd),
    ("ticket_issue", Item("id")),
    ("saved_ticket_issue", Item("id")),
    ("issue_errors", Project("project")),
    ("saved_pull_request_diff", Cwd),
    ("swept_pull_requests", Cwd),
    // Name or list folders and files anywhere, or the owner's terminals, panes and own state.
    ("agent_account_kind", Refuse),
    ("browse_files", Refuse),
    ("checkout_folder", Refuse),
    ("folder_repos", Refuse),
    ("get_collapsed_groups", Refuse),
    ("get_expanded_work_rows", Refuse),
    ("get_pr_pins", Refuse),
    ("get_project_settings", Refuse),
    ("get_project_state", Refuse),
    ("get_seen", Refuse),
    ("health", Refuse),
    ("list_remote_sessions", Refuse),
    ("markdown_files", Refuse),
    ("pane_dialog", Refuse),
    ("pane_prompting", Refuse),
    ("pr_verdicts", Refuse),
    ("read_claude_image", Refuse),
    ("read_file", Refuse),
    ("read_file_image", Refuse),
    ("file_github_url", Refuse),
    ("read_markdown", Refuse),
    ("release_history", Refuse),
    ("slack_custom_emoji", Refuse),
    ("tmux_sessions", Refuse),
    ("update_status", Refuse),
];

pub fn scope(cmd: &str) -> Scope {
    match label(cmd) {
        Some(Label::Read | Label::Chat) => GUEST.iter().find(|(name, _)| *name == cmd).map_or(Refuse, |(_, s)| *s),
        _ => Refuse,
    }
}

/// Whether guest `login` may run `cmd` with `args`, from the database as it is now. `worktrees` gives a list of folders
/// with their repositories' working trees added (commands/files.rs `with_worktrees`).
pub fn check(c: &Connection, login: &str, cmd: &str, args: &Value, worktrees: impl Fn(Vec<String>) -> Vec<String>) -> Result<(), String> {
    match scope(cmd) {
        Refuse => Err(format!("{cmd} is not open to people invited to a chat.")),
        Open | Image | List => Ok(()),
        Chat => check_chat(c, login, args),
        Project(arg) => check_project(c, login, args, str_arg(args, arg).map(String::from)),
        Item(arg) => check_queue_item(c, login, args, arg, item_project),
        Task(arg) => check_queue_item(c, login, args, arg, task_project),
        Session(arg) => check_session(c, login, args, arg),
        Cwd => check_cwd(c, login, args, worktrees),
    }
}

/// What a guest is told about anything that is not theirs to read.
fn not_in_your_chats() -> String {
    "That is not in any of your chats.".to_string()
}

/// Refuses a call about a chat guest `login` is not in, or about none.
fn check_chat(c: &Connection, login: &str, args: &Value) -> Result<(), String> {
    match chat_arg(args) {
        Some(chat) if shared::is_guest_of(c, login, chat)? => Ok(()),
        _ => Err(not_in_your_chats()),
    }
}

/// Refuses a call about a `project` that is not in the chat `args` names, or in any of guest `login`'s chats when it
/// names none; None is refused too.
fn check_project(c: &Connection, login: &str, args: &Value, project: Option<String>) -> Result<(), String> {
    let project = project.ok_or_else(not_in_your_chats)?;
    let allowed = match chat_arg(args) {
        Some(chat) => shared::guest_may_reach(c, login, chat, &project)?,
        None => shared::guest_projects(c, login)?.contains(&project),
    };
    allowed.then_some(()).ok_or_else(not_in_your_chats)
}

/// Refuses a call about the queue item argument `arg` names unless guest `login` may read its project, which
/// `find_project` looks up.
fn check_queue_item(
    c: &Connection,
    login: &str,
    args: &Value,
    arg: &str,
    find_project: impl Fn(&Connection, i64) -> Result<Option<String>, String>,
) -> Result<(), String> {
    let project = match args.get(arg).and_then(Value::as_i64) {
        Some(id) => find_project(c, id)?,
        None => None,
    };
    check_project(c, login, args, project)
}

/// Refuses a call about the session argument `arg` names unless guest `login` may read its project, and one whose
/// `transcript` is a path rather than a file name.
fn check_session(c: &Connection, login: &str, args: &Value, arg: &str) -> Result<(), String> {
    let transcript = str_arg(args, "transcript").unwrap_or_default();
    if transcript.contains('/') || transcript.contains("..") {
        return Err(not_in_your_chats());
    }
    let project = match str_arg(args, arg) {
        Some(session) => session_project(c, session)?,
        None => None,
    };
    check_project(c, login, args, project)
}

/// Refuses a call about a folder outside those of guest `login`'s projects and their working trees (`worktrees`).
fn check_cwd(c: &Connection, login: &str, args: &Value, worktrees: impl Fn(Vec<String>) -> Vec<String>) -> Result<(), String> {
    let cwd = str_arg(args, "cwd").ok_or_else(not_in_your_chats)?;
    let folders = worktrees(project_folders(c, &shared::guest_projects(c, login)?)?);
    inside(cwd, &folders).then_some(()).ok_or_else(not_in_your_chats)
}

fn chat_arg(args: &Value) -> Option<i64> {
    args.get("chat").and_then(Value::as_i64)
}

fn str_arg<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    args.get(name).and_then(Value::as_str)
}

/// The project queue item `id` belongs to.
pub(crate) fn item_project(c: &Connection, id: i64) -> Result<Option<String>, String> {
    c.query_row("SELECT project_id FROM queue_items WHERE id = ?1", [id], |r| r.get(0)).optional().map_err(err)
}

/// The project queue item `id` belongs to; None for a conversation.
fn task_project(c: &Connection, id: i64) -> Result<Option<String>, String> {
    c.query_row("SELECT project_id FROM queue_items WHERE id = ?1 AND kind IS NOT 'conversation'", [id], |r| r.get(0)).optional().map_err(err)
}

/// The project a Claude Code session belongs to: linked to the project, or run for one of its queue items.
fn session_project(c: &Connection, session: &str) -> Result<Option<String>, String> {
    c.query_row(
        "SELECT project_id FROM project_sessions WHERE session_id = ?1
         UNION ALL SELECT project_id FROM queue_items WHERE worker_session_id = ?1 OR triager_session_id = ?1
         UNION ALL SELECT q.project_id FROM queue_usage u JOIN queue_items q ON q.id = u.item_id WHERE u.session = ?1
         LIMIT 1",
        [session],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// The folders of `projects` and the working trees their queue items were given.
pub(crate) fn project_folders(c: &Connection, projects: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for p in projects {
        let mut stmt = c
            .prepare(
                "SELECT path FROM project_contexts WHERE project_id = ?1
                 UNION SELECT worktree FROM queue_items WHERE project_id = ?1 AND worktree IS NOT NULL",
            )
            .map_err(err)?;
        let rows = stmt.query_map(params![p], |r| r.get::<_, String>(0)).map_err(err)?;
        out.extend(rows.collect::<Result<Vec<_>, _>>().map_err(err)?);
    }
    Ok(out)
}

/// The folders linked to project `project`.
pub(crate) fn context_folders(c: &Connection, project: &str) -> Result<Vec<String>, String> {
    let mut stmt = c.prepare("SELECT path FROM project_contexts WHERE project_id = ?1 ORDER BY rowid").map_err(err)?;
    let rows = stmt.query_map([project], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Whether `path` is one of `folders` or inside one, never by way of `..`.
pub(crate) fn inside(path: &str, folders: &[String]) -> bool {
    let path = Path::new(path);
    path.is_absolute()
        && !path.components().any(|c| c == Component::ParentDir)
        && folders.iter().any(|f| !f.is_empty() && path.starts_with(f))
}

/// Keeps in a `List` command's answer only what guest `login` may read: their chats, the projects in them, and those
/// projects' queue items. Any other answer is left as it is.
pub fn filter(c: &Connection, login: &str, cmd: &str, answer: &mut Value) -> Result<(), String> {
    // list_chats answers its chats with whether sharing is on (commands/shared.rs `ChatList`).
    let rows = if cmd == "list_chats" { answer.get_mut("chats") } else { Some(answer) };
    let Some(rows) = rows.and_then(Value::as_array_mut) else { return Ok(()) };
    match cmd {
        "list_chats" => {
            let chats: Vec<i64> = shared::chats_for_login(c, login)?.into_iter().map(|ch| ch.id).collect();
            rows.retain(|r| r["id"].as_i64().is_some_and(|id| chats.contains(&id)));
        }
        "list_projects" | "list_all_queue" => {
            let field = if cmd == "list_projects" { "id" } else { "project_id" };
            let projects = shared::guest_projects(c, login)?;
            rows.retain(|r| r[field].as_str().is_some_and(|p| projects.iter().any(|q| q == p)));
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
