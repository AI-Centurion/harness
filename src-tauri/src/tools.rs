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
/// Where `request_feature` files issues; never taken from the model.
const FEATURE_REPO: &str = "codeallthethingz/harness-harness";
/// The most bytes of free text a tool takes.
pub const MAX_TEXT: usize = 20_000;
const MAX_TITLE: usize = 200;

struct Tool {
    name: &'static str,
    /// Left out of `--allowedTools`, so Claude Code asks the user in the terminal before each call.
    ask: bool,
    description: &'static str,
    /// Name, JSON type and description of each argument; all are required.
    args: &'static [(&'static str, &'static str, &'static str)],
}

const ID: (&str, &str, &str) = ("id", "string", "The project's id, from list_projects.");
const TASK: (&str, &str, &str) = ("task", "integer", "The task's number, from list_tasks.");
/// The states `set_task_status` may set, as the queue page lets the user: on hold, back in the queue, or, for a task
/// waiting on its checks, done (archived) or failed.
const STATUSES: [&str; 4] = ["hold", "queued", "done", "failed"];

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
    Tool { name: "request_feature", ask: true, description: "Files a feature request for the Harness app itself as a GitHub issue.", args: &[("title", "string", "A short title."), ("body", "string", "What the user wants, in plain words.")] },
];

/// The chat Claude's `--allowedTools` value: every tool of its.
pub fn chat_allowed() -> String {
    chat::TOOLS.iter().map(|t| format!("mcp__{CHAT_SERVER}__{}", t.name)).collect::<Vec<_>>().join(",")
}

/// Makes chat `chat`'s Claude a new token, in place of any it had, and writes the config file it reads with
/// `--mcp-config`: the `/chat` route and that token. Returns the file's path.
pub fn chat_config(app: &AppHandle, chat: i64) -> Result<PathBuf, String> {
    let tools = app.try_state::<Tools>().ok_or("Claude's tools did not start with Harness. Quit Harness and open it again.")?;
    let token = remote::new_token()?;
    let path = chat_config_file(app, chat)?;
    write_private(&path, &config(tools.port, CHAT_SERVER, "chat", &token))?;
    let mut chats = tools.chats.lock().unwrap_or_else(|e| e.into_inner());
    chats.retain(|_, c| *c != chat);
    chats.insert(token, chat);
    Ok(path)
}

/// Takes back chat `chat`'s token and deletes its config file: its Claude, if still running, reaches nothing.
pub fn forget_chat(app: &AppHandle, chat: i64) {
    if let Some(tools) = app.try_state::<Tools>() {
        tools.chats.lock().unwrap_or_else(|e| e.into_inner()).retain(|_, c| *c != chat);
    }
    if let Ok(path) = chat_config_file(app, chat) {
        let _ = std::fs::remove_file(path);
    }
}

fn chat_config_file(app: &AppHandle, chat: i64) -> Result<PathBuf, String> {
    Ok(crate::commands::settings::data_dir(app)?.join(format!("chat-mcp-{chat}.json")))
}

/// The `--allowedTools` value: every tool that does not ask first.
pub fn allowed() -> String {
    TOOLS.iter().filter(|t| !t.ask).map(|t| format!("mcp__{SERVER}__{}", t.name)).collect::<Vec<_>>().join(",")
}

/// Every tool's full name, including those that ask first: a persona's tool list must name them for a session to have them.
pub fn names() -> Vec<String> {
    TOOLS.iter().map(|t| format!("mcp__{SERVER}__{}", t.name)).collect()
}

/// The `claude` flags that give a session these tools, or nothing when the server did not start.
pub fn flags(app: &AppHandle) -> Result<String, String> {
    if app.try_state::<Tools>().is_none() {
        return Ok(String::new());
    }
    Ok(format!(
        " --mcp-config {} --allowedTools {}",
        crate::tmux::shell_quote(&config_file(app)?.to_string_lossy()),
        crate::tmux::shell_quote(&allowed())
    ))
}

