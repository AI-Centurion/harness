//! The Claude tokens `claude setup-token` makes, which a repository's GitHub runs can sign in with. An account can also
//! hold an Anthropic API key, which they cannot.

use super::*;

const PREFIX: &str = "sk-ant-oat";

/// The saved `account`'s token; None when it holds an API key or none that can be read.
pub fn oauth_token(account: &Saved) -> Option<String> {
    if account.kind != Kind::Claude {
        return None;
    }
    secret(&account.name, account.kind).ok().filter(|s| s.starts_with(PREFIX))
}

/// The saved accounts `project` is set to use: its own, or on Automatic each one Automatic takes, in its order. The main
/// login is not a saved account, so a project on it has none.
pub fn project_accounts(c: &Connection, project: &db::Project) -> Result<Vec<Saved>, String> {
    let used = if project.automatic { order(c)? } else { project.account.iter().cloned().collect() };
    Ok(saved(c)?.into_iter().filter(|a| used.contains(&a.name)).collect())
}

/// Trims `token` and checks it looks like one `claude setup-token` makes. The error never contains it.
pub fn check_oauth_token(token: &str) -> Result<&str, String> {
    let token = validate_secret(Kind::Claude, token)?;
    if !token.starts_with(PREFIX) {
        return Err("That is not a token `claude setup-token` prints.".into());
    }
    Ok(token)
}
