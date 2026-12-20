//! The file the installed app's stderr goes to. macOS discards the stderr of an app opened from Finder, the Dock or
//! the updater's restart, and with it every `eprintln!` and the message of a panic.

use std::fs::{File, OpenOptions};
use std::io::{IsTerminal, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};

/// The size at which the log is set aside as `harness.log.1`, replacing the one before it, when the app starts.
const FULL: u64 = 5 * 1024 * 1024;

/// `~/Library/Logs/<the app's identifier>/harness.log`, which Console lists under Log Reports.
pub(crate) fn path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    Path::new(&home).join("Library/Logs").join(harness_core::identifier()).join("harness.log")
}

/// Sends this process's stderr to the log from here on, starting with a line that says when the app started. Not for
/// a debug build, whose stderr `cargo tauri dev` shows, nor when a terminal is reading it. Best effort: without the
/// file the app runs as before.
pub(crate) fn start() {
    if !wanted() {
        return;
    }
    if let Ok(mut log) = open(&path(), FULL) {
        let _ = writeln!(log, "\nHarness started at {}, pid {}", now(), std::process::id());
        // SAFETY: both are open file descriptors of this process; `dup2` leaves `log` open, and closing it when it
        // drops leaves descriptor 2 on the file.
        unsafe { libc::dup2(log.as_raw_fd(), libc::STDERR_FILENO) };
    }
}

/// Whether this process's stderr goes to the log: true once `start` has run in an installed app.
pub(crate) fn wanted() -> bool {
    !cfg!(debug_assertions) && !std::io::stderr().is_terminal()
}

/// The local time now, as `2026-12-19 16:04:33 -0700`.
fn now() -> String {
    let mut text = [0u8; 32];
    // SAFETY: `localtime_r` fills the `tm` it is given, and `strftime` writes at most `text.len()` bytes into `text`
    // and returns how many.
    let written = unsafe {
        let seconds = libc::time(std::ptr::null_mut());
        let mut tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut tm);
        libc::strftime(text.as_mut_ptr().cast(), text.len(), c"%Y-%m-%d %H:%M:%S %z".as_ptr(), &tm)
    };
    String::from_utf8_lossy(&text[..written]).into_owned()
}

/// Opens the log at `path` to append to, making its folder, after setting a log of `full` bytes or more aside.
fn open(path: &Path, full: u64) -> std::io::Result<File> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    if std::fs::metadata(path).is_ok_and(|m| m.len() >= full) {
        std::fs::rename(path, path.with_extension("log.1"))?;
    }
    OpenOptions::new().create(true).append(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_is_appended_to_until_it_is_full_and_then_set_aside() {
        let dir = std::env::temp_dir().join(format!("harness-log-file-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("logs/harness.log");
        let aside = dir.join("logs/harness.log.1");
        writeln!(open(&path, 10).unwrap(), "one").unwrap();
        writeln!(open(&path, 10).unwrap(), "two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "one\ntwo\n");
        assert!(!aside.exists());
        writeln!(open(&path, 8).unwrap(), "three").unwrap();
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), "one\ntwo\n");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "three\n");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_time_is_written_as_a_date_a_time_and_an_offset() {
        let now = now();
        let parts: Vec<&str> = now.split(' ').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [10, 8, 5], "{now}");
    }
}
