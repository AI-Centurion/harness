//! Reading a conversation's messages from Slack: a thread with `conversations.replies`, a channel or direct message
//! with `conversations.history`.

use serde_json::Value;

use super::api;
use super::message::{self, Me};
use super::read_marker::{self, ThreadRead};
use super::search::Hit;
use crate::db::{SlackMessage, SlackThread};

/// How many messages either side of a mention outside a thread to show with it.
const AROUND: usize = 5;

/// The messages a new tab opens with: the whole thread, or the mention with the five messages before and after it.
pub fn first(token: &str, me: &Me, hit: &Hit) -> Result<Vec<SlackMessage>, String> {
    if hit.in_thread {
        return replies(token, me, &hit.channel, &hit.thread_ts, None, hit.direct);
    }
    around(token, me, &hit.channel, &hit.ts, hit.direct)
}

/// The message of `channel` at `ts` with the five before and after it.
fn around(token: &str, me: &Me, channel: &str, ts: &str, direct: bool) -> Result<Vec<SlackMessage>, String> {
    let limit = (AROUND + 1).to_string();
    let before = api::call("conversations.history", Some(token), &[("channel", channel), ("latest", ts), ("inclusive", "true"), ("limit", &limit)])?;
    let after = api::call("conversations.history", Some(token), &[("channel", channel), ("oldest", ts), ("limit", &AROUND.to_string())])?;
    let mut messages = history(&before, token, me, direct);
    messages.extend(history(&after, token, me, direct));
    Ok(messages)
}

/// The messages that forward another, among those a tab holds: its thread's, or its first message's and those around
/// it; and when it follows its whole conversation, the conversation's between the first and last ts of `saved`. A
/// direct message's main tab holds no thread's replies, which have tabs of their own.
pub fn forwards(token: &str, me: &Me, thread: &SlackThread, saved: Option<(&str, &str)>) -> Result<Vec<SlackMessage>, String> {
    let SlackThread { channel, thread_ts, direct, .. } = thread;
    let direct_main = *direct && !thread.in_thread;
    let mut messages = if direct_main { Vec::new() } else { replies(token, me, channel, thread_ts, None, *direct)? };
    if !thread.in_thread {
        messages.extend(around(token, me, channel, thread_ts, *direct)?);
    }
    if let Some((first, last)) = saved {
        messages.extend(between(token, me, channel, first, last, *direct)?);
    }
    messages.retain(|m| !m.forwarded.is_empty());
    Ok(messages)
}

/// Every message of `channel` from `first` to `last`, a page at a time.
fn between(token: &str, me: &Me, channel: &str, first: &str, last: &str, direct: bool) -> Result<Vec<SlackMessage>, String> {
    let (mut messages, mut cursor) = (Vec::new(), String::new());
    loop {
        let fields = [("channel", channel), ("oldest", first), ("latest", last), ("inclusive", "true"), ("limit", "200"), ("cursor", &cursor)];
        let v = api::call("conversations.history", Some(token), &fields)?;
        messages.extend(history(&v, token, me, direct));
        cursor = api::text(&v["response_metadata"]["next_cursor"]);
        if cursor.is_empty() {
            return Ok(messages);
        }
    }
}

/// What a tab gained: its messages after a ts, and when it keeps to its thread, what Slack says of that thread.
pub struct Newer {
    pub messages: Vec<SlackMessage>,
    pub thread: Option<ThreadRead>,
}

/// The messages after `after`: the whole conversation's when the tab follows it, the thread's otherwise.
pub fn newer(token: &str, me: &Me, thread: &SlackThread, after: &str, follows: bool) -> Result<Newer, String> {
    if follows {
        let v = api::call("conversations.history", Some(token), &[("channel", &thread.channel), ("oldest", after), ("limit", "100")])?;
        return Ok(Newer { messages: history(&v, token, me, thread.direct), thread: None });
    }
    let v = replies_answer(token, &thread.channel, &thread.thread_ts, Some(after))?;
    Ok(Newer { messages: message::from_answer(&v, token, me, thread.direct), thread: Some(read_marker::thread_read(&v, &thread.thread_ts)) })
}

/// The messages of a `conversations.history` answer. Read for a direct or group message, it is for the main tab, which
/// leaves out the thread replies also sent to the conversation: they belong in their thread's tab.
fn history(v: &Value, token: &str, me: &Me, direct: bool) -> Vec<SlackMessage> {
    if !direct {
        return message::from_answer(v, token, me, false);
    }
    let mut outside_threads = v.clone();
    if let Some(messages) = outside_threads["messages"].as_array_mut() {
        messages.retain(|m| !is_thread_reply(m));
    }
    message::from_answer(&outside_threads, token, me, true)
}

/// Whether `m` is a reply in a thread, not the thread's first message nor a message outside any thread.
pub fn is_thread_reply(m: &Value) -> bool {
    let thread_ts = api::text(&m["thread_ts"]);
    !thread_ts.is_empty() && thread_ts != api::text(&m["ts"])
}

fn replies(token: &str, me: &Me, channel: &str, thread_ts: &str, after: Option<&str>, direct: bool) -> Result<Vec<SlackMessage>, String> {
    Ok(message::from_answer(&replies_answer(token, channel, thread_ts, after)?, token, me, direct))
}

/// Slack's `conversations.replies` answer for the thread at `thread_ts`, from after `after` when given.
fn replies_answer(token: &str, channel: &str, thread_ts: &str, after: Option<&str>) -> Result<Value, String> {
    let mut fields = vec![("channel", channel), ("ts", thread_ts), ("limit", "200")];
    fields.extend(after.map(|a| ("oldest", a)));
    Ok(api::call("conversations.replies", Some(token), &fields)?)
}
