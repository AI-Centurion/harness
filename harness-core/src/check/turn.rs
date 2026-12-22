//! One `check` at a time on this Mac: a test run or a Rust build uses every core, so several at once each take many
//! times as long and leave the Mac short of memory.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

/// How long a check waits for its turn before it runs anyway: with the check itself, it stays under the 10 minutes an
/// agent's command may take.
pub const LONGEST_WAIT: Duration = Duration::from_secs(5 * 60);

/// How often a waiting check looks whether it is its turn.
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// Waits until no other process holds the lock file `path`, for at most `longest`, saying so through `say`. The turn
/// lasts until the file given is dropped or the process ends. None when the wait ran out or the file cannot be locked:
/// the check then runs without a turn.
pub fn take(path: &Path, longest: Duration, say: &dyn Fn(&str)) -> Option<File> {
    let file = OpenOptions::new().create(true).truncate(false).write(true).open(path).ok()?;
    let start = Instant::now();
    let mut waiting = false;
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(TryLockError::Error(_)) => return None,
            Err(TryLockError::WouldBlock) if start.elapsed() >= longest => {
                say(&format!("Still not free after {}s: running at the same time as the other check.", longest.as_secs()));
                return None;
            }
            Err(TryLockError::WouldBlock) => {}
        }
        if !waiting {
            say(&format!("Waiting for another check on this Mac to finish, for at most {}s.", longest.as_secs()));
            waiting = true;
        }
        std::thread::sleep(LOOK_AGAIN);
    }
    if waiting {
        say(&format!("Waited {}s.", start.elapsed().as_secs()));
    }
    Some(file)
}
