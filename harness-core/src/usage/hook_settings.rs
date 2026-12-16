//! The Claude Code settings that make this binary every session's status line and hooks.

use super::*;

/// The `--settings` JSON that makes `hook_binary` the status line, the rate-limit hook, the hook of every other failed
/// turn and the hook of every turn's end, writing into `dir`, and lets sandboxed commands reach the secrets socket.
pub fn settings(dir: &Path) -> Result<String, String> {
    let exe = hook_binary(std::env::current_exe().map_err(|e| e.to_string())?);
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
        ] },
        // So `harness secret request` reaches the app from a sandboxed Bash command.
        "sandbox": { "network": { "allowUnixSockets": crate::secrets::socket_paths() } }
    })
    .to_string())
}

/// The binary Claude Code runs as the status line and hooks: `harness-command` next to the running binary `exe`, which
/// starts without loading the app's window libraries; `exe` itself when it is missing, as in a build without it.
pub(super) fn hook_binary(exe: PathBuf) -> PathBuf {
    let command = exe.with_file_name("harness-command");
    if command.is_file() { command } else { exe }
}
