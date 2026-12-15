//! Sharing Harness over the tailnet: who is invited to read it, which of the owner's devices are paired or may read,
//! and the chats between them and Claude, each about some of the owner's projects (remote.rs, guest.rs,
//! commands/shared.rs).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::Value;

use super::{err, NOW};

/// A tailnet device, as `tailscale whois` names it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Device {
    /// Tailscale's stable node ID.
    pub id: String,
    /// The Tailscale login of the person signed in on it.
    pub login: String,
    /// The device's name on the tailnet.
    pub name: String,
    pub os: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Invite {
    pub login: String,
    pub name: String,
    pub added_at: String,
}

/// Invites `login` to chat `chat`, or renames an invite already made. An error when the chat has ended.
pub fn invite(c: &Connection, chat: i64, login: &str, name: &str) -> Result<(), String> {
    open_chat(c, chat)?;
    c.execute(
        &format!(
            "INSERT INTO invites (chat_id, login, name, added_at) VALUES (?1, ?2, ?3, {NOW})
             ON CONFLICT (chat_id, login) DO UPDATE SET name = ?3"
        ),
        params![chat, login, name],
    )
    .map(drop)
    .map_err(err)
}

pub fn remove_invite(c: &Connection, chat: i64, login: &str) -> Result<(), String> {
    c.execute("DELETE FROM invites WHERE chat_id = ?1 AND login = ?2", params![chat, login]).map(drop).map_err(err)
}

/// Whether `login` is invited to any chat that has not ended: a guest (access.rs `decide`).
pub fn is_invited(c: &Connection, login: &str) -> Result<bool, String> {
    Ok(!chats_for_login(c, login)?.is_empty())
}

