//! A Slack thread's Claude. A Slack tab starts without one, so the user reads the Slack text, which other people wrote,
//! before any agent with tools does. Bring in Claude starts a conversation in the hidden System project
//! (`db::system_project`), marked with the role `slack`, so it is under no project's Agents list, given the thread's projects and their folders, the
//! user's voice and every message so far (only the mentions, when the triager found the projects from them alone);
//! Update with unseen messages gives it the messages since, each with the paths of its downloaded images. Only those
//! two buttons hand Slack text to it. Claude never posts: the user's Send to Slack button under a block of its
//! conversation posts that block as the user.

use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{AppHandle, Manager};

use super::agent_prompt::{first_message, unseen, unseen_message, Project};
use super::{api, images, store, token};
use crate::db::{self, SlackMessage, SlackThread, REPLY_CHANNEL};
use crate::{queue, with_db, Db};

/// Held while a thread's Claude starts or ends, so ending a tab whose Claude is still starting waits for it, then
/// ends it too.
static CHANGING: Mutex<()> = Mutex::new(());

/// Starts the thread's Claude, unless one already runs; returns the thread.
pub fn bring_in(app: &AppHandle, id: i64) -> Result<SlackThread, String> {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    let thread = with_db(&db, |c| db::slack_thread(c, id))?;
    if thread.agent_item.is_some() {
        return Err("Claude is already in this conversation.".into());
    }
    if thread.projects.is_empty() {
        return Err(
            "No project matches this conversation, so Claude has no folder to work in.".into(),
        );
    }
    let messages = given(&thread, with_db(&db, |c| db::slack_messages(c, id))?);
    let projects = with_db(&db, |c| projects_of(c, &thread))?;
    let voice = with_db(&db, store::voice)?.map(|v| v.guide);
    let text = first_message(
        &thread,
        &projects,
        voice.as_deref(),
        &messages,
        &images::paths(app, &messages),
    );
    let system = with_db(&db, db::system_project)?;
    let item = queue::start_conversation(app, &system.id, &text, &[], None, None)?;
    with_db(&db, |c| db::set_item_role(c, item.id, db::ROLE_SLACK))?;
    with_db(&db, |c| {
        db::rename_queue_item(
            c,
            item.id,
            &format!("Slack: {}", thread.channel_name.trim_start_matches('#')),
        )
    })?;
    with_db(&db, |c| {
        db::set_slack_agent(c, id, item.id, messages.last().map(|m| m.ts.as_str()))
    })?;
    with_db(&db, |c| db::slack_thread(c, id))
}

/// Ends the thread's Claude as its End button does, if it runs, then the thread; if Claude cannot be ended, the
/// thread stays open.
pub fn end(app: &AppHandle, id: i64) -> Result<(), String> {
    let _changing = CHANGING.lock().unwrap_or_else(|e| e.into_inner());
    let db = app.state::<Db>();
    if let Some(agent) = with_db(&db, |c| db::slack_thread(c, id))?.agent_item {
        // None when it ended since the thread was read.
        if let Some(item) = with_db(&db, db::all_queue_items)?
            .into_iter()
            .find(|i| i.id == agent)
        {
            crate::commands::terminals::end_conversation(app, &item)?;
        }
    }
    with_db(&db, |c| db::end_slack_thread(c, id))
}

/// The messages Bring in Claude gives: only the mentions when the triager found the projects from them alone.
pub(super) fn given(thread: &SlackThread, messages: Vec<SlackMessage>) -> Vec<SlackMessage> {
    if thread.mention_only {
        messages.into_iter().filter(|m| m.mention).collect()
    } else {
        messages
    }
}

/// Gives the thread's Claude the messages after the unseen line, and moves the line under them; returns the thread.
pub fn update(app: &AppHandle, id: i64) -> Result<SlackThread, String> {
    let db = app.state::<Db>();
    let thread = with_db(&db, |c| db::slack_thread(c, id))?;
    let Some(item) = thread.agent_item else {
        return Err("Claude is not in this conversation. Bring Claude in first.".into());
    };
    let messages = with_db(&db, |c| db::slack_messages(c, id))?;
    let new = unseen(&messages, thread.seen_ts.as_deref());
    let Some(last) = new.last() else {
        return Err("Claude has seen every message.".into());
    };
    with_db(&db, |c| {
        db::add_pending_message(
            c,
            item,
            &unseen_message(new, &images::paths(app, new)),
            false,
        )
    })?;
    with_db(&db, |c| db::set_slack_seen(c, id, &last.ts))?;
    with_db(&db, |c| db::slack_thread(c, id))
}

/// Posts `text`, as it is, as the user, where the replies of the thread whose Claude is conversation `item` go: the
/// channel, or the thread.
pub fn send(db: &Db, item: i64, text: &str) -> Result<(), String> {
    let thread = with_db(db, |c| db::slack_thread_of_agent(c, item))?
        .ok_or("This conversation is not a Slack thread's Claude.")?;
    if with_db(db, store::status)?.needs_resign_in {
        return Err("Sign in to Slack again to send.".into());
    }
    let reply_ts = (thread.reply_to != REPLY_CHANNEL).then_some(thread.thread_ts.as_str());
    api::post_message(&token::access(db)?, &thread.channel, text, reply_ts)
}

/// The thread's projects, in the triager's order, each with the folders of its contexts.
pub(super) fn projects_of(conn: &Connection, thread: &SlackThread) -> Result<Vec<Project>, String> {
    let all = db::list_projects(conn, false)?;
    let project = |p: &db::Project| Project {
        name: p.name.clone(),
        folders: p.project_contexts.iter().map(|f| f.path.clone()).collect(),
    };
    Ok(thread
        .projects
        .iter()
        .filter_map(|wanted| all.iter().find(|p| &p.id == wanted))
        .map(project)
        .collect())
}
