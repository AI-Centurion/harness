//! The tools of each chat's Claude (crate::chat), served at `/chat`. They read; none writes anything but `set_view`,
//! which only says what everyone in the chat is shown. The chat comes from the token the call came with (tools.rs
//! `guard`), never from the model, and every call checks against the database as it is then that what it reads is in
//! one of the chat's projects, so a project taken out of the context is out of reach at once.

use rusqlite::Connection;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::{command, text, Tool};
use crate::commands::shared::panes;
use crate::db::{self, shared, QueueItem};
use crate::{guest, with_db, Db};

const QUERY: (&str, &str, &str) = ("query", "string", "The words to look for, in any case.");
const TASK: (&str, &str, &str) = ("task", "integer", "The task's number, from search_tickets.");
const KIND: (&str, &str, &str) = ("kind", "string", "brief (a task in the queue), archived (an archived task), pr (a pull request) or metrics (a project's metrics).");
const KEY: (&str, &str, &str) = ("key", "string", "For brief and archived the task's number; for pr the repository folder from list_pull_requests, then #, then the number; for metrics the project's id.");

pub(super) const TOOLS: &[Tool] = &[
    Tool { name: "list_chat_projects", ask: false, description: "Lists the projects in this chat: each one's id and name, and the folders of its repositories.", args: &[] },
    Tool { name: "search_tickets", ask: false, description: "Finds the tasks in this chat's projects, in the queue or archived, whose title, text, brief or worker's report holds the words: each one's number, project, state and title, newest first, at most 30.", args: &[QUERY] },
    Tool { name: "read_transcript", ask: false, description: "Gives the conversation of the worker that worked on a task: what it was told, what it said and the tools it ran.", args: &[TASK] },
    Tool { name: "list_pull_requests", ask: false, description: "Lists the pull requests of a project's repositories: each one's repository folder, number, state and title.", args: &[("project", "string", "The project's id, from list_chat_projects.")] },
    Tool { name: "read_pull_request", ask: false, description: "Gives a pull request: its title, state, branches and description, then its diff.", args: &[("repository", "string", "The repository folder, from list_pull_requests."), ("number", "integer", "The pull request's number.")] },
    Tool { name: "summarise_pane", ask: false, description: "Gives the whole text of a pane (a task, an archived task, a pull request or a project's metrics) for you to summarise.", args: &[KIND, KEY] },
    Tool { name: "search_pane", ask: false, description: "Gives the lines of a pane (a task, an archived task, a pull request or a project's metrics) that hold the words, each with its line number.", args: &[KIND, KEY, QUERY] },
    Tool { name: "set_view", ask: false, description: "Opens a pane for everyone in the chat: a project's page, a task, an archived task, a pull request or a project's metrics.", args: &[("kind", "string", "project, brief, archived, pr or metrics."), KEY] },
];

/// The most tasks `search_tickets` gives.
const MAX_FOUND: usize = 30;

