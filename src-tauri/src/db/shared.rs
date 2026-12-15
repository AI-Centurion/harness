//! Sharing Harness over the tailnet: who is invited to read it, which of the owner's devices are paired or may read,
//! and the chat between them and Claude (remote.rs, commands/shared.rs).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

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
    /// `message`, `claude`, `delivery`, `withdrawn` or `vote`.
    pub kind: String,
    /// What a `delivery` or `withdrawn` line is about.
    pub delivery: Option<DeliveryLine>,
    /// The result a `vote` line shows.
    pub vote: Option<VoteResult>,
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
    d.last_time, v.result FROM chat_messages m LEFT JOIN chat_deliveries d ON d.id = m.delivery_id
    LEFT JOIN chat_votes v ON v.id = m.vote_id";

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
    let vote = r.get::<_, Option<String>>(13)?.map(|json| from_json(13, &json)).transpose()?;
    Ok(ChatMessage { id: r.get(0)?, author: r.get(1)?, name: r.get(2)?, text: r.get(3)?, at: r.get(4)?, kind: r.get(5)?, delivery, vote })
}

/// Column `index`'s JSON, read as a `T`.
fn from_json<T: serde::de::DeserializeOwned>(index: usize, json: &str) -> rusqlite::Result<T> {
    serde_json::from_str(json).map_err(|e| rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(e)))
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

/// A chat question put to a vote and not yet closed, for the popup that asks each person in the chat to vote.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpenVote {
    pub id: i64,
    /// The chat line the question is.
    pub message_id: i64,
    pub question: String,
    pub choices: Vec<String>,
    /// The name of who started the vote.
    pub name: String,
    pub ends_at: String,
    /// The logins of those who have voted.
    pub voted: Vec<String>,
}

/// How a vote ended: each choice with the names of those who chose it, in the order the choices were given, and, when
/// the time ran out first, the names of those in the chat who did not vote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteResult {
    pub question: String,
    /// The time limit ended the vote, not the last ballot.
    pub timed_out: bool,
    pub tallies: Vec<Tally>,
    pub missed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    pub choice: String,
    pub voters: Vec<String>,
}

/// The most choices a vote may offer, and the longest time limit, in minutes (a day).
pub const MAX_CHOICES: usize = 10;
pub const MAX_VOTE_MINUTES: i64 = 24 * 60;

/// Puts chat line `message_id`'s question to a vote among `choices` for `minutes`, started by `login` `name`; `owner_name`
/// names the owner among those who did not vote. A line is put to one vote at a time.
pub fn start_vote(c: &Connection, message_id: i64, choices: &[String], minutes: i64, login: &str, name: &str, owner_name: &str) -> Result<OpenVote, String> {
    let choices = vote_choices(choices)?;
    if !(1..=MAX_VOTE_MINUTES).contains(&minutes) {
        return Err(format!("Give a time limit of 1 to {MAX_VOTE_MINUTES} minutes."));
    }
    let question = message(c, message_id)?;
    if !matches!(question.kind.as_str(), "message" | "claude") {
        return Err("Only a message can be put to a vote.".into());
    }
    if open_votes(c)?.iter().any(|v| v.message_id == message_id) {
        return Err("That question is being voted on already.".into());
    }
    c.execute(
        "INSERT INTO chat_votes (message_id, question, choices, started_by, name, owner_name, ends_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?7))",
        params![message_id, question.text, serde_json::to_string(&choices).map_err(|e| e.to_string())?, login, name, owner_name, format!("+{minutes} minutes")],
    )
    .map_err(err)?;
    open_vote(c, c.last_insert_rowid())
}

/// `choices` trimmed: at least two, no more than `MAX_CHOICES`, none empty and no two the same.
fn vote_choices(choices: &[String]) -> Result<Vec<String>, String> {
    let choices: Vec<String> = choices.iter().map(|c| c.trim().to_string()).collect();
    if choices.len() < 2 || choices.len() > MAX_CHOICES {
        return Err(format!("Give 2 to {MAX_CHOICES} choices."));
    }
    if choices.iter().any(String::is_empty) {
        return Err("A choice is empty: fill it in or remove it.".into());
    }
    if choices.iter().enumerate().any(|(i, choice)| choices[..i].contains(choice)) {
        return Err("Two choices are the same.".into());
    }
    Ok(choices)
}

