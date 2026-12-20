//! The Harness tools: an MCP server (JSON-RPC over HTTP, plain JSON answers) on 127.0.0.1 only, on a port and with
//! a bearer token kept from the last app start, for the Claude Code session `start_assistant` runs and for every
//! conversation (queue.rs `talk`). A tool runs only
//! the commands named in `TOOLS`, through the same handler as the phone (`remote::invoke`), not limited by the phone's access labels (access.rs).
//!
//! Any process on this Mac can reach the port, so the token is what keeps them out; the Host and Origin checks stop
//! web pages (DNS rebinding, other sites).
//!
//! `/chat` serves each chat's Claude (chat.rs) the read-only tools in tools/chat.rs, with a token of its own for each
//! chat. The token says which chat is calling, so the tools reach only that chat's projects and the model never names
//! the chat.

use std::collections::HashMap;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use axum::body::Bytes;
use axum::extract::{Extension, Request, State};
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, HOST, ORIGIN};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use serde_json::{json, Value};
use tauri::ipc::{InvokeResponse, InvokeResponseBody};
use tauri::{AppHandle, Manager};

use crate::{db, git, remote, with_db, Db};

mod chat_config;
mod config;
mod server;
mod rpc;
mod args;
mod run;
mod projects;
mod tasks;
mod task_status;
mod github;
mod contribute;
pub use chat_config::*;
pub use config::*;
use server::*;
use rpc::*;
use args::*;
use run::*;
use projects::*;
use tasks::*;
use task_status::*;
use github::*;
use contribute::*;
pub(crate) use contribute::stop_closed_builds;

/// Kept as app state; absent when the server could not start.
pub struct Tools {
    /// Made at each app start and kept in the assistant's tmux session, so a session started before the app last
    /// started, which holds an old port and token, is found and restarted. Not secret.
    pub start: String,
    port: u16,
    chats: ChatTokens,
}

/// The token each chat's Claude calls `/chat` with, and the chat it stands for. Made when that Claude starts, so every
/// token is gone after an app restart, as every chat's Claude starts again.
type ChatTokens = Arc<Mutex<HashMap<String, i64>>>;

/// The MCP server's name in the config file, so tool names are `mcp__harness__<tool>`.
const SERVER: &str = "harness";
/// The chat Claude's server name, so its tools are `mcp__harness_chat__<tool>`.
const CHAT_SERVER: &str = "harness_chat";
/// Where `file_issue` files issues and `build_issue` forks from; never taken from the model.
pub(crate) const HARNESS_REPO: &str = "AI-Centurion/harness";
pub use harness_core::cli::MAX_TEXT;
const MAX_TITLE: usize = 200;

struct Tool {
    name: &'static str,
    /// Left out of `--allowedTools`, so Claude Code asks the user in the terminal before each call.
    ask: bool,
    description: &'static str,
    /// Name, JSON type and description of each argument; all are required but those `optional` names.
    args: &'static [(&'static str, &'static str, &'static str)],
}

const ID: (&str, &str, &str) = ("id", "string", "The project's id, from list_projects.");
const ISSUE: (&str, &str, &str) = ("issue", "integer", "The issue's number, from the link file_issue gave.");
const TASK: (&str, &str, &str) = ("task", "integer", "The task's number, from list_tasks.");
/// The states `set_task_status` may set, as the queue page lets the user: on hold, back in the queue, or, for a task
/// waiting on its checks, done (archived) or failed.
const STATUSES: [&str; 4] = ["hold", "queued", "done", "failed"];
/// The kinds of issue `file_issue` files, each with the label it sets.
const KINDS: [(&str, &str); 2] = [("feature", "feature-request"), ("bug", "bug")];
/// The values an argument of this name may take, given to the model as its schema's `enum`.
fn choices(arg: &str) -> Option<Vec<&'static str>> {
    match arg {
        "kind" => Some(KINDS.iter().map(|k| k.0).collect()),
        "environment" => Some(ENVIRONMENTS.to_vec()),
        "account" => Some(ACCOUNTS.to_vec()),
        _ => None,
    }
}

/// Whether an argument of this name may be left out.
fn optional(arg: &str) -> bool {
    arg == "images"
}

