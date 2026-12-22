//! Sharing Harness with the people the owner invites, and the chat they share. Who is calling, invite links and
//! the owner's devices are in the files beside this one. Who may run each command is in access.rs `LABELS`.

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use crate::access::Caller;
use crate::db::shared::{self, ChatMessage};
use crate::{with_db, Db};

mod devices;
mod invites;
mod whoami;
pub(crate) use devices::*;
pub(crate) use invites::*;
pub(crate) use whoami::*;

/// The chats that have not ended, and whether sharing is on (remote.rs), which shows the chats to the owner.
#[derive(Debug, Serialize)]
pub(crate) struct ChatList {
    chats: Vec<shared::Chat>,
    sharing: bool,
}

/// The chats that have not ended. A guest gets only theirs (guest.rs `filter`); the owner's devices get every one.
#[tauri::command(async)]
pub(crate) fn list_chats(db: State<Db>) -> Result<ChatList, String> {
    with_db(&db, chat_list)
}

fn chat_list(c: &Connection) -> Result<ChatList, String> {
    Ok(ChatList {
        chats: shared::chats(c)?,
        sharing: crate::remote::sharing_on(c)?,
    })
}

/// Starts a chat about every project when `all`, or about `projects`, titled `title` (or, when blank, named for its context, else "Chat <id>"). The
/// owner's only (access.rs: Write).
#[tauri::command(async)]
pub(crate) fn new_chat(
    db: State<Db>,
    title: String,
    all: bool,
    projects: Vec<String>,
) -> Result<shared::Chat, String> {
    with_db(&db, |c| start_chat(c, &title, all, &projects))
}

fn start_chat(
    c: &Connection,
    title: &str,
    all: bool,
    projects: &[String],
) -> Result<shared::Chat, String> {
    let projects = known_projects(c, projects)?;
    let chat = shared::new_chat(c, title.trim(), all, &projects)?;
    if !chat.title.is_empty() {
        return Ok(chat);
    }
    let title = context_title(c, all, &projects)?.unwrap_or_else(|| default_title(chat.id));
    c.execute(
        "UPDATE chats SET title = ?2 WHERE id = ?1",
        rusqlite::params![chat.id, title],
    )
    .map_err(|e| e.to_string())?;
    shared::open_chat(c, chat.id)
}

fn default_title(chat: i64) -> String {
    format!("Chat {chat}")
}

/// A short title for a chat about `projects` (or every project when `all`): "All 💬", or the first project's name cut
/// to 4 characters and "…" unless it has 5 or fewer, then " 💬". None when the chat has no context.
fn context_title(c: &Connection, all: bool, projects: &[String]) -> Result<Option<String>, String> {
    if all {
        return Ok(Some("All 💬".into()));
    }
    let Some(first) = projects.first() else {
        return Ok(None);
    };
    let name = crate::db::list_projects(c, true)?
        .into_iter()
        .find(|p| &p.id == first)
        .map(|p| p.name);
    Ok(name.map(|name| {
        let short = if name.chars().count() <= 5 {
            name
        } else {
            name.chars().take(4).chain(['…']).collect()
        };
        format!("{short} 💬")
    }))
}

/// Makes every project when `all`, or `projects`, chat `chat`'s whole context. Guests lose a project taken out at
/// their next call, and its Claude at its next tool call. The owner's only (access.rs: Write).
#[tauri::command(async)]
pub(crate) fn set_chat_context(
    db: State<Db>,
    chat: i64,
    all: bool,
    projects: Vec<String>,
) -> Result<shared::Chat, String> {
    with_db(&db, |c| change_context(c, chat, all, &projects))
}

fn change_context(
    c: &Connection,
    chat: i64,
    all: bool,
    projects: &[String],
) -> Result<shared::Chat, String> {
    let before = shared::open_chat(c, chat)?;
    shared::set_chat_context(c, chat, all, &known_projects(c, projects)?)?;
    let had_context = before.all || !before.projects.is_empty();
    if !had_context && before.title == default_title(chat) {
        if let Some(title) = context_title(c, all, projects)? {
            return shared::rename_chat(c, chat, &title);
        }
    }
    shared::open_chat(c, chat)
}

/// Renames chat `chat` to `title` (db/shared.rs `rename_chat`); guests see it at their next poll. The owner's only
/// (access.rs: Write).
#[tauri::command(async)]
pub(crate) fn rename_chat(db: State<Db>, chat: i64, title: String) -> Result<shared::Chat, String> {
    with_db(&db, |c| shared::rename_chat(c, chat, &title))
}

/// `projects`, refused if any is not a project.
fn known_projects(c: &Connection, projects: &[String]) -> Result<Vec<String>, String> {
    let all = crate::db::list_projects(c, true)?;
    for p in projects {
        if !all.iter().any(|q| &q.id == p) {
            return Err(format!("No project with id {p}."));
        }
    }
    Ok(projects.to_vec())
}

/// Chat `chat` with its messages, the people invited to it and its votes still open.
#[derive(Debug, Serialize)]
pub(crate) struct ChatState {
    chat: shared::Chat,
    messages: Vec<ChatMessage>,
    invites: Vec<shared::Invite>,
    votes: Vec<shared::OpenVote>,
}

#[tauri::command(async)]
pub(crate) fn chat_messages(db: State<Db>, chat: i64) -> Result<ChatState, String> {
    with_db(&db, |c| chat_in(c, chat))
}

