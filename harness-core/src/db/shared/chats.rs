//! Chats, their titles, views and the projects each is about.

use super::*;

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
pub fn new_chat(
    c: &Connection,
    title: &str,
    all: bool,
    projects: &[String],
) -> Result<Chat, String> {
    c.execute(
        &format!("INSERT INTO chats (title, created_at) VALUES (?1, {NOW})"),
        [title],
    )
    .map_err(err)?;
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
    Ok(Chat {
        id,
        title,
        created_at,
        all,
        projects: chat_projects(c, id)?,
        view,
        view_seq,
        recent: recent(c, id)?,
    })
}

/// Chat `chat`'s newest `RECENT_LIMIT` lines, oldest first, by id and author.
pub(super) fn recent(c: &Connection, chat: i64) -> Result<Vec<Recent>, String> {
    let mut stmt = c
        .prepare("SELECT * FROM (SELECT id, author FROM chat_messages WHERE chat_id = ?1 ORDER BY id DESC LIMIT ?2) ORDER BY 1")
        .map_err(err)?;
    let rows = stmt
        .query_map(params![chat, RECENT_LIMIT], |r| {
            Ok(Recent {
                id: r.get(0)?,
                author: r.get(1)?,
            })
        })
        .map_err(err)?;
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
    c.execute(
        "UPDATE chats SET title = ?2 WHERE id = ?1",
        params![id, title],
    )
    .map_err(err)?;
    open_chat(c, id)
}

/// Shows `view` to everyone in chat `chat`: the owner's windows and the guests' follow it at their next poll.
pub fn set_chat_view(c: &Connection, chat: i64, view: &Value) -> Result<(), String> {
    open_chat(c, chat)?;
    c.execute(
        "UPDATE chats SET view = ?2, view_seq = view_seq + 1 WHERE id = ?1",
        params![chat, view.to_string()],
    )
    .map_err(err)?;
    Ok(())
}

/// The chats that have not ended, oldest first.
pub fn chats(c: &Connection) -> Result<Vec<Chat>, String> {
    chats_where(
        c,
        "SELECT id FROM chats WHERE ended_at IS NULL ORDER BY id",
        [],
    )
}

/// The chats `login` is invited to that have not ended, oldest first.
pub fn chats_for_login(c: &Connection, login: &str) -> Result<Vec<Chat>, String> {
    chats_where(c, "SELECT id FROM chats WHERE ended_at IS NULL AND id IN (SELECT chat_id FROM invites WHERE login = ?1) ORDER BY id", [login])
}

/// The chats whose ids `sql` selects.
pub(super) fn chats_where(
    c: &Connection,
    sql: &str,
    args: impl rusqlite::Params,
) -> Result<Vec<Chat>, String> {
    let mut stmt = c.prepare(sql).map_err(err)?;
    let ids: Vec<i64> = stmt
        .query_map(args, |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    ids.into_iter().map(|id| open_chat(c, id)).collect()
}

/// The projects stored as chat `chat`'s context, in the order added: none for an All chat or one that ended. What the
/// chat may read is `chat_scope`.
pub fn chat_projects(c: &Connection, chat: i64) -> Result<Vec<String>, String> {
    let mut stmt = c
        .prepare("SELECT project FROM chat_projects WHERE chat_id = ?1 ORDER BY rowid")
        .map_err(err)?;
    let rows = stmt.query_map([chat], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Makes chat `chat`'s whole context every project when `all`, or `projects`, which an All chat does not store.
/// Guests lose a project taken out at their next call.
pub fn set_chat_context(
    c: &Connection,
    chat: i64,
    all: bool,
    projects: &[String],
) -> Result<(), String> {
    let tx = c.unchecked_transaction().map_err(err)?;
    tx.execute(
        "UPDATE chats SET all_projects = ?2 WHERE id = ?1",
        params![chat, all],
    )
    .map_err(err)?;
    tx.execute("DELETE FROM chat_projects WHERE chat_id = ?1", [chat])
        .map_err(err)?;
    for p in projects.iter().filter(|_| !all) {
        tx.execute(
            "INSERT OR IGNORE INTO chat_projects (chat_id, project) VALUES (?1, ?2)",
            params![chat, p],
        )
        .map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// The projects chat `chat` may read, as the database is now: every project, archived ones too, for an All chat, so a
/// project added later is in it at once; its stored list otherwise. An error when the chat has ended.
pub fn chat_scope(c: &Connection, chat: i64) -> Result<Vec<String>, String> {
    scope_of(c, &open_chat(c, chat)?)
}

pub(super) fn scope_of(c: &Connection, chat: &Chat) -> Result<Vec<String>, String> {
    if !chat.all {
        return Ok(chat.projects.clone());
    }
    let mut stmt = c
        .prepare("SELECT id FROM projects ORDER BY position, rowid DESC")
        .map_err(err)?;
    let rows = stmt.query_map([], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Whether `login` is invited to chat `chat`, which has not ended.
pub fn is_guest_of(c: &Connection, login: &str, chat: i64) -> Result<bool, String> {
    Ok(chats_for_login(c, login)?.iter().any(|ch| ch.id == chat))
}

/// Whether `login` may read project `project` in chat `chat`: they are invited to it, it has not ended, and the
/// project is in its context.
pub fn guest_may_reach(
    c: &Connection,
    login: &str,
    chat: i64,
    project: &str,
) -> Result<bool, String> {
    match chats_for_login(c, login)?
        .into_iter()
        .find(|ch| ch.id == chat)
    {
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
        "DELETE FROM invite_links WHERE chat_id = ?1",
        "DELETE FROM chat_projects WHERE chat_id = ?1",
    ] {
        tx.execute(sql, [chat]).map_err(err)?;
    }
    tx.execute(
        &format!(
            "UPDATE chats SET ended_at = {NOW}, view = NULL WHERE id = ?1 AND ended_at IS NULL"
        ),
        [chat],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}
