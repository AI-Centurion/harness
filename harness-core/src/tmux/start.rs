//! Starting a worker in a tmux session under an account.

use super::*;

/// Sets the session's own environment (never the global one, so other sessions do not get it): `HARNESS_ACCOUNT`, the
/// compaction thresholds above, the PATH agents start with (`search_path::for_agents`: a tmux server started earlier
/// keeps the PATH it started with), and the variables that sign in to `login`'s account. A variable the login unsets
/// is marked with `-r`, so the session's next pane starts without it even when tmux's global environment has it.
/// Sent on tmux's stdin, so the token or key is never on a command line. accounts.rs allows no `'` in a name, token
/// or key.
pub(super) fn set_account(session: &str, login: &Login) -> Result<(), String> {
    let account = &login.account;
    let mut commands = format!("set-environment -t '={session}' HARNESS_ACCOUNT '{account}'\n");
    commands += &format!("set-environment -t '={session}' CLAUDE_CODE_AUTO_COMPACT_WINDOW {AUTO_COMPACT_WINDOW}\n");
    commands += &format!("set-environment -t '={session}' CLAUDE_CODE_IDLE_COMPACT_MIN_TOKENS {IDLE_COMPACT_MIN_TOKENS}\n");
    commands += &path_command(session, &crate::search_path::for_agents());
    for (name, value) in &login.env {
        commands += &match value {
            Some(v) => format!("set-environment -t '={session}' {name} '{v}'\n"),
            None => format!("set-environment -r -t '={session}' {name}\n"),
        };
    }
    tmux_stdin(&commands).map_err(|e| format!("Could not give the session the account: {e}"))
}

/// The command that sets session `session`'s PATH to `path`, leaving out empty folders and those with a `'` or a line
/// break, which cannot go inside tmux's quotes; empty when no folder is left.
pub(super) fn path_command(session: &str, path: &str) -> String {
    let dirs: Vec<&str> = path.split(':').filter(|d| !d.is_empty() && !d.contains(['\'', '\n'])).collect();
    if dirs.is_empty() {
        return String::new();
    }
    format!("set-environment -t '={session}' PATH '{}'\n", dirs.join(":"))
}

/// The account the session's next pane starts on, as `set_account` left it; None for a session started without one.
pub fn account(session: &str) -> Option<String> {
    let out = tmux(&["show-environment", "-t", &format!("={session}"), "HARNESS_ACCOUNT"]).ok()?;
    let line = String::from_utf8_lossy(&out.stdout);
    Some(line.trim().strip_prefix("HARNESS_ACCOUNT=")?.to_string()).filter(|_| out.status.success())
}

/// The session's first pane: its lowest pane id, as tmux ids only grow.
pub(super) fn lowest_pane(session: &str) -> Result<String, String> {
    let out = tmux(&["list-panes", "-s", "-t", &format!("={session}"), "-F", "#{pane_id}"])?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|p| Some((p.strip_prefix('%')?.parse::<u64>().ok()?, p.to_string())))
        .min()
        .map(|(_, p)| p)
        .ok_or_else(|| format!("The tmux session {session} has ended.").into())
}

/// The shell tmux starts in a new pane.
pub(super) fn default_shell() -> String {
    tmux(&["show-options", "-gv", "default-shell"])
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into())
}

/// The arguments for `respawn-pane` or `new-session` that run `command` in `shell` as an interactive login shell, so
/// it finds what the user's shell setup puts on the PATH, then leave that shell open in the pane once `command` ends.
/// Typing the command into a fresh shell instead loses it: keys that arrive before the shell reads them go through the
/// terminal's line buffer, which on macOS drops everything past 1024 bytes.
pub(super) fn pane_command(shell: &str, command: &str) -> Vec<String> {
    let rest = format!("{command}; exec {} -l", shell_quote(shell));
    [shell, "-l", "-i", "-c", &rest].map(String::from).to_vec()
}

/// Starts a queue worker (queue.rs): `command` in a new detached session `name` in `folder`, signed in with `login`, and
/// returns its pane id. Unlike a cloud session's, no shell is left in the pane, so it closes when `claude` ends.
pub fn start_worker(name: &str, folder: &str, login: &Login, command: &str) -> Result<String, String> {
    // A debug build's workers get its prefix, so their names never meet the installed app's `queue-item-<id>`.
    let name = &if cfg!(debug_assertions) { format!("{PREFIX}{name}") } else { name.to_string() };
    tmux_ok(&["new-session", "-d", "-s", name, "-c", folder])?;
    let target = format!("={name}:");
    let shell = default_shell();
    let run = || -> Result<String, String> {
        // The pane's shell started before the environment was set, so it is started again, running the command.
        set_account(name, login)?;
        tmux_ok(&["respawn-pane", "-k", "-t", &target, &shell, "-l", "-i", "-c", command])?;
        let out = tmux(&["display-message", "-p", "-t", &target, "#{pane_id}"])?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|p| out.status.success() && p.starts_with('%')).ok_or_else(|| "The worker ended as it started.".to_string())
    };
    run().inspect_err(|_| kill(name))
}

/// Runs `command` afresh in a queue worker's pane `pane` of tmux session `session`, signed in with `login`, as `start_worker`
/// does: -k ends the Claude running there, and the new shell gets the session's environment as just set.
pub fn restart(session: &str, pane: &str, login: &Login, command: &str) -> Result<(), String> {
    check_pane(pane)?;
    set_account(session, login)?;
    tmux_ok(&["respawn-pane", "-k", "-t", pane, &default_shell(), "-l", "-i", "-c", command])
}
