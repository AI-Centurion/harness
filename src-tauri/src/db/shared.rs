//! Sharing Harness over the tailnet: who is invited to read it, which of the owner's devices are paired or may read,
//! and the chats between them and Claude, each about some of the owner's projects (remote.rs, guest.rs,
//! commands/shared.rs).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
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

/// A chat: the owner, the people invited to it, and its own Claude, about the projects in its context: every project
/// when `all` is set, `projects` otherwise (`chat_scope`). Guests read those projects and nothing else (guest.rs); its
/// Claude reads them with its tools (tools.rs).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chat {
    pub id: i64,
    pub title: String,
    pub created_at: String,
    /// The context is every project, including ones added later; `projects` is then empty.
    pub all: bool,
    /// Project ids, in the order the projects were added, while `all` is off.
    pub projects: Vec<String>,
    /// What its Claude last showed everyone in it (tools.rs `set_view`), as JSON; None until it shows something.
    pub view: Option<Value>,
    /// How many views it has shown, so a window follows each new one once.
    pub view_seq: i64,
    /// Its newest `RECENT_LIMIT` lines, oldest first, by id and author: enough for a window to count the lines others
    /// posted since it last showed the chat, without reading the chat.
    pub recent: Vec<Recent>,
}

/// A chat line by its id and author, for counting the unread ones.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recent {
    pub id: i64,
    pub author: String,
}

/// The most lines a chat's `recent` holds, so the most unread lines a window counts in it.
pub const RECENT_LIMIT: i64 = 100;

/// Starts a chat about every project when `all`, or about `projects`.
pub fn new_chat(c: &Connection, title: &str, all: bool, projects: &[String]) -> Result<Chat, String> {
    c.execute(&format!("INSERT INTO chats (title, created_at) VALUES (?1, {NOW})"), [title]).map_err(err)?;
    let id = c.last_insert_rowid();
    set_chat_context(c, id, all, projects)?;
    open_chat(c, id)
}

/// Chat `id`, if it has not ended.
pub fn open_chat(c: &Connection, id: i64) -> Result<Chat, String> {
    let (title, created_at, view, view_seq, all) = c
        .query_row("SELECT title, created_at, view, view_seq, all_projects FROM chats WHERE id = ?1 AND ended_at IS NULL", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get::<_, Option<String>>(2)?, r.get(3)?, r.get(4)?))
        })
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No chat {id}: it ended, or was never started."))?;
    let view = view.and_then(|v| serde_json::from_str(&v).ok());
    Ok(Chat { id, title, created_at, all, projects: chat_projects(c, id)?, view, view_seq, recent: recent(c, id)? })
}

/// Chat `chat`'s newest `RECENT_LIMIT` lines, oldest first, by id and author.
fn recent(c: &Connection, chat: i64) -> Result<Vec<Recent>, String> {
    let mut stmt = c
        .prepare("SELECT * FROM (SELECT id, author FROM chat_messages WHERE chat_id = ?1 ORDER BY id DESC LIMIT ?2) ORDER BY 1")
        .map_err(err)?;
    let rows = stmt.query_map(params![chat, RECENT_LIMIT], |r| Ok(Recent { id: r.get(0)?, author: r.get(1)? })).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Renames chat `id` to `title`, trimmed, and answers the chat as renamed. An error when the title is blank or the
/// chat has ended; guests see the new name at their next poll.
pub fn rename_chat(c: &Connection, id: i64, title: &str) -> Result<Chat, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("A chat needs a name.".into());
    }
    open_chat(c, id)?;
    c.execute("UPDATE chats SET title = ?2 WHERE id = ?1", params![id, title]).map_err(err)?;
    open_chat(c, id)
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

