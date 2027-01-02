//! An email's attached files, whichever service it came from: saved for the user, or kept beside Harness's data for
//! Claude to read. Each service fetches the file's content its own way.

use std::path::{Path, PathBuf};
use std::process::Command;

use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use super::super::store::Message;
use super::Attachment;
use crate::commands::settings::data_dir;
use crate::google::copies::{file_name, free_path};

/// The file `part` of the email `message`, which it must have.
pub fn find<'a>(message: &'a Message, part: &str) -> Result<&'a Attachment, String> {
    let email = message.email.as_ref().ok_or("This message is not an email.")?;
    email.attachments.iter().find(|a| a.part == part).ok_or_else(|| "The email has no such file.".into())
}

/// Saves `content` as the file `name` in Downloads and shows it in Finder.
pub fn save_in_downloads(app: &AppHandle, name: &str, content: &[u8]) -> Result<(), String> {
    let path = free_path(&app.path().download_dir().map_err(|e| e.to_string())?, name);
    std::fs::write(&path, content).map_err(|e| format!("Could not save the file: {e}"))?;
    mark_as_downloaded(&path);
    app.opener().reveal_item_in_dir(&path).map_err(|e| format!("Saved as {}, which Finder could not show: {e}", path.display()))
}

/// The path of Claude's copy of the email's attached file `index`, in the folder of the service `service`. `read`
/// fetches the file's content when there is no copy yet.
pub fn claude_copy(app: &AppHandle, service: &str, message: &Message, index: usize, read: impl FnOnce(&Attachment) -> Result<Vec<u8>, String>) -> Result<PathBuf, String> {
    let file = message.email.as_ref().and_then(|e| e.attachments.get(index)).ok_or("The email has no such file.")?;
    let path = copy_path(&data_dir(app)?.join(service), &message.service_id, &file.part, &file.file_name);
    if !path.exists() {
        let content = read(file)?;
        std::fs::create_dir_all(path.parent().ok_or("No folder for the file.")?).map_err(|e| e.to_string())?;
        std::fs::write(&path, content).map_err(|e| e.to_string())?;
    }
    Ok(path)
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

#[cfg(test)]
mod tests {
    use super::copy_path;

    #[test]
    fn a_copy_stays_inside_its_folder_whatever_the_file_is_called() {
        let path = copy_path("/data/gmail".as_ref(), "m2", "1", "../../evil.sh");
        assert_eq!(path.strip_prefix("/data/gmail").unwrap().components().count(), 3);
    }
}