const TOOLS: &[Tool] = &[
    Tool { name: "list_projects", ask: false, description: "Lists every project: id, name, whether archived, whether set to production quality, whether its queue is paused, and its project contexts (the repositories and folders linked to it).", args: &[] },
    Tool { name: "create_project", ask: false, description: "Creates a project and returns its id.", args: &[("name", "string", "The project's name.")] },
    Tool { name: "rename_project", ask: false, description: "Renames a project.", args: &[ID, ("name", "string", "The new name.")] },
    Tool { name: "set_project_production", ask: false, description: "Sets a project to production quality (true) or prototype (false). Queue workers already running keep the rules they started with.", args: &[ID, ("production", "boolean", "True for production quality.")] },
    Tool { name: "add_project_context", ask: false, description: "Adds a project context (a repository or folder) to a project: a GitHub repository as owner/name is cloned into the project's folder first; an absolute path to an existing folder on this Mac is added as it is. A folder that does not exist yet, as an absolute path or a plain name (no slashes, meaning a folder of that name directly in the folders location), is created first, but only inside the folders location set in Harness's Settings and only one level deep: its parent folder must exist.", args: &[ID, ("repository", "string", "owner/name; an absolute folder path; or a plain folder name for a new folder in the folders location.")] },
    Tool { name: "add_task", ask: false, description: "Adds a task to a project's queue, where a worker picks it up. Add the project's project contexts first.", args: &[ID, ("text", "string", "The task, in the user's words.")] },
    Tool { name: "list_tasks", ask: false, description: "Lists a project's queue in order: each task's number, state, title and first line. States: triaging, clarify, queued, hold, failed, working, checks, work_failed, stopped, proposed.", args: &[ID] },
    Tool { name: "move_task", ask: false, description: "Moves a queued or held task to the bottom of another project's queue and triages it again there, as its brief was written for the old project; it is then queued. A task a worker has taken cannot be moved.", args: &[TASK, ("id", "string", "The id of the project to move it to, from list_projects.")] },
    Tool { name: "set_task_status", ask: false, description: "Puts a queued task on hold (hold), or a held task back in the queue in the same place (queued). Hold a task only when the user asks for it: a held task waits, shown as Changing, until the user sends it back. A task in state checks (its pull request is open and its checks run) can be marked done, which archives it, marked failed, which sets it to work_failed, or put back in the queue for a new worker (queued); its worker is closed if it still runs. A task being worked on cannot be changed.", args: &[TASK, ("status", "string", "hold, queued, done or failed.")] },
    Tool { name: "rename_task", ask: false, description: "Sets the title a task shows in the queue. The old title is kept in the task's history.", args: &[TASK, ("name", "string", "The new title, one short line.")] },
    Tool { name: "add_task_note", ask: false, description: "Adds a note, with the time, to a task's history, shown in the task's History section.", args: &[TASK, ("text", "string", "The note.")] },
    Tool { name: "answer_task_questions", ask: false, description: "For a task in state clarify, whose triager had questions or whose worker found its brief wrong: replaces its text with one that answers them, keeps the old text in the task's history, and sends the task back to triage.", args: &[TASK, ("text", "string", "The task's new text, in the user's words, with the answers in it.")] },
    Tool { name: "edit_task", ask: false, description: "Replaces the text of a task no worker has taken yet: proposed, queued, hold or clarify. The old text is kept in the task's history. A proposed task only takes the new text, as it has no brief yet. A queued, held or clarify task is triaged again, since its brief came from the old text: a queued or clarify one then goes back in the queue, a held one back on hold. A task a worker has taken (working, checks) cannot be edited; add a note instead.", args: &[TASK, ("text", "string", "The task's new text.")] },
    Tool { name: "set_queue_paused", ask: false, description: "Pauses (true) or resumes (false) a project's queue: while paused no new worker starts in it; workers already running carry on.", args: &[ID, ("paused", "boolean", "True to pause.")] },
    Tool { name: "start_conversation", ask: false, description: "Starts a conversation in a project: a Claude session the user talks to on the project's page, to answer questions or do work.", args: &[ID, ("text", "string", "The first message, in the user's words.")] },
    Tool { name: "unarchive_project", ask: false, description: "Brings an archived project back to the project list.", args: &[ID] },
    Tool { name: "archive_project", ask: true, description: "Archives a project: it leaves the project list and its queue workers, conversations and cloud sessions are stopped; nothing on disk changes.", args: &[ID] },
    Tool { name: "create_repository", ask: true, description: "Creates a new private GitHub repository, clones it into the project's folder and adds it to the project's project contexts.", args: &[ID, ("repository", "string", "owner/name of the new repository.")] },
    Tool { name: "file_issue", ask: true, description: "Files a bug report or a feature request for the Harness app itself as a GitHub issue, labelled bug or feature-request.", args: &[("kind", "string", "bug or feature."), ("title", "string", "A short title."), ("body", "string", "The bug or the feature, in plain words."), ("images", "array", "The path of every image pasted in this conversation, as it appears in it. They are published on the issue-images branch of the user's fork of Harness and shown in the issue.")] },
    Tool { name: "build_issue", ask: true, description: "Starts building a filed Harness issue in a cloud environment, never on this Mac: forks Harness on GitHub or reuses the fork, brings its main up to date, comments on the issue that the user started, and starts a GitHub Codespace or a Claude Code cloud session on the fork, which checks out a branch for the issue and runs a headless development copy of Harness with a blank database and the issue proposed in its queue. Returns a secret link that opens the copy in any browser; it stops working when the issue's pull request closes.", args: &[ISSUE, ("environment", "string", "Where to build: codespaces (a GitHub Codespace on the fork; needs only a GitHub account) or claude (a Claude Code cloud session)."), ("account", "string", "Which GitHub account builds it: mine (the one gh is signed in as on this Mac) or other (the user pastes that account's token into Harness's paste box for this build).")] },
    Tool { name: "open_issue_pr", ask: true, description: "Pushes the issue's branch from its cloud environment to the fork and opens a pull request from it into Harness that closes the issue. When that pull request closes, the cloud environment is stopped and the build link stops working.", args: &[ISSUE] },
];

mod chat;

#[cfg(test)]
mod tests;
