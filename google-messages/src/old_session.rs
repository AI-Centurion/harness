//! What the Go helper left in the folder: its session, which this helper cannot read, and the files it received.

use std::path::Path;

use crate::private_files::{remove_folder_if_present, remove_if_present};

/// The Go helper's session, with SQLite's files beside it.
const GO_SESSION_FILES: [&str; 4] = [
    "session.db",
    "session.db-wal",
    "session.db-shm",
    "session.db-journal",
];
/// The files the Go helper received.
const GO_MEDIA_FOLDER: &str = "media";

/// Removes what the Go helper left. True when it had a session, so the account has to be signed in again.
pub fn remove_go_session(folder: &Path) -> bool {
    let found = folder.join(GO_SESSION_FILES[0]).exists();
    for name in GO_SESSION_FILES {
        remove_if_present(&folder.join(name));
    }
    remove_folder_if_present(&folder.join(GO_MEDIA_FOLDER));
    found
}
