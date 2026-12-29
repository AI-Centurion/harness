//! Slack's own marker of how far the user has read a conversation, `last_read`, which the poll keeps for each tab
//! (db/slack_read.rs) so a tab's dot goes once its messages are read in Slack. Harness only reads the marker; it never
//! moves it. A channel's or direct or group message's marker comes from `conversations.info`; a thread's, from its
//! first message in the `conversations.replies` answer the poll already reads, at no extra call.
//!
//! `conversations.info` is a Tier 3 method, about 50 calls a minute, and the poll, every 45 seconds, already makes one
//! `conversations.history` or `conversations.replies` call (also Tier 3) per open tab. So each poll asks
//! `conversations.info` once per channel, for at most `INFO_CALLS_PER_POLL` channels, those asked least recently
//! first, and stops at a rate limit until the next poll. The reply box's refresh never asks it.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use serde_json::Value;

use super::api;
use crate::db::SlackThread;

/// At most this many `conversations.info` calls in one poll: about 27 a minute, every 45 seconds.
const INFO_CALLS_PER_POLL: usize = 20;

/// When each channel's marker was last asked for, so the channels left out of one poll go first in the next.
static LAST_ASKED: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

/// The markers of `channels`, by channel: each asked once, those asked least recently first, at most
/// `INFO_CALLS_PER_POLL`, and none after Slack says it was asked too often. A channel whose answer has no marker, or
/// whose call fails, is left out.
pub fn channel_markers(token: &str, channels: &[String]) -> HashMap<String, String> {
    let mut asked = LAST_ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let mut order: Vec<&String> = channels.iter().collect();
    order.sort();
    order.dedup();
    order.sort_by_key(|c| asked.get(*c).copied());
    let mut markers = HashMap::new();
    for channel in order.into_iter().take(INFO_CALLS_PER_POLL) {
        match api::call("conversations.info", Some(token), &[("channel", channel)]) {
            Ok(v) => markers.extend(last_read(&v["channel"]).map(|ts| (channel.clone(), ts))),
            Err(e) if e.is_rate_limit() => break,
            Err(e) => eprintln!("Slack: the read marker of {channel}: {e}"),
        }
        asked.insert(channel.clone(), Instant::now());
    }
    markers
}

/// What a `conversations.replies` answer says of the thread at `thread_ts`: Slack's marker on its first message, and
/// whether it has replies.
#[derive(Debug, PartialEq)]
pub struct ThreadRead {
    pub marker: Option<String>,
    pub has_replies: bool,
}

pub fn thread_read(v: &Value, thread_ts: &str) -> ThreadRead {
    let messages = v["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    let first = messages.iter().find(|m| api::text(&m["ts"]) == thread_ts);
    let replied = first.is_some_and(|m| m["reply_count"].as_i64().unwrap_or(0) > 0);
    ThreadRead { marker: first.and_then(last_read), has_replies: replied || messages.iter().any(|m| api::text(&m["ts"]) != thread_ts) }
}

/// The `last_read` of a conversation or a thread's first message, if Slack gave one.
fn last_read(v: &Value) -> Option<String> {
    Some(api::text(&v["last_read"])).filter(|ts| !ts.is_empty())
}

/// Whether the tab takes its channel's marker: it follows the conversation (`follows`) or keeps to the thread at a
/// message outside any thread, and holds no thread replies, which a channel's marker says nothing about. A direct or
/// group message's main tab holds none: their replies have tabs of their own.
pub fn wants_channel_marker(thread: &SlackThread, follows: bool) -> bool {
    (follows && thread.direct) || (!thread.in_thread && !thread.holds_thread_replies)
}

/// The tab's marker: its channel's when it takes it, else its thread's from `thread`, the replies answer read for it;
/// the channel's too while that thread has no replies. None when Slack gave none, or the channel was not asked.
pub fn tab_marker(tab: &SlackThread, follows: bool, thread: Option<&ThreadRead>, channels: &HashMap<String, String>) -> Option<String> {
    let channel = || channels.get(&tab.channel).cloned();
    if follows {
        return if wants_channel_marker(tab, follows) { channel() } else { None };
    }
    let thread = thread?;
    thread.marker.clone().or_else(|| if wants_channel_marker(tab, follows) && !thread.has_replies { channel() } else { None })
}
