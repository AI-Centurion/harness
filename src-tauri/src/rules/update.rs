//! The last rules update: what a merge onto a new default brought in and kept, the rules it replaced so they can be
//! restored, and whether the user has opened its notice.

use std::path::Path;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::{save, KeptRule, MergedRules};
use crate::db;

/// The setting holding the default the rules were last brought up to date with, so app start merges once per default.
/// Its name is from when the user chose how to update; it stays, so rules handled for the current default stay so.
pub const CHOSEN_FOR: &str = "rules_update_chosen_for";
/// The setting holding the last rules update, as JSON.
pub const LAST_UPDATE: &str = "rules_last_update";

/// The last merge of the user's rules onto a new default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RulesUpdate {
    /// The new default's rules that came in.
    pub incoming_rules: Vec<String>,
    /// The user's rules kept over the new default's, each with the default's version.
    pub kept_rules: Vec<KeptRule>,
    /// The rules the merge replaced. Kept here, as `PREVIOUS_RULES` changes with any later save.
    pub replaced_rules: String,
    /// Whether the user clicked the sidebar's notice of it.
    pub seen: bool,
}

impl RulesUpdate {
    /// The update of `merged` onto the rules `replaced`, not seen yet.
    pub fn new(merged: &MergedRules, replaced: &str) -> Self {
        RulesUpdate { incoming_rules: merged.incoming_rules.clone(), kept_rules: merged.kept_rules.clone(), replaced_rules: replaced.to_string(), seen: false }
    }
}

/// The last rules update, if one was made and not restored since.
pub fn last_update(c: &Connection) -> Result<Option<RulesUpdate>, String> {
    let Some(json) = db::get_setting(c, LAST_UPDATE)? else { return Ok(None) };
    serde_json::from_str(&json).map(Some).map_err(|e| format!("Could not read the last rules update: {e}"))
}

/// Records `update` as the last rules update.
pub fn record_update(c: &Connection, update: &RulesUpdate) -> Result<(), String> {
    db::set_setting(c, LAST_UPDATE, &serde_json::to_string(update).map_err(|e| e.to_string())?)
}

/// Marks the last rules update as seen, so the sidebar's notice goes.
pub fn mark_update_seen(c: &Connection) -> Result<(), String> {
    let Some(update) = last_update(c)? else { return Ok(()) };
    record_update(c, &RulesUpdate { seen: true, ..update })
}

/// Saves the rules the last update replaced, under `dir`, and forgets that update; returns them. The default stays
/// handled, so the next app start does not merge again.
pub fn restore_rules_before_update(c: &Connection, dir: &Path) -> Result<String, String> {
    let update = last_update(c)?.ok_or("There is no rules update to undo.")?;
    super::in_savepoint(c, || {
        db::delete_setting(c, LAST_UPDATE)?;
        save(c, dir, &update.replaced_rules)
    })?;
    Ok(update.replaced_rules)
}
