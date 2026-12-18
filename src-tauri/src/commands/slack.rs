//! The Slack tabs in Collaborate: the conversations that called on the user, their messages, reading and ending them.
//! Slack text is the owner's alone: reads are Private and changes Write in access.rs, so no guest or reader sees them.

use tauri::State;

use crate::db::{self, SlackMessage, SlackThread};
use crate::{with_db, Db};

/// The open tabs, oldest first.
#[tauri::command(async)]
pub(crate) fn slack_threads(db: State<Db>) -> Result<Vec<SlackThread>, String> {
    with_db(&db, db::open_slack_threads)
}

#[tauri::command(async)]
pub(crate) fn slack_thread_messages(db: State<Db>, id: i64) -> Result<Vec<SlackMessage>, String> {
    with_db(&db, |c| db::slack_messages(c, id))
}

/// Marks the tab's messages read.
#[tauri::command(async)]
pub(crate) fn read_slack_thread(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::read_slack_thread(c, id))
}

/// Closes the tab; a new mention in its conversation opens it again.
#[tauri::command(async)]
pub(crate) fn end_slack_thread(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::end_slack_thread(c, id))
}
