//! What each look at the Messages database brings into the inbox: the messages that came since the last look, a page of
//! older ones until a year back, and the recent messages that were edited or unsent.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use super::super::store::{ConversationUpdate, Edit, MessageUpdate, PersonUpdate, PhoneNumber, Update};
use super::contacts::ContactNames;
use super::database::{Chat, MessageRow, MessagesDatabase, OpenError};

/// How many messages are read at a time.
const PAGE: i64 = 500;
/// How far back older messages are read.
const HISTORY_SECONDS: i64 = 365 * 24 * 60 * 60;
/// How many of the newest rows are looked at again for edits.
const EDIT_WINDOW: i64 = 1000;

/// How far the inbox's copy of the Messages database is, in its row ids.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Progress {
    /// The newest row read.
    pub newest_row: i64,
    /// Older messages are read down to this row, which is not.
    pub oldest_row: i64,
    pub history_done: bool,
}

/// The edits already brought in, by row: when each message was last edited.
#[derive(Default)]
pub struct EditsSeen(HashMap<i64, i64>);

/// Reads what changed since `progress`, or the newest messages when there is none. `now` is in seconds since 1970.
pub fn look(db: &MessagesDatabase, names: &ContactNames, progress: Option<Progress>, edits_seen: &mut EditsSeen, now: i64) -> Result<(Vec<Update>, Progress), OpenError> {
    let mut progress = match progress {
        Some(p) => p,
        None => {
            let newest = db.newest_row()?;
            Progress { newest_row: newest, oldest_row: newest + 1, history_done: false }
        }
    };
    let mut updates = read_new(db, names, &mut progress)?;
    if !progress.history_done {
        updates.extend(read_older_page(db, names, &mut progress, now)?);
    }
    let edits = edits_since(db, &progress, edits_seen)?;
    if !edits.is_empty() {
        updates.push(Update { edits, ..Update::default() });
    }
    Ok((updates, progress))
}

/// The messages after `progress.newest_row`, a page at a time; they may open tabs.
fn read_new(db: &MessagesDatabase, names: &ContactNames, progress: &mut Progress) -> Result<Vec<Update>, OpenError> {
    let mut updates = Vec::new();
    loop {
        let new = db.messages_after(progress.newest_row, PAGE)?;
        let Some(last) = new.last() else { break };
        progress.newest_row = last.row;
        updates.push(update(db, names, &new, false)?);
        if (new.len() as i64) < PAGE {
            break;
        }
    }
    Ok(updates)
}

/// One page of the messages before `progress.oldest_row`, down to a year back; they open no tab.
fn read_older_page(db: &MessagesDatabase, names: &ContactNames, progress: &mut Progress, now: i64) -> Result<Option<Update>, OpenError> {
    let cutoff = now - HISTORY_SECONDS;
    let mut older = db.messages_before(progress.oldest_row, PAGE)?;
    progress.oldest_row = older.last().map_or(progress.oldest_row, |m| m.row);
    progress.history_done = (older.len() as i64) < PAGE || older.last().is_some_and(|m| m.sent_at < cutoff);
    older.retain(|m| m.sent_at >= cutoff);
    if older.is_empty() {
        return Ok(None);
    }
    update(db, names, &older, true).map(Some)
}

fn edits_since(db: &MessagesDatabase, progress: &Progress, edits_seen: &mut EditsSeen) -> Result<Vec<Edit>, OpenError> {
    let from = progress.newest_row - EDIT_WINDOW;
    edits_seen.0.retain(|row, _| *row > from);
    let edited = db.edited_after(from)?.into_iter().filter(|m| edits_seen.0.insert(m.row, m.edited_at) != Some(m.edited_at));
    let mut edits = Vec::new();
    for m in edited {
        let deleted = m.text.is_empty() && db.attachments(m.row)?.is_empty();
        let conversation = db.chat(m.chat)?.guid;
        edits.push(Edit { conversation, id: m.guid.clone(), sender: sender(&m), from_me: m.from_me, text: m.text, deleted, media: None });
    }
    Ok(edits)
}

/// The messages `rows`, with their chats and the names of the people in them.
fn update(db: &MessagesDatabase, names: &ContactNames, rows: &[MessageRow], history: bool) -> Result<Update, OpenError> {
    let chats = rows.iter().map(|m| m.chat).collect::<BTreeSet<_>>().into_iter().map(|id| Ok((id, db.chat(id)?))).collect::<Result<BTreeMap<_, _>, OpenError>>()?;
    let handles: BTreeSet<&str> = chats.values().flat_map(|c| c.handles.iter().map(String::as_str)).chain(rows.iter().map(|m| m.handle.as_str())).filter(|h| !h.is_empty()).collect();
    let mut messages = Vec::new();
    for m in rows {
        messages.extend(message_updates(db, m, &chats[&m.chat].guid)?);
    }
    Ok(Update {
        people: handles.iter().map(|h| PersonUpdate { address: h.to_string(), name: names.name_of(h).unwrap_or(h).into(), placeholder: names.name_of(h).is_none() }).collect(),
        conversations: chats.values().map(|c| ConversationUpdate { address: c.guid.clone(), name: chat_name(c, names), group: c.group }).collect(),
        messages,
        history,
        phone_numbers: handles.iter().filter(|h| !h.contains('@')).map(|h| PhoneNumber { address: h.to_string(), number: h.to_string() }).collect(),
        ..Update::default()
    })
}

/// The message's text, and each of its photos and files as a message of its own.
fn message_updates(db: &MessagesDatabase, m: &MessageRow, conversation: &str) -> Result<Vec<MessageUpdate>, OpenError> {
    let attachments = if m.has_attachments { db.attachments(m.row)? } else { Vec::new() };
    let base = |id: String, text: String| MessageUpdate {
        conversation: conversation.into(),
        id,
        sender: sender(m),
        from_me: m.from_me,
        read: m.read || m.from_me,
        kind: "text".into(),
        text,
        file_name: String::new(),
        mime: String::new(),
        sent_at: m.sent_at,
        service_data: String::new(),
        email: None,
    };
    let text = (!m.text.is_empty()).then(|| base(m.guid.clone(), m.text.clone()));
    let files = attachments.into_iter().enumerate().map(|(i, a)| MessageUpdate {
        kind: kind(&a.mime, &a.file_name).into(),
        file_name: a.file_name,
        mime: a.mime,
        service_data: a.path,
        ..base(format!("{}/{i}", m.guid), String::new())
    });
    Ok(text.into_iter().chain(files).collect())
}

/// The user's own messages have no sender.
fn sender(m: &MessageRow) -> String {
    if m.from_me { String::new() } else { m.handle.clone() }
}

/// A group's own name, else the names of the people in it; a one-to-one chat's person.
fn chat_name(chat: &Chat, names: &ContactNames) -> String {
    if !chat.display_name.is_empty() {
        return chat.display_name.clone();
    }
    let mut people = chat.handles.iter().map(|h| names.name_of(h).unwrap_or(h).to_string());
    if !chat.group {
        return people.next().unwrap_or_default();
    }
    let people: Vec<String> = people.collect();
    match people.len() {
        0..=3 => people.join(", "),
        n => format!("{} and {} more", people[..2].join(", "), n - 2),
    }
}

fn kind(mime: &str, file_name: &str) -> &'static str {
    let ending = file_name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    match mime.split('/').next() {
        Some("image") => "image",
        Some("video") => "video",
        Some("audio") => "audio",
        _ if ["heic", "heif", "jpg", "jpeg", "png", "gif"].contains(&ending.as_str()) => "image",
        _ => "document",
    }
}
