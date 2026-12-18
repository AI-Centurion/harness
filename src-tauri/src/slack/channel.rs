//! What a channel says it is for: its topic and purpose, from `conversations.info`.

use serde_json::Value;

use super::format::{one_line, readable};
use super::{api, people};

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
