//! Opening a user-facing server in the user's browser on its first start: not when it restarts under its name.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

/// Waits up to 30 s (60 tries half a second apart) for the address in `$1` to answer, then opens it either way.
const WAIT_THEN_OPEN: &str = r#"for _ in $(seq 60); do curl -s -o /dev/null --max-time 2 "$1" && break; sleep 0.5; done; exec open "$1""#;

/// Whether a start opens the server in the browser: only a user-facing one, and only when no server of the project
/// still runs under its name, so a restart leaves the user's tab as it is.
pub(super) fn should_open(user_facing: bool, old_running: bool) -> bool {
    user_facing && !old_running
}

/// Opens `url` in the user's browser once it answers (`WAIT_THEN_OPEN`), in a process of its own that `harness
/// server` does not wait for, so the user does not land on a page that cannot connect while the server boots.
pub fn open_in_browser(url: &str) {
    let opener = Command::new("/bin/sh")
        .args(["-c", WAIT_THEN_OPEN, "sh", url])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
    // The server runs either way; the user can open its address from the project's row.
    drop(opener);
}
