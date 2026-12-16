//! The Claude Code settings that make this binary every session's status line and hooks.

use super::*;

/// The `--settings` JSON that makes `hook_binary` the status line, the rate-limit hook, the hook of every other failed
/// turn and the hook of every turn's end, writing into `dir`, and lets sandboxed commands reach the secrets socket and
/// write where builds write (`writable_paths`).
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
        "sandbox": {
            // So `harness secret request` reaches the app from a sandboxed Bash command.
            "network": { "allowUnixSockets": crate::secrets::socket_paths() },
            "filesystem": { "allowWrite": writable_paths(Path::new(&std::env::var("HOME").unwrap_or_default())) }
        }
    })
    .to_string())
}

/// Where a sandboxed command may write besides its working folder, under `home`: cargo's registry and git checkouts in
/// `~/.cargo`, and the build caches a slot's `target` links to (git `caches_root`), outside the slot.
pub(super) fn writable_paths(home: &Path) -> [String; 2] {
    [home.join(".cargo"), crate::git::caches_root(home)].map(|p| p.to_string_lossy().into_owned())
}

/// The binary Claude Code runs as the status line and hooks: `harness-command` next to the running binary `exe`, which
/// starts without loading the app's window libraries; `exe` itself when it is missing, as in a build without it.
pub(super) fn hook_binary(exe: PathBuf) -> PathBuf {
    let command = exe.with_file_name("harness-command");
    if command.is_file() { command } else { exe }
}
