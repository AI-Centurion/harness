//! Sharing Harness over the tailnet: who is invited to read it, which of the owner's devices are paired or may read,
//! and the chat between them and Claude (remote.rs, commands/shared.rs).

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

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

/// Invites `login`, or renames an invite already made.
pub fn invite(c: &Connection, login: &str, name: &str) -> Result<(), String> {
    c.execute(
        &format!("INSERT INTO invites (login, name, added_at) VALUES (?1, ?2, {NOW}) ON CONFLICT (login) DO UPDATE SET name = ?2"),
        params![login, name],
    )
    .map(drop)
    .map_err(err)
}

pub fn remove_invite(c: &Connection, login: &str) -> Result<(), String> {
    c.execute("DELETE FROM invites WHERE login = ?1", [login]).map(drop).map_err(err)
}

pub fn is_invited(c: &Connection, login: &str) -> Result<bool, String> {
    c.query_row("SELECT 1 FROM invites WHERE login = ?1", [login], |_| Ok(())).optional().map(|r| r.is_some()).map_err(err)
}

/// Oldest first.
pub fn invites(c: &Connection) -> Result<Vec<Invite>, String> {
    let mut stmt = c.prepare("SELECT login, name, added_at FROM invites ORDER BY added_at, login").map_err(err)?;
    let rows = stmt.query_map([], |r| Ok(Invite { login: r.get(0)?, name: r.get(1)?, added_at: r.get(2)? })).map_err(err)?;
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

/// One line of the chat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatMessage {
    pub id: i64,
    /// A Tailscale login, `owner` or `claude`.
    pub author: String,
    pub name: String,
    pub text: String,
    pub at: String,
    /// `message`, `claude`, `delivery` or `withdrawn`.
    pub kind: String,
    /// What a `delivery` or `withdrawn` line is about.
    pub delivery: Option<DeliveryLine>,
}

/// The delivery a chat line tells of, for its text and its link.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeliveryLine {
    pub id: i64,
    pub kind: String,
    pub key: String,
    pub name: String,
    pub link: Option<String>,
    pub entries: i64,
    pub last_time: String,
}

/// The author Claude's answers carry.
pub const CLAUDE: &str = "claude";
/// The author the owner's lines carry: their Tailscale login is not known while phone access is off.
pub const OWNER: &str = "owner";
/// The most messages `chat` returns: the newest.
pub const CHAT_LIMIT: i64 = 500;

pub fn post(c: &Connection, author: &str, name: &str, text: &str, kind: &str, delivery_id: Option<i64>) -> Result<ChatMessage, String> {
    c.execute(
        &format!("INSERT INTO chat_messages (author, name, text, at, kind, delivery_id) VALUES (?1, ?2, ?3, {NOW}, ?4, ?5)"),
        params![author, name, text, kind, delivery_id],
    )
    .map_err(err)?;
    message(c, c.last_insert_rowid())
}

/// A chat line's columns, with its delivery's.
const MESSAGE: &str = "SELECT m.id, m.author, m.name, m.text, m.at, m.kind, d.id, d.kind, d.key, d.name, d.link, d.entries,
    d.last_time FROM chat_messages m LEFT JOIN chat_deliveries d ON d.id = m.delivery_id";

pub fn message(c: &Connection, id: i64) -> Result<ChatMessage, String> {
    c.query_row(&format!("{MESSAGE} WHERE m.id = ?1"), [id], to_message)
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No chat message {id}."))
}

fn to_message(r: &rusqlite::Row) -> rusqlite::Result<ChatMessage> {
    let delivery = match r.get::<_, Option<i64>>(6)? {
        Some(id) => Some(DeliveryLine {
            id,
            kind: r.get(7)?,
            key: r.get(8)?,
            name: r.get(9)?,
            link: r.get(10)?,
            entries: r.get(11)?,
            last_time: r.get(12)?,
        }),
        None => None,
    };
    Ok(ChatMessage { id: r.get(0)?, author: r.get(1)?, name: r.get(2)?, text: r.get(3)?, at: r.get(4)?, kind: r.get(5)?, delivery })
}

