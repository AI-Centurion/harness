//! Reading a conversation's messages from Slack: a thread with `conversations.replies`, a channel or direct message
//! with `conversations.history`.

use super::api;
use super::message::{self, Me};
use super::search::Hit;
use crate::db::{SlackMessage, SlackThread, REPLY_CHANNEL};

/// How many messages either side of a mention outside a thread to show with it.
const AROUND: usize = 5;

/// The messages a new tab opens with: the whole thread, or the mention with the five messages before and after it.
pub fn first(token: &str, me: &Me, hit: &Hit) -> Result<Vec<SlackMessage>, String> {
    if hit.in_thread {
        return replies(token, me, &hit.channel, &hit.thread_ts, None, hit.direct);
    }
    let limit = (AROUND + 1).to_string();
    let before = api::call(
        "conversations.history",
        Some(token),
        &[
            ("channel", &hit.channel),
            ("latest", &hit.ts),
            ("inclusive", "true"),
            ("limit", &limit),
        ],
    )?;
    let after = api::call(
        "conversations.history",
        Some(token),
        &[
            ("channel", &hit.channel),
            ("oldest", &hit.ts),
            ("limit", &AROUND.to_string()),
        ],
    )?;
    let mut messages = message::from_answer(&before, token, me, hit.direct);
    messages.extend(message::from_answer(&after, token, me, hit.direct));
    Ok(messages)
}

/// The messages after `after`: the channel's when replies go there, which the tab follows until it ends; the
/// thread's otherwise.
pub fn newer(
    token: &str,
    me: &Me,
    thread: &SlackThread,
    after: &str,
) -> Result<Vec<SlackMessage>, String> {
    if thread.reply_to == REPLY_CHANNEL {
        let v = api::call(
            "conversations.history",
            Some(token),
            &[
                ("channel", &thread.channel),
                ("oldest", after),
                ("limit", "100"),
            ],
        )?;
        return Ok(message::from_answer(&v, token, me, thread.direct));
    }
    replies(
        token,
        me,
        &thread.channel,
        &thread.thread_ts,
        Some(after),
        thread.direct,
    )
}

fn replies(
    token: &str,
    me: &Me,
    channel: &str,
    thread_ts: &str,
    after: Option<&str>,
    direct: bool,
) -> Result<Vec<SlackMessage>, String> {
    let mut fields = vec![("channel", channel), ("ts", thread_ts), ("limit", "200")];
    fields.extend(after.map(|a| ("oldest", a)));
    let v = api::call("conversations.replies", Some(token), &fields)?;
    Ok(message::from_answer(&v, token, me, direct))
}
