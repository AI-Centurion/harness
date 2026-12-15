//! Sharing Harness with people on the tailnet: who is calling, invites, the owner's new devices, and the chat.
//! Who may run each command is in access.rs `LABELS`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use rusqlite::Connection;
use serde_json::Value;
use tauri::{AppHandle, Manager, State};

use crate::access::{Access, Caller};
use crate::db::shared::{self, ChatMessage, DeviceRequest, Holding, Paired};
use crate::{with_db, Db};

/// Who is using this window, for the read-only banner.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct Whoami {
    access: Access,
    /// The caller's Tailscale login for Read access, else `shared::OWNER`: the author their chat lines carry.
    login: String,
    /// The caller's name: theirs for Read access, else the owner's.
    name: String,
    /// The name of the person signed in to Tailscale on this Mac; empty while phone access is off.
    owner: String,
    /// This Mac's name on the tailnet; empty while phone access is off.
    mac: String,
}

fn whoami_for(caller: Option<Caller>, owner: Option<crate::access::Peer>) -> Whoami {
    let owner = owner.unwrap_or_default();
    match caller {
        Some(c) => Whoami { access: Access::Read, login: c.login, name: c.name, owner: owner.name, mac: owner.device.name },
        None => Whoami { access: Access::Full, login: shared::OWNER.into(), name: owner.name.clone(), owner: owner.name, mac: owner.device.name },
    }
}

/// The caller's access: Read for someone invited (remote.rs `call` names them as `caller`), Full for the owner.
#[tauri::command]
pub(crate) async fn whoami(app: AppHandle, caller: Option<Caller>) -> Result<Whoami, String> {
    Ok(whoami_for(caller, crate::remote::owner(&app).await))
}

/// Someone on the tailnet, for the Invite dialog.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct Person {
    login: String,
    name: String,
    /// The name of the device they used last: an online one, or else the one last seen.
    device: String,
    /// One of their devices is online now.
    online: bool,
    /// When one of their devices was last online, when none is now.
    last_seen: Option<String>,
    invited: bool,
}

/// Everyone signed in to a device on the tailnet but the owner, read from `tailscale status --json`, and everyone
/// invited, by name. Devices nobody is signed in to (tagged devices) are left out.
fn people(status: &Value, invites: &[shared::Invite]) -> Vec<Person> {
    let user = |id: &Value| id.as_u64().map(|id| &status["User"][id.to_string()]);
    let owner = status["Self"]["UserID"].as_u64();
    let mut found: BTreeMap<String, Person> = BTreeMap::new();
    for device in status["Peer"].as_object().into_iter().flat_map(|p| p.values()) {
        let tagged = device["Tags"].as_array().is_some_and(|t| !t.is_empty());
        let Some(u) = user(&device["UserID"]).filter(|_| !tagged && device["UserID"].as_u64() != owner) else { continue };
        let Some(login) = u["LoginName"].as_str().filter(|l| !l.is_empty() && *l != "tagged-devices") else { continue };
        let online = device["Online"].as_bool() == Some(true);
        let seen = device["LastSeen"].as_str().filter(|t| !online && !t.starts_with("0001-")).map(String::from);
        let person = found.entry(login.into()).or_insert_with(|| Person {
            login: login.into(),
            name: u["DisplayName"].as_str().filter(|n| !n.is_empty()).unwrap_or(login).into(),
            device: String::new(),
            online: false,
            last_seen: None,
            invited: false,
        });
        let latest = if person.online { false } else { online || person.device.is_empty() || seen > person.last_seen };
        if latest {
            person.device = device["HostName"].as_str().unwrap_or_default().into();
        }
        person.online |= online;
        person.last_seen = if person.online { None } else { person.last_seen.take().max(seen) };
    }
    for invite in invites {
        let person = found.entry(invite.login.clone()).or_insert_with(|| Person {
            login: invite.login.clone(),
            name: invite.name.clone(),
            device: String::new(),
            online: false,
            last_seen: None,
            invited: true,
        });
        person.invited = true;
    }
    let mut list: Vec<Person> = found.into_values().collect();
    list.sort_by_key(|p| p.name.to_lowercase());
    list
}

