//! Fetching an email's attached file from Gmail. Saving it is shared with the other email services (email/attachments.rs).

use super::message::{data, decoded, part};
use super::MESSAGES;
use crate::google::api::{CallError, Google};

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
