//! Links made with the Go helper, whose session file this helper cannot read.

use std::path::Path;

/// This helper's session, under a name of its own so that it never opens the Go helper's.
pub const SESSION_FILE: &str = "linked-device.db";
/// The Go helper's session, with SQLite's files beside it.
const GO_SESSION_FILES: [&str; 4] = ["session.db", "session.db-wal", "session.db-shm", "session.db-journal"];

/// Removes a session left by the Go helper. True when there was one and no session of this helper's replaces it, so
/// the account has to be linked again.
pub fn remove_go_session(folder: &Path) -> bool {
    let found = folder.join(GO_SESSION_FILES[0]).exists();
    for name in GO_SESSION_FILES {
        let file = folder.join(name);
        if let Err(e) = remove_if_present(&file) {
            log::warn!("could not remove {}: {e}", file.display());
        }
    }
    found && !folder.join(SESSION_FILE).exists()
}

/// Removes `file`; a file that is already gone is no error.
pub fn remove_if_present(file: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}
