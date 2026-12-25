//! Listing, showing and killing tmux sessions and panes.

use super::*;

/// Ends the tmux session `name`; one already gone is not an error.
pub fn kill(name: &str) {
    let _ = tmux(&["kill-session", "-t", &format!("={name}")]);
}

/// Closes the tmux pane `pane` (`%<number>`), which ends the program in it at once; nothing is typed into it.
/// A `json:` agent's process group is ended instead.
pub fn kill_pane(pane: &str) -> Result<(), String> {
    if crate::agent::is_json(pane) {
        return crate::agent::stop(pane);
    }
    check_pane(pane)?;
    tmux_ok(&["kill-pane", "-t", pane])
}

/// Makes tmux pane `pane` (`%<number>`) the current pane of its window, and that window the current one of its
/// session, so a terminal attached to the session shows it. Returns the session's name.
pub fn show_pane(pane: &str) -> Result<String, String> {
    if crate::agent::is_json(pane) {
        return Err("This agent runs without a terminal.".into());
    }
    check_pane(pane)?;
    tmux_ok(&["select-window", "-t", pane])?;
    tmux_ok(&["select-pane", "-t", pane])?;
    pane_session(pane).ok_or_else(|| "That agent's tmux pane is gone.".to_string())
}

/// The name of the tmux session holding pane `pane` (`%<number>`); None when the pane is gone.
pub fn pane_session(pane: &str) -> Option<String> {
    let out = tmux(&["display-message", "-p", "-t", pane, "#{session_name}"]).ok()?;
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| out.status.success() && !s.is_empty())
}

/// Names of every tmux session of this build (a debug build's all start `harness-dev-`, see `start_worker`); none when
/// tmux is missing or no tmux server is running.
pub fn sessions() -> Vec<String> {
    match tmux(&["list-sessions", "-F", "#{session_name}"]) {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|s| s.starts_with("harness-dev-") == cfg!(debug_assertions))
            .map(String::from)
            .collect(),
        _ => Vec::new(),
    }
}

/// The session name and the first process's id of each tmux pane; none when tmux is missing or not running.
pub fn first_processes() -> Vec<(String, i32)> {
    match tmux(&["list-panes", "-a", "-F", "#{pane_pid} #{session_name}"]) {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).lines().filter_map(first_process).collect(),
        _ => Vec::new(),
    }
}

/// The session name and process id in `line`, `<process id> <session name>`.
fn first_process(line: &str) -> Option<(String, i32)> {
    let (id, session) = line.split_once(' ')?;
    Some((session.to_string(), id.parse().ok()?))
}