/// Closes the chat's votes whose time is up first, so everyone polling sees their results; no timer is needed.
fn chat_in(c: &Connection, chat: i64) -> Result<ChatState, String> {
    let open = shared::open_chat(c, chat)?;
    shared::close_due_votes(c, chat)?;
    Ok(ChatState {
        chat: open,
        messages: shared::chat(c, chat)?,
        invites: shared::invites(c, chat)?,
        votes: shared::open_votes(c, chat)?,
    })
}

/// The owner's name in the chat, when this Mac's user account has none.
const OWNER_NAME: &str = "Owner";

/// The login and name a caller's chat lines carry: theirs for Read and Guest access, else the owner's (`owner`, this
/// Mac's user's name).
fn author_for(caller: Option<Caller>, owner: String) -> Caller {
    caller.unwrap_or_else(|| Caller {
        login: shared::OWNER.into(),
        name: Some(owner)
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| OWNER_NAME.into()),
    })
}

/// The owner's name, for Claude's instructions and for "sent by".
fn owner_name(owner: String) -> String {
    author_for(None, owner).name
}

/// The text of a message, trimmed; an error when it is empty or longer than tools.rs `MAX_TEXT`.
fn message_text(text: &str) -> Result<&str, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Write a message first.".into());
    }
    if text.len() > crate::tools::MAX_TEXT {
        return Err(format!(
            "That message is too long: keep it under {} characters.",
            crate::tools::MAX_TEXT
        ));
    }
    Ok(text)
}

/// Posts `text` to chat `chat` as the caller. A message that mentions @Claude goes to the chat's Claude too, whose
/// answer is posted when it comes (chat.rs).
#[tauri::command]
pub(crate) async fn post_chat(
    app: AppHandle,
    db: State<'_, Db>,
    caller: Option<Caller>,
    chat: i64,
    text: String,
) -> Result<ChatMessage, String> {
    let text = message_text(&text)?.to_string();
    let owner = crate::remote::owner_name();
    let by = author_for(caller, owner.clone());
    let posted = with_db(&db, |c| {
        shared::post(c, chat, &by.login, &by.name, &text, "message")
    })?;
    if crate::chat::mentions_claude(&text) {
        let owner = owner_name(owner);
        std::thread::spawn(move || {
            if let Err(e) = crate::chat::ask(&app, chat, &owner, &by.name, &text) {
                let why = format!("Claude could not start: {e}");
                let _ = with_db(&app.state::<Db>(), |c| {
                    shared::post(
                        c,
                        chat,
                        shared::CLAUDE,
                        crate::chat::CLAUDE_NAME,
                        &why,
                        "claude",
                    )
                });
            }
        });
    }
    Ok(posted)
}

/// Puts the question on chat `chat`'s line `message_id` to a vote among `choices`, closing after `minutes`; every
/// person in the chat is asked to vote (chat.tsx `VotePopup`).
#[tauri::command]
pub(crate) async fn start_vote(
    db: State<'_, Db>,
    caller: Option<Caller>,
    chat: i64,
    message_id: i64,
    choices: Vec<String>,
    minutes: i64,
) -> Result<shared::OpenVote, String> {
    let owner = crate::remote::owner_name();
    let by = author_for(caller, owner.clone());
    with_db(&db, |c| {
        shared::start_vote(
            c,
            chat,
            message_id,
            &choices,
            minutes,
            &by.login,
            &by.name,
            &owner_name(owner),
        )
    })
}

/// Casts the caller's vote for `choice` in chat `chat`'s vote `vote_id`, and closes the vote once everyone in the chat
/// has voted.
#[tauri::command]
pub(crate) async fn cast_vote(
    db: State<'_, Db>,
    caller: Option<Caller>,
    chat: i64,
    vote_id: i64,
    choice: String,
) -> Result<(), String> {
    let by = author_for(caller, crate::remote::owner_name());
    with_db(&db, |c| vote(c, &by, chat, vote_id, &choice))
}

fn vote(c: &Connection, by: &Caller, chat: i64, id: i64, choice: &str) -> Result<(), String> {
    shared::cast_ballot(c, chat, id, &by.login, &by.name, choice)?;
    if shared::everyone_voted(c, chat, id)? {
        shared::close_vote(c, chat, id, false)?;
    }
    Ok(())
}

/// What chat line `message` sends into a conversation: its text, then who wrote it and that the owner sent it.
fn forwarded(message: &ChatMessage, owner: &str) -> String {
    format!("{}\n\n— {} · sent by {owner}", message.text, message.name)
}

/// Sends chat line `id` into the conversation in `pane`. The owner's only (access.rs: Write).
#[tauri::command]
pub(crate) async fn send_chat_to_claude(
    app: AppHandle,
    db: State<'_, Db>,
    id: i64,
    pane: String,
) -> Result<(), String> {
    let message = with_db(&db, |c| shared::message(c, id))?;
    let text = forwarded(&message, &owner_name(crate::remote::owner_name()));
    super::terminals::send_to_pane(app, pane, text).await
}

/// Ends chat `chat`: stops its Claude, then deletes its messages, votes, invites and context (db/shared.rs
/// `end_chat`). The owner's only (access.rs: Write). Claude stops first, so an answer it was writing is not posted into
/// the ended chat.
#[tauri::command]
pub(crate) async fn end_chat(app: AppHandle, db: State<'_, Db>, chat: i64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::chat::stop(&app, chat))
        .await
        .map_err(|e| e.to_string())??;
    with_db(&db, |c| shared::end_chat(c, chat))
}

pub(crate) mod panes;

#[cfg(test)]
mod tests;