/// The config file Claude Code reads with `--mcp-config`. It holds the token, so only the user may read it.
pub fn config_file(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::commands::settings::data_dir(app)?.join("assistant-mcp.json"))
}

/// Binds the server on a free loopback port, writes the config file and starts serving. Called once, at app start.
/// The port and token of the last app start are kept, so a conversation started before a restart, which holds the
/// old config, still reaches the tools.
/// shortcut: when the old port is taken, a new one is bound and such a conversation has no tools until it restarts.
pub fn start(app: &AppHandle) -> Result<Tools, String> {
    let old = std::fs::read_to_string(config_file(app)?).ok().and_then(|t| previous(&t));
    let bind = |port| std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port));
    let listener = old.as_ref().and_then(|(port, _)| bind(*port).ok()).map_or_else(|| bind(0), Ok).map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token = match old {
        Some((_, token)) => token,
        None => remote::new_token()?,
    };
    write_private(&config_file(app)?, &config(port, SERVER, "mcp", &token))?;
    let chats = ChatTokens::default();
    let server = Server { app: app.clone(), hosts: [format!("127.0.0.1:{port}"), format!("localhost:{port}")], token, chats: chats.clone() };
    tauri::async_runtime::spawn(serve(server, listener));
    Ok(Tools { start: uuid::Uuid::new_v4().to_string(), port, chats })
}

/// An `--mcp-config` file's text: server `name` at `route` on `port`, called with `token`.
fn config(port: u16, name: &str, route: &str, token: &str) -> String {
    json!({ "mcpServers": { (name): {
        "type": "http",
        "url": format!("http://127.0.0.1:{port}/{route}"),
        "headers": { "Authorization": format!("Bearer {token}") },
    }}})
    .to_string()
}

/// The port and token in a config file `start` wrote.
fn previous(config: &str) -> Option<(u16, String)> {
    let server = &serde_json::from_str::<Value>(config).ok()?["mcpServers"][SERVER];
    let port = server["url"].as_str()?.strip_prefix("http://127.0.0.1:")?.strip_suffix("/mcp")?.parse().ok()?;
    let token = server["headers"]["Authorization"].as_str()?.strip_prefix("Bearer ")?;
    (!token.is_empty()).then(|| (port, token.to_string()))
}

fn write_private(path: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("Could not write the assistant's settings file: {e}");
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path).map_err(fail)?;
    // `mode` applies only to a new file.
    f.set_permissions(std::fs::Permissions::from_mode(0o600)).map_err(fail)?;
    f.write_all(text.as_bytes()).map_err(fail)
}

#[derive(Clone)]
struct Server {
    app: AppHandle,
    hosts: [String; 2],
    token: String,
    /// The tokens `/chat` takes, and the only ones it takes.
    chats: ChatTokens,
}

/// The chat whose Claude is calling `/chat`, from its token.
#[derive(Clone, Copy)]
struct ChatId(i64);

async fn serve(server: Server, listener: std::net::TcpListener) {
    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return };
    let router = Router::new()
        .route("/mcp", post(mcp))
        .route("/chat", post(chat_mcp))
        .layer(middleware::from_fn_with_state(server.clone(), guard))
        .with_state(server);
    let _ = axum::serve(listener, router).await;
}

async fn guard(State(s): State<Server>, mut req: Request, next: Next) -> Response {
    let headers = req.headers();
    let host = headers.get(HOST).and_then(|v| v.to_str().ok());
    if !host.is_some_and(|h| s.hosts.iter().any(|a| a == h)) || headers.contains_key(ORIGIN) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let sent = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or_default();
    if req.uri().path() != "/chat" {
        if !remote::same(sent.as_bytes(), s.token.as_bytes()) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
        return next.run(req).await;
    }
    let Some(chat) = chat_for(&s.chats.lock().unwrap_or_else(|e| e.into_inner()), sent) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    req.extensions_mut().insert(ChatId(chat));
    next.run(req).await
}

/// The chat `sent` is the token of, compared in constant time with each.
fn chat_for(chats: &HashMap<String, i64>, sent: &str) -> Option<i64> {
    chats.iter().filter(|(token, _)| !sent.is_empty() && remote::same(sent.as_bytes(), token.as_bytes())).map(|(_, c)| *c).next()
}