/// Chat `chat`'s invites, oldest first.
pub fn invites(c: &Connection, chat: i64) -> Result<Vec<Invite>, String> {
    let mut stmt = c.prepare("SELECT login, name, added_at FROM invites WHERE chat_id = ?1 ORDER BY added_at, login").map_err(err)?;
    let rows = stmt.query_map([chat], |r| Ok(Invite { login: r.get(0)?, name: r.get(1)?, added_at: r.get(2)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// One of the owner's devices paired with the token on the Tailscale address: it gets full access.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Paired {
    pub device: Device,
    pub paired_at: String,
}

pub fn pin_device(c: &Connection, d: &Device) -> Result<(), String> {
    c.execute(
        &format!(
            "INSERT INTO paired_devices (device_id, login, name, os, paired_at) VALUES (?1, ?2, ?3, ?4, {NOW})
             ON CONFLICT (device_id) DO UPDATE SET login = ?2, name = ?3, os = ?4"
        ),
        params![d.id, d.login, d.name, d.os],
    )
    .map(drop)
    .map_err(err)
}

pub fn unpin_device(c: &Connection, id: &str) -> Result<(), String> {
    c.execute("DELETE FROM paired_devices WHERE device_id = ?1", [id]).map(drop).map_err(err)
}

pub fn is_pinned(c: &Connection, id: &str) -> Result<bool, String> {
    c.query_row("SELECT 1 FROM paired_devices WHERE device_id = ?1", [id], |_| Ok(())).optional().map(|r| r.is_some()).map_err(err)
}

/// Oldest first.
pub fn paired_devices(c: &Connection) -> Result<Vec<Paired>, String> {
    let mut stmt = c.prepare("SELECT device_id, login, name, os, paired_at FROM paired_devices ORDER BY paired_at, device_id").map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok(Paired { device: Device { id: r.get(0)?, login: r.get(1)?, name: r.get(2)?, os: r.get(3)? }, paired_at: r.get(4)? }))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// An unpaired device of the owner's that asked to read, and the answer: `asking`, `read` or `refused`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceRequest {
    pub device: Device,
    pub ip: String,
    pub access: String,
    pub asked_at: String,
}

/// The answer given for device `id`: `asking`, `read` or `refused`; None when it never asked.
pub fn device_access(c: &Connection, id: &str) -> Result<Option<String>, String> {
    c.query_row("SELECT access FROM device_access WHERE device_id = ?1", [id], |r| r.get(0)).optional().map_err(err)
}

/// Records that device `d` asks to read. True when it had not asked before, so the Mac is told once.
pub fn ask_access(c: &Connection, d: &Device, ip: &str) -> Result<bool, String> {
    c.execute(
        &format!(
            "INSERT INTO device_access (device_id, login, name, os, ip, access, asked_at) VALUES (?1, ?2, ?3, ?4, ?5, 'asking', {NOW})
             ON CONFLICT (device_id) DO NOTHING"
        ),
        params![d.id, d.login, d.name, d.os, ip],
    )
    .map(|n| n == 1)
    .map_err(err)
}

/// Answers device `id`'s request with `read` or `refused`. An error when it never asked.
pub fn set_device_access(c: &Connection, id: &str, access: &str) -> Result<(), String> {
    if !matches!(access, "read" | "refused") {
        return Err(format!("{access} is not an answer: give read or refused."));
    }
    match c.execute("UPDATE device_access SET access = ?2 WHERE device_id = ?1", params![id, access]).map_err(err)? {
        0 => Err("That device has not asked for access.".into()),
        _ => Ok(()),
    }
}

/// Forgets device `id`'s request and answer, so it asks again.
pub fn forget_device(c: &Connection, id: &str) -> Result<(), String> {
    c.execute("DELETE FROM device_access WHERE device_id = ?1", [id]).map(drop).map_err(err)
}

/// Newest first.
pub fn device_requests(c: &Connection) -> Result<Vec<DeviceRequest>, String> {
    let mut stmt = c.prepare("SELECT device_id, login, name, os, ip, access, asked_at FROM device_access ORDER BY asked_at DESC, device_id").map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(DeviceRequest {
                device: Device { id: r.get(0)?, login: r.get(1)?, name: r.get(2)?, os: r.get(3)? },
                ip: r.get(4)?,
                access: r.get(5)?,
                asked_at: r.get(6)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// A chat: the owner, the people invited to it, and its own Claude, about the projects in its context. Guests read
/// those projects and nothing else (guest.rs); its Claude reads them with its tools (tools.rs).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chat {
    pub id: i64,
    pub title: String,
    pub created_at: String,
    /// Project ids, in the order the projects were added.
    pub projects: Vec<String>,
    /// What its Claude last showed everyone in it (tools.rs `set_view`), as JSON; None until it shows something.
    pub view: Option<Value>,
    /// How many views it has shown, so a window follows each new one once.
    pub view_seq: i64,
}

/// Starts a chat about `projects`.
pub fn new_chat(c: &Connection, title: &str, projects: &[String]) -> Result<Chat, String> {
    c.execute(&format!("INSERT INTO chats (title, created_at) VALUES (?1, {NOW})"), [title]).map_err(err)?;
    let id = c.last_insert_rowid();
    set_chat_projects(c, id, projects)?;
    open_chat(c, id)
}

/// Chat `id`, if it has not ended.
pub fn open_chat(c: &Connection, id: i64) -> Result<Chat, String> {
    let (title, created_at, view, view_seq) = c
        .query_row("SELECT title, created_at, view, view_seq FROM chats WHERE id = ?1 AND ended_at IS NULL", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, Option<String>>(2)?, r.get(3)?))
        })
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No chat {id}: it ended, or was never started."))?;
    let view = view.and_then(|v| serde_json::from_str(&v).ok());
    Ok(Chat { id, title, created_at, projects: chat_projects(c, id)?, view, view_seq })
}

/// Shows `view` to everyone in chat `chat`: the owner's windows and the guests' follow it at their next poll.
pub fn set_chat_view(c: &Connection, chat: i64, view: &Value) -> Result<(), String> {
    open_chat(c, chat)?;
    c.execute("UPDATE chats SET view = ?2, view_seq = view_seq + 1 WHERE id = ?1", params![chat, view.to_string()]).map_err(err)?;
    Ok(())
}

/// The chats that have not ended, oldest first.
pub fn chats(c: &Connection) -> Result<Vec<Chat>, String> {
    chats_where(c, "SELECT id FROM chats WHERE ended_at IS NULL ORDER BY id", [])
}

/// The chats `login` is invited to that have not ended, oldest first.
pub fn chats_for_login(c: &Connection, login: &str) -> Result<Vec<Chat>, String> {
    chats_where(c, "SELECT id FROM chats WHERE ended_at IS NULL AND id IN (SELECT chat_id FROM invites WHERE login = ?1) ORDER BY id", [login])
}

/// The chats whose ids `sql` selects.
fn chats_where(c: &Connection, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Chat>, String> {
    let mut stmt = c.prepare(sql).map_err(err)?;
    let ids: Vec<i64> = stmt.query_map(args, |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    ids.into_iter().map(|id| open_chat(c, id)).collect()
}

/// The projects in chat `chat`'s context, in the order added; none for a chat that ended.
pub fn chat_projects(c: &Connection, chat: i64) -> Result<Vec<String>, String> {
    let mut stmt = c.prepare("SELECT project FROM chat_projects WHERE chat_id = ?1 ORDER BY rowid").map_err(err)?;
    let rows = stmt.query_map([chat], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Makes `projects` chat `chat`'s whole context. Guests lose a project taken out at their next call.
pub fn set_chat_projects(c: &Connection, chat: i64, projects: &[String]) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute("DELETE FROM chat_projects WHERE chat_id = ?1", [chat]).map_err(err)?;
    for p in projects {
        tx.execute("INSERT OR IGNORE INTO chat_projects (chat_id, project) VALUES (?1, ?2)", params![chat, p]).map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// Whether `login` is invited to chat `chat`, which has not ended.
pub fn is_guest_of(c: &Connection, login: &str, chat: i64) -> Result<bool, String> {
    Ok(chats_for_login(c, login)?.iter().any(|ch| ch.id == chat))
}

/// Whether `login` may read project `project` in chat `chat`: they are invited to it, it has not ended, and the
/// project is in its context.
pub fn guest_may_reach(c: &Connection, login: &str, chat: i64, project: &str) -> Result<bool, String> {
    Ok(chats_for_login(c, login)?.iter().any(|ch| ch.id == chat && ch.projects.iter().any(|p| p == project)))
}

/// Every project in the context of a chat `login` is invited to: all a guest may read.
pub fn guest_projects(c: &Connection, login: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for p in chats_for_login(c, login)?.into_iter().flat_map(|ch| ch.projects) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    Ok(out)
}

/// One line of a chat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatMessage {
    pub id: i64,
    pub chat_id: i64,
    /// A Tailscale login, `owner` or `claude`.
    pub author: String,
    pub name: String,
    pub text: String,
    pub at: String,
    /// `message`, `claude` (Claude's answer) or `added` (Claude joined).
    pub kind: String,
}

/// The author Claude's answers carry.
pub const CLAUDE: &str = "claude";
/// The author the owner's lines carry: their Tailscale login is not known while phone access is off.
pub const OWNER: &str = "owner";
/// The most messages `chat` returns: the newest.
pub const CHAT_LIMIT: i64 = 500;

/// Adds a line to chat `chat`. An error when the chat has ended.
pub fn post(c: &Connection, chat: i64, author: &str, name: &str, text: &str, kind: &str) -> Result<ChatMessage, String> {
    open_chat(c, chat)?;
    c.execute(
        &format!("INSERT INTO chat_messages (chat_id, author, name, text, at, kind) VALUES (?1, ?2, ?3, ?4, {NOW}, ?5)"),
        params![chat, author, name, text, kind],
    )
    .map_err(err)?;
    message(c, c.last_insert_rowid())
}

const MESSAGE: &str = "SELECT id, chat_id, author, name, text, at, kind FROM chat_messages";

pub fn message(c: &Connection, id: i64) -> Result<ChatMessage, String> {
    c.query_row(&format!("{MESSAGE} WHERE id = ?1"), [id], to_message)
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No chat message {id}."))
}

fn to_message(r: &rusqlite::Row) -> rusqlite::Result<ChatMessage> {
    Ok(ChatMessage { id: r.get(0)?, chat_id: r.get(1)?, author: r.get(2)?, name: r.get(3)?, text: r.get(4)?, at: r.get(5)?, kind: r.get(6)? })
}

/// Chat `chat`'s newest `CHAT_LIMIT` messages, oldest first.
pub fn chat(c: &Connection, chat: i64) -> Result<Vec<ChatMessage>, String> {
    let mut stmt = c.prepare(&format!("SELECT * FROM ({MESSAGE} WHERE chat_id = ?1 ORDER BY id DESC LIMIT ?2) ORDER BY 1")).map_err(err)?;
    let rows = stmt.query_map(params![chat, CHAT_LIMIT], to_message).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Ends chat `chat`: deletes its messages, its invites and its context at once, and marks it ended. Its guests lose
/// access to its projects (and all access, when it was their only chat) at their next call; the owner's paired and
/// answered devices keep theirs. Ending a chat that already ended does nothing.
pub fn end_chat(c: &Connection, chat: i64) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(err)?;
    for sql in [
        "DELETE FROM chat_messages WHERE chat_id = ?1",
        "DELETE FROM invites WHERE chat_id = ?1",
        "DELETE FROM chat_projects WHERE chat_id = ?1",
    ] {
        tx.execute(sql, [chat]).map_err(err)?;
    }
    tx.execute(&format!("UPDATE chats SET ended_at = {NOW}, view = NULL WHERE id = ?1 AND ended_at IS NULL"), [chat]).map_err(err)?;
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests;
