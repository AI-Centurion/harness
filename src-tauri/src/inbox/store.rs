//! The inbox's tables: conversations, their messages, and the names of the people in them, each under the service they
//! came from.

use std::hash::{DefaultHasher, Hash, Hasher};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use super::email::Email;

fn text(e: rusqlite::Error) -> String {
    e.to_string()
}

// proof of concept: made here at each start; move into harness-core's migrations when the inbox is kept.
pub fn create_tables(c: &Connection) -> Result<(), String> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS inbox_people (
            service TEXT NOT NULL, address TEXT NOT NULL, name TEXT NOT NULL,
            PRIMARY KEY (service, address));
         CREATE TABLE IF NOT EXISTS inbox_conversations (
            id INTEGER PRIMARY KEY, service TEXT NOT NULL, address TEXT NOT NULL, name TEXT NOT NULL DEFAULT '',
            is_group INTEGER NOT NULL DEFAULT 0, muted INTEGER NOT NULL DEFAULT 0,
            UNIQUE (service, address));
         CREATE TABLE IF NOT EXISTS inbox_messages (
            id INTEGER PRIMARY KEY, conversation INTEGER NOT NULL, service_id TEXT NOT NULL, sender TEXT NOT NULL,
            from_me INTEGER NOT NULL, read INTEGER NOT NULL, kind TEXT NOT NULL, text TEXT NOT NULL,
            file_name TEXT NOT NULL, mime TEXT NOT NULL, sent_at INTEGER NOT NULL, service_data TEXT NOT NULL,
            edited INTEGER NOT NULL DEFAULT 0, deleted INTEGER NOT NULL DEFAULT 0,
            UNIQUE (conversation, service_id));
         CREATE TABLE IF NOT EXISTS inbox_conversation_projects (
            conversation INTEGER NOT NULL, project TEXT NOT NULL, PRIMARY KEY (conversation, project));
         CREATE TABLE IF NOT EXISTS inbox_phone_numbers (
            service TEXT NOT NULL, address TEXT NOT NULL, number TEXT NOT NULL, PRIMARY KEY (service, address));
         CREATE INDEX IF NOT EXISTS inbox_messages_by_time ON inbox_messages (conversation, sent_at);",
    )
    .map_err(text)?;
    // When the conversation's tab in Collaborate opened, in milliseconds since 1970; NULL while it has none.
    let has_tabs = c.prepare("SELECT tab_opened_at FROM inbox_conversations").is_ok();
    if !has_tabs {
        c.execute_batch("ALTER TABLE inbox_conversations ADD COLUMN tab_opened_at INTEGER; UPDATE inbox_conversations SET tab_opened_at = id WHERE NOT muted;").map_err(text)?;
    }
    // The conversation the user brought Claude in as, and the messages it has been given (claude.rs).
    let has_claude = c.prepare("SELECT agent_item FROM inbox_conversations").is_ok();
    if !has_claude {
        c.execute_batch("ALTER TABLE inbox_conversations ADD COLUMN agent_item INTEGER; ALTER TABLE inbox_messages ADD COLUMN seen_by_claude INTEGER NOT NULL DEFAULT 0;").map_err(text)?;
    }
    // The name the user gave the person here, which wins over the one their phone sends.
    let has_given_name = c.prepare("SELECT given_name FROM inbox_conversations").is_ok();
    if !has_given_name {
        c.execute_batch("ALTER TABLE inbox_conversations ADD COLUMN given_name TEXT;").map_err(text)?;
    }
    // What an email has beyond a chat message (email.rs), as JSON; NULL for a chat message.
    let has_email = c.prepare("SELECT email FROM inbox_messages").is_ok();
    if !has_email {
        c.execute_batch("ALTER TABLE inbox_messages ADD COLUMN email TEXT;").map_err(text)?;
    }
    Ok(())
}

const NOW: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";

/// Opens the conversation's tab, or closes it until a new message opens it again.
pub fn set_tab(c: &Connection, conversation: i64, open: bool) -> Result<(), String> {
    let opened = if open { format!("COALESCE(tab_opened_at, {NOW})") } else { "NULL".into() };
    c.execute(&format!("UPDATE inbox_conversations SET tab_opened_at = {opened} WHERE id = ?1"), [conversation]).map(|_| ()).map_err(text)
}