/// Runs tool `name` for chat `chat`'s Claude.
pub(super) async fn run(
    app: &AppHandle,
    chat: i64,
    name: &str,
    args: &Value,
) -> Result<String, String> {
    let db = app.state::<Db>();
    match name {
        "list_chat_projects" => with_db(&db, |c| list_chat_projects(c, chat)),
        "search_tickets" => {
            let query = text(args, "query", super::MAX_TITLE)?;
            with_db(&db, |c| {
                search_tickets(c, chat, query, &|id| crate::queue::brief(app, id))
            })
        }
        "read_transcript" => {
            let session = with_db(&db, |c| worker_session(c, chat, args["task"].as_i64()))?;
            let app = app.clone();
            let log = super::blocking(move || {
                crate::commands::terminals::transcript_log(
                    app,
                    session.clone(),
                    session,
                    None,
                    None,
                    None,
                )
            })
            .await?
            .page
            .entries;
            Ok(panes::capped(
                crate::sessions::plain_log(&log)
                    .into_iter()
                    .map(|(_, t)| t)
                    .collect::<Vec<_>>()
                    .join("\n\n"),
            ))
        }
        "list_pull_requests" => {
            let project = text(args, "project", super::MAX_TITLE)?;
            let folders = with_db(&db, |c| project_folders(c, chat, project))?;
            let mut lines = Vec::new();
            for cwd in folders {
                lines.extend(pr_lines(
                    &cwd,
                    &command(app, "pull_requests", json!({ "cwd": cwd })).await?,
                ));
            }
            Ok(if lines.is_empty() {
                "No pull requests.".into()
            } else {
                lines.join("\n")
            })
        }
        "read_pull_request" => {
            let key = format!(
                "{}#{}",
                text(args, "repository", super::MAX_TEXT)?,
                args["number"].as_u64().ok_or("number is missing.")?
            );
            read_pane(app, chat, "pr", key).await
        }
        "summarise_pane" | "search_pane" => {
            let (kind, key) = (
                text(args, "kind", super::MAX_TITLE)?,
                text(args, "key", super::MAX_TEXT)?,
            );
            let pane = read_pane(app, chat, kind, key.into()).await?;
            match name {
                "summarise_pane" => Ok(pane),
                _ => Ok(search_lines(&pane, text(args, "query", super::MAX_TITLE)?)),
            }
        }
        "set_view" => {
            let (kind, key) = (
                text(args, "kind", super::MAX_TITLE)?,
                text(args, "key", super::MAX_TEXT)?,
            );
            let worktrees = folders_with_worktrees(app, chat, kind, key);
            with_db(&db, |c| {
                in_chat(c, chat, kind, key, &|_| worktrees.clone())?;
                shared::set_chat_view(c, chat, &json!({ "kind": kind, "key": key }))
            })?;
            Ok("Everyone in the chat now sees it.".into())
        }
        _ => Err(super::no_such_tool(name)),
    }
}

/// The text of pane `kind` `key`, once it is found to be in one of chat `chat`'s projects.
async fn read_pane(app: &AppHandle, chat: i64, kind: &str, key: String) -> Result<String, String> {
    if kind == "project" {
        return Err(
            "A project's page has no text of its own: use list_pull_requests or search_tickets."
                .into(),
        );
    }
    let worktrees = folders_with_worktrees(app, chat, kind, &key);
    with_db(&app.state::<Db>(), |c| {
        in_chat(c, chat, kind, &key, &|_| worktrees.clone())
    })?;
    let (app, kind) = (app.clone(), kind.to_string());
    super::blocking(move || panes::snapshot(&app, &kind, &key).map(|s| s.text)).await
}

/// For a pull request, the folders of chat `chat`'s projects and their repositories' working trees, read before the
/// database is locked, as git is slow; nothing for any other pane.
fn folders_with_worktrees(app: &AppHandle, chat: i64, kind: &str, key: &str) -> Vec<String> {
    if kind != "pr" || key.is_empty() {
        return vec![];
    }
    let folders = with_db(&app.state::<Db>(), |c| {
        guest::project_folders(c, &shared::chat_scope(c, chat)?)
    })
    .unwrap_or_default();
    crate::commands::files::with_worktrees(folders)
}

/// Refuses pane `kind` `key` unless it is in one of chat `chat`'s projects. `worktrees` gives the folders a pull
/// request's repository may be in, from the projects' own folders.
pub(super) fn in_chat(
    c: &Connection,
    chat: i64,
    kind: &str,
    key: &str,
    worktrees: &dyn Fn(Vec<String>) -> Vec<String>,
) -> Result<(), String> {
    let projects = shared::chat_scope(c, chat)?;
    let has = |p: Option<String>| p.is_some_and(|p| projects.contains(&p));
    let inside = match kind {
        "project" | "metrics" => has(Some(key.into())),
        "brief" | "archived" => has(match key.parse() {
            Ok(id) => guest::item_project(c, id)?,
            Err(_) => None,
        }),
        "pr" => match key.rsplit_once('#') {
            Some((cwd, _)) => guest::inside(cwd, &worktrees(guest::project_folders(c, &projects)?)),
            None => false,
        },
        _ => return Err(format!("{kind} is not a pane you can read or show.")),
    };
    inside
        .then_some(())
        .ok_or_else(|| "That is not in this chat's projects.".into())
}

