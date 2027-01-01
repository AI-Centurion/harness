//! The comment tabs in Collaborate: the Jira issues and GitHub issues and pull requests that involve the user, their
//! comments, reading, ending and replying to them. They are the owner's alone: reads are Private and changes Write in
//! access.rs, so no guest or reader sees them.

use tauri::State;

use crate::db::{self, CommentThread, ThreadComment};
use crate::{comment_threads, with_db, Db};

/// The open tabs, oldest first.
#[tauri::command(async)]
pub(crate) fn comment_threads(db: State<Db>) -> Result<Vec<CommentThread>, String> {
    with_db(&db, db::open_comment_threads)
}

/// The tab's comments, oldest first.
#[tauri::command(async)]
pub(crate) fn comment_thread_comments(db: State<Db>, id: i64) -> Result<Vec<ThreadComment>, String> {
    with_db(&db, |c| db::comment_thread_comments(c, id))
}

/// Marks the tab's comments read.
#[tauri::command(async)]
pub(crate) fn read_comment_thread(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::read_comment_thread(c, id))
}

/// Closes the tab until a newer comment from someone else opens it again.
#[tauri::command(async)]
pub(crate) fn end_comment_thread(db: State<Db>, id: i64) -> Result<(), String> {
    with_db(&db, |c| db::end_comment_thread(c, id))
}

/// Posts `text` as the user's comment on the tab's issue or pull request; the reply box's Comment button.
#[tauri::command(async)]
pub(crate) fn reply_to_comment_thread(db: State<Db>, id: i64, text: String) -> Result<(), String> {
    comment_threads::reply(&db, id, &text)
}
