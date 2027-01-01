//! Brings the user's saved "Rules for agents" up to date with this version's default (`tmux::DEFAULT_RULES`) at app
//! start. Saved rules equal to a default Harness shipped before are replaced; rules the user changed get a
//! conversation that talks the new default through, and the update waits for their choice (update.rs). No Tauri.

use std::path::Path;

use rusqlite::Connection;

use crate::{db, prompts, tmux};

mod save;
mod talk;
mod update;
pub use save::*;
pub use talk::*;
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

/// Run at each app start. Replaces saved rules that equal a past default; for rules the user changed, returns the
/// first message of a conversation about the new default while it waits for their choice, unless one was opened for
/// it already. With `talk` false (no project to talk in) it returns None and leaves that for a later start.
pub fn sync(c: &Connection, dir: &Path, talk: bool) -> Result<Option<String>, String> {
    let Some(saved) = db::get_setting(c, "rules")? else { return Ok(None) };
    if is_past_default(saved.trim_end()) {
        save(c, dir, tmux::DEFAULT_RULES)?;
        return Ok(None);
    }
    if !talk || !pending(c)? || talk_opened(c)? {
        return Ok(None);
    }
    talk_message(c).map(Some)
}

/// Whether `saved` (trimmed) is a default Harness shipped before this one. Settings may save the text with or without
/// its last newline.
fn is_past_default(saved: &str) -> bool {
    PAST.iter().any(|p| p.trim_end() == saved)
}

/// The project the conversation about a new default opens in: the one that holds Harness's own checkout (a folder
/// named harness, or harness-harness from before the repository was renamed), else the first; None without projects.
pub fn talk_project(c: &Connection) -> Option<String> {
    let projects = db::visible_projects(c, false).unwrap_or_default();
    projects
        .iter()
        .find(|p| p.project_contexts.iter().any(|f| Path::new(&f.path).file_name().is_some_and(|n| n == "harness" || n == "harness-harness")))
        .or(projects.first())
        .map(|p| p.id.clone())
}

#[cfg(test)]
mod tests;
