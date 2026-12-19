//! The usage percent at which Automatic moves on from each Claude account.

use super::*;

/// Each Claude account's switch threshold, as saved; `of` gives the default for an account never set.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Thresholds(HashMap<String, f64>);

impl Thresholds {
    /// The percent used at which Automatic moves on from `account`.
    pub fn of(&self, account: &str) -> f64 {
        self.0.get(account).copied().unwrap_or(DEFAULT_THRESHOLD)
    }
}

pub fn thresholds(c: &Connection) -> Result<Thresholds, String> {
    let saved = db::get_setting(c, THRESHOLDS)?;
    Ok(saved
        .map(|v| serde_json::from_str(&v).map_err(|e| e.to_string()))
        .transpose()?
        .unwrap_or_default())
}

/// Every Claude account's switch threshold, the main login's included, by name, defaults filled in, for Settings.
pub fn all_thresholds(c: &Connection) -> Result<HashMap<String, f64>, String> {
    let saved = thresholds(c)?;
    Ok(claude_order(c)?
        .into_iter()
        .map(|n| (n.clone(), saved.of(&n)))
        .collect())
}

/// Saves the percent, kept to 1 to 100, at which Automatic moves on from Claude account `name` (`MAIN` for the main
/// login). `None` forgets it, for a removed account.
pub(super) fn save_threshold(
    c: &Connection,
    name: &str,
    percent: Option<f64>,
) -> Result<(), String> {
    let mut all = thresholds(c)?;
    match percent {
        Some(p) => all.0.insert(name.into(), p.clamp(1.0, 100.0)),
        None => all.0.remove(name),
    };
    db::set_setting(
        c,
        THRESHOLDS,
        &serde_json::to_string(&all).map_err(|e| e.to_string())?,
    )
}

/// Sets Claude account `name`'s switch threshold to `percent`, kept to 1 to 100.
pub fn set_threshold(c: &Connection, name: &str, percent: f64) -> Result<(), String> {
    if !claude_order(c)?.iter().any(|n| n == name) {
        return Err(format!("There is no Claude account named {name}."));
    }
    if !percent.is_finite() {
        return Err("Give the switch threshold as a percent from 1 to 100.".into());
    }
    save_threshold(c, name, Some(percent))
}
