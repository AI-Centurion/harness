//! The people invited to read a chat, each known by the public key their browser made when they opened the invite
//! link, and the one-time invite links.

use super::*;

/// How long an invite link works after it is made.
pub const INVITE_LINK_DAYS: u32 = 7;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Invite {
    /// The guest's public key, base64url: what `caller.login` holds for them.
    pub login: String,
    /// The name the guest typed.
    pub name: String,
    pub added_at: String,
}

/// Keeps a one-time invite link to chat `chat`. `code` is the link's hash. An error when the chat has ended or is
/// about no project, so it has nothing to show.
pub fn add_invite_link(c: &Connection, chat: i64, code: &str) -> Result<(), String> {
    let open = open_chat(c, chat)?;
    if !open.all && open.projects.is_empty() {
        return Err("Add a project to the chat before inviting anyone.".into());
    }
    c.execute(
        &format!("INSERT INTO invite_links (code, chat_id, created_at) VALUES (?1, ?2, {NOW})"),
        params![code, chat],
    )
    .map(drop)
    .map_err(err)
}

/// Uses up invite link `code` (a hash, as kept): the chat it invites to, or None when it is unknown, used or too old.
pub fn take_invite_link(c: &Connection, code: &str) -> Result<Option<i64>, String> {
    let fresh = format!("strftime('%Y-%m-%dT%H:%M:%fZ', 'now', '-{INVITE_LINK_DAYS} days')");
    let chat = c
        .query_row(
            &format!("SELECT chat_id FROM invite_links WHERE code = ?1 AND created_at > {fresh}"),
            [code],
            |r| r.get(0),
        )
        .optional()
        .map_err(err)?;
    c.execute(
        &format!("DELETE FROM invite_links WHERE code = ?1 OR created_at <= {fresh}"),
        [code],
    )
    .map_err(err)?;
    Ok(chat)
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

/// The name a guest gave, from any of their invites.
pub fn guest_name(c: &Connection, login: &str) -> Result<Option<String>, String> {
    c.query_row(
        "SELECT name FROM invites WHERE login = ?1 ORDER BY added_at LIMIT 1",
        [login],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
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
