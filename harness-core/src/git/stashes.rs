//! Clearing a slot's files into a stash and restoring them.

use super::*;

/// Detaches the slot at `slot` onto `base` and removes its untracked files, keeping ignored ones (build folders such as
/// `src-tauri/target` and `node_modules`) for the next session. Uncommitted work is stashed first, under a message that
/// names the branch; commits stay on their branch.
pub(super) fn clear_slot(slot: &Path, base: &str) -> Result<(), String> {
    let git = |args: &[&str]| run("git", slot, args);
    if dirty(slot) {
        let on = git(&["branch", "--show-current"])
            .ok()
            .map(|b| b.trim().to_string())
            .filter(|b| !b.is_empty());
        let on = on.map_or_else(|| "a detached HEAD".to_string(), |b| format!("branch {b}"));
        git(&[
            "stash",
            "push",
            "-u",
            "-m",
            &format!("harness: left in {} on {on}", slot.display()),
        ])?;
    }
    git(&["checkout", "--quiet", "--detach", base])?;
    git(&["clean", "-fdq"]).map(|_| ())
}

/// Applies, in the working tree `slot`, the newest stash whose message contains `mark` (as `clear_slot` names it), then
/// drops it. Ok(false) when there is none; Err when it does not apply cleanly, and the stash stays.
pub fn pop_stash(slot: &Path, mark: &str) -> Result<bool, String> {
    let list = || run("git", slot, &["stash", "list", "--format=%gd %H %gs"]);
    let found = list()?
        .lines()
        .find(|l| l.contains(mark))
        .and_then(|l| l.split(' ').nth(1))
        .map(str::to_string);
    let Some(sha) = found else { return Ok(false) };
    run("git", slot, &["stash", "apply", "--quiet", &sha])?;
    // Found again by its commit: another session may have stashed meanwhile and moved its number.
    if let Some(entry) = list()?
        .lines()
        .find(|l| l.split(' ').nth(1) == Some(&sha))
        .and_then(|l| l.split(' ').next())
    {
        run("git", slot, &["stash", "drop", "--quiet", entry])?;
    }
    Ok(true)
}
