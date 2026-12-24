//! The messages a Slack message forwards, which Slack sends as attachments: read as Harness keeps them, and written out
//! for a prompt. Link previews are attachments too, and are left out.

use serde_json::Value;

use super::format::{defang, one_line, readable};
use super::api;
use crate::db::{ForwardedSlackMessage, SlackMessage};

/// The messages `m` forwards; `name` gives a user's name for an ID, and `conversation` a channel's.
pub fn messages(m: &Value, name: &mut dyn FnMut(&str) -> String, conversation: &mut dyn FnMut(&str) -> Option<String>) -> Vec<ForwardedSlackMessage> {
    let attachments = m["attachments"].as_array().map(Vec::as_slice).unwrap_or_default();
    let forwarded = attachments.iter().filter(|a| is_forwarded(a));
    forwarded.map(|a| ForwardedSlackMessage { author: author(a, name), ts: api::text(&a["ts"]), source: source(a, conversation), text: text(a, name) }).collect()
}

/// Whether `attachment` is a forwarded message.
pub fn is_forwarded(attachment: &Value) -> bool {
    attachment["is_share"] == true || attachment["is_msg_unfurl"] == true
}

/// The author's name as the card has it, else as the workspace shows it.
fn author(attachment: &Value, name: &mut dyn FnMut(&str) -> String) -> String {
    let written = [&attachment["author_name"], &attachment["author_subname"]].into_iter().map(api::text).find(|n| !n.trim().is_empty());
    let id = api::text(&attachment["author_id"]);
    written.unwrap_or_else(|| if id.is_empty() { "Unknown author".into() } else { name(&id) })
}

/// Where the message was written, such as `Thread in #general`: Slack's own footer may say only `Thread in Slack
/// Conversation`, so it stands only when the conversation has no name.
fn source(attachment: &Value, conversation: &mut dyn FnMut(&str) -> Option<String>) -> String {
    let (slug, id, footer) = (api::text(&attachment["channel_name"]), api::text(&attachment["channel_id"]), api::text(&attachment["footer"]));
    let named = if !slug.is_empty() {
        Some(format!("#{}", slug.trim_start_matches('#')))
    } else if !id.is_empty() {
        conversation(&id)
    } else {
        None
    };
    let in_thread = footer.starts_with("Thread in") || api::text(&attachment["from_url"]).contains("thread_ts=");
    match named {
        Some(place) if in_thread => format!("Thread in {place}"),
        Some(place) => format!("Posted in {place}"),
        None => footer,
    }
}

/// The message's text, then the name of each file attached to it on its own line.
fn text(attachment: &Value, name: &mut dyn FnMut(&str) -> String) -> String {
    let files = attachment["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    let names = files.iter().map(|f| api::text(&f["name"])).filter(|n| !n.is_empty()).map(|n| format!("[file: {n}]"));
    let written = readable(&api::text(&attachment["text"]), name);
    std::iter::once(written).filter(|t| !t.trim().is_empty()).chain(names).collect::<Vec<_>>().join("\n")
}

/// What `m` forwards, as lines of a prompt under its own text, with a closing marker inside broken up.
pub fn prompt_lines(m: &SlackMessage) -> String {
    m.forwarded.iter().map(|f| defang(&lines(f))).collect()
}

fn lines(f: &ForwardedSlackMessage) -> String {
    let source = if f.source.is_empty() { String::new() } else { format!(", {}", f.source) };
    let text: String = f.text.lines().map(|line| format!("    {line}\n")).collect();
    format!("  [forwarded message from {}]\n{text}", one_line(&format!("{}{source}", f.author)))
}