/// Which tools a route serves: the owner's, or those of one chat's Claude.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Scope {
    Owner,
    Chat(i64),
}

async fn mcp(State(s): State<Server>, body: Bytes) -> Response {
    rpc(&s, Scope::Owner, &body).await
}

async fn chat_mcp(State(s): State<Server>, Extension(ChatId(chat)): Extension<ChatId>, body: Bytes) -> Response {
    rpc(&s, Scope::Chat(chat), &body).await
}

/// One JSON-RPC message. Notifications get 202 and no body; no event stream is offered.
async fn rpc(s: &Server, scope: Scope, body: &[u8]) -> Response {
    let Ok(msg) = serde_json::from_slice::<Value>(body) else {
        return answer(Value::Null, Err((-32700, "Not JSON.".into())));
    };
    let Some(id) = msg.get("id").cloned() else { return StatusCode::ACCEPTED.into_response() };
    let params = &msg["params"];
    let (name, tools) = served(scope);
    let result = match msg["method"].as_str().unwrap_or_default() {
        "initialize" => Ok(json!({
            "protocolVersion": params["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": name, "version": s.app.package_info().version.to_string() },
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools.iter().map(schema).collect::<Vec<_>>() })),
        "tools/call" => {
            let tool = params["name"].as_str().unwrap_or_default();
            let ran = match scope {
                Scope::Owner => run(&s.app, tool, &params["arguments"]).await,
                Scope::Chat(chat) => chat::run(&s.app, chat, tool, &params["arguments"]).await,
            };
            let (text, error) = match ran {
                Ok(t) => (t, false),
                Err(e) => (e, true),
            };
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": error }))
        }
        m => Err((-32601, format!("Unknown method {m}."))),
    };
    answer(id, result)
}

/// The server name and tools a route serves.
fn served(scope: Scope) -> (&'static str, &'static [Tool]) {
    match scope {
        Scope::Owner => (SERVER, TOOLS),
        Scope::Chat(_) => (CHAT_SERVER, chat::TOOLS),
    }
}

fn answer(id: Value, result: Result<Value, (i64, String)>) -> Response {
    let body = match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
    };
    ([(CONTENT_TYPE, "application/json")], body.to_string()).into_response()
}

fn schema(t: &Tool) -> Value {
    let properties: serde_json::Map<String, Value> =
        t.args.iter().map(|(n, ty, d)| (n.to_string(), json!({ "type": ty, "description": d }))).collect();
    let required: Vec<&str> = t.args.iter().map(|a| a.0).collect();
    json!({ "name": t.name, "description": t.description, "inputSchema": { "type": "object", "properties": properties, "required": required } })
}

/// A string argument, trimmed; refused when missing, empty, longer than `max` bytes or holding control characters
/// other than line breaks and tabs.
fn text<'a>(args: &'a Value, key: &str, max: usize) -> Result<&'a str, String> {
    let t = args[key].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or(format!("{key} is missing."))?;
    if t.len() > max {
        return Err(format!("{key} is longer than {max} bytes."));
    }
    if t.chars().any(|c| c.is_control() && !"\n\t".contains(c)) {
        return Err(format!("{key} holds control characters."));
    }
    Ok(t)
}

/// The `id` argument, refused unless it names a project.
fn project(app: &AppHandle, args: &Value) -> Result<db::Project, String> {
    let id = args["id"].as_str().unwrap_or_default();
    uuid::Uuid::parse_str(id).map_err(|_| format!("No project with id {id}."))?;
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, true))?;
    projects.into_iter().find(|p| p.id == id).ok_or(format!("No project with id {id}."))
}

/// The `task` argument as a number; whether it names a task is for the database to say.
fn task_number(args: &Value) -> Result<i64, String> {
    args["task"].as_i64().filter(|n| *n > 0).ok_or("task must be a task's number, from list_tasks.".into())
}

