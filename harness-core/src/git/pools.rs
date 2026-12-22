//! The pool of working trees that workers and conversations take.

use super::*;

/// The pool of working trees of queue workers and conversations alike, shared by every repository: `wt-<n>` folders
/// (`slot_name`).
pub fn pool(home: &Path) -> PathBuf {
    home.join("harness-harness/worktrees")
}

/// The folder where conversations' working trees were kept, as `wtc-<n>` folders, before they shared `pool`; emptied
/// and removed as its trees come free (`retire_pool`).
pub fn old_conversation_pool(home: &Path) -> PathBuf {
    home.join("harness-harness/conversation-worktrees")
}

/// The name of the slot numbered `n` in pool `root` for the agent called `agent` (names.rs), as `wt-2-plucky-otter`;
/// `wt-2` for none.
pub(super) fn slot_name(root: &Path, n: usize, agent: Option<&str>) -> PathBuf {
    root.join(agent.map_or_else(|| format!("wt-{n}"), |a| format!("wt-{n}-{a}")))
}

/// Renames the slot at `slot` for its new holder, the agent called `agent` (`slot_name`), with `git worktree move`, and
/// returns its path. Refused while a program runs in it (`in_use`): that program's folder would vanish.
pub fn rename_slot(slot: &Path, agent: Option<&str>, in_use: bool) -> Result<PathBuf, String> {
    let (Some(n), Some(parent)) = (slot_number(slot), slot.parent()) else {
        return Err(format!(
            "{} is not a working tree of a pool.",
            slot.display()
        ));
    };
    let to = slot_name(parent, n, agent);
    if to == slot {
        return Ok(to);
    }
    if in_use {
        return Err(format!(
            "A program is running in {}, so it keeps its name.",
            slot.display()
        ));
    }
    let repo = main_checkout(slot)
        .ok_or_else(|| format!("The repository of {} is gone.", slot.display()))?;
    run(
        "git",
        Path::new(&repo),
        &[
            "worktree",
            "move",
            &slot.to_string_lossy(),
            &to.to_string_lossy(),
        ],
    )?;
    Ok(to)
}

/// The slots in pool `root`, lowest number first.
pub(super) fn pool_slots(root: &Path) -> Vec<PathBuf> {
    let mut slots: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && is_slot(p))
        .collect();
    slots.sort_by_key(|p| slot_number(p));
    slots
}

/// Whether HEAD of the working tree at `path` is on a branch, local or GitHub's (`origin/…`): its commits are not
/// lost when the folder goes.
pub(super) fn head_on_a_branch(path: &Path) -> bool {
    run(
        "git",
        path,
        &["branch", "-a", "--contains", "HEAD", "--format=%(refname)"],
    )
    .is_ok_and(|o| o.lines().any(|l| l.starts_with("refs/")))
}

/// Who or what keeps the slot at `slot` from being free, or None when it is free: a session `held` names, a process
/// running in it (`folders`, from `process_folders`), or `unsaved_work`.
pub(super) fn busy(
    slot: &Path,
    folders: &[PathBuf],
    held: &dyn Fn(&Path) -> Option<String>,
) -> Option<String> {
    let name = slot.file_name().unwrap_or_default().to_string_lossy();
    if let Some(who) = held(slot) {
        return Some(who);
    }
    if runs_in(folders, slot) {
        return Some(format!("a program running in {name}"));
    }
    unsaved_work(slot)
}

/// The work in the slot at `slot` that a checkout could lose, or None when there is none: uncommitted files, or commits
/// on no branch. What git cannot tell counts as work.
pub(super) fn unsaved_work(slot: &Path) -> Option<String> {
    let name = slot.file_name().unwrap_or_default().to_string_lossy();
    if dirty(slot) {
        return Some(format!("uncommitted files in {name}"));
    }
    (!head_on_a_branch(slot)).then(|| format!("commits on no branch in {name}"))
}
