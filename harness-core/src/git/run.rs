//! Running git and gh.

use super::*;

/// The errors `run` gives for a folder with no GitHub repository to ask: it is gone, is not a git repository, or has no remote.
pub const FOLDER_GONE: &str = "This folder no longer exists.";
pub const NOT_A_REPOSITORY: &str = "Not a git repository.";
pub const NO_GITHUB_REMOTE: &str = "No GitHub remote.";

/// Whether `run`'s error `e` says the folder has no GitHub repository, as opposed to GitHub failing to answer.
pub fn has_no_github_repository(e: &str) -> bool {
    [FOLDER_GONE, NOT_A_REPOSITORY, NO_GITHUB_REMOTE].contains(&e)
}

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
            ErrorKind::NotFound if !cwd.is_dir() => FOLDER_GONE.to_string(),
            ErrorKind::NotFound => format!("`{program}` is not installed or not on the app's PATH."),
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(if err.contains("not a git repository") {
        NOT_A_REPOSITORY.into()
    } else if err.contains("gh auth login") {
        "`gh` is not signed in to GitHub.".into()
    } else if err.contains("no git remotes") {
        NO_GITHUB_REMOTE.into()
    } else {
        err.lines().next().unwrap_or("Failed.").trim().to_string()
    })
}

/// The HTTP status in `gh`'s error `e`, as in "gh: Not Found (HTTP 404)" or "HTTP 404: Not Found"; None when GitHub gave
/// none, as while it cannot be reached.
pub fn http_status(e: &str) -> Option<u16> {
    e.split("HTTP ").skip(1).find_map(|after| after.get(..3)?.parse().ok())
}