/// The `task` argument, refused unless it names a task in a queue (a conversation is not one).
fn task(app: &AppHandle, args: &Value) -> Result<db::QueueItem, String> {
    let n = task_number(args)?;
    let item = with_db(&app.state::<Db>(), |c| db::queue_item(c, n)).map_err(|_| format!("No task {n}."))?;
    if item.state == "talking" {
        return Err(format!("No task {n}."));
    }
    Ok(item)
}

/// The `status` argument, one of `STATUSES`, and the states a task must be in to take it.
fn status(args: &Value) -> Result<(&'static str, &'static [&'static str]), String> {
    match args["status"].as_str() {
        Some("hold") => Ok(("hold", &["queued"])),
        Some("queued") => Ok(("queued", &["hold", "checks"])),
        Some("done") => Ok(("done", &["checks"])),
        Some("failed") => Ok(("failed", &["checks"])),
        _ => Err(format!("status must be one of {}.", STATUSES.join(", "))),
    }
}

/// A GitHub `owner/name`, never a URL.
fn github_repo<'a>(args: &'a Value) -> Result<&'a str, String> {
    let repo = text(args, "repository", 200)?;
    if repo.contains(':') || git::repo_name(repo).is_err() {
        return Err(format!("Give the repository as owner/name, not \"{repo}\"."));
    }
    Ok(repo)
}

/// Runs a window command by name, as the owner, and gives back its answer, or its own error message.
async fn command(app: &AppHandle, cmd: &str, mut args: Value) -> Result<Value, String> {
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
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

async fn run(app: &AppHandle, name: &str, args: &Value) -> Result<String, String> {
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
        _ => Err(no_such_tool(name)),
    }
}

fn no_such_tool(name: &str) -> String {
    format!("There is no tool named {name}.")
}

async fn list_projects(app: &AppHandle) -> Result<String, String> {
    let app = app.clone();
    blocking(move || {
        let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, true))?;
        let paused = with_db(&app.state::<Db>(), crate::queue::paused)?;
        let list: Vec<Value> = projects
            .iter()
            .map(|p| {
                json!({
                    "id": p.id,
                    "name": p.name,
                    "archived": p.archived,
                    "production": p.production,
                    "paused": paused.contains(&p.id),
                    "project_contexts": p.project_contexts.iter().map(|f| &f.path).collect::<Vec<_>>(),
                })
            })
            .collect();
        Ok(Value::from(list).to_string())
    })
    .await
}

fn list_tasks(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let items = with_db(&app.state::<Db>(), |c| db::queue_items(c, &p.id))?;
    let list: Vec<Value> = items
        .iter()
        .map(|i| json!({ "task": i.id, "state": i.state, "title": i.description, "first_line": i.text.lines().next().unwrap_or_default() }))
        .collect();
    Ok(Value::from(list).to_string())
}

async fn move_task(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let p = project(app, args)?;
    refuse_move(item.id, &item.state, &item.project_id, &p)?;
    command(app, "move_queue_item_to_project", json!({ "id": item.id, "project": p.id })).await?;
    Ok(format!("Moved task {} to the bottom of {}'s queue; it is being triaged again there.", item.id, p.name))
}

/// Refuses to move task `id`, in `state` and in project `from`, to `to` when it is there already or a worker has it.
fn refuse_move(id: i64, state: &str, from: &str, to: &db::Project) -> Result<(), String> {
    if from == to.id {
        return Err(format!("Task {id} is already in {}.", to.name));
    }
    if !matches!(state, "queued" | "hold") {
        return Err(format!("Task {id} is {state}: only a queued or held task can be moved."));
    }
    Ok(())
}

async fn set_task_status(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let (to, from) = status(args)?;
    let Some(cmd) = status_command(item.id, &item.state, to, from)? else {
        return Ok(format!("Task {} is already {to}.", item.id));
    };
    let args = if cmd == "leave_checks" { json!({ "id": item.id, "to": to }) } else { json!({ "id": item.id }) };
    command(app, cmd, args).await?;
    Ok(format!("Task {} is now {to}.", item.id))
}

