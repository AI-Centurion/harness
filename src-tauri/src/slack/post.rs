//! Posting the user's reply from a Slack tab, as the user: into the thread, or to the channel or direct message when
//! the tab's replies go there. Only the reply box's Send button calls this; Claude never posts.

use std::path::Path;

use tauri::{AppHandle, Manager};

use super::files::{self, Place, Upload};
use super::token;
use crate::db::{self, REPLY_CHANNEL};
use crate::{attachments, with_db, Db};

/// Posts `text` and the saved images at `images` (attachments.rs `save`) to the tab `thread`'s conversation.
pub fn reply(app: &AppHandle, thread: i64, text: &str, images: &[String]) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() && images.is_empty() {
        return Err("Write a reply or add an image first.".into());
    }
    if images.iter().any(|p| !attachments::is_saved(app, p)) {
        return Err("An image to post is no longer on the Mac.".into());
    }
    let db = app.state::<Db>();
    let thread = with_db(&db, |c| db::slack_thread(c, thread))?;
    let place = Place {
        channel: &thread.channel,
        thread_ts: (thread.reply_to != REPLY_CHANNEL).then_some(thread.thread_ts.as_str()),
    };
    let uploads: Vec<Upload> = images
        .iter()
        .map(|path| Upload {
            name: name(path),
            path,
        })
        .collect();
    files::post(&token::access(&db)?, &place, &escape(text), &uploads)
}

/// The file name Slack shows for a saved image.
pub(super) fn name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("image")
}

/// `text` with the three characters Slack's markup reserves escaped, so a `<` the user typed is not read as a link or
/// a mention.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
