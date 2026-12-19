//! The saved accounts' names, kinds and pauses, kept in the settings table.

use super::*;

/// A saved account as Settings lists it.
#[derive(Debug, PartialEq, Serialize)]
pub struct Saved {
    pub name: String,
    pub kind: Kind,
}

/// The saved accounts with their kinds, oldest first.
pub fn saved(c: &Connection) -> Result<Vec<Saved>, String> {
    let kinds = kinds(c)?;
    Ok(names(c)?
        .into_iter()
        .map(|name| Saved {
            kind: kinds.get(&name).copied().unwrap_or_default(),
            name,
        })
        .collect())
}

/// Each saved account's kind, by name; a name not in it is a Claude account.
pub fn kinds(c: &Connection) -> Result<HashMap<String, Kind>, String> {
    let saved = db::get_setting(c, KINDS)?;
    Ok(saved
        .map(|v| serde_json::from_str(&v).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default())
}

/// `account`'s kind: Claude for the main login and for a name saved without one.
pub fn kind(c: &Connection, account: &str) -> Result<Kind, String> {
    Ok(kinds(c)?.get(account).copied().unwrap_or_default())
}

pub(super) fn set_kind(c: &Connection, name: &str, kind: Option<Kind>) -> Result<(), String> {
    let mut all = kinds(c)?;
    match kind {
        Some(Kind::DeepSeek) => all.insert(name.into(), Kind::DeepSeek),
        _ => all.remove(name),
    };
    db::set_setting(
        c,
        KINDS,
        &serde_json::to_string(&all).map_err(|e| e.to_string())?,
    )
}

pub fn names(c: &Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, NAMES)?;
    Ok(saved
        .map(|v| serde_json::from_str(&v).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default())
}

pub(super) fn save_names(c: &Connection, names: &[String]) -> Result<(), String> {
    db::set_setting(
        c,
        NAMES,
        &serde_json::to_string(names).map_err(|e| e.to_string())?,
    )
}

/// Names of the saved accounts that Automatic skips.
pub fn paused(c: &Connection) -> Result<Vec<String>, String> {
    let saved = db::get_setting(c, PAUSED)?;
    Ok(saved
        .map(|v| serde_json::from_str(&v).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default())
}

/// Pauses or resumes a saved account. The main login cannot be paused, so Automatic always has an account.
pub fn set_paused(c: &Connection, name: &str, on: bool) -> Result<(), String> {
    if !names(c)?.iter().any(|n| n == name) {
        return Err(format!("There is no saved account named {name}."));
    }
    let mut list: Vec<String> = paused(c)?.into_iter().filter(|n| n != name).collect();
    if on {
        list.push(name.to_string());
    }
    db::set_setting(
        c,
        PAUSED,
        &serde_json::to_string(&list).map_err(|e| e.to_string())?,
    )
}
