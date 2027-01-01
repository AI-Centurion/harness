//! The last rules update (rules.rs): reading it for the sidebar's notice and Settings, marking its notice seen, and
//! restoring the rules it replaced.

use super::*;
use crate::rules::RulesUpdate;

/// The last merge of the user's rules onto a new default, if one was made and not restored since.
#[tauri::command(async)]
pub(crate) fn rules_last_update(db: State<Db>) -> Result<Option<RulesUpdate>, String> {
    with_db(&db, rules::last_update)
}

/// Marks the last rules update as seen, so the sidebar's notice goes.
#[tauri::command(async)]
pub(crate) fn mark_rules_update_seen(db: State<Db>) -> Result<(), String> {
    with_db(&db, rules::mark_update_seen)
}

/// Saves the rules the last update replaced, forgets that update, and returns those rules.
#[tauri::command(async)]
pub(crate) fn restore_rules_before_update(app: AppHandle, db: State<Db>) -> Result<String, String> {
    let dir = data_dir(&app)?;
    with_db(&db, |c| rules::restore_rules_before_update(c, &dir))
}
