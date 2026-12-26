//! Keeping the build caches small while the disk still has room: a slot's cache for a repository it no longer holds
//! goes after a while, and the one it builds in goes when it is too big.

use super::super::{folder_key, lock_pool, main_checkout, open_files, pool_slots, runs_in, slot_parts};
use super::{slot_caches, subfolders};
use crate::tool_caches::{disk_size, gigabytes};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How long a slot's build cache for a repository stays after the slot went to another one.
pub const KEEP_AFTER_LEAVING: Duration = Duration::from_secs(60 * 60);

/// The size above which the build cache a slot works with is emptied.
pub const CACHE_LIMIT: u64 = 8_000_000_000;

/// The empty file in a repository's cache whose time says when its slot was first seen holding another repository.
const LEFT_MARKER: &str = "slot-left";

/// Removes the build caches of pool `root`'s slots that are for a repository the slot was seen to have left at least
/// `keep` ago, and empties those over `limit` bytes that a slot works with. One a program has a file open in, as a
/// running build or a binary built there, stays for the next time. Returns a line for each, saying what it did or why
/// it failed.
pub fn trim_caches(root: &Path, keep: Duration, limit: u64) -> Vec<String> {
    let slots = slot_caches(root).filter(|c| slot_parts(c).is_some_and(|(kind, _)| kind == "wt"));
    let caches: Vec<PathBuf> = slots.flat_map(|c| subfolders(&c).filter(|r| r.is_dir()).collect::<Vec<_>>()).collect();
    caches.iter().filter_map(|cache| trim(root, cache, keep, limit)).collect()
}

/// Does `trim_caches` for the one repository's cache `cache`, as `caches/wt-1/Users-will-workspace-harness`.
fn trim(root: &Path, cache: &Path, keep: Duration, limit: u64) -> Option<String> {
    let held = is_held(root, cache)?;
    let why = if held { too_big(cache, limit) } else { left_long_ago(cache, keep) }?;
    let removed = set_aside(root, cache, held).and_then(|aside| match aside {
        Some(aside) => std::fs::remove_dir_all(aside).map(|()| true).map_err(|e| e.to_string()),
        None => Ok(false),
    });
    match removed {
        Ok(true) => Some(format!("Removed the build cache {}: {why}.", cache.display())),
        Ok(false) => None,
        Err(e) => Some(format!("Could not remove the build cache {} ({why}): {e}", cache.display())),
    }
}

/// Whether the slot that `cache` belongs to holds the repository it is for; false when the slot is gone, None when git
/// cannot tell which repository the slot holds.
fn is_held(root: &Path, cache: &Path) -> Option<bool> {
    let slot_cache = cache.parent()?;
    let Some(slot) = pool_slots(root).into_iter().find(|s| slot_parts(s) == slot_parts(slot_cache)) else { return Some(false) };
    let main = main_checkout(&slot)?;
    Some(cache.file_name()?.to_str()? == folder_key(Path::new(&main)))
}

/// Why the held cache `cache` is to be emptied, or None when it is within `limit`. Forgets that its slot had left.
fn too_big(cache: &Path, limit: u64) -> Option<String> {
    let _ = std::fs::remove_file(cache.join(LEFT_MARKER));
    let size = disk_size(cache).filter(|&s| s > limit)?;
    Some(format!("{:.1} GB, over {:.0} GB", gigabytes(size), gigabytes(limit)))
}

/// Why the cache `cache`, which its slot does not work with, is to go, or None until `keep` after the first time this
/// was asked (`LEFT_MARKER`).
fn left_long_ago(cache: &Path, keep: Duration) -> Option<String> {
    let marker = cache.join(LEFT_MARKER);
    let Ok(left) = std::fs::metadata(&marker).and_then(|m| m.modified()) else {
        let _ = std::fs::write(&marker, "");
        return None;
    };
    left.elapsed().is_ok_and(|t| t >= keep).then(|| "its working tree holds another repository".to_string())
}

/// Renames `cache` out of the way, so that deleting its gigabytes does not hold the pool, and gives a held one an empty
/// `cargo-target` in its place, as cargo cannot build through a `target` link that leads nowhere. None, and nothing
/// done, when a program has a file open in it or its slot has changed repository since `held` was read. A renamed
/// folder that outlives Harness is a cache for no repository, so a later `trim_caches` removes it.
fn set_aside(root: &Path, cache: &Path, held: bool) -> Result<Option<PathBuf>, String> {
    let _pool = lock_pool(root)?;
    if is_held(root, cache) != Some(held) || runs_in(&open_files()?, cache) {
        return Ok(None);
    }
    let name = cache.file_name().unwrap_or_default().to_string_lossy();
    let aside = cache.with_file_name(format!("deleted-{name}"));
    std::fs::rename(cache, &aside).map_err(|e| e.to_string())?;
    if held {
        std::fs::create_dir_all(cache.join("cargo-target")).map_err(|e| e.to_string())?;
    }
    Ok(Some(aside))
}

#[cfg(test)]
mod tests;
