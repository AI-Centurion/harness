//! The Claude account whose token the runs on GitHub's runners sign in with: one choice for the app, which a project
//! can override for itself.

use super::*;

/// Settings key of the app's choice: `AUTO` when never saved, `MAIN` or a saved account's name.
const CHOICE: &str = "github_runner_account";

pub fn github_runner_account(c: &Connection) -> Result<String, String> {
    Ok(db::get_setting(c, CHOICE)?.unwrap_or_else(|| AUTO.into()))
}

pub fn set_github_runner_account(c: &Connection, account: &str) -> Result<(), String> {
    refuse_unusable(c, account)?;
    db::set_setting(c, CHOICE, account)
}

/// The project's own choice; empty when it follows the app's.
pub fn project_github_runner_account(c: &Connection, project_id: &str) -> Result<String, String> {
    Ok(db::get_setting(c, &db::github_runner_account_key(project_id))?.unwrap_or_default())
}

/// Saves the project's own choice; `account` empty follows the app's.
pub fn set_project_github_runner_account(c: &Connection, project_id: &str, account: &str) -> Result<(), String> {
    if !account.is_empty() {
        refuse_unusable(c, account)?;
    }
    db::set_setting(c, &db::github_runner_account_key(project_id), account)
}

/// Refuses an account that is not a saved Claude account, the main login or `AUTO`.
fn refuse_unusable(c: &Connection, account: &str) -> Result<(), String> {
    if account == AUTO || claude_order(c)?.iter().any(|a| a == account) {
        return Ok(());
    }
    Err(format!("There is no Claude account named {account}."))
}

/// The accounts to take a token from for the project's next run, best first: the chosen one, or on Automatic each Claude
/// account in its `order` after the account selected in the sidebar, those below their switch threshold before the rest, whose usage comes back first ahead.
pub fn github_runner_accounts(c: &Connection, project_id: &str) -> Result<Vec<Saved>, String> {
    let own = project_github_runner_account(c, project_id)?;
    let choice = if own.is_empty() { github_runner_account(c)? } else { own };
    let names = if choice == AUTO { automatic_accounts(c)? } else { vec![choice] };
    Ok(names.into_iter().map(|name| Saved { name, kind: Kind::Claude }).collect())
}

fn automatic_accounts(c: &Connection) -> Result<Vec<String>, String> {
    let (now, thresholds, kinds) = (crate::usage::now(), thresholds(c)?, kinds(c)?);
    let selected = live_selection(c, now, &thresholds)?;
    let rest = order(c)?.into_iter().filter(|name| Some(name) != selected.as_ref());
    let mut accounts = Vec::new();
    for name in selected.clone().into_iter().chain(rest) {
        if kinds.get(&name).copied().unwrap_or_default() == Kind::Claude {
            accounts.push((crate::usage::limited_until(c, &name, now, thresholds.of(&name))?, name));
        }
    }
    accounts.sort_by_key(|(until, _)| *until);
    Ok(accounts.into_iter().map(|(_, name)| name).collect())
}
