//! What the proxy reads from and writes to the app's database: the Trim prompts switch, and each prompt's size.
//! Neither may stop a request from being relayed, so a database that cannot be opened is passed over.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use super::enabled;
use crate::db;

/// The app's database file.
pub(super) fn settings_db() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    Path::new(&home).join(format!(
        "Library/Application Support/{}/harness.db",
        crate::identifier()
    ))
}

/// Whether the switch in the database at `path` is on; on when it cannot be read.
pub(super) fn trims(path: &Path) -> bool {
    let read = || {
        let c =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(db::err)?;
        enabled(&c)
    };
    read().unwrap_or(true)
}

/// Saves a prompt's size to the database at `path` (`db::record_prompt_size`); nothing when it cannot be written.
pub(super) fn record_size(path: &Path, bytes_in: usize, bytes_out: usize) {
    let write = || {
        let c = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(db::err)?;
        c.busy_timeout(Duration::from_secs(1)).map_err(db::err)?;
        db::record_prompt_size(&c, bytes_in, bytes_out)
    };
    let _ = write();
}
