//! The Slack triager (personas::SLACK_TRIAGER): which projects a new Slack conversation is about, and whether replies
//! go in its thread or the channel. Slack text comes from other people, so the triager runs locked down (locked.rs)
//! and can only answer in the shape below; ids it makes up are dropped. A mention inside a thread is always answered
//! in the thread.
//!
//! It is shown the images in the messages it reads, up to `MAX_IMAGES` of them.
//!
//! The triager first reads only the messages that mention the user. When it is sure of the projects from those, that
//! answer stands and Claude is later given only them; otherwise it reads the whole conversation.

use std::path::Path;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::locked::{self, Image};
use super::triage_prompt::{message, readme, Context, Conversation, Project};
use super::{channel, images};
use crate::db::{self, SlackMessage, SlackThread, REPLY_CHANNEL, REPLY_THREAD};
use crate::{personas, with_db, Db};

/// The most images one triage is shown, and the largest, in bytes, that the model takes.
const MAX_IMAGES: usize = 8;
const MAX_IMAGE: usize = 5 * 1024 * 1024;

/// What the triager decided, and whether from the mentions alone.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub projects: Vec<String>,
    pub reply_to: String,
    pub mention_only: bool,
}

/// Triages each open thread the triager has not answered for, saving its answer or why it failed.
pub fn pending(app: &AppHandle, token: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    for thread in with_db(&db, db::untriaged_slack_threads)? {
        let result = with_db(&db, |c| db::slack_messages(c, thread.id))
            .and_then(|messages| ask(app, token, &thread, &messages));
        with_db(&db, |c| match &result {
            Ok(answer) => db::set_slack_triage(
                c,
                thread.id,
                &answer.projects,
                &answer.reply_to,
                answer.mention_only,
            ),
            Err(e) => db::set_slack_triage_error(c, thread.id, e),
        })?;
    }
    Ok(())
}

fn ask(
    app: &AppHandle,
    token: &str,
    thread: &SlackThread,
    messages: &[SlackMessage],
) -> Result<Answer, String> {
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false))?;
    let listed = projects
        .iter()
        .map(|p| seen_by_triager(app, p))
        .collect::<Result<Vec<_>, String>>()?;
    let about = if thread.direct {
        String::new()
    } else {
        channel::about(token, &thread.channel)
    };
    let ids: Vec<&str> = projects.iter().map(|p| p.id.as_str()).collect();
    let run = |messages: &[SlackMessage], mention_only| {
        let (attached, images) = shown(app, messages);
        let conversation = Conversation {
            thread,
            about: &about,
            messages,
            mention_only,
            attached: &attached,
        };
        locked::run(
            app,
            personas::SLACK_TRIAGER,
            &schema(),
            &message(&listed, &conversation),
            &images,
        )
        .map(|v| answer(&v, &ids, thread.in_thread, mention_only))
    };
    if let Some(mentions) = mentions_alone(messages) {
        let first = run(&mentions, true)?;
        if first.mention_only {
            return Ok(first);
        }
    }
    run(messages, false)
}

/// The images in `messages` the triager is shown, in order, with their Slack file ids; one that could not be
/// downloaded or is too large is left out.
fn shown(app: &AppHandle, messages: &[SlackMessage]) -> (Vec<String>, Vec<Image>) {
    let fetched = messages.iter().flat_map(|m| &m.files).filter_map(|f| {
        images::fetch(app, f)
            .ok()
            .map(|(path, bytes)| (f, path, bytes))
    });
    let small = fetched
        .filter(|(_, _, bytes)| bytes.len() <= MAX_IMAGE)
        .take(MAX_IMAGES);
    small
        .map(|(f, path, bytes)| {
            (
                f.id.clone(),
                Image {
                    media_type: images::media_type(&path),
                    bytes,
                },
            )
        })
        .unzip()
}

/// The messages that mention the user, when there are some and others besides them.
pub fn mentions_alone(messages: &[SlackMessage]) -> Option<Vec<SlackMessage>> {
    let mentions: Vec<SlackMessage> = messages.iter().filter(|m| m.mention).cloned().collect();
    (!mentions.is_empty() && mentions.len() < messages.len()).then_some(mentions)
}

/// The triager's answer, keeping only ids of real projects, and the thread as the target for a mention in a thread.
/// `mention_only`: it read only the mentions, so the answer counts as from them alone only when it was sure.
pub fn answer(v: &Value, ids: &[&str], in_thread: bool, mention_only: bool) -> Answer {
    let picked = v["projects"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let projects = picked
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| ids.contains(id))
        .map(String::from)
        .collect();
    let channel = !in_thread && v["reply_to"] == REPLY_CHANNEL;
    Answer {
        projects,
        reply_to: if channel { REPLY_CHANNEL } else { REPLY_THREAD }.into(),
        mention_only: mention_only && v["sure"] == true,
    }
}

/// `project` as the triager sees it: each context with the context mapper's description of it and its README's start.
fn seen_by_triager(app: &AppHandle, project: &db::Project) -> Result<Project, String> {
    let db = app.state::<Db>();
    let mut contexts = Vec::new();
    for f in &project.project_contexts {
        let entries = with_db(&db, |c| db::context_entries(c, &project.id, &f.path))?;
        let description = entries
            .into_iter()
            .find(|e| e.path == "./")
            .and_then(|e| e.description);
        let folder = Path::new(&f.path);
        let name = folder
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| f.path.clone());
        contexts.push(Context {
            name,
            description,
            readme: readme(folder),
        });
    }
    Ok(Project {
        id: project.id.clone(),
        name: project.name.clone(),
        contexts,
    })
}

/// The shape of the triager's answer.
fn schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "projects": { "type": "array", "items": { "type": "string" } },
            "reply_to": { "type": "string", "enum": [REPLY_THREAD, REPLY_CHANNEL] },
            "sure": { "type": "boolean" },
        },
        "required": ["projects", "reply_to", "sure"],
        "additionalProperties": false,
    })
}
