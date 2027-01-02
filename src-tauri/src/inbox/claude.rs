//! A messaging conversation's Claude, as a Slack conversation has one (slack/agent.rs). Its tab starts without one, so
//! the user reads what other people wrote before any agent with tools does. Bring in Claude starts a conversation in the
//! hidden System project, given the conversation's projects and messages; Update with unseen messages gives it the ones
//! since. Only those two buttons hand it messages, and it cannot send any.

use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use super::claude_prompt::{attached_files, first_message, unseen_message, FilePaths};
use super::store::{self, Conversation, Message};
use super::account_of;
use crate::{conversation_projects, db, queue, with_db, Db};

/// How many of the newest messages Claude is given at most, as many as the tab shows.
pub const MESSAGES_GIVEN: i64 = 300;
/// How many of the newest photos and documents are downloaded for it.
const FILES_GIVEN: usize = 20;

/// Held while a conversation's Claude starts or ends, so ending a tab whose Claude is still starting waits for it, then
/// ends it too.
static CHANGING: Mutex<()> = Mutex::new(());

/// Starts the conversation's Claude, unless one already runs; returns the conversation.
pub fn bring_in(app: &AppHandle, id: i64) -> Result<Conversation, String> {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    let conversation = with_db(&db, |c| store::conversation(c, id))?;
    if conversation.agent_item.is_some() {
        return Err("Claude is already in this conversation.".into());
    }
    let projects = with_db(&db, |c| conversation_projects::find(c, &conversation.projects))?;
    if projects.is_empty() {
        return Err("Pick the projects this conversation is about first.".into());
    }
    let messages = with_db(&db, |c| store::messages(c, id, MESSAGES_GIVEN))?;
    let service = account_of(&conversation).name();
    let text = first_message(service, &conversation, &projects, &messages, &download_files(app, &conversation, &messages));
    let system = with_db(&db, db::system_project)?;
    let item = queue::start_conversation(app, &system.id, &text, &[], None, None)?;
    with_db(&db, |c| {
        db::set_item_role(c, item.id, db::ROLE_MESSAGING)?;
        db::rename_queue_item(c, item.id, &format!("{service}: {}", conversation.name))?;
        store::set_agent(c, id, item.id)?;
        store::mark_seen_by_claude(c, id, &messages)?;
        store::conversation(c, id)
    })
}

/// Gives the conversation's Claude the messages it has not seen; returns the conversation.
pub fn update(app: &AppHandle, id: i64) -> Result<Conversation, String> {
    let db = app.state::<Db>();
    let conversation = with_db(&db, |c| store::conversation(c, id))?;
    let Some(item) = conversation.agent_item else {
        return Err("Claude is not in this conversation. Bring Claude in first.".into());
    };
    let mut unseen = with_db(&db, |c| store::messages(c, id, MESSAGES_GIVEN))?;
    unseen.retain(|m| !m.seen_by_claude);
    if unseen.is_empty() {
        return Err("Claude has seen every message.".into());
    }
    let text = unseen_message(&unseen, &download_files(app, &conversation, &unseen));
    with_db(&db, |c| {
        db::add_pending_message(c, item, &text, false)?;
        store::mark_seen_by_claude(c, id, &unseen)?;
        store::conversation(c, id)
    })
}

/// Ends the conversation's Claude as its End button does, if it runs, then runs `change`; if Claude cannot be ended,
/// `change` does not run.
pub fn end_then(app: &AppHandle, id: i64, change: impl FnOnce(&rusqlite::Connection) -> Result<(), String>) -> Result<(), String> {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    if let Some(agent) = with_db(&db, |c| store::conversation(c, id))?.agent_item {
        // None when it ended since the conversation was read.
        if let Some(item) = with_db(&db, db::all_queue_items)?.into_iter().find(|i| i.id == agent) {
            crate::commands::terminals::end_conversation(app, &item)?;
        }
    }
    with_db(&db, change)
}

/// Ends every Claude brought into a conversation of `service`, as when its account is disconnected.
pub fn end_all(app: &AppHandle, service: &str) -> Result<(), String> {
    let conversations = with_db(&app.state::<Db>(), store::conversations)?;
    for c in conversations.iter().filter(|c| c.service == service && c.agent_item.is_some()) {
        end_then(app, c.id, |_| Ok(()))?;
    }
    Ok(())
}

/// Downloads the newest photos and documents among `messages`. One that cannot be downloaded is left out, and Claude is
/// told so.
fn download_files(app: &AppHandle, conversation: &Conversation, messages: &[Message]) -> FilePaths {
    let account = account_of(conversation);
    let wanted = |kind: &str| matches!(kind, "image" | "document");
    let files = messages.iter().rev().flat_map(|m| attached_files(m).into_iter().enumerate().filter(|(_, (kind, _))| wanted(kind)).map(move |(index, _)| (m, index)));
    files.take(FILES_GIVEN).filter_map(|(m, index)| Some(((m.id, index), account.download(app, conversation, m, index).ok()?.path.display().to_string()))).collect()
}
