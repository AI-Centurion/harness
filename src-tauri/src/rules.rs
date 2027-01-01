//! Brings the user's saved "Rules for agents" up to date with this version's default (`tmux::DEFAULT_RULES`) at app
//! start. Saved rules equal to a default Harness shipped before are replaced; rules the user changed get a
//! conversation that talks the new default through. No Tauri.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use rusqlite::Connection;

use crate::{db, prompts, tmux};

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

/// The setting holding the default the last rules conversation was opened for.
const TALK_FOR: &str = "rules_talk_for";

/// Run at each app start. Replaces saved rules that equal a past default (and `rules.md` in `dir`, as saving Settings
/// writes it); for rules the user changed, returns the first message of a conversation about the new default, once
/// per default. With `talk` false (no project to talk in) it returns None and leaves that for a later start.
pub fn sync(c: &Connection, dir: &Path, talk: bool) -> Result<Option<String>, String> {
    let Some(saved) = db::get_setting(c, "rules")? else { return Ok(None) };
    // Settings may save the text with or without its last newline.
    let saved = saved.trim_end();
    if saved == tmux::DEFAULT_RULES.trim_end() {
        return Ok(None);
    }
    if is_past_default(saved) {
        install_default(c, dir)?;
        return Ok(None);
    }
    if !talk {
        return Ok(None);
    }
    start_talk_once(c, saved)
}

/// Whether `saved` (trimmed) is a default Harness shipped before this one.
fn is_past_default(saved: &str) -> bool {
    PAST.iter().any(|p| p.trim_end() == saved)
}

/// Saves the current default as the rules, in `rules.md` under `dir` and in the settings.
fn install_default(c: &Connection, dir: &Path) -> Result<(), String> {
    tmux::write_rules(dir, "rules.md", tmux::DEFAULT_RULES)?;
    db::set_setting(c, "rules", tmux::DEFAULT_RULES)
}

/// The first message of a conversation about the current default, unless one was already opened for it; records
/// that it was.
fn start_talk_once(c: &Connection, saved: &str) -> Result<Option<String>, String> {
    if db::get_setting(c, TALK_FOR)?.as_deref() == Some(tmux::DEFAULT_RULES) {
        return Ok(None);
    }
    let text = talk_message(saved)?;
    db::set_setting(c, TALK_FOR, tmux::DEFAULT_RULES)?;
    Ok(Some(text))
}

/// The rules conversation's first message, showing the diff from `saved` to the current default.
fn talk_message(saved: &str) -> Result<String, String> {
    let changes = diff(saved, tmux::DEFAULT_RULES.trim_end())?;
    Ok(prompts::fill(prompts::text(include_str!("../../prompts/rules-talk.md")), &[("diff", changes.trim_end())]))
}

/// A unified diff from `old` (the user's rules) to `new` (the new default), by `diff -u`.
fn diff(old: &str, new: &str) -> Result<String, String> {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!("harness-rules-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (a, b) = (dir.join("yours.md"), dir.join("default.md"));
    let wrote = std::fs::write(&a, format!("{old}\n")).and_then(|_| std::fs::write(&b, format!("{new}\n")));
    let out = wrote.and_then(|_| {
        std::process::Command::new("diff").args(["-u", "--label", "Your rules", "--label", "New default"]).arg(&a).arg(&b).output()
    });
    let _ = std::fs::remove_dir_all(&dir);
    let out = out.map_err(|e| format!("Could not compare the rules: {e}"))?;
    // diff exits 1 when the files differ, 2 on trouble.
    if out.status.code() == Some(2) {
        return Err(format!("Could not compare the rules: {}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(test)]
mod tests;
