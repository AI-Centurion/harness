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

/// The accounts `project` is set to use: its own, or on Automatic each one Automatic takes, in its order. The main login
/// is among them as `MAIN`.
pub fn project_accounts(c: &Connection, project: &db::Project) -> Result<Vec<Saved>, String> {
    let used = if project.automatic { order(c)? } else { vec![project.account.clone().unwrap_or_else(|| MAIN.into())] };
    let main = Saved { name: MAIN.into(), kind: Kind::Claude };
    Ok(std::iter::once(main).chain(saved(c)?).filter(|a| used.contains(&a.name)).collect())
}

/// Saves the main account's token in the Keychain as `MAIN`, replacing any saved before. It is for repositories' GitHub
/// runs: sessions on this Mac keep Claude Code's own login (`Login::main`), as a token cannot use Remote Control, the
/// claude.ai connectors, artifacts or the skills of a claude.ai account.
pub fn save_main_token(token: &str) -> Result<(), String> {
    save_item(Kind::Claude.service(), MAIN, Kind::Claude.secret_name(), check_oauth_token(token)?)
}

/// Whether the main account's token is in the Keychain.
pub fn main_token_saved() -> Result<bool, String> {
    item_exists(Kind::Claude.service(), MAIN, Kind::Claude.secret_name())
}

/// Trims `token` and checks it looks like one `claude setup-token` makes. The error never contains it.
pub fn check_oauth_token(token: &str) -> Result<&str, String> {
    let token = validate_secret(Kind::Claude, token)?;
    if !token.starts_with(PREFIX) {
        return Err("That is not a token `claude setup-token` prints.".into());
    }
    Ok(token)
}