/// Each project in chat `chat`: its id, name and folders.
fn list_chat_projects(c: &Connection, chat: i64) -> Result<String, String> {
    let projects = shared::chat_scope(c, chat)?;
    let lines: Vec<String> = db::list_projects(c, true)?
        .into_iter()
        .filter(|p| projects.contains(&p.id))
        .map(|p| {
            let folders: Vec<String> = p.project_contexts.into_iter().map(|f| f.path).collect();
            format!(
                "{} ({}): {}",
                p.name,
                p.id,
                if folders.is_empty() {
                    "no folders".into()
                } else {
                    folders.join(", ")
                }
            )
        })
        .collect();
    Ok(if lines.is_empty() {
        "This chat has no projects.".into()
    } else {
        lines.join("\n")
    })
}

/// The tasks of chat `chat`'s projects whose title, text, brief (from `brief`) or report holds `query`, newest first.
fn search_tickets(
    c: &Connection,
    chat: i64,
    query: &str,
    brief: &dyn Fn(i64) -> String,
) -> Result<String, String> {
    let query = query.to_lowercase();
    let mut found = Vec::new();
    for item in chat_items(c, chat)? {
        let fields = [
            Some(item.text.as_str()),
            item.description.as_deref(),
            item.worker_report.as_deref(),
            Some(&brief(item.id)),
        ];
        if fields
            .iter()
            .flatten()
            .any(|f| f.to_lowercase().contains(&query))
        {
            found.push(format!(
                "#{} in {}, {}: {}",
                item.id,
                item.project_id,
                item.state,
                db::item_title(item.description.as_deref(), &item.text)
            ));
        }
        if found.len() == MAX_FOUND {
            break;
        }
    }
    Ok(if found.is_empty() {
        "No task holds those words.".into()
    } else {
        found.join("\n")
    })
}

/// Every task of chat `chat`'s projects, in the queue or archived, newest first; an archived one in state `archived`.
fn chat_items(c: &Connection, chat: i64) -> Result<Vec<QueueItem>, String> {
    let projects = shared::chat_scope(c, chat)?;
    let mut stmt = c
        .prepare("SELECT id, archived_at IS NOT NULL, project_id FROM queue_items ORDER BY id DESC")
        .map_err(db::err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, bool>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(db::err)?;
    let mut items = Vec::new();
    for row in rows {
        let (id, archived, project) = row.map_err(db::err)?;
        if !projects.contains(&project) {
            continue;
        }
        items.push(if archived {
            QueueItem {
                state: "archived".into(),
                ..db::archived_item(c, id)?
            }
        } else {
            db::queue_item(c, id)?
        });
    }
    Ok(items)
}

/// The Claude Code session of the worker on task `task`, once the task is found in one of chat `chat`'s projects.
fn worker_session(c: &Connection, chat: i64, task: Option<i64>) -> Result<String, String> {
    let task = task.ok_or("task is missing.")?;
    in_chat(c, chat, "brief", &task.to_string(), &|f| f)?;
    let session: Option<String> = c
        .query_row(
            "SELECT worker_session_id FROM queue_items WHERE id = ?1",
            [task],
            |r| r.get(0),
        )
        .map_err(db::err)?;
    session
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Task {task} has no worker conversation."))
}

/// The folders of project `project`, once it is found in chat `chat`.
fn project_folders(c: &Connection, chat: i64, project: &str) -> Result<Vec<String>, String> {
    in_chat(c, chat, "project", project, &|f| f)?;
    guest::context_folders(c, project)
}

/// `pull_requests`'s answer for repository folder `cwd`, a line for each.
fn pr_lines(cwd: &str, prs: &Value) -> Vec<String> {
    prs.as_array()
        .into_iter()
        .flatten()
        .map(|pr| {
            format!(
                "{cwd} #{}, {}: {}",
                pr["number"],
                pr["state"].as_str().unwrap_or_default(),
                pr["title"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

/// The lines of `text` that hold `query`, in any case, each after its line number.
fn search_lines(text: &str, query: &str) -> String {
    let query = query.to_lowercase();
    let found: Vec<String> = text
        .lines()
        .enumerate()
        .filter(|(_, l)| l.to_lowercase().contains(&query))
        .map(|(n, l)| format!("{}: {l}", n + 1))
        .collect();
    if found.is_empty() {
        return "No line holds those words.".into();
    }
    found.join("\n")
}

#[cfg(test)]
mod tests;
