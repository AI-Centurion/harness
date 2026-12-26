//! Giving a working tree back to its pool, and keeping the pools tidy.

use super::*;

/// Gives back the slot at `slot` for the next take, when no process runs in it (`in_use`) and its commits are on a
/// branch. Uncommitted files are stashed first (`clear_slot`, at the commit it is on). A slot numbered above `size`
/// (how many slots pool `root` keeps), or not in pool `root` (an old pool's), is removed. Err says why it was kept.
pub fn release_slot(root: &Path, size: usize, slot: &Path, in_use: bool) -> Result<(), String> {
    if in_use {
        return Err("a program is running in it, or Harness could not tell".into());
    }
    if dirty(slot) {
        clear_slot(slot, "HEAD")?;
    }
    if !head_on_a_branch(slot) {
        return Err("its commits are on no branch".into());
    }
    let parent = slot.parent().ok_or("A slot has a parent folder.")?;
    if stays_in_pool(root, size, parent, slot) {
        return Ok(());
    }
    remove_slot(parent, slot)
}

/// Whether the slot at `slot`, in folder `parent`, is one of the first `size` slots of pool `root`.
pub(super) fn stays_in_pool(root: &Path, size: usize, parent: &Path, slot: &Path) -> bool {
    real(parent) == real(root) && slot_number(slot).is_some_and(|n| n <= size)
}

/// Removes the slot at `slot` of the pool in `parent` from its repository, holding that pool.
pub(super) fn remove_slot(parent: &Path, slot: &Path) -> Result<(), String> {
    let _pool = lock_pool(parent)?;
    let repo = main_checkout(slot).ok_or("Its repository is gone.")?;
    remove_worktree(Path::new(&repo), &slot.to_string_lossy())
}

/// Runs `git clean -fdX` (ignored files only: build folders) in every free slot of the pool `root`, and removes the
/// build caches no held slot works with (`caches::clear`). Returns the disk's free bytes before and after.
pub fn clean_pools(root: &Path, held: &dyn Fn(&Path) -> Option<String>) -> (Option<u64>, Option<u64>) {
    let disk = root.ancestors().find(|a| a.exists()).map(Path::to_path_buf).unwrap_or_default();
    let before = free_space(&disk);
    let folders = process_folders().unwrap_or_default();
    if let Ok(_pool) = lock_pool(root) {
        let slots = pool_slots(root);
        let (kept, free): (Vec<&PathBuf>, Vec<&PathBuf>) = slots.iter().partition(|s| busy(s, &folders, held).is_some());
        for slot in free {
            let _ = run("git", slot, &["clean", "-fdXq"]);
        }
        caches::clear(root, "wt", &kept);
    }
    (before, free_space(&disk))
}

/// Removes the free slots that are not to stay: in pool `root`, those numbered above `size`; and every free slot
/// of the old pools of one repository each (`root/<repository>/wt-<n>` or `agent-<n>`), with the old pool's folder once
/// empty. A held one goes when it is given back (`release_slot`). Returns a line for each slot that failed to go.
pub fn sweep_pools(root: &Path, size: usize, held: &dyn Fn(&Path) -> Option<String>) -> Vec<String> {
    let folders = process_folders().unwrap_or_default();
    let old: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && !is_slot(p)).collect();
    let above: Vec<PathBuf> = pool_slots(root).into_iter().filter(|s| slot_number(s).is_some_and(|n| n > size)).collect();
    let mut notes = remove_free(root, &above, &folders, held);
    for dir in old {
        notes.extend(empty_old_pool(&dir, &folders, held));
    }
    notes
}

/// Removes every free slot of the conversations' old pool `old` (`old_conversation_pool`), the build caches of those
/// slots, and the folder once empty. A slot a conversation still holds stays until it is given back
/// (`release_slot`). Returns a line for each slot that failed to go; nothing when there is no such folder.
pub fn retire_pool(old: &Path, held: &dyn Fn(&Path) -> Option<String>) -> Vec<String> {
    if !old.is_dir() {
        return Vec::new();
    }
    let notes = empty_old_pool(old, &process_folders().unwrap_or_default(), held);
    let left = pool_slots(old);
    caches::clear(old, "wtc", &left.iter().collect::<Vec<_>>());
    notes
}

/// Removes every free slot of the old pool `dir`, then its lock and the folder once empty.
fn empty_old_pool(dir: &Path, folders: &[PathBuf], held: &dyn Fn(&Path) -> Option<String>) -> Vec<String> {
    let notes = remove_free(dir, &pool_slots(dir), folders, held);
    let _ = std::fs::remove_file(dir.join(".slots.lock"));
    let _ = std::fs::remove_dir(dir);
    notes
}

/// Removes each of `slots` of the pool `pool` that is free (`busy`, with `folders` from `process_folders`) from its
/// repository, holding the pool. Returns a line for each that failed to go.
fn remove_free(pool: &Path, slots: &[PathBuf], folders: &[PathBuf], held: &dyn Fn(&Path) -> Option<String>) -> Vec<String> {
    let Ok(_pool) = lock_pool(pool) else { return Vec::new() };
    slots
        .iter()
        .filter(|s| busy(s, folders, held).is_none())
        .filter_map(|slot| main_checkout(slot).ok_or("Its repository is gone.".to_string()).and_then(|r| remove_worktree(Path::new(&r), &slot.to_string_lossy())).err())
        .collect()
}

/// Holds the pool of `root` for one take or release at a time, across processes (the app and `harness` commands);
/// let go when the file is dropped.
pub(super) fn lock_pool(root: &Path) -> Result<std::fs::File, String> {
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(root).map_err(|e| format!("Could not make {}: {e}", root.display()))?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(root.join(".slots.lock")).map_err(|e| e.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(format!("Could not lock the working trees in {}.", root.display()));
    }
    Ok(file)
}

/// The current folder of every process of this user, from one `lsof`.
pub fn process_folders() -> Result<Vec<PathBuf>, String> {
    run("lsof", Path::new("/"), &["-a", "-d", "cwd", "-Fn"]).map(|o| o.lines().filter_map(|l| l.strip_prefix('n')).map(PathBuf::from).collect())
}

/// Every file a process of this user has open, the programs they run and their current folders included, from one `lsof`.
pub fn open_files() -> Result<Vec<PathBuf>, String> {
    // SAFETY: getuid only reads the process's user.
    let user = unsafe { libc::getuid() }.to_string();
    run("lsof", Path::new("/"), &["-w", "-n", "-P", "-u", &user, "-Fn"]).map(|o| o.lines().filter_map(|l| l.strip_prefix("n/")).map(|p| Path::new("/").join(p)).collect())
}

/// Whether any of `folders` (as `process_folders` or `open_files` gives them) is `path` or inside it.
pub fn runs_in(folders: &[PathBuf], path: &Path) -> bool {
    let path = real(path);
    folders.iter().any(|f| f.starts_with(&path))
}