async fn rename_task(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let name = text(args, "name", MAX_TITLE)?;
    if name.contains('\n') {
        return Err("name must be one line.".into());
    }
    command(app, "rename_queue_item", json!({ "id": item.id, "name": name })).await?;
    Ok(format!("Task {} is now titled {name}.", item.id))
}

async fn add_task_note(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let note = text(args, "text", MAX_TEXT)?;
    command(app, "add_queue_note", json!({ "id": item.id, "text": note })).await?;
    Ok(format!("Added the note to task {}.", item.id))
}

async fn answer_task_questions(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let new = text(args, "text", MAX_TEXT)?;
    command(app, "answer_clarify", json!({ "id": item.id, "text": new })).await?;
    Ok(format!("Task {} has its new text and is being triaged again.", item.id))
}

async fn edit_task(app: &AppHandle, args: &Value) -> Result<String, String> {
    let item = task(app, args)?;
    let new = text(args, "text", MAX_TEXT)?;
    refuse_edit(item.id, &item.state)?;
    command(app, "edit_queue_text", json!({ "id": item.id, "text": new })).await?;
    Ok(edited_reply(item.id, &item.state))
}

/// Refuses to edit task `id`'s text unless it is in `state` proposed, queued, hold or clarify, with the reason.
fn refuse_edit(id: i64, state: &str) -> Result<(), String> {
    match state {
        "proposed" | "queued" | "hold" | "clarify" => Ok(()),
        "working" | "checks" => Err(format!("Task {id} is {state}: a worker has taken it, so its text can't change. Add a note instead.")),
        "triaging" => Err(format!("Task {id} is triaging: its brief is being written from its text. Edit it once it is queued.")),
        _ => Err(format!("Task {id} is {state}: only a proposed, queued, held or clarify task's text can change. Add a note instead.")),
    }
}

/// What `edit_task` did to task `id`, which was in `state`.
fn edited_reply(id: i64, state: &str) -> String {
    match state {
        "proposed" => format!("Task {id} has its new text."),
        "hold" => format!("Task {id} has its new text and is being triaged again; it goes back on hold after."),
        _ => format!("Task {id} has its new text and is being triaged again."),
    }
}

/// The window command that takes task `id` from `state` to `to`: none when it is `to` already, an error unless it is
/// one of `from`.
fn status_command(id: i64, state: &str, to: &str, from: &[&str]) -> Result<Option<&'static str>, String> {
    if state == to {
        return Ok(None);
    }
    if !from.contains(&state) {
        return Err(format!("Task {id} is {state}: only a {} task can be set to {to}.", from.join(" or ")));
    }
    Ok(Some(match (state, to) {
        ("checks", _) => "leave_checks",
        (_, "hold") => "hold_queue_item",
        _ => "unhold_queue_item",
    }))
}

async fn set_queue_paused(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let paused = args["paused"].as_bool().ok_or("paused must be true or false.")?;
    command(app, "set_queue_paused", json!({ "project": p.id, "on": paused })).await?;
    Ok(paused_reply(paused))
}

fn paused_reply(paused: bool) -> String {
    String::from(if paused { "Paused the queue." } else { "Resumed the queue." })
}

async fn create_project(app: &AppHandle, args: &Value) -> Result<String, String> {
    let name = db::validate_name(text(args, "name", MAX_TITLE)?)?;
    let p = command(app, "create_project", json!({ "name": name })).await?;
    Ok(json!({ "id": p["id"], "name": p["name"] }).to_string())
}

async fn rename_project(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let name = db::validate_name(text(args, "name", MAX_TITLE)?)?;
    command(app, "rename_project", json!({ "id": p.id, "name": name })).await?;
    Ok(format!("Renamed to {name}."))
}

fn set_project_production(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let production = args["production"].as_bool().ok_or("production must be true or false.")?;
    crate::commands::projects::set_project_production(app.state::<Db>(), p.id, production)?;
    Ok(production_reply(production))
}

fn production_reply(production: bool) -> String {
    String::from(if production { "Set to production quality." } else { "Set to prototype." })
}