/// The votes not yet closed, oldest first.
pub fn open_votes(c: &Connection) -> Result<Vec<OpenVote>, String> {
    let mut stmt = c
        .prepare(
            "SELECT v.id, v.message_id, v.question, v.choices, v.name, v.ends_at,
                 (SELECT COALESCE(json_group_array(b.login), '[]') FROM chat_ballots b WHERE b.vote_id = v.id)
             FROM chat_votes v WHERE v.closed_at IS NULL ORDER BY v.id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| {
            Ok(OpenVote {
                id: r.get(0)?,
                message_id: r.get(1)?,
                question: r.get(2)?,
                choices: from_json(3, &r.get::<_, String>(3)?)?,
                name: r.get(4)?,
                ends_at: r.get(5)?,
                voted: from_json(6, &r.get::<_, String>(6)?)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

fn open_vote(c: &Connection, id: i64) -> Result<OpenVote, String> {
    open_votes(c)?.into_iter().find(|v| v.id == id).ok_or_else(|| "That vote has ended.".into())
}

/// Records `login` `name`'s `choice` in vote `id`. One ballot each, while the vote is open.
pub fn cast_ballot(c: &Connection, id: i64, login: &str, name: &str, choice: &str) -> Result<(), String> {
    let vote = open_vote(c, id)?;
    if !vote.choices.iter().any(|ch| ch == choice) {
        return Err(format!("{choice} is not one of the choices."));
    }
    if vote.voted.iter().any(|l| l == login) {
        return Err("You have voted on this already.".into());
    }
    c.execute("INSERT INTO chat_ballots (vote_id, login, name, choice) VALUES (?1, ?2, ?3, ?4)", params![id, login, name, choice])
        .map(drop)
        .map_err(err)
}

/// Everyone in the chat but Claude, as (login, name): the owner, named `owner_name`, then the people invited.
fn participants(c: &Connection, owner_name: &str) -> Result<Vec<(String, String)>, String> {
    let guests = invites(c)?.into_iter().map(|i| (i.login, i.name));
    Ok(std::iter::once((OWNER.to_string(), owner_name.to_string())).chain(guests).collect())
}

/// Whether everyone in the chat has voted in open vote `id`.
pub fn everyone_voted(c: &Connection, id: i64) -> Result<bool, String> {
    let vote = open_vote(c, id)?;
    let owner_name: String = c.query_row("SELECT owner_name FROM chat_votes WHERE id = ?1", [id], |r| r.get(0)).map_err(err)?;
    Ok(participants(c, &owner_name)?.iter().all(|(login, _)| vote.voted.contains(login)))
}

/// Closes vote `id` and posts its result to the chat, as a `vote` line from who started it. `timed_out`: the time
/// limit ended it, so the result names those in the chat who did not vote.
pub fn close_vote(c: &Connection, id: i64, timed_out: bool) -> Result<ChatMessage, String> {
    let vote = open_vote(c, id)?;
    let (login, owner_name): (String, String) = c.query_row("SELECT started_by, owner_name FROM chat_votes WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    let missed = if timed_out { participants(c, &owner_name)?.into_iter().filter(|(l, _)| !vote.voted.contains(l)).map(|(_, name)| name).collect() } else { Vec::new() };
    let tallies = tallies(&vote.choices, &ballots(c, id)?);
    let result = VoteResult { question: vote.question, timed_out, tallies, missed };
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute(&format!("UPDATE chat_votes SET closed_at = {NOW}, result = ?2 WHERE id = ?1"), params![id, serde_json::to_string(&result).map_err(|e| e.to_string())?])
        .map_err(err)?;
    tx.execute(&format!("INSERT INTO chat_messages (author, name, text, at, kind, vote_id) VALUES (?1, ?2, '', {NOW}, 'vote', ?3)"), params![login, vote.name, id])
        .map_err(err)?;
    let line = tx.last_insert_rowid();
    tx.commit().map_err(err)?;
    message(c, line)
}

/// Vote `id`'s ballots in the order they were cast, as (voter's name, choice).
fn ballots(c: &Connection, id: i64) -> Result<Vec<(String, String)>, String> {
    let mut stmt = c.prepare("SELECT name, choice FROM chat_ballots WHERE vote_id = ?1 ORDER BY rowid").map_err(err)?;
    let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Each of `choices`, in order, with the names of those whose ballot chose it.
fn tallies(choices: &[String], ballots: &[(String, String)]) -> Vec<Tally> {
    choices
        .iter()
        .map(|choice| Tally { choice: choice.clone(), voters: ballots.iter().filter(|(_, chose)| chose == choice).map(|(name, _)| name.clone()).collect() })
        .collect()
}

/// Closes every open vote whose time limit has passed, posting each result.
pub fn close_due_votes(c: &Connection) -> Result<(), String> {
    let mut stmt = c.prepare(&format!("SELECT id FROM chat_votes WHERE closed_at IS NULL AND ends_at <= {NOW} ORDER BY id")).map_err(err)?;
    let due: Vec<i64> = stmt.query_map([], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    due.into_iter().try_for_each(|id| close_vote(c, id, true).map(drop))
}

/// Ends the chat: deletes every message, delivery, vote and invite, at once. Invited people lose Read access
/// (access.rs `decide`) until invited again; the owner's paired devices and answered devices keep theirs.
pub fn end_chat(c: &Connection) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute_batch("DELETE FROM chat_messages; DELETE FROM chat_deliveries; DELETE FROM chat_votes; DELETE FROM chat_ballots; DELETE FROM invites;").map_err(err)?;
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests;