/// What a service reports: new names, conversations, messages and changes to them.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Update {
    pub people: Vec<PersonUpdate>,
    pub conversations: Vec<ConversationUpdate>,
    pub messages: Vec<MessageUpdate>,
    /// Whether the messages are older ones, which open no tab.
    pub history: bool,
    pub edits: Vec<Edit>,
    pub read_up_to: Vec<ReadUpTo>,
    pub phone_numbers: Vec<PhoneNumber>,
    /// Chats muted or unmuted on the service since it last reported.
    pub mutes: Vec<Mute>,
}

/// A mute from the service stops new messages from opening the chat's tab; a tab already open stays open.
#[derive(Deserialize)]
pub struct Mute {
    pub conversation: String,
    pub muted: bool,
}

#[derive(Deserialize)]
pub struct PhoneNumber {
    pub address: String,
    pub number: String,
}

#[derive(Deserialize)]
pub struct PersonUpdate {
    pub address: String,
    pub name: String,
    /// A phone number in place of a name: kept only while no name is known.
    pub placeholder: bool,
}

#[derive(Deserialize)]
pub struct ConversationUpdate {
    pub address: String,
    pub name: String,
    pub group: bool,
    /// Whether the service mutes it. Taken only when the conversation is new, so a mute chosen in Harness stays.
    #[serde(default)]
    pub muted: Option<bool>,
}

#[derive(Deserialize)]
pub struct MessageUpdate {
    pub conversation: String,
    pub id: String,
    pub sender: String,
    pub from_me: bool,
    pub read: bool,
    pub kind: String,
    pub text: String,
    pub file_name: String,
    pub mime: String,
    pub sent_at: i64,
    pub service_data: String,
    #[serde(default)]
    pub email: Option<Email>,
    /// Whether a new message opens the conversation's tab. Discord's helper says no for a server message that does
    /// not mention the user; the other services leave it out.
    #[serde(default = "opens_tab_unless_told")]
    pub opens_tab: bool,
}

fn opens_tab_unless_told() -> bool {
    true
}

#[derive(Deserialize)]
pub struct Edit {
    pub conversation: String,
    pub id: String,
    pub sender: String,
    pub from_me: bool,
    pub text: String,
    pub deleted: bool,
    /// The photo or file that takes the place of what the message held, as when the phone has finished downloading it.
    #[serde(default)]
    pub media: Option<Media>,
}

#[derive(Deserialize)]
pub struct Media {
    pub kind: String,
    pub file_name: String,
    pub mime: String,
    pub service_data: String,
}

#[derive(Deserialize)]
pub struct ReadUpTo {
    pub conversation: String,
    pub at: i64,
}

pub fn save(c: &Connection, service: &str, u: &Update) -> Result<(), String> {
    let t = c.unchecked_transaction().map_err(text)?;
    for p in &u.people {
        let known = if p.placeholder { "DO NOTHING" } else { "DO UPDATE SET name = excluded.name" };
        let insert = format!("INSERT INTO inbox_people (service, address, name) VALUES (?1, ?2, ?3) ON CONFLICT (service, address) {known}");
        t.execute(&insert, params![service, p.address, p.name]).map_err(text)?;
    }
    for v in &u.conversations {
        t.execute(
            "INSERT INTO inbox_conversations (service, address, name, is_group, muted) VALUES (?1, ?2, ?3, ?4, COALESCE(?5, 0))
             ON CONFLICT (service, address) DO UPDATE SET name = CASE WHEN excluded.name = '' THEN name ELSE excluded.name END",
            params![service, v.address, v.name, v.group, v.muted],
        )
        .map_err(text)?;
    }
    for m in &u.messages {
        let email = m.email.as_ref().map(serde_json::to_string).transpose().map_err(|e| e.to_string())?;
        let added = t.execute(
            "INSERT INTO inbox_messages (conversation, service_id, sender, from_me, read, kind, text, file_name, mime, sent_at, service_data, email)
             SELECT id, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13 FROM inbox_conversations WHERE service = ?1 AND address = ?2
             ON CONFLICT (conversation, service_id) DO NOTHING",
            params![service, m.conversation, m.id, m.sender, m.from_me, m.read, m.kind, m.text, m.file_name, m.mime, m.sent_at, m.service_data, email],
        )
        .map_err(text)?;
        if added > 0 && !u.history && !m.from_me && m.opens_tab {
            t.execute(
                &format!("UPDATE inbox_conversations SET tab_opened_at = COALESCE(tab_opened_at, {NOW}) WHERE service = ?1 AND address = ?2 AND NOT muted"),
                [service, &m.conversation],
            )
            .map_err(text)?;
        }
    }
    for e in &u.edits {
        save_edit(&t, service, e)?;
    }
    for r in &u.read_up_to {
        t.execute(
            "UPDATE inbox_messages SET read = 1 WHERE sent_at <= ?3
             AND conversation = (SELECT id FROM inbox_conversations WHERE service = ?1 AND address = ?2)",
            params![service, r.conversation, r.at],
        )
        .map_err(text)?;
    }
    for m in &u.mutes {
        t.execute("UPDATE inbox_conversations SET muted = ?3 WHERE service = ?1 AND address = ?2", params![service, m.conversation, m.muted]).map_err(text)?;
    }
    for p in &u.phone_numbers {
        t.execute("INSERT OR REPLACE INTO inbox_phone_numbers (service, address, number) VALUES (?1, ?2, ?3)", [service, &p.address, &p.number]).map_err(text)?;
    }
    t.commit().map_err(text)
}