async fn add_project_context(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let given = text(args, "repository", 4096)?;
    let path = if names_folder(given) {
        local_folder(app, given).await?
    } else {
        clone_github_repo(app, &p, args).await?
    };
    add_to_project(app, &p, &path).await
}

/// Whether `add_project_context` takes `given` as a folder on this Mac (an absolute path or a plain name) rather than `owner/name`.
fn names_folder(given: &str) -> bool {
    given.starts_with('/') || !given.contains('/')
}

/// The folder `given` names, made in the folders location when it does not exist yet.
async fn local_folder(app: &AppHandle, given: &str) -> Result<String, String> {
    let given = given.to_string();
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    // As Settings shows it, the default included.
    let saved = with_db(&app.state::<Db>(), crate::commands::projects::folders_location)?;
    let path = blocking(move || crate::workspace::folder(&home, &saved, &given)).await?;
    Ok(path.to_string_lossy().into_owned())
}

/// Clones the `repository` argument into project `p`'s folder and gives back where it went.
async fn clone_github_repo(app: &AppHandle, p: &db::Project, args: &Value) -> Result<String, String> {
    let repo = github_repo(args)?;
    let cloned = command(app, "clone_repo", json!({ "id": p.id, "repo": repo })).await?;
    Ok(cloned.as_str().ok_or("The clone gave no folder.")?.to_string())
}

/// `add_task` or `start_conversation`: sends the `text` argument to a project's queue or to a new conversation.
async fn send_text(app: &AppHandle, name: &str, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let task = text(args, "text", MAX_TEXT)?;
    let (cmd, reply) = send_text_command(name);
    command(app, cmd, json!({ "project": p.id, "text": task, "images": [], "agentWritten": true })).await?;
    Ok(String::from(reply))
}

/// The window command for `add_task` or `start_conversation`, and the reply once it has run.
fn send_text_command(name: &str) -> (&'static str, &'static str) {
    if name == "add_task" {
        ("add_queue_item", "Added to the queue.")
    } else {
        ("start_conversation", "Started the conversation.")
    }
}

/// `archive_project` or `unarchive_project`, which are also the window commands' names.
async fn set_archived(app: &AppHandle, name: &str, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    command(app, name, json!({ "id": p.id })).await?;
    Ok("Done.".into())
}

async fn create_repository(app: &AppHandle, args: &Value) -> Result<String, String> {
    let p = project(app, args)?;
    let repo = github_repo(args)?.to_string();
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let id = p.id.clone();
    let path = blocking(move || {
        let dir = crate::workspace::ensure(&home, &id)?;
        let dest = dir.join(git::repo_name(&repo)?);
        if dest.exists() {
            return Err(format!("{} already exists.", dest.display()));
        }
        // Always private; `--clone` clones into a folder named for the repository, in `dir`.
        gh(&dir, &["repo", "create", &repo, "--private", "--clone"])?;
        Ok(dest.to_string_lossy().into_owned())
    })
    .await?;
    add_to_project(app, &p, &path).await
}

async fn request_feature(app: &AppHandle, args: &Value) -> Result<String, String> {
    let title = format!("--title={}", text(args, "title", MAX_TITLE)?);
    let body = format!("--body={}", text(args, "body", MAX_TEXT)?);
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let url = blocking(move || gh(&home, &["issue", "create", "--repo", FEATURE_REPO, &title, &body])).await?;
    Ok(format!("Filed {}", url.trim()))
}

async fn add_to_project(app: &AppHandle, p: &db::Project, path: &str) -> Result<String, String> {
    let added = command(app, "add_project_context", json!({ "id": p.id, "path": path })).await?;
    Ok(if added.as_bool() == Some(true) { format!("Added {path}.") } else { format!("{path} was already in the project.") })
}

/// Runs `gh` in `cwd` with the arguments as given, never through a shell and never waiting for input.
fn gh(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("gh")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
        .output()
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => "`gh` is not installed or not on the app's PATH.".to_string(),
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("gh failed.").trim().to_string())
}

mod chat;

#[cfg(test)]
mod tests;
