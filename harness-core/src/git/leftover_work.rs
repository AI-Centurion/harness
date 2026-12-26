//! Work left in slots nobody holds: finding it once it has sat idle, reading it for review, then deleting or saving it.

use super::*;

/// How long a slot's leftover work must be untouched before it is reviewed.
pub const LEFTOVER_IDLE: Duration = Duration::from_secs(3 * 60 * 60);

/// The leftover work in a slot, as it was when read (`read_leftover_work`).
#[derive(Debug, Clone, PartialEq)]
pub struct LeftoverWork {
    /// The commit checked out, and git's id for the contents of all files on top of it: both the same means the same work.
    pub head: String,
    pub contents: String,
    /// The commit the slot's work and the default branch share.
    pub shared_commit: String,
    /// The files changed, and their diff.
    pub files: Vec<String>,
    pub diff: String,
}

/// The slots of pool `root` that hold work a checkout could lose (`unsaved_work`) while no session (`held`) and no
/// program has them, and whose work was last changed `idle` or longer before `now`.
pub fn idle_leftover_slots(root: &Path, idle: Duration, now: SystemTime, held: &dyn Fn(&Path) -> Option<String>) -> Result<Vec<PathBuf>, String> {
    let folders = process_folders()?;
    let abandoned = |s: &PathBuf| held(s).is_none() && !runs_in(&folders, s) && unsaved_work(s).is_some();
    let is_idle = |s: &PathBuf| last_change(s).is_ok_and(|t| now.duration_since(t).is_ok_and(|d| d >= idle));
    Ok(pool_slots(root).into_iter().filter(|s| abandoned(s) && is_idle(s)).collect())
}

/// When the work in `slot` last changed: its last checkout or commit, or the newest of its uncommitted files. For a
/// deleted file, its nearest folder that is left.
fn last_change(slot: &Path) -> Result<SystemTime, String> {
    let git = |args: &[&str]| run("git", slot, args);
    let modified = |p: &Path| p.metadata().and_then(|m| m.modified()).map_err(|e| format!("{}: {e}", p.display()));
    let mut newest = modified(Path::new(git(&["rev-parse", "--path-format=absolute", "--git-path", "logs/HEAD"])?.trim()))?;
    let changed = git(&["diff", "--name-only", "--no-renames", "-z", "HEAD"])? + &git(&["ls-files", "--others", "--exclude-standard", "-z"])?;
    for file in changed.split('\0').filter(|f| !f.is_empty() && !Path::new(f).ends_with(".DS_Store")) {
        let path = slot.join(file);
        let there = path.ancestors().find(|p| p.symlink_metadata().is_ok()).unwrap_or(slot);
        newest = newest.max(there.symlink_metadata().and_then(|m| m.modified()).map_err(|e| e.to_string())?);
    }
    Ok(newest)
}

/// Reads the leftover work in `slot`: its uncommitted files, and its commits when they are on no branch. Stages the
/// files, so that new ones are in the diff too.
pub fn read_leftover_work(slot: &Path) -> Result<LeftoverWork, String> {
    let git = |args: &[&str]| run("git", slot, args);
    let default = default_branch(slot).ok_or(NO_DEFAULT_BRANCH)?;
    let (head, contents) = snapshot(slot)?;
    let shared_commit = git(&["merge-base", "HEAD", &format!("origin/{default}")])?.trim().to_string();
    let from = if head_on_a_branch(slot) { &head } else { &shared_commit };
    let files = git(&["diff", "--cached", "--name-only", "--no-renames", "-z", from])?;
    let files = files.split('\0').filter(|f| !f.is_empty()).map(str::to_string).collect();
    let diff = git(&["diff", "--cached", "--no-ext-diff", from])?;
    Ok(LeftoverWork { head, contents, shared_commit, files, diff })
}

/// The commit checked out in `slot`, and git's id for its files, which it stages.
fn snapshot(slot: &Path) -> Result<(String, String), String> {
    let git = |args: &[&str]| run("git", slot, args).map(|o| o.trim().to_string());
    git(&["add", "--all"])?;
    Ok((git(&["rev-parse", "HEAD"])?, git(&["write-tree"])?))
}

/// What the default branch changed in the files of `work` since `work` split from it: the commits' titles, then the diff.
pub fn default_branch_changes(slot: &Path, work: &LeftoverWork) -> Result<String, String> {
    if work.files.is_empty() {
        return Ok(String::new());
    }
    let default = default_branch(slot).ok_or(NO_DEFAULT_BRANCH)?;
    fetch_default(slot, &default);
    let range = format!("{}..origin/{default}", work.shared_commit);
    let on_files = |args: &[&str]| {
        let files = work.files.iter().map(String::as_str);
        run("git", slot, &["--literal-pathspecs"].into_iter().chain(args.iter().copied()).chain([range.as_str(), "--"]).chain(files).collect::<Vec<_>>())
    };
    Ok(on_files(&["log", "--format=%h %s"])? + "\n" + &on_files(&["diff", "--no-ext-diff"])?)
}

/// Deletes `work` from `slot` of pool `root` for good, which frees the slot. Err, with nothing deleted, when a session
/// or a program has taken the slot since, or its work changed.
pub fn delete_leftover_work(root: &Path, slot: &Path, work: &LeftoverWork, held: &dyn Fn(&Path) -> Option<String>) -> Result<(), String> {
    let _pool = lock_pool(root)?;
    check_unchanged(slot, work, held)?;
    let default = default_branch(slot).ok_or(NO_DEFAULT_BRANCH)?;
    run("git", slot, &["reset", "--quiet", "--hard"])?;
    clear_slot(slot, &format!("origin/{default}"))
}

/// Saves `work` outside `slot` of pool `root`, which frees the slot: commits on no branch get a branch, and uncommitted
/// files a stash. Returns where it is, in words for the user. Err as in `delete_leftover_work`.
pub fn save_leftover_work(root: &Path, slot: &Path, work: &LeftoverWork, held: &dyn Fn(&Path) -> Option<String>) -> Result<String, String> {
    let _pool = lock_pool(root)?;
    check_unchanged(slot, work, held)?;
    let mut places = Vec::new();
    if !head_on_a_branch(slot) {
        let branch = format!("leftover-{}", work.head.chars().take(8).collect::<String>());
        run("git", slot, &["branch", "--force", &branch, "HEAD"])?;
        places.push(format!("its commits are on the local branch `{branch}`"));
    }
    if dirty(slot) {
        clear_slot(slot, "HEAD")?;
        let stash = run("git", slot, &["rev-parse", "refs/stash"])?;
        places.push(format!("its uncommitted files are in the git stash with commit {}", stash.trim()));
    }
    Ok(places.join(", and "))
}

/// Err unless `slot` still holds exactly `work`, and no session (`held`) or program has it.
fn check_unchanged(slot: &Path, work: &LeftoverWork, held: &dyn Fn(&Path) -> Option<String>) -> Result<(), String> {
    if let Some(who) = held(slot) {
        return Err(format!("{who} has taken it since"));
    }
    if runs_in(&process_folders()?, slot) {
        return Err("a program is running in it".into());
    }
    if snapshot(slot)? != (work.head.clone(), work.contents.clone()) {
        return Err("its files changed during the review".into());
    }
    Ok(())
}
