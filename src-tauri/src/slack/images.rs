//! The images in a Slack tab's messages, downloaded with the user token into the Slack image cache
//! (attachments.rs `cache_slack`): as `data:` URLs for the tab, as paths for the thread's Claude to read, and as bytes
//! for the triager.

use std::collections::HashMap;

use tauri::{AppHandle, Manager};

use super::{files, token};
use crate::db::{self, SlackFile, SlackMessage};
use crate::{attachments, with_db, Db};

/// An image's path in the cache and its bytes, downloaded first when it is not there.
pub fn fetch(app: &AppHandle, file: &SlackFile) -> Result<(String, Vec<u8>), String> {
    attachments::cache_slack(app, &file.id, || {
        files::download(&token::access(&app.state::<Db>())?, &file.url)
    })
}

/// The cached path of each image in `messages`, by Slack file id; an image that could not be downloaded has none.
pub fn paths(app: &AppHandle, messages: &[SlackMessage]) -> HashMap<String, String> {
    let all = messages.iter().flat_map(|m| &m.files);
    all.filter_map(|f| fetch(app, f).ok().map(|(path, _)| (f.id.clone(), path)))
        .collect()
}

/// The image `file` of the tab `thread`, as a `data:` URL; only an image one of its messages carries.
pub fn data_url(app: &AppHandle, thread: i64, file: &str) -> Result<String, String> {
    let messages = with_db(&app.state::<Db>(), |c| db::slack_messages(c, thread))?;
    let found = messages
        .iter()
        .flat_map(|m| &m.files)
        .find(|f| f.id == file)
        .ok_or("This image is not in the conversation.")?;
    attachments::data_url(&fetch(app, found)?.1)
}

/// The media type of a cached image, from the extension the cache gave it.
pub fn media_type(path: &str) -> &'static str {
    match path.rsplit('.').next() {
        Some("png") => "image/png",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => "image/jpeg",
    }
}
