//! The Slack tokens in the macOS Keychain, through `/usr/bin/security`, with the token on its standard input or
//! output, never on a command line.

use std::io::Write;
use std::process::{Command, Stdio};

const SECURITY: &str = "/usr/bin/security";
/// The Keychain service the tokens are saved under. A dev build keeps its sign-in in its own data folder, so it keeps
/// its tokens apart too: sharing them, its sign-in, sign-out or renewal would use up the installed app's.
const SERVICE: &str = if cfg!(debug_assertions) {
    "Harness Slack (dev)"
} else {
    "Harness Slack"
};
pub const ACCESS: &str = "access";
pub const REFRESH: &str = "refresh";

/// Saves `token` under `account`. A token holds only letters, digits, `.`, `-` and `_`, so it cannot break out of the
/// quotes of the command `security -i` reads.
pub fn save(account: &str, token: &str) -> Result<(), String> {
    if token.is_empty()
        || !token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err(
            "Slack sent a token in a form Harness does not expect, so it was not saved.".into(),
        );
    }
    // `-i` reads commands from stdin. Output is dropped: an error from `security` could quote the line.
    let mut child = Command::new(SECURITY)
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not run {SECURITY}: {e}"))?;
    // -U replaces the token of an earlier sign-in.
    let line =
        format!("add-generic-password -U -s \"{SERVICE}\" -a \"{account}\" -w \"{token}\"\n");
    let written = child.stdin.take().map(|mut s| s.write_all(line.as_bytes()));
    let ok = child.wait().map(|s| s.success()).unwrap_or(false);
    if !ok || !matches!(written, Some(Ok(()))) {
        return Err("The Keychain did not save the Slack token.".into());
    }
    Ok(())
}

/// The token saved under `account`, if there is one.
pub fn read(account: &str) -> Option<String> {
    let out = Command::new(SECURITY)
        .args(["find-generic-password", "-s", SERVICE, "-a", account, "-w"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let token = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !token.is_empty()).then_some(token)
}

/// Deletes the token saved under `account`. One already gone counts as deleted.
pub fn delete(account: &str) -> Result<(), String> {
    let out = Command::new(SECURITY)
        .args(["delete-generic-password", "-s", SERVICE, "-a", account])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run {SECURITY}: {e}"))?;
    // 44: no such item, which is the state wanted.
    if !out.status.success() && out.status.code() != Some(44) {
        return Err("The Keychain did not delete the Slack token.".into());
    }
    Ok(())
}
