//! Running git and gh.

use super::*;

pub fn run(program: &str, cwd: &Path, args: &[&str]) -> Result<String, String> {
    run_bytes(program, cwd, args).map(|out| String::from_utf8_lossy(&out).into_owned())
}

/// `run`, keeping stdout as bytes, for output that is not text.
pub(super) fn run_bytes(program: &str, cwd: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound if !cwd.is_dir() => "This folder no longer exists.".to_string(),
            ErrorKind::NotFound => format!("`{program}` is not installed or not on the app's PATH."),
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(if err.contains("not a git repository") {
        "Not a git repository.".into()
    } else if err.contains("gh auth login") {
        "`gh` is not signed in to GitHub.".into()
    } else if err.contains("no git remotes") {
        "No GitHub remote.".into()
    } else {
        err.lines().next().unwrap_or("Failed.").trim().to_string()
    })
}
