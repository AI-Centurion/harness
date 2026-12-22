//! Where a thread is, as its prompts name it, and what a channel says it is for: its topic and purpose, from
//! `conversations.info`.

use serde_json::Value;

use super::format::{one_line, readable};
use super::{api, people};
use crate::db::SlackThread;

/// The channel's topic and purpose, one line each; empty for a direct message, or when Slack will not say.
pub fn about(token: &str, channel: &str) -> String {
    let Ok(v) = api::call("conversations.info", Some(token), &[("channel", channel)]) else {
        return String::new();
    };
    described(&v["channel"], &mut |user| people::name(token, user))
}

/// `channel`'s topic and purpose as plain text, each labelled and on its own line; `name` gives a user's name for an ID.
pub fn described(channel: &Value, name: &mut dyn FnMut(&str) -> String) -> String {
    let said = [
        ("Channel topic", &channel["topic"]["value"]),
        ("Channel purpose", &channel["purpose"]["value"]),
    ];
    let lines = said
        .into_iter()
        .map(|(label, v)| (label, one_line(&readable(&api::text(v), name))))
        .filter(|(_, v)| !v.is_empty());
    lines
        .map(|(label, v)| format!("{label}: {v}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where `thread` is, as a prompt names it: `#general`, `a direct message with ann`, or `a thread in` either.
pub fn place(thread: &SlackThread) -> String {
    let conversation = if thread.direct {
        format!("a direct message with {}", thread.channel_name)
    } else {
        thread.channel_name.clone()
    };
    if thread.in_thread {
        format!("a thread in {conversation}")
    } else {
        conversation
    }
}
