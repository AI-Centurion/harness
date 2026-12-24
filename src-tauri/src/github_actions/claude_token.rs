//! The Claude token a repository's runs sign in with, its secret `CLAUDE_CODE_OAUTH_TOKEN`. Harness saves it just before
//! each run, so a run can use another account than the one before. A repository whose secret someone else saved keeps
//! that one until the user lets Harness replace it.

use std::path::Path;

use harness_core::{accounts, db, git};
use rusqlite::Connection;

use super::workflow::{has_secret, set_secret};
use crate::{with_db, Db};

const SECRET: &str = "CLAUDE_CODE_OAUTH_TOKEN";
/// Settings key: the repositories whose secret is Harness's to replace, a JSON list of `owner/name` in lower case.
const REPLACED: &str = "github_claude_token_repositories";

/// What a run signs in to Claude with.
pub(crate) struct RunToken {
    /// The account the run's usage counts for: the token's, or the main login when the repository has its own token.
    pub(crate) account: String,
    /// `owner/name` in lower case, and the token to save there; None when the repository keeps its own.
    new: Option<(String, String)>,
}

/// The token for the next run of project `project_id` in the repository at `folder`. The database is let go before
/// GitHub is asked and before the Keychain is read, which can wait on the user.
pub(crate) fn run_token(db: &Db, project_id: &str, folder: &Path) -> Result<RunToken, String> {
    let repository = git::origin_owner_name(folder).ok_or("The project's folder has no GitHub repository.")?.to_lowercase();
    if !with_db(db, replaced)?.contains(&repository) && has_secret(folder, SECRET)? {
        return Ok(RunToken { account: accounts::MAIN.into(), new: None });
    }
    let accounts = with_db(db, |c| accounts::github_runner_accounts(c, project_id))?;
    let (account, token) = accounts.into_iter().find_map(|a| accounts::oauth_token(&a).map(|token| (a.name, token))).ok_or(
        "The Claude account chosen for GitHub runners has no token. In Settings → Remote work, create one for the main login.",
    )?;
    Ok(RunToken { account, new: Some((repository, token)) })
}

/// Saves `token` in the repository at `folder`, unless the repository keeps its own.
pub(crate) fn save_run_token(db: &Db, folder: &Path, token: &RunToken) -> Result<(), String> {
    let Some((repository, token)) = &token.new else { return Ok(()) };
    // Listed first: a token saved but not listed would count as someone else's.
    with_db(db, |c| replace_token(c, repository))?;
    set_secret(folder, SECRET, token)
}

/// Whether the repository `name` at `folder` has a Claude token Harness did not save and may not replace.
pub(crate) fn has_own_token(db: &Db, name: &str, folder: &Path) -> Result<bool, String> {
    Ok(!with_db(db, replaced)?.iter().any(|r| r == name) && has_secret(folder, SECRET)?)
}

pub(super) fn replaced(c: &Connection) -> Result<Vec<String>, String> {
    Ok(db::get_setting(c, REPLACED)?.and_then(|saved| serde_json::from_str(&saved).ok()).unwrap_or_default())
}

/// Lets Harness replace the Claude token of `repository` (`owner/name`, lower case) from its next run on.
pub(crate) fn replace_token(c: &Connection, repository: &str) -> Result<(), String> {
    let mut repositories = replaced(c)?;
    if repositories.iter().any(|r| r == repository) {
        return Ok(());
    }
    repositories.push(repository.into());
    db::set_setting(c, REPLACED, &serde_json::to_string(&repositories).map_err(|e| e.to_string())?)
}
