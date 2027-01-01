//! Saving the rules: `rules.md` and the `rules` setting together, keeping the text they replace so it can be restored.

use std::path::Path;

use rusqlite::Connection;

use crate::{db, tmux};

/// The setting holding the rules text the last save replaced.
pub const PREVIOUS_RULES: &str = "previous_rules";

/// Saves `text` as the rules: the `rules` setting and `rules.md` under `dir`, as saving Settings does. The text it
/// replaces goes into `PREVIOUS_RULES` first. A text equal to the saved rules (but for trailing whitespace) saves
/// nothing, so a save that did not change the rules keeps the earlier backup. When the file cannot be written, both
/// settings are left as they were.
pub fn save(c: &Connection, dir: &Path, text: &str) -> Result<(), String> {
    let saved = db::get_setting(c, "rules")?;
    if saved.as_deref().map(str::trim_end) == Some(text.trim_end()) {
        return Ok(());
    }
    in_savepoint(c, || {
        if let Some(old) = &saved {
            db::set_setting(c, PREVIOUS_RULES, old)?;
        }
        db::set_setting(c, "rules", text)?;
        write_file(dir, text)
    })
}

/// The rules the last save replaced, if any.
pub fn previous(c: &Connection) -> Result<Option<String>, String> {
    db::get_setting(c, PREVIOUS_RULES)
}

/// Puts the rules the last save replaced back, keeping the current ones as the previous rules in their turn.
pub fn restore(c: &Connection, dir: &Path) -> Result<String, String> {
    let Some(old) = previous(c)? else { return Err("There are no previous rules to restore.".into()) };
    save(c, dir, &old)?;
    Ok(old)
}

/// Writes `rules.md` under `dir`; blank rules remove it, as no rules file is passed to agents then.
fn write_file(dir: &Path, text: &str) -> Result<(), String> {
    if tmux::write_rules(dir, "rules.md", text)?.is_none() {
        match std::fs::remove_file(dir.join("rules.md")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("Could not remove the rules file: {e}")),
            _ => {}
        }
    }
    Ok(())
}

/// Runs `f` so that all of its writes happen or none do.
fn in_savepoint(c: &Connection, f: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    c.execute_batch("SAVEPOINT rules_save").map_err(|e| e.to_string())?;
    match f() {
        Ok(()) => c.execute_batch("RELEASE rules_save").map_err(|e| format!("Could not save the rules: {e}")),
        Err(e) => {
            let _ = c.execute_batch("ROLLBACK TO rules_save; RELEASE rules_save");
            Err(e)
        }
    }
}
