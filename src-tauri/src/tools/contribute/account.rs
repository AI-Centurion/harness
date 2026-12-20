//! Another GitHub account for one build: its token comes through the secrets paste box (secrets.rs), never through
//! the chat, and is kept in a file of its own, readable only by the user, until the build stops (builds.rs `stop`).
//! It reaches `gh` only as `GH_TOKEN` in the environment (`gh_as`), never as an argument.

use std::os::unix::fs::OpenOptionsExt;

use super::*;

/// The `account` argument's values.
pub(crate) const ACCOUNTS: [&str; 2] = ["mine", "other"];

/// The token file for `account`: none for "mine", which uses `gh`'s own sign-in; for "other", asks the user to paste
/// a token and keeps it for the build of `issue`.
pub(super) fn token_for(app: &AppHandle, issue: u64, account: &str) -> Result<Option<PathBuf>, String> {
    match account {
        "mine" => Ok(None),
        "other" => {
            let reason = format!("A GitHub token of the account that builds #{issue}, with the repo, workflow and codespace scopes.");
            let pasted = PathBuf::from(crate::secrets::ask(app, "GitHub token", &reason)?);
            let kept = keep(&token_dir(app)?, issue, &pasted);
            let _ = std::fs::remove_file(&pasted);
            kept.map(Some)
        }
        _ => Err(format!("account must be one of {}.", ACCOUNTS.join(", "))),
    }
}

/// Where the tokens are kept: not in a build's folder, which a server start copies.
fn token_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::commands::settings::data_dir(app)?.join("cloud-tokens"))
}

/// Copies the token in `pasted` to `dir/<issue>`, made readable only by the user, without its surrounding space.
pub(super) fn keep(dir: &Path, issue: u64, pasted: &Path) -> Result<PathBuf, String> {
    let token = std::fs::read_to_string(pasted).map_err(|e| format!("Could not read the pasted token: {}", e.kind()))?;
    let token = token.trim();
    if token.is_empty() {
        return Err("The pasted token was empty.".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not make {}: {e}", dir.display()))?;
    let path = dir.join(issue.to_string());
    let _ = std::fs::remove_file(&path);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path).map_err(|e| format!("Could not save the token: {}", e.kind()))?;
    file.write_all(token.as_bytes()).map_err(|e| format!("Could not save the token: {}", e.kind()))?;
    Ok(path)
}

/// Runs `gh` with `args`, as the account in the token file `token`, or as `gh`'s own sign-in.
pub(super) fn gh_as(token: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let mut command = harness_core::codespace::gh(token)?;
    command.args(args);
    harness_core::codespace::output(command, "")
}

/// The GitHub login the build runs as.
pub(super) fn login(token: Option<&Path>) -> Result<String, String> {
    Ok(gh_as(token, &["api", "user", "--jq", ".login"])?.trim().to_string())
}
