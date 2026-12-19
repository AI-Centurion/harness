//! The people invited to read a chat.

use super::*;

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
    c.execute(
        "DELETE FROM invites WHERE chat_id = ?1 AND login = ?2",
        params![chat, login],
    )
    .map(drop)
    .map_err(err)
}

/// Whether `login` is invited to any chat that has not ended: a guest (access.rs `decide`).
pub fn is_invited(c: &Connection, login: &str) -> Result<bool, String> {
    Ok(!chats_for_login(c, login)?.is_empty())
}

/// Chat `chat`'s invites, oldest first.
pub fn invites(c: &Connection, chat: i64) -> Result<Vec<Invite>, String> {
    let mut stmt = c
        .prepare(
            "SELECT login, name, added_at FROM invites WHERE chat_id = ?1 ORDER BY added_at, login",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([chat], |r| {
            Ok(Invite {
                login: r.get(0)?,
                name: r.get(1)?,
                added_at: r.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