/// Only the message's own sender may change it. A group admin's deletion of someone else's message is left out.
fn save_edit(c: &Connection, service: &str, e: &Edit) -> Result<(), String> {
    const ITS_MESSAGE: &str = "service_id = ?3 AND from_me = ?4 AND (from_me OR sender = ?5)
        AND conversation = (SELECT id FROM inbox_conversations WHERE service = ?1 AND address = ?2)";
    if let Some(m) = &e.media {
        // Claude has seen only what the message held before. The sender changed nothing, so it is not marked edited.
        return c
            .execute(
                &format!("UPDATE inbox_messages SET text = ?6, kind = ?7, file_name = ?8, mime = ?9, service_data = ?10, seen_by_claude = 0 WHERE {ITS_MESSAGE}"),
                params![service, e.conversation, e.id, e.from_me, e.sender, e.text, m.kind, m.file_name, m.mime, m.service_data],
            )
            .map(|_| ())
            .map_err(text);
    }
    c.execute(
        &format!("UPDATE inbox_messages SET text = ?6, edited = NOT ?7, deleted = ?7 WHERE {ITS_MESSAGE}"),
        params![service, e.conversation, e.id, e.from_me, e.sender, e.text, e.deleted],
    )
    .map(|_| ())
    .map_err(text)
}

/// Forgets everything that came from `service`.
pub fn clear(c: &Connection, service: &str) -> Result<(), String> {
    c.execute("DELETE FROM inbox_conversation_projects WHERE conversation IN (SELECT id FROM inbox_conversations WHERE service = ?1)", [service]).map_err(text)?;
    c.execute("DELETE FROM inbox_messages WHERE conversation IN (SELECT id FROM inbox_conversations WHERE service = ?1)", [service]).map_err(text)?;
    c.execute("DELETE FROM inbox_conversations WHERE service = ?1", [service]).map_err(text)?;
    c.execute("DELETE FROM inbox_phone_numbers WHERE service = ?1", [service]).map_err(text)?;
    c.execute("DELETE FROM inbox_people WHERE service = ?1", [service]).map_err(text)?;
    Ok(())
}

#[derive(Serialize)]
pub struct Conversation {
    pub id: i64,
    pub service: String,
    #[serde(skip)]
    pub address: String,
    pub name: String,
    /// The phone number of the one other person in it, where known, so their name can be saved as a contact.
    pub number: Option<String>,
    pub group: bool,
    pub muted: bool,
    pub unread: i64,
    /// The newest message, for the list.
    pub last_text: String,
    pub last_kind: String,
    pub last_from_me: bool,
    pub last_at: i64,
    pub tab_opened_at: Option<i64>,
    /// The projects the user says it is about, in the order picked.
    pub projects: Vec<String>,
    /// The conversation the user brought Claude into it as, while that conversation runs.
    pub agent_item: Option<i64>,
}

