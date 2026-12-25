//! A Slack message, from a search hit, a thread or a channel's history, as Harness keeps it: readable text, the
//! sender's name, whether it calls on the signed-in user, the images attached to it, and the messages it forwards.

use serde_json::Value;

use super::{api, channel, format, forwarded, message_text, people};
use crate::db::{SlackFile, SlackMessage};

/// The signed-in user and the user groups they are in: what makes a message a mention.
#[derive(Clone)]
pub struct Me {
    pub id: String,
    pub groups: Vec<String>,
}

impl Me {
    /// Whether `text`, in Slack's markup, names the user or one of their groups. `@here` and `@channel` do not count.
    pub fn is_named_in(&self, text: &str) -> bool {
        text.contains(&format!("<@{}>", self.id)) || text.contains(&format!("<@{}|", self.id)) || self.groups.iter().any(|g| names_group(text, g))
    }
}

fn names_group(text: &str, group: &str) -> bool {
    text.contains(&format!("<!subteam^{group}>")) || text.contains(&format!("<!subteam^{group}|")) || text.contains(&format!("<@{group}>"))
}

/// The messages of a `conversations.replies` or `conversations.history` answer that `kept` keeps.
/// In a direct message every message from someone else calls on the user. Senders' names come with the messages first,
/// so a mention of someone who wrote in the conversation reads by name even when `users.info` does not know them.
pub fn from_answer(v: &Value, token: &str, me: &Me, direct: bool) -> Vec<SlackMessage> {
    let messages = v["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    messages.iter().for_each(people::learn);
    messages.iter().filter_map(|m| read(m, token, me, direct)).collect()
}

/// `kept`, with the names of people and conversations asked of Slack.
pub fn read(m: &Value, token: &str, me: &Me, direct: bool) -> Option<SlackMessage> {
    kept(m, &mut |user| people::name(token, user), &mut |id| channel::name(token, id), me, direct)
}

/// `m` as Harness keeps it, or None for a message with no text, images or forwarded messages, such as someone
/// joining. `name` gives a user's name for an ID, and `conversation` a channel's.
pub fn kept(m: &Value, name: &mut dyn FnMut(&str) -> String, conversation: &mut dyn FnMut(&str) -> Option<String>, me: &Me, direct: bool) -> Option<SlackMessage> {
    let raw = message_text::of(m);
    let ts = api::text(&m["ts"]);
    let files = images(m);
    let forwarded = forwarded::messages(m, name, conversation);
    if (raw.trim().is_empty() && files.is_empty() && forwarded.is_empty()) || ts.is_empty() || joined_or_left(m) {
        return None;
    }
    let user = api::text(&m["user"]);
    let sender = if user.is_empty() { bot_name(m) } else { name(&user) };
    let mention = user != me.id && (direct || me.is_named_in(&raw));
    Some(SlackMessage { ts, name: sender, text: format::readable(&raw, name), mention, user, files, forwarded })
}

/// The images attached to `m` that can be downloaded; other files, and files Slack hides, are left out.
pub fn images(m: &Value) -> Vec<SlackFile> {
    let files = m["files"].as_array().map(Vec::as_slice).unwrap_or_default();
    let file = |f: &Value| SlackFile { id: api::text(&f["id"]), name: api::text(&f["name"]), mimetype: api::text(&f["mimetype"]), url: api::text(&f["url_private"]) };
    files.iter().map(file).filter(|f| f.mimetype.starts_with("image/") && !f.id.is_empty() && !f.url.is_empty()).collect()
}

fn joined_or_left(m: &Value) -> bool {
    matches!(m["subtype"].as_str(), Some("channel_join" | "channel_leave" | "group_join" | "group_leave"))
}

fn bot_name(m: &Value) -> String {
    [&m["username"], &m["bot_profile"]["name"]].into_iter().map(api::text).find(|n| !n.is_empty()).unwrap_or_else(|| "A bot".into())
}
