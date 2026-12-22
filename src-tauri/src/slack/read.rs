//! Reading a conversation's messages from Slack: a thread with `conversations.replies`, a channel or direct message
//! with `conversations.history`.

use super::api;
use super::message::{self, Me};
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
    let mut messages = message::from_answer(&before, token, me, direct);
    messages.extend(message::from_answer(&after, token, me, direct));
    Ok(messages)
}

/// The messages that forward another, among those a tab holds: its thread's, or its first message's and those around
/// it; and when it follows its whole conversation, the conversation's between the first and last ts of `saved`.
pub fn forwards(token: &str, me: &Me, thread: &SlackThread, saved: Option<(&str, &str)>) -> Result<Vec<SlackMessage>, String> {
    let SlackThread { channel, thread_ts, direct, .. } = thread;
    let mut messages = replies(token, me, channel, thread_ts, None, *direct)?;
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
        messages.extend(message::from_answer(&v, token, me, direct));
        cursor = api::text(&v["response_metadata"]["next_cursor"]);
        if cursor.is_empty() {
            return Ok(messages);
        }
    }
}

/// The messages after `after`: the whole conversation's when the tab follows it, the thread's otherwise.
pub fn newer(token: &str, me: &Me, thread: &SlackThread, after: &str, follows: bool) -> Result<Vec<SlackMessage>, String> {
    if follows {
        let v = api::call("conversations.history", Some(token), &[("channel", &thread.channel), ("oldest", after), ("limit", "100")])?;
        return Ok(message::from_answer(&v, token, me, thread.direct));
    }
    replies(token, me, &thread.channel, &thread.thread_ts, Some(after), thread.direct)
}

fn replies(token: &str, me: &Me, channel: &str, thread_ts: &str, after: Option<&str>, direct: bool) -> Result<Vec<SlackMessage>, String> {
    let mut fields = vec![("channel", channel), ("ts", thread_ts), ("limit", "200")];
    fields.extend(after.map(|a| ("oldest", a)));
    let v = api::call("conversations.replies", Some(token), &fields)?;
    Ok(message::from_answer(&v, token, me, direct))
}
