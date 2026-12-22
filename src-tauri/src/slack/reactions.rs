//! The messages the user reacted to with Harness's emoji, from `reactions.list`, which lists only the signed-in user's
//! reactions. Each becomes the same `Hit` a search gives, so it goes to its tab the way a mention does.

use std::collections::HashSet;

use serde_json::{json, Value};

use super::search::{self, Hit};
use super::{api, people, token};
use crate::Db;

/// Reactions per page.
const PAGE: &str = "100";

/// The most pages one check reads. Slack's docs give no order, but a live call (December 2026) listed reactions newest
/// first whatever the message's age: a week-old message reacted to after today's came first. Each reaction is its own
/// item, so a message with two of the user's reactions is listed twice. Anything reacted to since the last check is
/// on the first page, so a check stops at the first page with nothing new; the second page is for a burst of more
/// than a page of reactions between two checks.
const MAX_PAGES: usize = 2;

/// A reacted message: its channel's ID, its ts, and the message as `reactions.list` gives it.
pub struct Reacted {
    pub channel: String,
    pub ts: String,
    pub message: Value,
}

/// The messages `user` reacted to with `emoji` that `is_new` lets through. Pages are read until one holds no such
/// message, or `MAX_PAGES` have been.
pub fn list(
    token: &str,
    user: &str,
    emoji: &str,
    is_new: &mut dyn FnMut(&Reacted) -> Result<bool, String>,
) -> Result<Vec<Reacted>, String> {
    let (mut found, mut cursor) = (Vec::new(), String::new());
    for _ in 0..MAX_PAGES {
        let v = api::call(
            "reactions.list",
            Some(token),
            &[("full", "true"), ("limit", PAGE), ("cursor", &cursor)],
        )?;
        let page = new_on_page(&v, user, emoji, is_new)?;
        cursor = api::text(&v["response_metadata"]["next_cursor"]);
        let done = page.is_empty() || cursor.is_empty();
        found.extend(page);
        if done {
            break;
        }
    }
    Ok(found)
}

/// The messages on a page of `reactions.list` that `user` reacted to with `emoji` and that `is_new` lets through.
pub fn new_on_page(
    v: &Value,
    user: &str,
    emoji: &str,
    is_new: &mut dyn FnMut(&Reacted) -> Result<bool, String>,
) -> Result<Vec<Reacted>, String> {
    let mut page = Vec::new();
    for item in reacted(v, user, emoji) {
        if is_new(&item)? {
            page.push(item);
        }
    }
    Ok(page)
}

/// The messages in a `reactions.list` answer that `user` reacted to with `emoji`, each once. Files and file comments
/// are left out.
pub fn reacted(v: &Value, user: &str, emoji: &str) -> Vec<Reacted> {
    let items = v["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut seen = HashSet::new();
    let messages = items
        .iter()
        .filter(|i| i["type"] == "message" && has_reaction(&i["message"], user, emoji));
    let found = messages.map(|i| Reacted {
        channel: api::text(&i["channel"]),
        ts: api::text(&i["message"]["ts"]),
        message: i["message"].clone(),
    });
    found
        .filter(|r| {
            !r.channel.is_empty()
                && !r.ts.is_empty()
                && seen.insert((r.channel.clone(), r.ts.clone()))
        })
        .collect()
}

/// Whether `user` is among those who reacted to `message` with `emoji`.
fn has_reaction(message: &Value, user: &str, emoji: &str) -> bool {
    let reactions = message["reactions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    reactions.iter().any(|r| {
        r["name"] == emoji
            && r["users"]
                .as_array()
                .is_some_and(|users| users.iter().any(|u| u == user))
    })
}

/// `reacted` as a search hit, with its channel from `conversations.info`.
pub fn hit(token: &str, reacted: &Reacted) -> Result<Hit, String> {
    let v = api::call(
        "conversations.info",
        Some(token),
        &[("channel", &reacted.channel)],
    )?;
    as_hit(reacted, &v["channel"], &mut |user| {
        people::name(token, user)
    })
    .ok_or_else(|| "Slack listed a reaction without its message.".into())
}

/// `reacted` in `channel` as a search hit; `name` names the other person in a direct message. The message says its
/// thread, unlike a search hit, so that is taken over the link.
pub fn as_hit(
    reacted: &Reacted,
    channel: &Value,
    name: &mut dyn FnMut(&str) -> String,
) -> Option<Hit> {
    let (mut m, mut channel) = (reacted.message.clone(), channel.clone());
    channel["id"] = json!(reacted.channel);
    m["channel"] = channel;
    let mut hit = search::hit(&m, name)?;
    let thread_ts = api::text(&m["thread_ts"]);
    if !thread_ts.is_empty() {
        hit.in_thread = true;
        hit.thread_ts = thread_ts;
    }
    Some(hit)
}

/// How many messages carry `emoji` as anyone's reaction, in the conversations the user can see, from Slack search's
/// `has::name:`; how popular the emoji already is. Search lags a little behind new reactions.
pub fn uses(db: &Db, emoji: &str) -> Result<u64, String> {
    let token = token::access(db)?;
    let v = api::call(
        "search.messages",
        Some(&token),
        &[("query", &format!("has::{emoji}:")), ("count", "1")],
    )?;
    Ok(v["messages"]["total"].as_u64().unwrap_or(0))
}
