//! The lock that lets one working tree on this Mac run its checks at a time, so agents' checks do not slow each other
//! down until they time out. Harness's own `npm run e2e` (package.json) holds the same file with `lockf`.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// The file locked while checks run; it stays, empty, when they end.
pub(super) fn checks_lock_path(home: &str) -> PathBuf {
    Path::new(home).join("Library/Caches/harness-checks.lock")
}

/// Locks the file at `path`, first calling `on_wait` when another process holds it, then waiting for that one. The lock
/// goes when the file is dropped or this process ends.
pub(super) fn lock_checks(path: &Path, on_wait: impl FnOnce()) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let file = OpenOptions::new().create(true).truncate(false).write(true).open(path)?;
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            on_wait();
            file.lock()?;
        }
        Err(TryLockError::Error(e)) => return Err(e),
    }
    Ok(file)
}