/// Everyone on the tailnet the owner can invite, and everyone invited.
#[tauri::command(async)]
pub(crate) fn tailnet_people(db: State<Db>) -> Result<Vec<Person>, String> {
    let status: Value = serde_json::from_str(&crate::remote::tailscale(&["status", "--json"])?).map_err(|e| e.to_string())?;
    Ok(people(&status, &with_db(&db, shared::invites)?))
}

#[derive(Debug, Deserialize)]
pub(crate) struct Invitee {
    login: String,
    name: String,
}

/// Lets each of `people` read this Harness from their own devices on the tailnet.
#[tauri::command(async)]
pub(crate) fn invite_people(db: State<Db>, people: Vec<Invitee>) -> Result<(), String> {
    with_db(&db, |c| people.iter().try_for_each(|p| shared::invite(c, p.login.trim(), p.name.trim())))
}

/// Takes back an invite: their next request is refused.
#[tauri::command(async)]
pub(crate) fn remove_invite(db: State<Db>, login: String) -> Result<(), String> {
    with_db(&db, |c| shared::remove_invite(c, &login))
}

/// The owner's own devices: those paired with the token, and those that asked to read, with the answer.
#[derive(Debug, Serialize)]
pub(crate) struct Devices {
    paired: Vec<Paired>,
    requests: Vec<DeviceRequest>,
}

#[tauri::command(async)]
pub(crate) fn device_requests(db: State<Db>) -> Result<Devices, String> {
    with_db(&db, |c| Ok(Devices { paired: shared::paired_devices(c)?, requests: shared::device_requests(c)? }))
}

/// Answers a device of the owner's that asked to read: `read` or `refused`.
#[tauri::command(async)]
pub(crate) fn decide_device(db: State<Db>, id: String, access: String) -> Result<(), String> {
    with_db(&db, |c| shared::set_device_access(c, &id, &access))
}

/// Takes away a device's access: its pairing, and its answer, so it asks again next time.
#[tauri::command(async)]
pub(crate) fn remove_device(db: State<Db>, id: String) -> Result<(), String> {
    with_db(&db, |c| {
        shared::unpin_device(c, &id)?;
        shared::forget_device(c, &id)
    })
}

/// The chat, what Claude has been given of each conversation, the people invited, who are in the chat, the votes
/// still open, and whether sharing is on (remote.rs), which shows the chat to the owner.
#[derive(Debug, Serialize)]
pub(crate) struct Chat {
    messages: Vec<ChatMessage>,
    holdings: Vec<Holding>,
    invites: Vec<shared::Invite>,
    votes: Vec<shared::OpenVote>,
    sharing: bool,
}

#[tauri::command(async)]
pub(crate) fn chat_messages(db: State<Db>) -> Result<Chat, String> {
    with_db(&db, chat_in)
}

/// Closes the votes whose time is up first, so everyone polling sees their results; no timer is needed.
fn chat_in(c: &Connection) -> Result<Chat, String> {
    shared::close_due_votes(c)?;
    Ok(Chat {
        messages: shared::chat(c)?,
        holdings: shared::holdings(c)?,
        invites: shared::invites(c)?,
        votes: shared::open_votes(c)?,
        sharing: crate::remote::sharing_on(c)?,
    })
}

/// The owner's name in the chat, when phone access is off and Tailscale does not say.
const OWNER_NAME: &str = "Owner";

/// The login and name a caller's chat lines carry: theirs for Read access, else the owner's.
fn author_for(caller: Option<Caller>, owner: Option<crate::access::Peer>) -> Caller {
    caller.unwrap_or_else(|| Caller {
        login: shared::OWNER.into(),
        name: owner.map(|o| o.name).filter(|n| !n.is_empty()).unwrap_or_else(|| OWNER_NAME.into()),
    })
}

/// The owner's name, for Claude's instructions and for "sent by".
fn owner_name(owner: Option<crate::access::Peer>) -> String {
    author_for(None, owner).name
}

