//! One `check` at a time on this Mac: a test run or a Rust build uses every core, so several at once each take many
//! times as long and leave the Mac short of memory.

use std::fmt::Display;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a check waits for its turn before it gives up, well under the 10 minutes an agent's command may take.
pub const LONGEST_WAIT: Duration = Duration::from_secs(5 * 60);

/// How often a waiting check looks whether it is its turn.
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// Leave to run a check, until it is dropped or the process ends. It holds no lock where the file cannot be locked, so
/// that a check still runs there.
pub struct Turn {
    _lock: Option<File>,
}

/// Waits until no other process holds the lock file `path`, for at most `longest`, saying so through `say`. None when
/// the wait ran out.
pub fn take(path: &Path, longest: Duration, say: &dyn Fn(&str)) -> Option<Turn> {
    let without_lock = |e: &dyn Display| {
        say(&format!(
            "Could not wait for other checks on this Mac, so these run now: {e}"
        ));
        Some(Turn { _lock: None })
    };
    let file = match OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
    {
        Ok(file) => file,
        Err(e) => return without_lock(&e),
    };
    let start = Instant::now();
    let mut waiting = false;
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(TryLockError::Error(e)) => return without_lock(&e),
            Err(TryLockError::WouldBlock) if start.elapsed() >= longest => return None,
            Err(TryLockError::WouldBlock) => {}
        }
        if !waiting {
            say(&format!(
                "Waiting for another check on this Mac to finish, for at most {}s.",
                longest.as_secs()
            ));
            waiting = true;
        }
        std::thread::sleep(LOOK_AGAIN);
    }
    if waiting {
        say(&format!("Waited {}s.", start.elapsed().as_secs()));
    }
    Some(Turn { _lock: Some(file) })
}