/// The newest `CHAT_LIMIT` messages, oldest first.
pub fn chat(c: &Connection) -> Result<Vec<ChatMessage>, String> {
    let mut stmt = c.prepare(&format!("SELECT * FROM ({MESSAGE} ORDER BY m.id DESC LIMIT ?1) ORDER BY 1")).map_err(err)?;
    let rows = stmt.query_map([CHAT_LIMIT], to_message).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// What a pane showed, delivered to Claude. `kind` names the pane: `log` or `assistant` (a conversation's log, given in
/// parts: `entries` log entries, the last at `last_time`) or `brief`, `archived`, `metrics`, `pr`, `branch-diff`,
/// `file` or `artifact` (a snapshot, replaced by the next delivery of the same `key`; `last_time` is when it was
/// taken). `key` names which pane of the kind it is (commands/shared.rs `pane_text`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Delivery {
    pub id: i64,
    pub kind: String,
    pub key: String,
    pub name: String,
    pub link: Option<String>,
    pub by_name: String,
    pub entries: i64,
    pub last_time: String,
    pub text: String,
    pub at: String,
}

/// What Claude has of one pane, for the chip "Claude has: <name> to HH:MM".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Holding {
    pub kind: String,
    pub key: String,
    pub name: String,
    pub last_time: String,
}

/// The time of the last entry Claude has of a log, not withdrawn: the next delivery starts after it.
pub fn delivered_to(c: &Connection, kind: &str, key: &str) -> Result<Option<String>, String> {
    c.query_row(
        "SELECT MAX(last_time) FROM chat_deliveries WHERE kind = ?1 AND key = ?2 AND revoked_at IS NULL",
        params![kind, key],
        |r| r.get(0),
    )
    .map_err(err)
}

/// The fields of a new delivery; its id and time are given when stored. An empty `last_time` is the time stored.
pub struct NewDelivery<'a> {
    pub kind: &'a str,
    pub key: &'a str,
    pub name: &'a str,
    pub link: Option<&'a str>,
    pub by_name: &'a str,
    pub entries: i64,
    pub last_time: &'a str,
    pub text: &'a str,
}

pub fn add_delivery(c: &Connection, d: &NewDelivery) -> Result<i64, String> {
    c.execute(
        &format!(
            "INSERT INTO chat_deliveries (kind, key, name, link, by_name, entries, last_time, text, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, COALESCE(NULLIF(?7, ''), {NOW}), ?8, {NOW})"
        ),
        params![d.kind, d.key, d.name, d.link, d.by_name, d.entries, d.last_time, d.text],
    )
    .map_err(err)?;
    Ok(c.last_insert_rowid())
}

/// Withdraws everything Claude has of a pane. Returns how many deliveries that was.
pub fn revoke(c: &Connection, kind: &str, key: &str) -> Result<usize, String> {
    c.execute(
        &format!("UPDATE chat_deliveries SET revoked_at = {NOW} WHERE kind = ?1 AND key = ?2 AND revoked_at IS NULL"),
        params![kind, key],
    )
    .map_err(err)
}

/// Every delivery not withdrawn, oldest first: what Claude may read.
pub fn deliveries(c: &Connection) -> Result<Vec<Delivery>, String> {
    let mut stmt = c
        .prepare(
            "SELECT id, kind, key, name, link, by_name, entries, last_time, text, at FROM chat_deliveries
             WHERE revoked_at IS NULL ORDER BY id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Delivery {
                id: r.get(0)?,
                kind: r.get(1)?,
                key: r.get(2)?,
                name: r.get(3)?,
                link: r.get(4)?,
                by_name: r.get(5)?,
                entries: r.get(6)?,
                last_time: r.get(7)?,
                text: r.get(8)?,
                at: r.get(9)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The newest delivery of a pane not withdrawn.
pub fn latest(c: &Connection, kind: &str, key: &str) -> Result<Option<Delivery>, String> {
    Ok(deliveries(c)?.into_iter().rev().find(|d| d.kind == kind && d.key == key))
}

/// One entry per pane Claude has, in the order first delivered, with its newest delivery's name and time.
pub fn holdings(c: &Connection) -> Result<Vec<Holding>, String> {
    let mut out: Vec<Holding> = Vec::new();
    for d in deliveries(c)? {
        let holding = Holding { kind: d.kind, key: d.key, name: d.name, last_time: d.last_time };
        match out.iter_mut().find(|h| h.kind == holding.kind && h.key == holding.key) {
            Some(h) => *h = holding,
            None => out.push(holding),
        }
    }
    Ok(out)
}

/// Ends the chat: deletes every message, every delivery and every invite, at once. Invited people lose Read access
/// (access.rs `decide`) until invited again; the owner's paired devices and answered devices keep theirs.
pub fn end_chat(c: &Connection) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute_batch("DELETE FROM chat_messages; DELETE FROM chat_deliveries; DELETE FROM invites;").map_err(err)?;
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests;
