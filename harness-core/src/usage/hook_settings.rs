//! The Claude Code settings that make this binary every session's status line and hooks.

use super::*;

/// The `--settings` JSON that makes `command_binary` the status line, the rate-limit hook, the hook of every other failed
/// turn, the hook of every turn's end and the hook of every compaction's start, writing into `dir`, and lets sandboxed
/// commands reach the secrets socket and write where builds write (`writable_paths`).
pub fn settings(dir: &Path) -> Result<String, String> {
    let exe = crate::command_binary(std::env::current_exe().map_err(|e| e.to_string())?);
    let run = |what: &str| {
        format!(
            "{} {what} {}",
            crate::tmux::shell_quote(&exe.to_string_lossy()),
            crate::tmux::shell_quote(&dir.to_string_lossy())
        )
    };
    Ok(json!({
        "statusLine": { "type": "command", "command": run("statusline") },
        "hooks": { "StopFailure": [
            { "matcher": "rate_limit", "hooks": [{ "type": "command", "command": run("limit-hit") }] },
            // No matcher: every error type, the usage limit too.
            { "hooks": [{ "type": "command", "command": run("stop-failure") }] }
        ], "Stop": [
            // The end of every turn that did not fail.
            { "hooks": [{ "type": "command", "command": run("turn-end") }] }
        ], "PreCompact": [
            // No matcher: `auto` and `manual` alike.
            { "hooks": [{ "type": "command", "command": run("compact-start") }] }
        ] },
        "sandbox": {
            // So `harness secret request` reaches the app from a sandboxed Bash command.
            "network": { "allowUnixSockets": crate::secrets::socket_paths() },
            "filesystem": { "allowWrite": writable_paths(Path::new(&std::env::var("HOME").unwrap_or_default())) }
        }
    })
    .to_string())
}

/// Where a sandboxed command may write besides its working folder, under `home`: cargo's registry and git checkouts in
/// `~/.cargo`, the build caches a slot's `target` links to (git `caches_root`), outside the slot, and the servers'
/// copies of working trees (`servers::servers_root`), which `harness server` makes and its server writes in.
pub(super) fn writable_paths(home: &Path) -> [String; 3] {
    [home.join(".cargo"), crate::git::caches_root(home), crate::servers::servers_root(home)].map(|p| p.to_string_lossy().into_owned())
}
