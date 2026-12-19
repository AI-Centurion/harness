//! An agent's process group: its account, whether it is alive, and stopping it.

use super::*;

/// The account agent `handle` was last started on.
pub fn account(handle: &str) -> Option<String> {
    std::fs::read_to_string(dir(handle).ok()?.join("account")).ok()
}

/// The kind of the account agent `handle` was last started on: Claude when the agent predates the `kind` file.
pub(super) fn kind(handle: &str) -> Kind {
    let saved = dir(handle)
        .ok()
        .and_then(|d| std::fs::read_to_string(d.join("kind")).ok());
    saved
        .and_then(|k| serde_json::from_str(&k).ok())
        .unwrap_or_default()
}

/// The agent's process group, if it is still running. The group leader's command line must name the agent's inbox,
/// so a pid reused by another program after a restart of the Mac never counts.
pub(super) fn group(handle: &str) -> Option<i32> {
    let dir = dir(handle).ok()?;
    let pgid: i32 = std::fs::read_to_string(dir.join("pid"))
        .ok()?
        .trim()
        .parse()
        .ok()
        .filter(|p| *p > 1)?;
    // SAFETY: signal 0 only checks that the group exists.
    if unsafe { libc::killpg(pgid, 0) } != 0 {
        return None;
    }
    let out = Command::new("ps")
        .args(["-ww", "-o", "command=", "-p", &pgid.to_string()])
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .contains(&*dir.join("inbox.jsonl").to_string_lossy())
        .then_some(pgid)
}

pub fn alive(handle: &str) -> bool {
    group(handle).is_some()
}

/// Ends agent `handle`: its shell, `tail` and `claude`.
pub fn stop(handle: &str) -> Result<(), String> {
    if let Some(pgid) = group(handle) {
        // SAFETY: plain kill(2) on a group checked to be this agent's.
        unsafe { libc::killpg(pgid, libc::SIGTERM) };
        // Waits up to 3 s, so a restart right after does not find the agent still running.
        for _ in 0..30 {
            if !alive(handle) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        unsafe { libc::killpg(pgid, libc::SIGKILL) };
    }
    Ok(())
}

/// The handles of the agents running now.
pub fn live() -> HashSet<String> {
    let Some(Ok(entries)) = ROOT.get().map(std::fs::read_dir) else {
        return HashSet::new();
    };
    entries
        .flatten()
        .filter_map(|e| Some(format!("{PREFIX}{}", e.file_name().to_str()?)))
        .filter(|h| alive(h))
        .collect()
}
