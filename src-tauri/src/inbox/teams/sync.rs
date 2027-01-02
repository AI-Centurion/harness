//! One look at the user's chats: the list of chats says which have new messages; each of those, and the few newest
//! chats, where an older message may have been edited or deleted, is asked for what changed since the last look. The
//! first look reads the newest chats' recent messages, two pages of each, none of them opening a tab.

use serde_json::Value;
use tauri::{AppHandle, Manager};

use super::super::{claude, store};
use super::account::save;
use super::chat::{self, Chat};
use super::messages::{self, millis, Read};
use super::progress::{self, Progress};
use super::updates::{updates, ChatState};
use super::ID;
use crate::microsoft::graph::Graph;
use crate::microsoft::http::CallError;
use crate::microsoft::{self, Account};
use crate::oauth::{authorize_url, encode};
use crate::{with_db, Db};

/// How many of the newest chats the first look reads.
const FIRST_CHATS: usize = 20;
/// How many of the newest chats each look asks for edits and deletions.
const WATCHED_CHATS: usize = 5;
/// Messages in a page, the most Graph gives.
const PAGE: &str = "50";
/// Pages of a chat's messages read when the inbox does not have it yet, and at most after that.
const FIRST_PAGES: usize = 2;
const MOST_PAGES: usize = 10;

/// Saves what changed in the chats since the last look; the account's address.
pub fn look(app: &AppHandle, run: u64) -> Result<String, CallError> {
    let db = app.state::<Db>();
    let graph = microsoft::TEAMS.graph(&db)?;
    let me = microsoft::TEAMS.account(&db)?.ok_or_else(|| CallError::SignInEnded("Microsoft Teams is not connected.".into()))?;
    let mut progress = progress_for(app, run, &me)?;
    let chats = chat::list(&graph.get(&authorize_url("me/chats", &[("$expand", "lastMessagePreview"), ("$top", PAGE)]))?);
    for chat in to_read(&chats, &progress) {
        let newest = save_chat(app, run, &graph, &me.user_id, &progress, &chat)?;
        progress.chats.insert(chat.id.clone(), newest);
        // After each chat, so that a pause Graph asks for in the next does not read this one again.
        save(app, run, |c| progress::save(c, &progress))?;
    }
    Ok(me.address)
}

/// The progress with the signed-in account's chats. For another account than the last, it starts over, and the last
/// one's chats go.
fn progress_for(app: &AppHandle, run: u64, me: &Account) -> Result<Progress, CallError> {
    let last = with_db(&app.state::<Db>(), progress::load)?;
    if let Some(last) = last.clone().filter(|p| p.user_id == me.user_id) {
        return Ok(last);
    }
    if last.is_some() {
        claude::end_all(app, ID)?;
    }
    let progress = Progress { user_id: me.user_id.clone(), since: now(), chats: Default::default() };
    save(app, run, |c| store::clear(c, ID).and_then(|_| progress::save(c, &progress)))?;
    Ok(progress)
}

/// The chats to ask for their messages: at first the newest; after that, those with a message newer than the last
/// change seen, and the newest few.
pub fn to_read(chats: &[Chat], progress: &Progress) -> Vec<Chat> {
    if progress.chats.is_empty() {
        return chats.iter().filter(|c| c.last_message_at > 0).take(FIRST_CHATS).cloned().collect();
    }
    let changed = |c: &Chat| progress.chats.get(&c.id).is_none_or(|seen| c.last_message_at > millis(seen));
    let watched = |i: usize, c: &Chat| i < WATCHED_CHATS && progress.chats.contains_key(&c.id);
    chats.iter().enumerate().filter(|(i, c)| c.last_message_at > 0 && (changed(c) || watched(*i, c))).map(|(_, c)| c.clone()).collect()
}

/// Reads the chat's changed messages and saves them; the newest change seen.
fn save_chat(app: &AppHandle, run: u64, graph: &Graph, me: &str, progress: &Progress, chat: &Chat) -> Result<String, CallError> {
    let id = encode(&chat.id);
    let members = chat::members(&graph.get(&format!("chats/{id}/members"))?);
    let seen = progress.chats.get(&chat.id);
    let pages = changed_messages(graph, &id, seen.map(String::as_str))?;
    let read: Vec<Read> = pages.iter().filter_map(|m| messages::read(m, me)).collect();
    let newest = read.iter().map(|m| m.changed_at.clone()).chain(seen.cloned()).max_by_key(|at| millis(at)).unwrap_or_default();
    let state = ChatState { chat, name: chat::name(chat, &members, me), members: &members, since: progress.since };
    let updates = updates(&state, read);
    save(app, run, |c| updates.iter().try_for_each(|u| store::save(c, ID, u)))?;
    Ok(newest)
}

/// The chat's messages that changed after `seen`, following Graph's next pages; with no `seen`, its newest messages.
pub fn changed_messages(graph: &Graph, chat: &str, seen: Option<&str>) -> Result<Vec<Value>, CallError> {
    let base = format!("chats/{chat}/messages");
    let (mut link, most) = match seen.filter(|s| !s.is_empty()) {
        Some(seen) => {
            let after = format!("lastModifiedDateTime gt {seen}");
            (authorize_url(&base, &[("$top", PAGE), ("$orderby", "lastModifiedDateTime desc"), ("$filter", &after)]), MOST_PAGES)
        }
        None => (authorize_url(&base, &[("$top", PAGE)]), FIRST_PAGES),
    };
    let mut all = Vec::new();
    for _ in 0..most {
        let page = graph.get(&link)?;
        all.extend(page["value"].as_array().into_iter().flatten().cloned());
        match page["@odata.nextLink"].as_str() {
            Some(next) => link = next.to_string(),
            None => break,
        }
    }
    Ok(all)
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
