//! Inviting people to a chat with one-time links, and the people invited.

use tauri::{AppHandle, State};

use crate::db::shared;
use crate::follow::FollowSessions;
use crate::{with_db, Db};

/// A link that invites whoever opens it first to chat `chat`: from their own browser they read the chat and the
/// projects in its context, every project for an All chat, under the name they type. A chat about no project has
/// nothing to show them, so it gets no link.
#[tauri::command(async)]
pub(crate) fn create_invite_link(app: AppHandle, chat: i64) -> Result<String, String> {
    crate::remote::invite_link(&app, chat)
}

/// The people invited to chat `chat`.
#[tauri::command(async)]
pub(crate) fn invites(db: State<Db>, chat: i64) -> Result<Vec<shared::Invite>, String> {
    with_db(&db, |c| shared::invites(c, chat))
}

/// Takes back an invite to chat `chat`: their next request about it is refused.
#[tauri::command(async)]
pub(crate) fn remove_invite(db: State<Db>, sessions: State<FollowSessions>, chat: i64, login: String) -> Result<(), String> {
    with_db(&db, |c| shared::remove_invite(c, chat, &login))?;
    sessions.remove_guest(chat, &login);
    Ok(())
}