/// The text of a message, trimmed; an error when it is empty or longer than tools.rs `MAX_TEXT`.
fn message_text(text: &str) -> Result<&str, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Write a message first.".into());
    }
    if text.len() > crate::tools::MAX_TEXT {
        return Err(format!("That message is too long: keep it under {} characters.", crate::tools::MAX_TEXT));
    }
    Ok(text)
}

/// Posts `text` to the chat as the caller. A message that mentions @Claude goes to the chat's Claude too, whose answer
/// is posted when it comes (chat.rs).
#[tauri::command]
pub(crate) async fn post_chat(app: AppHandle, db: State<'_, Db>, caller: Option<Caller>, text: String) -> Result<ChatMessage, String> {
    let text = message_text(&text)?.to_string();
    let owner = crate::remote::owner(&app).await;
    let by = author_for(caller, owner.clone());
    let posted = with_db(&db, |c| shared::post(c, &by.login, &by.name, &text, "message", None))?;
    if crate::chat::mentions_claude(&text) {
        let owner = owner_name(owner);
        std::thread::spawn(move || {
            if let Err(e) = crate::chat::ask(&app, &owner, &by.name, &text) {
                let _ = with_db(&app.state::<Db>(), |c| shared::post(c, shared::CLAUDE, crate::chat::CLAUDE_NAME, &format!("Claude could not start: {e}"), "claude", None));
            }
        });
    }
    Ok(posted)
}

/// Puts the question on chat line `message_id` to a vote among `choices`, closing after `minutes`; every person in the
/// chat is asked to vote (chat.tsx `VotePopup`).
#[tauri::command]
pub(crate) async fn start_vote(app: AppHandle, db: State<'_, Db>, caller: Option<Caller>, message_id: i64, choices: Vec<String>, minutes: i64) -> Result<shared::OpenVote, String> {
    let owner = crate::remote::owner(&app).await;
    let by = author_for(caller, owner.clone());
    with_db(&db, |c| shared::start_vote(c, message_id, &choices, minutes, &by.login, &by.name, &owner_name(owner)))
}

/// Casts the caller's vote for `choice`, and closes the vote once everyone in the chat has voted.
#[tauri::command]
pub(crate) async fn cast_vote(app: AppHandle, db: State<'_, Db>, caller: Option<Caller>, vote_id: i64, choice: String) -> Result<(), String> {
    let by = author_for(caller, crate::remote::owner(&app).await);
    with_db(&db, |c| vote(c, &by, vote_id, &choice))
}

fn vote(c: &Connection, by: &Caller, id: i64, choice: &str) -> Result<(), String> {
    shared::cast_ballot(c, id, &by.login, &by.name, choice)?;
    if shared::everyone_voted(c, id)? {
        shared::close_vote(c, id, false)?;
    }
    Ok(())
}

