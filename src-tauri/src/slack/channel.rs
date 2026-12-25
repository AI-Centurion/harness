//! Where a thread is, as its prompts name it; and from `conversations.info`, what a channel says it is for (its topic
//! and purpose) and the name of a conversation known only by its ID, kept for as long as Harness runs.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;

use super::api::CallError;
use super::format::{one_line, readable};
use super::{api, people, search};
use crate::db::SlackThread;

/// Each conversation ID asked about, with its name, or None when Slack would not say, so it is not asked for again.
static NAMES: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// Conversation `id` as text names it: `#general`, or `a direct message with ann`. None when Slack will not say, as
/// for one the user is not in.
pub fn name(token: &str, id: &str) -> Option<String> {
    name_from(id, &mut |user| people::name(token, user), |id| api::call("conversations.info", Some(token), &[("channel", id)]))
}

/// `name`, with `conversations_info` answering Slack's `conversations.info` for a conversation.
pub fn name_from(id: &str, name: &mut dyn FnMut(&str) -> String, conversations_info: impl FnOnce(&str) -> Result<Value, CallError>) -> Option<String> {
    if let Some(found) = NAMES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).get(id) {
        return found.clone();
    }
    let found = match conversations_info(id) {
        Ok(v) => Some(conversation(is_direct(&v["channel"]), &search::channel_name(&v["channel"], name))),
        Err(CallError::Refused { .. }) => None,
        Err(_) => return None,
    };
    NAMES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(id.to_string(), found.clone());
    found
}

/// Whether `channel`, as Slack describes it, is a direct or group message.
pub fn is_direct(channel: &Value) -> bool {
    channel["is_im"] == true || channel["is_mpim"] == true
}

fn conversation(direct: bool, name: &str) -> String {
    if direct { format!("a direct message with {name}") } else { name.to_string() }
}

/// The channel's topic and purpose, one line each; empty for a direct message, or when Slack will not say.
pub fn about(token: &str, channel: &str) -> String {
    let Ok(v) = api::call("conversations.info", Some(token), &[("channel", channel)]) else { return String::new() };
    described(&v["channel"], &mut |user| people::name(token, user))
}

/// `channel`'s topic and purpose as plain text, each labelled and on its own line; `name` gives a user's name for an ID.
pub fn described(channel: &Value, name: &mut dyn FnMut(&str) -> String) -> String {
    let said = [("Channel topic", &channel["topic"]["value"]), ("Channel purpose", &channel["purpose"]["value"])];
    let lines = said.into_iter().map(|(label, v)| (label, one_line(&readable(&api::text(v), name)))).filter(|(_, v)| !v.is_empty());
    lines.map(|(label, v)| format!("{label}: {v}")).collect::<Vec<_>>().join("\n")
}

/// Where `thread` is, as a prompt names it: `#general`, `a direct message with ann`, or `a thread in` either.
pub fn place(thread: &SlackThread) -> String {
    let conversation = conversation(thread.direct, &thread.channel_name);
    if thread.in_thread { format!("a thread in {conversation}") } else { conversation }
}
