//! An email's attached files: saved for the user, or kept beside Harness's data for Claude to read.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::message::{data, decoded, part};
use super::MESSAGES;
use crate::google::api::{CallError, Google};
use crate::google::copies::file_name;

/// The content of the file that is part `id` of the email `message`.
pub fn read(google: &Google, message: &str, id: &str) -> Result<Vec<u8>, CallError> {
    let email = google.get(&format!("{MESSAGES}/{message}"), &[("format", "full")])?;
    let missing = || CallError::Other("The email no longer has this file.".into());
    let file = part(&email["payload"], id).ok_or_else(missing)?;
    if let Some(content) = data(file) {
        return Ok(content);
    }
    let attachment = file["body"]["attachmentId"].as_str().ok_or_else(missing)?;
    let answer = google.get(&format!("{MESSAGES}/{message}/attachments/{attachment}"), &[])?;
    answer["data"].as_str().and_then(decoded).ok_or_else(missing)
}

/// Where the copy of a file for Claude goes, inside `folder`.
pub fn copy_path(folder: &Path, message: &str, part: &str, name: &str) -> PathBuf {
    folder.join(file_name(message)).join(file_name(part)).join(file_name(name))
}

/// Marks a saved file as from the internet, so macOS checks it before it first opens, as with a browser's downloads.
pub fn mark_as_downloaded(path: &Path) {
    // Best effort: the file is the user's even when it cannot be marked.
    let _ = Command::new("/usr/bin/xattr").args(["-w", "com.apple.quarantine", "0081;00000000;Harness;"]).arg(path).status();
}
