//! `harness conversation move <project>`: a conversation asks to carry on in another project. Works on the database,
//! without the app; the app's queue loop (src-tauri queue/conversation_move.rs) starts the new conversation and ends
//! this one.

use super::{app_db_in, caller_pane, find_project};
use crate::db;

/// `harness conversation move <project name or id>`, run by a conversation, found from `caller_pane`: records that it
/// moves to that project, and says what happens next.
pub fn conversation_move(args: &[String]) -> Result<String, String> {
    conversation_move_in(
        std::env::var("HOME").ok().as_deref(),
        caller_pane().as_deref(),
        args,
    )
}

/// `conversation_move` with the home folder `home`, None when HOME is not set, run from tmux pane `pane`.
fn conversation_move_in(
    home: Option<&str>,
    pane: Option<&str>,
    args: &[String],
) -> Result<String, String> {
    let [project] = args else {
        return Err(crate::usage("conversation move"));
    };
    let pane =
        pane.ok_or("Not run by Harness: only a Harness conversation can move to another project.")?;
    let conn = app_db_in(home.ok_or("HOME is not set.")?)?;
    let item = db::pane_item(&conn, pane)?
        .map(|id| db::queue_item(&conn, id))
        .transpose()?;
    let item = item.filter(|i| i.state == "talking").ok_or(
        "This pane is not a Harness conversation: only a conversation can move to another project.",
    )?;
    let projects = db::visible_projects(&conn, false)?;
    let target = find_project(&projects, project)?;
    if target.id == item.project_id {
        return Err(format!("This conversation is already in {}.", target.name));
    }
    db::add_pending_move(&conn, item.id, &target.id)?;
    Ok(format!(
        "Harness moves this conversation to {} within a few seconds: it starts a new conversation there that picks up from this one, then ends this one.",
        target.name
    ))
}

#[cfg(test)]
mod tests;
