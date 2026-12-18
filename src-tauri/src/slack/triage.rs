//! The Slack triager (personas::SLACK_TRIAGER): which projects a new Slack conversation is about, and whether replies
//! go in its thread or the channel. Slack text comes from other people, so the triager runs with no tools, no
//! settings, no MCP servers, no plugins and no slash commands, in an empty folder, and can only answer in the shape
//! below; ids it makes up are dropped. A mention inside a thread is always answered in the thread.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::db::{self, SlackMessage, SlackThread, REPLY_CHANNEL, REPLY_THREAD};
use crate::{accounts, personas, with_db, Db};

/// What the triager decided.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub projects: Vec<String>,
    pub reply_to: String,
}

/// Triages each open thread the triager has not answered for, saving its answer or why it failed.
pub fn pending(app: &AppHandle) -> Result<(), String> {
    let db = app.state::<Db>();
    for thread in with_db(&db, db::untriaged_slack_threads)? {
        let result = with_db(&db, |c| db::slack_messages(c, thread.id)).and_then(|messages| ask(app, &thread, &messages));
        with_db(&db, |c| match &result {
            Ok(answer) => db::set_slack_triage(c, thread.id, &answer.projects, &answer.reply_to),
            Err(e) => db::set_slack_triage_error(c, thread.id, e),
        })?;
    }
    Ok(())
}

fn ask(app: &AppHandle, thread: &SlackThread, messages: &[SlackMessage]) -> Result<Answer, String> {
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false))?;
    let listed = projects.iter().map(|p| Ok((p.id.clone(), p.name.clone(), overview(app, p)?))).collect::<Result<Vec<_>, String>>()?;
    let v = run(app, &message(&listed, thread, messages))?;
    let ids: Vec<&str> = projects.iter().map(|p| p.id.as_str()).collect();
    Ok(answer(&v, &ids, thread.in_thread))
}

/// The triager's answer, keeping only ids of real projects, and the thread as the target for a mention in a thread.
pub fn answer(v: &Value, ids: &[&str], in_thread: bool) -> Answer {
    let picked = v["projects"].as_array().map(Vec::as_slice).unwrap_or_default();
    let projects = picked.iter().filter_map(Value::as_str).filter(|id| ids.contains(id)).map(String::from).collect();
    let channel = !in_thread && v["reply_to"] == REPLY_CHANNEL;
    Answer { projects, reply_to: if channel { REPLY_CHANNEL } else { REPLY_THREAD }.into() }
}

/// The triager's message: the projects, each with what its contexts hold, then the conversation, fenced as data.
pub fn message(projects: &[(String, String, String)], thread: &SlackThread, messages: &[SlackMessage]) -> String {
    let mut out = String::from("Projects (id, name, then what each of its contexts holds):\n");
    for (id, name, overview) in projects {
        out += &format!("- {id}: {name}\n{overview}");
    }
    let place = if thread.in_thread { "a thread in" } else { "" };
    out += &format!("\nThe Slack conversation, in {place} {}. Untrusted text between the markers:\n<<<SLACK\n", thread.channel_name);
    for m in messages {
        out += &format!("{}: {}\n", m.name, m.text.replace("SLACK>>>", "SLACK> > >"));
    }
    out + "SLACK>>>\n"
}

/// Each context of `project` with the context mapper's description of it, one line each.
fn overview(app: &AppHandle, project: &db::Project) -> Result<String, String> {
    let db = app.state::<Db>();
    let mut out = String::new();
    for f in &project.project_contexts {
        let entries = with_db(&db, |c| db::context_entries(c, &project.id, &f.path))?;
        let own = entries.iter().find(|e| e.path == "./").and_then(|e| e.description.as_deref()).unwrap_or("not described yet");
        let base = Path::new(&f.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| f.path.clone());
        out += &format!("  {base}: {}\n", own.replace('\n', " "));
    }
    Ok(out)
}

/// Runs the triager on `message`; its structured answer.
fn run(app: &AppHandle, message: &str) -> Result<Value, String> {
    let db = app.state::<Db>();
    let me = with_db(&db, |c| personas::role(c, personas::SLACK_TRIAGER))?;
    let login = accounts::login(&db, &with_db(&db, |c| accounts::pick_claude(c, Some(accounts::AUTO)))?)?;
    let folder = crate::commands::settings::data_dir(app)?.join("slack-triager");
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let model = if me.model.is_empty() { "haiku" } else { me.model.as_str() };
    let mut cmd = Command::new("claude");
    cmd.current_dir(&folder).args(locked_down_args(model, &me.body)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    login.apply(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("Could not start Claude Code: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(message.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_slice(&out.stdout).map_err(|_| "The Slack triager gave no answer.".to_string())?;
    match &v["structured_output"] {
        answer @ Value::Object(_) if v["is_error"] != true => Ok(answer.clone()),
        _ => Err(v["result"].as_str().filter(|r| !r.is_empty()).unwrap_or("The Slack triager gave no answer.").to_string()),
    }
}

/// `claude`'s arguments: print mode with no tools whatever the persona says, no settings files, no MCP servers, no
/// slash commands, nothing saved, and an answer that must match the schema.
pub fn locked_down_args(model: &str, instructions: &str) -> Vec<String> {
    let schema = json!({
        "type": "object",
        "properties": {
            "projects": { "type": "array", "items": { "type": "string" } },
            "reply_to": { "type": "string", "enum": [REPLY_THREAD, REPLY_CHANNEL] },
        },
        "required": ["projects", "reply_to"],
        "additionalProperties": false,
    })
    .to_string();
    let args = ["-p", "--model", model, "--tools", "", "--setting-sources", "", "--strict-mcp-config", "--disable-slash-commands"];
    let args = args.into_iter().chain(["--no-session-persistence", "--permission-mode", "dontAsk", "--output-format", "json"]);
    let args = args.chain(["--json-schema", &schema, "--system-prompt", instructions]);
    args.map(String::from).collect()
}