/// Gives the chat's Claude what pane `kind` `key` shows, under the label `name`, and posts a line saying so. A log
/// (`panes::LOG_KINDS`) gives the entries added since its last delivery; any other pane gives a snapshot that replaces
/// the last one of the same key. Anyone in the chat may deliver; the text is read here, never taken from the window.
#[tauri::command]
pub(crate) async fn deliver_to_claude(app: AppHandle, caller: Option<Caller>, kind: String, key: String, name: String) -> Result<ChatMessage, String> {
    let by = author_for(caller, crate::remote::owner(&app).await);
    tauri::async_runtime::spawn_blocking(move || {
        let pane = Pane { kind: &kind, key: &key, name: &name };
        if panes::LOG_KINDS.contains(&kind.as_str()) {
            let (session_id, transcript) = panes::log_key(&key);
            let log = crate::sessions::plain_log(&super::terminals::transcript_log(app.clone(), session_id.into(), transcript.into(), None)?);
            with_db(&app.state::<Db>(), |c| deliver_log(c, &by, &pane, &log))
        } else {
            let snapshot = panes::snapshot(&app, &kind, &key)?;
            with_db(&app.state::<Db>(), |c| deliver_snapshot(c, &by, &pane, &snapshot))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Which pane a delivery is of, and its label in the chat.
struct Pane<'a> {
    kind: &'a str,
    key: &'a str,
    name: &'a str,
}

/// Delivers the entries of `log`, (time, text) pairs, added since the pane's last delivery.
fn deliver_log(c: &Connection, by: &Caller, pane: &Pane, log: &[(String, String)]) -> Result<ChatMessage, String> {
    let after = shared::delivered_to(c, pane.kind, pane.key)?;
    let fresh = crate::chat::fresh(log, after.as_deref()).ok_or_else(|| format!("Claude has all of {} already.", pane.name))?;
    let delivery = shared::NewDelivery {
        kind: pane.kind,
        key: pane.key,
        name: pane.name,
        link: None,
        by_name: &by.name,
        entries: fresh.entries,
        last_time: &fresh.last_time,
        text: &fresh.text,
    };
    store(c, by, &delivery)
}

/// Delivers `snapshot` in place of the pane's last, unless that one says the same.
fn deliver_snapshot(c: &Connection, by: &Caller, pane: &Pane, snapshot: &panes::Snapshot) -> Result<ChatMessage, String> {
    if let Some(held) = shared::latest(c, pane.kind, pane.key)? {
        if held.text == snapshot.text {
            return Err(format!("Claude has {} as it is already.", pane.name));
        }
        shared::revoke(c, pane.kind, pane.key)?;
    }
    let delivery = shared::NewDelivery {
        kind: pane.kind,
        key: pane.key,
        name: pane.name,
        link: snapshot.link.as_deref(),
        by_name: &by.name,
        entries: 0,
        last_time: "",
        text: &snapshot.text,
    };
    store(c, by, &delivery)
}

/// Stores `delivery` and posts the line that says `by` made it.
fn store(c: &Connection, by: &Caller, delivery: &shared::NewDelivery) -> Result<ChatMessage, String> {
    let id = shared::add_delivery(c, delivery)?;
    shared::post(c, &by.login, &by.name, "", "delivery", Some(id))
}

/// Takes back everything the chat's Claude has of pane `kind` `key`, and posts a line saying so.
#[tauri::command]
pub(crate) async fn withdraw_delivery(app: AppHandle, caller: Option<Caller>, kind: String, key: String) -> Result<ChatMessage, String> {
    let by = author_for(caller, crate::remote::owner(&app).await);
    with_db(&app.state::<Db>(), |c| withdraw(c, &by, &kind, &key))
}

fn withdraw(c: &Connection, by: &Caller, kind: &str, key: &str) -> Result<ChatMessage, String> {
    let last = shared::latest(c, kind, key)?.ok_or("Claude has nothing of that pane.")?;
    shared::revoke(c, kind, key)?;
    shared::post(c, &by.login, &by.name, "", "withdrawn", Some(last.id))
}

/// What chat line `message` sends into a conversation: its text, then who wrote it and that the owner sent it.
fn forwarded(message: &ChatMessage, owner: &str) -> String {
    format!("{}\n\n— {} · sent by {owner}", message.text, message.name)
}

/// Sends chat line `id` into the conversation in `pane`. The owner's only (access.rs: Write).
#[tauri::command]
pub(crate) async fn send_chat_to_claude(app: AppHandle, db: State<'_, Db>, id: i64, pane: String) -> Result<(), String> {
    let message = with_db(&db, |c| shared::message(c, id))?;
    let text = forwarded(&message, &owner_name(crate::remote::owner(&app).await));
    super::terminals::send_to_pane(app, pane, text).await
}

/// Ends the chat: stops its Claude, then deletes every message, delivery, vote and invite (db/shared.rs `end_chat`). The
/// owner's only (access.rs: Write). Claude stops first, so an answer it was writing is not posted into the empty chat.
#[tauri::command]
pub(crate) async fn end_chat(db: State<'_, Db>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(crate::chat::stop).await.map_err(|e| e.to_string())??;
    with_db(&db, shared::end_chat)
}

mod panes;

#[cfg(test)]
mod tests;
