//! Automatic's order of accounts, and picking the account a session starts on.

use super::*;

/// Automatic's order: the main login, then every saved account not paused, Claude and DeepSeek, as Settings lists
/// them.
pub fn order(c: &Connection) -> Result<Vec<String>, String> {
    let paused = paused(c)?;
    let unpaused = names(c)?.into_iter().filter(|n| !paused.contains(n));
    Ok(std::iter::once(MAIN.to_string()).chain(unpaused).collect())
}

/// The main login, then every saved Claude account, paused or not: the accounts with usage limits and switch thresholds.
pub fn claude_order(c: &Connection) -> Result<Vec<String>, String> {
    let claude = saved(c)?.into_iter().filter(|s| s.kind == Kind::Claude).map(|s| s.name);
    Ok(std::iter::once(MAIN.to_string()).chain(claude).collect())
}

/// The account a project's session starts on for its saved choice (`None` or "" for the main login): for Automatic,
/// the first in `order` below its switch threshold, or when none is, the one whose usage comes back first.
pub fn pick(c: &Connection, choice: Option<&str>, usage: &Path) -> Result<String, String> {
    Ok(match choice.filter(|a| !a.is_empty()) {
        None => MAIN.into(),
        Some(AUTO) => {
            let now = crate::usage::now();
            let order = order(c)?;
            let thresholds = thresholds(c)?;
            let until = |a: &String| crate::usage::limited_until(usage, a, now, thresholds.of(a));
            match order.iter().find(|a| until(*a).is_none()) {
                Some(a) => a.clone(),
                None => order.iter().min_by_key(|a| until(*a)).cloned().unwrap_or_else(|| MAIN.into()),
            }
        }
        Some(name) => name.into(),
    })
}

/// `pick`'s account, or the main login when that is a DeepSeek account: for cloud sessions, which run on Anthropic's
/// servers under a claude.ai login and cannot be pointed at DeepSeek's API.
pub fn pick_claude(c: &Connection, choice: Option<&str>, usage: &Path) -> Result<String, String> {
    let account = pick(c, choice, usage)?;
    Ok(if kind(c, &account)? == Kind::DeepSeek { MAIN.into() } else { account })
}
