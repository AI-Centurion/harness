//! The account the user selected for Automatic in the sidebar, and the account Automatic last started sessions on.

use super::*;

/// Settings key of the account the user selected for Automatic: `pick` starts on it until it reaches its switch
/// threshold, then forgets it.
const SELECTED: &str = "selected_claude_account";
/// Settings key of the account Automatic last started sessions on and when that changed, a JSON `AutomaticAccount`.
const AUTOMATIC: &str = "automatic_claude_account";

/// The account Automatic starts new sessions on, and when it last changed to it, in seconds since 1970; None when it
/// has been the same since Harness first recorded it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct AutomaticAccount {
    pub name: String,
    pub changed_at: Option<u64>,
}

/// The selected account while it is saved, unpaused and below its switch threshold at `now`. Deletes the selection
/// otherwise, so it does not come back when the account's usage resets.
pub(super) fn live_selection(c: &Connection, now: u64, thresholds: &Thresholds) -> Result<Option<String>, String> {
    let Some(name) = db::get_setting(c, SELECTED)? else { return Ok(None) };
    let unpaused = order(c)?.contains(&name);
    if unpaused && crate::usage::limited_until(c, &name, now, thresholds.of(&name))?.is_none() {
        return Ok(Some(name));
    }
    db::delete_setting(c, SELECTED)?;
    Ok(None)
}

/// Why account `name` cannot be selected for Automatic at `now`: unknown, paused or at its switch threshold; None when
/// it can.
pub fn unselectable_reason(c: &Connection, name: &str, now: u64) -> Result<Option<String>, String> {
    if name != MAIN && !names(c)?.iter().any(|n| n == name) {
        return Ok(Some(format!("There is no account named {name}.")));
    }
    if paused(c)?.iter().any(|n| n == name) {
        return Ok(Some("Paused in Settings → Accounts.".into()));
    }
    let threshold = thresholds(c)?.of(name);
    if crate::usage::limited_until(c, name, now, threshold)?.is_some() {
        return Ok(Some(format!("At its switch threshold of {threshold}%.")));
    }
    Ok(None)
}

/// Selects account `name` for Automatic's new sessions until it reaches its switch threshold, and records the change.
/// Refuses an unknown, paused or at-threshold account. Sessions already running stay on their account.
pub fn select(c: &Connection, name: &str) -> Result<(), String> {
    let now = crate::usage::now();
    if let Some(reason) = unselectable_reason(c, name, now)? {
        return Err(format!("{name} cannot be selected. {reason}"));
    }
    db::set_setting(c, SELECTED, name)?;
    automatic_account(c, now).map(drop)
}

/// Forgets the selection when it is account `name`, for one paused or removed.
pub(super) fn clear_selection(c: &Connection, name: &str) -> Result<(), String> {
    if db::get_setting(c, SELECTED)?.as_deref() == Some(name) {
        db::delete_setting(c, SELECTED)?;
    }
    Ok(())
}

/// The account Automatic picks at `now`, recorded with the time it changed when it differs from the one last recorded.
/// The first account ever recorded is not a change.
pub fn automatic_account(c: &Connection, now: u64) -> Result<AutomaticAccount, String> {
    let name = pick(c, Some(AUTO))?;
    let last: Option<AutomaticAccount> = db::get_setting(c, AUTOMATIC)?.and_then(|v| serde_json::from_str(&v).ok());
    let account = match last {
        Some(last) if last.name == name => return Ok(last),
        Some(_) => AutomaticAccount { name, changed_at: Some(now) },
        None => AutomaticAccount { name, changed_at: None },
    };
    db::set_setting(c, AUTOMATIC, &serde_json::to_string(&account).map_err(|e| e.to_string())?)?;
    Ok(account)
}
