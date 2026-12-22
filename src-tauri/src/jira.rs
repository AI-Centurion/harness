//! The Jira account Harness is connected to: its site, email and name in the settings table, its API token in the
//! Keychain. The requests themselves are harness-core's `jira`.

use harness_core::jira::{self, Account, Login};

use crate::{accounts, db, with_db, Db};

/// The setting that holds the connected `Account` as JSON.
const ACCOUNT: &str = "jira_account";

/// The connected account; None when Jira is not connected.
pub(crate) fn account(db: &Db) -> Result<Option<Account>, String> {
    let saved = with_db(db, |c| db::get_setting(c, ACCOUNT))?.filter(|s| !s.is_empty());
    saved
        .map(|s| {
            serde_json::from_str(&s)
                .map_err(|e| format!("The saved Jira account could not be read: {e}"))
        })
        .transpose()
}

/// What a request to Jira needs; an error that says to connect when there is no account or no token.
pub(crate) fn login(db: &Db) -> Result<Login, String> {
    let account =
        account(db)?.ok_or("Jira is not connected. Connect it in Settings, under Jira.")?;
    let token = accounts::jira_token()?.ok_or(
        "The Jira API token is not in the Keychain. Connect again in Settings, under Jira.",
    )?;
    Ok(Login { account, token })
}

/// Signs in to `site`, then saves the token and the account. An account connected before is replaced.
pub(crate) fn connect(db: &Db, site: &str, email: &str, token: &str) -> Result<Account, String> {
    let signed_in = jira::sign_in(site, email, token)?;
    if account(db)?.is_some_and(|before| before.site != signed_in.site) {
        disconnect(db)?;
    }
    accounts::save_jira_token(token.trim())?;
    let saved = serde_json::to_string(&signed_in).map_err(|e| e.to_string())?;
    with_db(db, |c| db::set_setting(c, ACCOUNT, &saved))?;
    Ok(signed_in)
}

/// Deletes the token, the account and the saved copies of its issues. The Jira projects added to Harness's projects
/// stay, for when the same site is connected again.
pub(crate) fn disconnect(db: &Db) -> Result<(), String> {
    accounts::delete_jira_token()?;
    if let Some(account) = account(db)? {
        with_db(db, |c| db::delete_issue_views(c, &account.site))?;
    }
    with_db(db, |c| db::delete_setting(c, ACCOUNT))
}
