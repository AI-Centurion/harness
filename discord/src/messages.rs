//! A Discord message as Harness keeps messages: readable text, and one message for each attachment, as a Harness
//! message holds one file at most.

use serde_json::Value;

use crate::directory::{text, Directory};
use crate::protocol::{Edit, Message, Person};
use crate::time::id_seconds;

/// Ordinary messages and replies; joins, pins, calls and the like are left out.
const KEPT_TYPES: [i64; 2] = [0, 19];

/// The Harness messages in Discord message `m`, with its author and the people it names. `read`: whether the user has
/// read it in Discord. None for a message of another type, or with nothing to show.
pub fn translate(m: &Value, directory: &mut Directory, read: bool) -> Option<(Vec<Message>, Vec<Person>)> {
    if !KEPT_TYPES.contains(&m["type"].as_i64().unwrap_or(0)) {
        return None;
    }
    let (id, channel) = (m["id"].as_str()?, m["channel_id"].as_str()?);
    let mut people: Vec<Person> = directory.learn_user(&m["author"]).into_iter().collect();
    people.extend(m["mentions"].as_array().into_iter().flatten().filter_map(|u| directory.learn_user(u)));
    let sender = text(&m["author"]["id"]);
    let from_me = sender == directory.own;
    let base = Message {
        conversation: channel.into(),
        id: id.into(),
        sender,
        from_me,
        read: read || from_me,
        kind: "text".into(),
        text: readable(m, directory),
        sent_at: id_seconds(id)?,
        opens_tab: directory.calls_on_me(channel, &m["mentions"], &m["mention_roles"]),
        ..Message::default()
    };
    let mut messages = Vec::new();
    for (index, attachment) in m["attachments"].as_array().into_iter().flatten().enumerate() {
        let mime = attachment["content_type"].as_str().unwrap_or("application/octet-stream").to_string();
        messages.push(Message {
            id: if index == 0 { id.into() } else { format!("{id}.{index}") },
            // The text goes with the first file, as its caption.
            text: if index == 0 { base.text.clone() } else { String::new() },
            kind: kind_of(&mime).into(),
            file_name: text(&attachment["filename"]),
            mime,
            service_data: index.to_string(),
            ..base.clone()
        });
    }
    if messages.is_empty() && !base.text.trim().is_empty() {
        messages.push(base);
    }
    (!messages.is_empty()).then_some((messages, people))
}

fn kind_of(mime: &str) -> &'static str {
    match mime.split('/').next() {
        Some("image") => "image",
        Some("video") => "video",
        Some("audio") => "audio",
        _ => "document",
    }
}

/// The message's text with mentions, channels and custom emoji named, and its stickers and embeds when it has no text.
fn readable(m: &Value, directory: &Directory) -> String {
    let content = m["content"].as_str().unwrap_or_default();
    let mut out = named(content, directory);
    for sticker in m["sticker_items"].as_array().into_iter().flatten() {
        out = join(&out, &format!("Sticker: {}", text(&sticker["name"])));
    }
    if out.is_empty() {
        for embed in m["embeds"].as_array().into_iter().flatten() {
            let parts = [&embed["title"], &embed["description"], &embed["url"]].map(text);
            out = join(&out, &parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n"));
        }
    }
    out
}

fn join(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.into(),
        (_, true) => a.into(),
        _ => format!("{a}\n{b}"),
    }
}

/// `content` with each `<@id>`, `<@!id>`, `<@&role>`, `<#channel>` and `<:emoji:id>` as a person reads it.
fn named(content: &str, directory: &Directory) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(start) = rest.find('<') {
        out += &rest[..start];
        let after = &rest[start..];
        let Some(end) = after.find('>') else { break };
        match name_of(&after[1..end], directory) {
            Some(name) => out += &name,
            None => out += &after[..=end],
        }
        rest = &after[end + 1..];
    }
    out + rest
}

fn name_of(inside: &str, directory: &Directory) -> Option<String> {
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if let Some(role) = inside.strip_prefix("@&").filter(|r| digits(r)) {
        return Some(format!("@{}", directory.role_name(role).unwrap_or("role")));
    }
    if let Some(user) = inside.strip_prefix("@!").or(inside.strip_prefix('@')).filter(|u| digits(u)) {
        return Some(format!("@{}", directory.person_name(user).unwrap_or("someone")));
    }
    if let Some(channel) = inside.strip_prefix('#').filter(|c| digits(c)) {
        return Some(format!("#{}", directory.channel_name(channel).unwrap_or("channel")));
    }
    let emoji = inside.strip_prefix("a:").or(inside.strip_prefix(':'))?;
    let (name, id) = emoji.split_once(':')?;
    digits(id).then(|| format!(":{name}:"))
}

/// The change a MESSAGE_UPDATE makes to the text, when it carries the text.
pub fn edit_of(m: &Value, directory: &Directory) -> Option<Edit> {
    m.get("content")?;
    let sender = text(&m["author"]["id"]);
    Some(Edit {
        conversation: text(&m["channel_id"]),
        id: text(&m["id"]),
        from_me: sender == directory.own,
        sender,
        text: readable(m, directory),
        deleted: false,
    })
}
