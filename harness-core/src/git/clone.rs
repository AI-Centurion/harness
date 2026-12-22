//! Cloning a repository.

use super::*;

/// Clones `repo` into `dest` with `gh repo clone`, never waiting for input: no stdin, no gh or git
/// prompts, and ssh in batch mode. A failure gives the last line gh or git printed.
pub fn clone(repo: &str, dest: &Path) -> Result<(), String> {
    let out = Command::new("gh")
        .arg("repo")
        .arg("clone")
        .arg("--")
        .arg(repo)
        .arg(dest)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => "`gh` is not installed or not on the app's PATH.".to_string(),
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("Cloning failed.")
        .trim()
        .to_string())
}
