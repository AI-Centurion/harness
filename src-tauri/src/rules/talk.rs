//! The first message of the conversation about a new default: the user's rules, the default, and the diff between.

use std::sync::atomic::{AtomicUsize, Ordering};

use rusqlite::Connection;

use super::update::RULES_SHOWN;
use crate::{db, prompts, tmux};

/// The rules conversation's first message for the saved rules, which it records as the ones the conversation read.
pub fn talk_message(c: &Connection) -> Result<String, String> {
    let saved = db::get_setting(c, "rules")?.ok_or("There are no saved rules to compare.")?;
    let text = message(saved.trim_end())?;
    db::set_setting(c, RULES_SHOWN, &saved)?;
    Ok(text)
}

/// `prompts/rules-talk.md` filled for `saved`: it, the current default, and the diff from one to the other.
fn message(saved: &str) -> Result<String, String> {
    let new = tmux::DEFAULT_RULES.trim_end();
    let changes = diff(saved, new)?;
    Ok(prompts::fill(
        prompts::text(include_str!("../../../prompts/rules-talk.md")),
        &[("yours", saved), ("default", new), ("diff", changes.trim_end())],
    ))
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
