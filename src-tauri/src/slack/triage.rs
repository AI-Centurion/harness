//! The Slack triager (personas::SLACK_TRIAGER): which projects a new Slack conversation is about, and whether replies
//! go in its thread or the channel. Slack text comes from other people, so the triager runs locked down (locked.rs)
//! and can only answer in the shape below; ids it makes up are dropped. A mention inside a thread is always answered
//! in the thread.

use std::path::Path;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::{channel, locked};
use super::triage_prompt::{message, readme, Context, Conversation, Project};
use crate::db::{self, SlackMessage, SlackThread, REPLY_CHANNEL, REPLY_THREAD};
use crate::{personas, with_db, Db};

/// What the triager decided.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub projects: Vec<String>,
    pub reply_to: String,
}

/// Triages each open thread the triager has not answered for, saving its answer or why it failed.
pub fn pending(app: &AppHandle, token: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    for thread in with_db(&db, db::untriaged_slack_threads)? {
        let result = with_db(&db, |c| db::slack_messages(c, thread.id)).and_then(|messages| ask(app, token, &thread, &messages));
        with_db(&db, |c| match &result {
            Ok(answer) => db::set_slack_triage(c, thread.id, &answer.projects, &answer.reply_to),
            Err(e) => db::set_slack_triage_error(c, thread.id, e),
        })?;
    }
    Ok(())
}

fn ask(app: &AppHandle, token: &str, thread: &SlackThread, messages: &[SlackMessage]) -> Result<Answer, String> {
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false))?;
    let listed = projects.iter().map(|p| seen_by_triager(app, p)).collect::<Result<Vec<_>, String>>()?;
    let about = if thread.direct { String::new() } else { channel::about(token, &thread.channel) };
    let v = locked::run(app, personas::SLACK_TRIAGER, &schema(), &message(&listed, &Conversation { thread, about: &about, messages }))?;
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

/// `project` as the triager sees it: each context with the context mapper's description of it and its README's start.
fn seen_by_triager(app: &AppHandle, project: &db::Project) -> Result<Project, String> {
    let db = app.state::<Db>();
    let mut contexts = Vec::new();
    for f in &project.project_contexts {
        let entries = with_db(&db, |c| db::context_entries(c, &project.id, &f.path))?;
        let description = entries.into_iter().find(|e| e.path == "./").and_then(|e| e.description);
        let folder = Path::new(&f.path);
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| f.path.clone());
        contexts.push(Context { name, description, readme: readme(folder) });
    }
    Ok(Project { id: project.id.clone(), name: project.name.clone(), contexts })
}

/// The shape of the triager's answer.
fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "projects": { "type": "array", "items": { "type": "string" } },
            "reply_to": { "type": "string", "enum": [REPLY_THREAD, REPLY_CHANNEL] },
        },
        "required": ["projects", "reply_to"],
        "additionalProperties": false,
    })
}
