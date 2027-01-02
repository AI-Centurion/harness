//! The photos and files of iPhone Messages, opened from where Messages keeps them. Each is copied into Harness's own
//! folder first, as getting one ready to open (media_file.rs) writes beside it, and Messages' folder is not written to.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use super::super::media_file::{self, MediaFile};
use super::super::store::Message;

/// The message's file, copied into `copies` and ready to open. `home` is the user's home folder, which a path that
/// starts with `~` is in.
pub fn open(message: &Message, home: &Path, copies: &Path) -> Result<MediaFile, String> {
    let original = in_home(&message.service_data, home);
    let copy = copies.join(message.id.to_string());
    if !copy.exists() {
        std::fs::create_dir_all(copies).map_err(|e| e.to_string())?;
        // Under a name of its own until it is whole, as the screen and Claude may ask for the same file at once.
        let unfinished = copies.join(format!("{}.{}", message.id, uuid::Uuid::new_v4()));
        match std::fs::copy(&original, &unfinished) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Err("This file is still in iCloud. Open the chat in Messages on this Mac to download it, then try again.".into()),
            Err(e) if e.kind() == ErrorKind::PermissionDenied => return Err("Harness needs Full Disk Access to open this file.".into()),
            Err(e) => return Err(format!("Could not open this file: {e}")),
            Ok(_) => std::fs::rename(&unfinished, &copy).map_err(|e| e.to_string())?,
        }
    }
    media_file::ready_to_open(&copy, &message.mime, &message.file_name)
}

fn in_home(path: &str, home: &Path) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(inside) => home.join(inside),
        None => PathBuf::from(path),
    }
}
