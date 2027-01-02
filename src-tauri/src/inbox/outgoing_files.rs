//! The photos and files the user attaches to a reply in a text chat, on their way to the phone. A web page's file
//! picker gives bytes, not a path, so the page hands each file over in parts (`add_part`), as ordinary commands that the
//! phone page can carry too. Harness names each file itself and keeps the name the recipient sees beside it; sending
//! names a file saved here by its id, never a path.

use std::collections::HashMap;
use std::fs::{DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::PathBuf;
use std::sync::Mutex;

/// The largest file a text chat sends, in bytes. Source: `LARGEST_FILE` in google-messages/src/commands/send_file.rs,
/// in a separate Cargo package; the client refuses anything larger.
pub const LARGEST_FILE: u64 = 100 * 1024 * 1024;
pub const TOO_LARGE: &str = "Not added: too large to send in a text chat";
const GONE: &str = "This attachment is no longer on the Mac. Remove it and attach it again.";

/// A file being saved, or saved: the name the recipient sees, its size, and how many of its bytes are written.
struct OutgoingFile {
    name: String,
    size: u64,
    written: u64,
}

pub struct OutgoingFiles {
    folder: PathBuf,
    files: Mutex<HashMap<String, OutgoingFile>>,
}

impl OutgoingFiles {
    /// Keeps the files in `folder`, first deleting any an earlier run left there.
    pub fn new(folder: PathBuf) -> OutgoingFiles {
        let _ = std::fs::remove_dir_all(&folder);
        OutgoingFiles { folder, files: Mutex::default() }
    }

    /// Starts an empty file of `size` bytes, sent as `name`; its id, for `add_part`, `ready` and `remove`.
    pub fn create(&self, name: &str, size: u64) -> Result<String, String> {
        if size > LARGEST_FILE {
            return Err(TOO_LARGE.into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let fail = |e: std::io::Error| format!("Could not save the attachment on the Mac: {e}");
        DirBuilder::new().recursive(true).mode(0o700).create(&self.folder).map_err(fail)?;
        OpenOptions::new().write(true).create_new(true).mode(0o600).open(self.folder.join(&id)).map_err(fail)?;
        self.files.lock().unwrap().insert(id.clone(), OutgoingFile { name: name.into(), size, written: 0 });
        Ok(id)
    }

    /// Writes `part` at `offset`, which must be where the last part ended.
    pub fn add_part(&self, id: &str, offset: u64, part: &[u8]) -> Result<(), String> {
        let mut files = self.files.lock().unwrap();
        let file = files.get_mut(id).ok_or(GONE)?;
        if offset != file.written {
            return Err(format!("Expected the part at byte {}, not {offset}.", file.written));
        }
        if file.written + part.len() as u64 > file.size {
            return Err("The attachment is larger than it said.".into());
        }
        let fail = |e: std::io::Error| format!("Could not save the attachment on the Mac: {e}");
        OpenOptions::new().append(true).open(self.folder.join(id)).and_then(|mut f| f.write_all(part)).map_err(fail)?;
        file.written += part.len() as u64;
        Ok(())
    }

    /// The path of the whole saved file, and the name the recipient sees.
    pub fn ready(&self, id: &str) -> Result<(PathBuf, String), String> {
        let files = self.files.lock().unwrap();
        let file = files.get(id).ok_or(GONE)?;
        if file.written != file.size {
            return Err("The attachment is not all on the Mac yet.".into());
        }
        Ok((self.folder.join(id), file.name.clone()))
    }

    /// Deletes the file, once sent or removed from the reply.
    pub fn remove(&self, id: &str) {
        if self.files.lock().unwrap().remove(id).is_some() {
            let _ = std::fs::remove_file(self.folder.join(id));
        }
    }
}

#[cfg(test)]
#[path = "outgoing_files_tests.rs"]
mod tests;
