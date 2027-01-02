//! Sending a reply: Harness asks the Messages app to send it to the chat, by the chat's id, so a group gets it too. The
//! script is a file of its own and the text and id are its arguments, so nothing in them is read as part of it, and a
//! text that starts with `-` is not read as an option of `osascript`. macOS asks the user once whether Harness may
//! control Messages.

use std::path::Path;
use std::process::Command;

const SCRIPT: &str = "on run {replyText, chatId}\n\ttell application \"Messages\" to send replyText to chat id chatId\nend run\n";
/// The error `osascript` gives when macOS did not let it control Messages.
const NOT_ALLOWED: &str = "-1743";
/// The error it gives when Messages has no such chat.
const NO_SUCH_CHAT: &str = "-1728";

#[derive(Debug, PartialEq)]
pub enum SendError {
    /// macOS did not let Harness control Messages: Automation is off for it.
    NotAllowed,
    Other(String),
}

impl SendError {
    pub fn to_text(&self) -> String {
        match self {
            SendError::NotAllowed => "macOS did not let Harness control Messages. Allow it in System Settings, then send again.".into(),
            SendError::Other(e) => e.clone(),
        }
    }
}

/// Sends `text` to the chat `chat_id` with the `osascript` program at `osascript`; the script is kept in `folder`.
pub fn send(osascript: &Path, folder: &Path, chat_id: &str, text: &str) -> Result<(), SendError> {
    let script = folder.join("send-reply.applescript");
    let written = std::fs::create_dir_all(folder).and_then(|_| std::fs::write(&script, SCRIPT));
    written.map_err(|e| SendError::Other(format!("Could not write the script that sends the reply: {e}")))?;
    let output = Command::new(osascript).arg(&script).arg(text).arg(chat_id).output().map_err(|e| SendError::Other(format!("Could not run osascript: {e}")))?;
    if output.status.success() {
        return Ok(());
    }
    Err(error_in(&String::from_utf8_lossy(&output.stderr)))
}

fn error_in(said: &str) -> SendError {
    if said.contains(NOT_ALLOWED) {
        return SendError::NotAllowed;
    }
    if said.contains(NO_SUCH_CHAT) {
        return SendError::Other("Messages does not have this chat any more. Reply in the Messages app.".into());
    }
    SendError::Other(format!("Messages did not send the reply: {}", said.trim()))
}

#[cfg(test)]
#[path = "send_tests.rs"]
mod tests;
