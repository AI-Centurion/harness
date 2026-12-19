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
    let claude = saved(c)?
        .into_iter()
        .filter(|s| s.kind == Kind::Claude)
        .map(|s| s.name);
    Ok(std::iter::once(MAIN.to_string()).chain(claude).collect())
}

/// The account a project's session starts on for its saved choice (`None` or "" for the main login): for Automatic,
/// the first in `order` below its switch threshold, or when none is, the one whose usage comes back first.
pub fn pick(c: &Connection, choice: Option<&str>) -> Result<String, String> {
    Ok(match choice.filter(|a| !a.is_empty()) {
        None => MAIN.into(),
        Some(AUTO) => {
            let now = crate::usage::now();
            let thresholds = thresholds(c)?;
            let until = order(c)?
                .into_iter()
                .map(|a| {
                    Ok((
                        crate::usage::limited_until(c, &a, now, thresholds.of(&a))?,
                        a,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?;
            match until.iter().find(|(u, _)| u.is_none()) {
                Some((_, a)) => a.clone(),
                None => until
                    .into_iter()
                    .min_by_key(|(u, _)| *u)
                    .map_or_else(|| MAIN.into(), |(_, a)| a),
            }
        }
        Some(name) => name.into(),
    })
}

/// Whether `account` is at its switch threshold at `now`, so Automatic starts no session on it.
pub fn at_threshold(c: &Connection, account: &str, now: u64) -> Result<bool, String> {
    Ok(crate::usage::limited_until(c, account, now, thresholds(c)?.of(account))?.is_some())
}

/// `pick`'s account, or the main login when that is a DeepSeek account: for cloud sessions, which run on Anthropic's
/// servers under a claude.ai login and cannot be pointed at DeepSeek's API.
pub fn pick_claude(c: &Connection, choice: Option<&str>) -> Result<String, String> {
    let account = pick(c, choice)?;
    Ok(if kind(c, &account)? == Kind::DeepSeek {
        MAIN.into()
    } else {
        account
    })
}