/// The projects stored as chat `chat`'s context, in the order added: none for an All chat or one that ended. What the
/// chat may read is `chat_scope`.
pub fn chat_projects(c: &Connection, chat: i64) -> Result<Vec<String>, String> {
    let mut stmt = c.prepare("SELECT project FROM chat_projects WHERE chat_id = ?1 ORDER BY rowid").map_err(err)?;
    let rows = stmt.query_map([chat], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Makes chat `chat`'s whole context every project when `all`, or `projects`, which an All chat does not store.
/// Guests lose a project taken out at their next call.
pub fn set_chat_context(c: &Connection, chat: i64, all: bool, projects: &[String]) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute("UPDATE chats SET all_projects = ?2 WHERE id = ?1", params![chat, all]).map_err(err)?;
    tx.execute("DELETE FROM chat_projects WHERE chat_id = ?1", [chat]).map_err(err)?;
    for p in projects.iter().filter(|_| !all) {
        tx.execute("INSERT OR IGNORE INTO chat_projects (chat_id, project) VALUES (?1, ?2)", params![chat, p]).map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// The projects chat `chat` may read, as the database is now: every project, archived ones too, for an All chat, so a
/// project added later is in it at once; its stored list otherwise. An error when the chat has ended.
pub fn chat_scope(c: &Connection, chat: i64) -> Result<Vec<String>, String> {
    scope_of(c, &open_chat(c, chat)?)
}

fn scope_of(c: &Connection, chat: &Chat) -> Result<Vec<String>, String> {
    if !chat.all {
        return Ok(chat.projects.clone());
    }
    let mut stmt = c.prepare("SELECT id FROM projects ORDER BY position, rowid DESC").map_err(err)?;
    let rows = stmt.query_map([], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Whether `login` is invited to chat `chat`, which has not ended.
pub fn is_guest_of(c: &Connection, login: &str, chat: i64) -> Result<bool, String> {
    Ok(chats_for_login(c, login)?.iter().any(|ch| ch.id == chat))
}

/// Whether `login` may read project `project` in chat `chat`: they are invited to it, it has not ended, and the
/// project is in its context.
pub fn guest_may_reach(c: &Connection, login: &str, chat: i64, project: &str) -> Result<bool, String> {
    match chats_for_login(c, login)?.into_iter().find(|ch| ch.id == chat) {
        Some(ch) => Ok(scope_of(c, &ch)?.iter().any(|p| p == project)),
        None => Ok(false),
    }
}

/// Every project in the context of a chat `login` is invited to: all a guest may read.
pub fn guest_projects(c: &Connection, login: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    for ch in chats_for_login(c, login)? {
        for p in scope_of(c, &ch)? {
            if !out.contains(&p) {
                out.push(p);
            }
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
    /// `message`, `claude` (Claude's answer), `added` (Claude joined) or `vote` (a vote's result).
    pub kind: String,
    /// The result a `vote` line shows.
    pub vote: Option<VoteResult>,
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

/// A chat line's columns, with the result of the vote it shows.
const MESSAGE: &str = "SELECT m.id, m.chat_id, m.author, m.name, m.text, m.at, m.kind, v.result FROM chat_messages m
    LEFT JOIN chat_votes v ON v.id = m.vote_id";

pub fn message(c: &Connection, id: i64) -> Result<ChatMessage, String> {
    c.query_row(&format!("{MESSAGE} WHERE m.id = ?1"), [id], to_message)
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No chat message {id}."))
}

fn to_message(r: &rusqlite::Row) -> rusqlite::Result<ChatMessage> {
    let vote = r.get::<_, Option<String>>(7)?.map(|json| from_json(7, &json)).transpose()?;
    Ok(ChatMessage { id: r.get(0)?, chat_id: r.get(1)?, author: r.get(2)?, name: r.get(3)?, text: r.get(4)?, at: r.get(5)?, kind: r.get(6)?, vote })
}

/// Column `index`'s JSON, read as a `T`.
fn from_json<T: serde::de::DeserializeOwned>(index: usize, json: &str) -> rusqlite::Result<T> {
    serde_json::from_str(json).map_err(|e| rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(e)))
}

/// Chat `chat`'s newest `CHAT_LIMIT` messages, oldest first.
pub fn chat(c: &Connection, chat: i64) -> Result<Vec<ChatMessage>, String> {
    let mut stmt = c.prepare(&format!("SELECT * FROM ({MESSAGE} WHERE m.chat_id = ?1 ORDER BY m.id DESC LIMIT ?2) ORDER BY 1")).map_err(err)?;
    let rows = stmt.query_map(params![chat, CHAT_LIMIT], to_message).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// A chat question put to a vote and not yet closed, for the popup that asks each person in its chat to vote.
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

/// Puts chat `chat`'s line `message_id`'s question to a vote among `choices` for `minutes`, started by `login` `name`;
/// `owner_name` names the owner among those who did not vote. A line is put to one vote at a time.
pub fn start_vote(c: &Connection, chat: i64, message_id: i64, choices: &[String], minutes: i64, login: &str, name: &str, owner_name: &str) -> Result<OpenVote, String> {
    let choices = vote_choices(choices)?;
    if !(1..=MAX_VOTE_MINUTES).contains(&minutes) {
        return Err(format!("Give a time limit of 1 to {MAX_VOTE_MINUTES} minutes."));
    }
    open_chat(c, chat)?;
    let question = message(c, message_id)?;
    if question.chat_id != chat {
        return Err(format!("No chat message {message_id}."));
    }
    if !matches!(question.kind.as_str(), "message" | "claude") {
        return Err("Only a message can be put to a vote.".into());
    }
    if open_votes(c, chat)?.iter().any(|v| v.message_id == message_id) {
        return Err("That question is being voted on already.".into());
    }
    c.execute(
        "INSERT INTO chat_votes (chat_id, message_id, question, choices, started_by, name, owner_name, ends_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?8))",
        params![chat, message_id, question.text, serde_json::to_string(&choices).map_err(|e| e.to_string())?, login, name, owner_name, format!("+{minutes} minutes")],
    )
    .map_err(err)?;
    open_vote(c, chat, c.last_insert_rowid())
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

/// Chat `chat`'s votes not yet closed, oldest first.
pub fn open_votes(c: &Connection, chat: i64) -> Result<Vec<OpenVote>, String> {
    let mut stmt = c
        .prepare(
            "SELECT v.id, v.message_id, v.question, v.choices, v.name, v.ends_at,
                 (SELECT COALESCE(json_group_array(b.login), '[]') FROM chat_ballots b WHERE b.vote_id = v.id)
             FROM chat_votes v WHERE v.chat_id = ?1 AND v.closed_at IS NULL ORDER BY v.id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([chat], |r| {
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

fn open_vote(c: &Connection, chat: i64, id: i64) -> Result<OpenVote, String> {
    open_votes(c, chat)?.into_iter().find(|v| v.id == id).ok_or_else(|| "That vote has ended.".into())
}

/// Records `login` `name`'s `choice` in chat `chat`'s vote `id`. One ballot each, while the vote is open.
pub fn cast_ballot(c: &Connection, chat: i64, id: i64, login: &str, name: &str, choice: &str) -> Result<(), String> {
    let vote = open_vote(c, chat, id)?;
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

/// Everyone in chat `chat` but its Claude, as (login, name): the owner, named `owner_name`, then the people invited.
fn participants(c: &Connection, chat: i64, owner_name: &str) -> Result<Vec<(String, String)>, String> {
    let guests = invites(c, chat)?.into_iter().map(|i| (i.login, i.name));
    Ok(std::iter::once((OWNER.to_string(), owner_name.to_string())).chain(guests).collect())
}

/// Whether everyone in chat `chat` has voted in its open vote `id`.
pub fn everyone_voted(c: &Connection, chat: i64, id: i64) -> Result<bool, String> {
    let vote = open_vote(c, chat, id)?;
    let owner_name: String = c.query_row("SELECT owner_name FROM chat_votes WHERE id = ?1", [id], |r| r.get(0)).map_err(err)?;
    Ok(participants(c, chat, &owner_name)?.iter().all(|(login, _)| vote.voted.contains(login)))
}

/// Closes chat `chat`'s vote `id` and posts its result to the chat, as a `vote` line from who started it. `timed_out`:
/// the time limit ended it, so the result names those in the chat who did not vote.
pub fn close_vote(c: &Connection, chat: i64, id: i64, timed_out: bool) -> Result<ChatMessage, String> {
    let vote = open_vote(c, chat, id)?;
    let (login, owner_name): (String, String) = c.query_row("SELECT started_by, owner_name FROM chat_votes WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    let missed = if timed_out { participants(c, chat, &owner_name)?.into_iter().filter(|(l, _)| !vote.voted.contains(l)).map(|(_, name)| name).collect() } else { Vec::new() };
    let tallies = tallies(&vote.choices, &ballots(c, id)?);
    let result = VoteResult { question: vote.question, timed_out, tallies, missed };
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute(&format!("UPDATE chat_votes SET closed_at = {NOW}, result = ?2 WHERE id = ?1"), params![id, serde_json::to_string(&result).map_err(|e| e.to_string())?])
        .map_err(err)?;
    tx.execute(
        &format!("INSERT INTO chat_messages (chat_id, author, name, text, at, kind, vote_id) VALUES (?1, ?2, ?3, '', {NOW}, 'vote', ?4)"),
        params![chat, login, vote.name, id],
    )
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

/// Closes chat `chat`'s open votes whose time limit has passed, posting each result.
pub fn close_due_votes(c: &Connection, chat: i64) -> Result<(), String> {
    let mut stmt = c.prepare(&format!("SELECT id FROM chat_votes WHERE chat_id = ?1 AND closed_at IS NULL AND ends_at <= {NOW} ORDER BY id")).map_err(err)?;
    let due: Vec<i64> = stmt.query_map([chat], |r| r.get(0)).map_err(err)?.collect::<Result<_, _>>().map_err(err)?;
    due.into_iter().try_for_each(|id| close_vote(c, chat, id, true).map(drop))
}

/// Ends chat `chat`: deletes its messages, votes, invites and context at once, and marks it ended. Its guests lose
/// access to its projects (and all access, when it was their only chat) at their next call; the owner's paired and
/// answered devices keep theirs. Ending a chat that already ended does nothing.
pub fn end_chat(c: &Connection, chat: i64) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(err)?;
    for sql in [
        "DELETE FROM chat_messages WHERE chat_id = ?1",
        "DELETE FROM chat_ballots WHERE vote_id IN (SELECT id FROM chat_votes WHERE chat_id = ?1)",
        "DELETE FROM chat_votes WHERE chat_id = ?1",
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