const CONVERSATIONS: &str = "SELECT v.id, v.service, v.address, COALESCE(v.given_name, NULLIF(v.name, ''), p.name, 'Unnamed group'), v.is_group, v.muted,
        (SELECT COUNT(*) FROM inbox_messages u WHERE u.conversation = v.id AND NOT u.read),
        CASE WHEN m.deleted THEN 'Message deleted' WHEN m.text = '' THEN m.file_name ELSE m.text END, m.kind, m.from_me, m.sent_at, v.tab_opened_at,
        (SELECT json_group_array(project ORDER BY rowid) FROM inbox_conversation_projects WHERE conversation = v.id),
        (SELECT q.id FROM queue_items q WHERE q.id = v.agent_item AND q.archived_at IS NULL AND q.state = 'talking'),
        (SELECT n.number FROM inbox_phone_numbers n JOIN inbox_messages s ON s.sender = n.address AND NOT s.from_me
            WHERE n.service = v.service AND s.conversation = v.id LIMIT 1)
    FROM inbox_conversations v
    JOIN inbox_messages m ON m.id = (SELECT id FROM inbox_messages WHERE conversation = v.id ORDER BY sent_at DESC, id DESC LIMIT 1)
    LEFT JOIN inbox_people p ON p.service = v.service AND p.address = v.address AND NOT v.is_group";

fn conversation_row(r: &Row) -> rusqlite::Result<Conversation> {
    let (address, name, group): (String, String, bool) = (r.get(2)?, r.get(3)?, r.get(4)?);
    let told: Option<String> = r.get(14)?;
    Ok(Conversation {
        id: r.get(0)?,
        service: r.get(1)?,
        number: if group { None } else { told.or_else(|| number_in(&address)).or_else(|| number_in(&name)) },
        address,
        name,
        group,
        muted: r.get(5)?,
        unread: r.get(6)?,
        last_text: r.get::<_, String>(7)?.chars().take(200).collect(),
        last_kind: r.get(8)?,
        last_from_me: r.get(9)?,
        last_at: r.get(10)?,
        tab_opened_at: r.get(11)?,
        projects: serde_json::from_str(&r.get::<_, String>(12)?).unwrap_or_default(),
        agent_item: r.get(13)?,
    })
}

/// The phone number a WhatsApp address or a name is, if it is one.
fn number_in(text: &str) -> Option<String> {
    if let Some(digits) = text.strip_suffix("@s.whatsapp.net") {
        return Some(format!("+{digits}"));
    }
    let digits = text.chars().filter(char::is_ascii_digit).count();
    (digits >= 5 && text.chars().all(|c| c.is_ascii_digit() || "+-() .\u{a0}".contains(c))).then(|| text.to_string())
}

/// The name the user gave the person in the conversation.
pub fn set_given_name(c: &Connection, conversation: i64, name: &str) -> Result<(), String> {
    c.execute("UPDATE inbox_conversations SET given_name = ?2 WHERE id = ?1", params![conversation, name]).map(|_| ()).map_err(text)
}

/// Whether the inbox has the conversation at `address` in `service`.
pub fn has_conversation(c: &Connection, service: &str, address: &str) -> Result<bool, String> {
    c.query_row("SELECT EXISTS (SELECT 1 FROM inbox_conversations WHERE service = ?1 AND address = ?2)", [service, address], |r| r.get(0)).map_err(text)
}

/// Every conversation with a message, the newest first.
pub fn conversations(c: &Connection) -> Result<Vec<Conversation>, String> {
    let mut q = c.prepare(&format!("{CONVERSATIONS} ORDER BY m.sent_at DESC")).map_err(text)?;
    let rows = q.query_map([], conversation_row).map_err(text)?;
    rows.collect::<Result<_, _>>().map_err(text)
}

pub fn conversation(c: &Connection, id: i64) -> Result<Conversation, String> {
    let found = c.query_row(&format!("{CONVERSATIONS} WHERE v.id = ?1"), [id], conversation_row).optional().map_err(text)?;
    found.ok_or_else(|| "This conversation is no longer in the inbox.".into())
}

#[derive(Serialize)]
pub struct Message {
    pub id: i64,
    #[serde(skip)]
    pub service_id: String,
    pub sender: String,
    pub from_me: bool,
    pub kind: String,
    pub text: String,
    pub file_name: String,
    pub mime: String,
    pub sent_at: i64,
    #[serde(skip)]
    pub service_data: String,
    /// Differs once other media takes the place of the message's, so that the screen loads it.
    pub media_version: String,
    pub edited: bool,
    pub deleted: bool,
    #[serde(skip)]
    pub conversation: i64,
    /// Whether the conversation's Claude has been given it.
    pub seen_by_claude: bool,
    pub email: Option<Email>,
}

const MESSAGES: &str = "SELECT m.id, m.service_id, COALESCE(p.name, 'Unknown number'), m.from_me, m.kind, m.text, m.file_name, m.mime, m.sent_at,
        m.service_data, m.edited, m.deleted, m.conversation, m.seen_by_claude, m.email
    FROM inbox_messages m JOIN inbox_conversations v ON v.id = m.conversation
    LEFT JOIN inbox_people p ON p.service = v.service AND p.address = m.sender";

