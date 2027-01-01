//! Brings the user's saved "Rules for agents" up to date with this version's default (`tmux::DEFAULT_RULES`) at app
//! start. Saved rules equal to a default Harness shipped before are replaced; rules the user edited are merged onto the
//! new default (merge.rs), and the update is recorded for the sidebar's notice and Settings (update.rs). No Tauri.

use std::path::Path;

use rusqlite::Connection;

use crate::{db, prompts, tmux};

mod merge;
mod save;
mod update;
pub use merge::*;
pub use save::*;
pub use update::*;

/// Every default the rules have had before this one, oldest first: `prompts/past-rules/`.
const PAST: &[&str] = &[
    prompts::text(include_str!("../../prompts/past-rules/000.md")),
    prompts::text(include_str!("../../prompts/past-rules/001.md")),
    prompts::text(include_str!("../../prompts/past-rules/002.md")),
    prompts::text(include_str!("../../prompts/past-rules/003.md")),
    prompts::text(include_str!("../../prompts/past-rules/004.md")),
    prompts::text(include_str!("../../prompts/past-rules/005.md")),
    prompts::text(include_str!("../../prompts/past-rules/006.md")),
    prompts::text(include_str!("../../prompts/past-rules/007.md")),
    prompts::text(include_str!("../../prompts/past-rules/008.md")),
    prompts::text(include_str!("../../prompts/past-rules/009.md")),
    prompts::text(include_str!("../../prompts/past-rules/010.md")),
    prompts::text(include_str!("../../prompts/past-rules/011.md")),
    prompts::text(include_str!("../../prompts/past-rules/012.md")),
    prompts::text(include_str!("../../prompts/past-rules/013.md")),
    prompts::text(include_str!("../../prompts/past-rules/014.md")),
    prompts::text(include_str!("../../prompts/past-rules/015.md")),
    prompts::text(include_str!("../../prompts/past-rules/016.md")),
    prompts::text(include_str!("../../prompts/past-rules/017.md")),
    prompts::text(include_str!("../../prompts/past-rules/018.md")),
    prompts::text(include_str!("../../prompts/past-rules/019.md")),
    prompts::text(include_str!("../../prompts/past-rules/020.md")),
    prompts::text(include_str!("../../prompts/past-rules/021.md")),
    prompts::text(include_str!("../../prompts/past-rules/022.md")),
    prompts::text(include_str!("../../prompts/past-rules/023.md")),
    prompts::text(include_str!("../../prompts/past-rules/024.md")),
    prompts::text(include_str!("../../prompts/past-rules/025.md")),
    prompts::text(include_str!("../../prompts/past-rules/026.md")),
    prompts::text(include_str!("../../prompts/past-rules/027.md")),
    prompts::text(include_str!("../../prompts/past-rules/028.md")),
];

/// Run at each app start. Replaces saved rules that equal a past default; merges rules the user edited onto the
/// current default once, and records that update.
pub fn sync(c: &Connection, dir: &Path) -> Result<(), String> {
    sync_to_default(c, dir, PAST, tmux::DEFAULT_RULES)
}

/// `sync` with the defaults given: `past`, oldest first, and `current`.
fn sync_to_default(c: &Connection, dir: &Path, past: &[&str], current: &str) -> Result<(), String> {
    let Some(saved) = db::get_setting(c, "rules")? else { return Ok(()) };
    if past.iter().any(|p| p.trim_end() == saved.trim_end()) {
        return save(c, dir, current);
    }
    if saved.trim_end() == current.trim_end() || db::get_setting(c, CHOSEN_FOR)?.as_deref() == Some(current) {
        return Ok(());
    }
    in_savepoint(c, || {
        db::set_setting(c, CHOSEN_FOR, current)?;
        let MergeOutcome::Merged(merged) = merge_onto_default(&saved, past, current) else { return Ok(()) };
        record_update(c, &RulesUpdate::new(&merged, &saved))?;
        save(c, dir, &merged.text)
    })
}

#[cfg(test)]
mod tests;