fn media_version(service_data: &str) -> String {
    let mut hasher = DefaultHasher::new();
    service_data.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

fn message_row(r: &Row) -> rusqlite::Result<Message> {
    let service_data: String = r.get(9)?;
    Ok(Message {
        id: r.get(0)?,
        service_id: r.get(1)?,
        sender: r.get(2)?,
        from_me: r.get(3)?,
        kind: r.get(4)?,
        text: r.get(5)?,
        file_name: r.get(6)?,
        mime: r.get(7)?,
        sent_at: r.get(8)?,
        media_version: media_version(&service_data),
        service_data,
        edited: r.get(10)?,
        deleted: r.get(11)?,
        conversation: r.get(12)?,
        seen_by_claude: r.get(13)?,
        email: r.get::<_, Option<String>>(14)?.and_then(|email| serde_json::from_str(&email).ok()),
    })
}

/// The conversation's newest `limit` messages, oldest first.
pub fn messages(c: &Connection, conversation: i64, limit: i64) -> Result<Vec<Message>, String> {
    let mut q = c.prepare(&format!("{MESSAGES} WHERE m.conversation = ?1 ORDER BY m.sent_at DESC, m.id DESC LIMIT ?2")).map_err(text)?;
    let rows = q.query_map([conversation, limit], message_row).map_err(text)?;
    let mut messages: Vec<Message> = rows.collect::<Result<_, _>>().map_err(text)?;
    messages.reverse();
    Ok(messages)
}

pub fn message(c: &Connection, id: i64) -> Result<Message, String> {
    c.query_row(&format!("{MESSAGES} WHERE m.id = ?1"), [id], message_row).map_err(text)
}

/// Marks the conversation read, and gives the messages that were not, for the service to mark too.
pub fn read(c: &Connection, conversation: i64) -> Result<Vec<Message>, String> {
    let mut q = c.prepare(&format!("{MESSAGES} WHERE m.conversation = ?1 AND NOT m.read")).map_err(text)?;
    let rows = q.query_map([conversation], message_row).map_err(text)?;
    let unread = rows.collect::<Result<_, _>>().map_err(text)?;
    c.execute("UPDATE inbox_messages SET read = 1 WHERE conversation = ?1", [conversation]).map_err(text)?;
    Ok(unread)
}

/// Muting also closes the tab, and new messages no longer open it.
pub fn set_muted(c: &Connection, conversation: i64, muted: bool) -> Result<(), String> {
    c.execute("UPDATE inbox_conversations SET muted = ?2, tab_opened_at = CASE WHEN ?2 THEN NULL ELSE tab_opened_at END WHERE id = ?1", params![conversation, muted]).map(|_| ()).map_err(text)
}

/// The user's pick of the projects the conversation is about, in order.
pub fn set_projects(c: &Connection, conversation: i64, projects: &[String]) -> Result<(), String> {
    let t = c.unchecked_transaction().map_err(text)?;
    t.execute("DELETE FROM inbox_conversation_projects WHERE conversation = ?1", [conversation]).map_err(text)?;
    for p in projects {
        t.execute("INSERT OR IGNORE INTO inbox_conversation_projects (conversation, project) VALUES (?1, ?2)", params![conversation, p]).map_err(text)?;
    }
    t.commit().map_err(text)
}

/// Records the queue item the user brought Claude in as. It has been given no message yet.
pub fn set_agent(c: &Connection, conversation: i64, item: i64) -> Result<(), String> {
    c.execute("UPDATE inbox_conversations SET agent_item = ?2 WHERE id = ?1", [conversation, item]).map_err(text)?;
    c.execute("UPDATE inbox_messages SET seen_by_claude = 0 WHERE conversation = ?1", [conversation]).map(|_| ()).map_err(text)
}

/// Marks as seen the messages Claude was given, `given`, and any older ones there was no room for. A message that came
/// in meanwhile stays unseen.
pub fn mark_seen_by_claude(c: &Connection, conversation: i64, given: &[Message]) -> Result<(), String> {
    let Some(newest) = given.iter().map(|m| m.id).max() else { return Ok(()) };
    c.execute("UPDATE inbox_messages SET seen_by_claude = 1 WHERE conversation = ?1 AND id <= ?2", [conversation, newest]).map(|_| ()).map_err(text)
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
