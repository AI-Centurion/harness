//! The build caches of the pools' slots. Slot `wt-<n>` (or `wtc-<n>`) has the folder `caches/wt-<n>` beside the pools,
//! the same whichever agent holds the slot, with a folder per repository in it, so that a slot that goes to another
//! repository and comes back finds its build where it left it, and two repositories never share one. A slot's `target`
//! is a link to its cache's `cargo-target`, so every cargo run in the slot builds there, whatever started it: a worker,
//! a conversation that took the slot mid-session, or a hook or check either of them runs.

use super::{folder_key, main_checkout, pool_kind, run, slot_parts};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The folder holding the build caches of pool `root`'s slots: beside the pool, so the pool's scan (`pool_slots`) never
/// reads a cache as a slot.
fn caches_folder(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("caches")
}

/// The build cache of the slot `slot` of pool `root` for the repository whose main checkout is `main`, as
/// `caches/wt-1/Users-will-workspace-harness`. None for a folder that is no slot, or a slot of the old pools of one
/// repository each (`agent-<n>`).
pub fn slot_cache(root: &Path, slot: &Path, main: &Path) -> Option<PathBuf> {
    let (kind, n) = slot_parts(slot).filter(|(kind, _)| *kind != "agent")?;
    Some(caches_folder(root).join(format!("{kind}-{n}")).join(folder_key(main)))
}

/// Points `target` in the slot `slot` of pool `root`, just checked out, at its cache's `cargo-target` for the
/// repository it holds (`slot_cache`), when that repository has a `Cargo.toml` at its top and ignores a file named
/// `target`. A `target` folder already there becomes the cache, so its build is kept; one there while the cache has a
/// build too replaces it, as the newer. A build cache only saves time, so failing leaves the slot as it was.
pub(super) fn link_cargo_target(root: &Path, slot: &Path) {
    let Some(cache) = main_checkout(slot).and_then(|m| slot_cache(root, slot, Path::new(&m))) else { return };
    if slot.join("Cargo.toml").is_file() {
        let _ = link(slot, &cache.join("cargo-target"));
    }
}

/// Makes `slot/target` a link to `cache`, as `link_cargo_target` says; undone when git does not ignore the link.
fn link(slot: &Path, cache: &Path) -> std::io::Result<()> {
    let target = slot.join("target");
    let moved = match std::fs::symlink_metadata(&target) {
        Ok(m) if m.is_symlink() => {
            std::fs::remove_file(&target)?;
            false
        }
        Ok(m) if m.is_dir() => {
            if cache.exists() {
                std::fs::remove_dir_all(cache)?;
            }
            std::fs::create_dir_all(cache.parent().unwrap_or(cache))?;
            std::fs::rename(&target, cache)?;
            true
        }
        Ok(_) => return Ok(()),
        Err(_) => false,
    };
    std::fs::create_dir_all(cache)?;
    std::os::unix::fs::symlink(cache, &target)?;
    // Ignored as a folder (`target/`) is not ignored as a link: the link would make the slot look changed.
    if run("git", slot, &["check-ignore", "-q", "target"]).is_ok() {
        return Ok(());
    }
    std::fs::remove_file(&target)?;
    if moved { std::fs::rename(cache, &target) } else { Ok(()) }
}

/// Removes the build caches of pool `root` that no agent's work can be using: every cache of a slot not among `held`
/// (the slots someone or something keeps, git.rs `busy`), and, of a held slot, those of repositories other than the
/// one it holds.
pub(super) fn clear(root: &Path, held: &[&PathBuf]) {
    let kind = pool_kind(root);
    let caches = std::fs::read_dir(caches_folder(root)).into_iter().flatten().flatten().map(|e| e.path());
    for cache in caches.filter(|c| slot_parts(c).is_some_and(|(k, _)| k == kind)) {
        let holder = held.iter().find(|s| slot_parts(s) == slot_parts(&cache));
        let Some(slot) = holder else {
            let _ = std::fs::remove_dir_all(&cache);
            continue;
        };
        let keep = main_checkout(slot).map(|m| folder_key(Path::new(&m)));
        for repo in std::fs::read_dir(&cache).into_iter().flatten().flatten().map(|e| e.path()) {
            if repo.file_name().and_then(|n| n.to_str()) != keep.as_deref() {
                let _ = std::fs::remove_dir_all(&repo);
            }
        }
    }
}

/// The disk space a slot's build caches take (`slot_cache`), for Settings.
#[derive(Debug, PartialEq, Serialize)]
pub struct CacheSize {
    /// The slot's cache folder, as `wt-1` or `wtc-2`.
    pub slot: String,
    pub bytes: u64,
}

/// The disk space each slot's build caches take, the pools' under `home` (`worker_pool`), workers' slots first, each
/// lowest number first; none when there are none or `du` fails.
pub fn cache_sizes(home: &Path) -> Vec<CacheSize> {
    let folder = caches_folder(&super::worker_pool(home));
    let mut caches: Vec<PathBuf> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| slot_parts(p).is_some()).collect();
    caches.sort_by_key(|c| slot_parts(c));
    if caches.is_empty() {
        return Vec::new();
    }
    let names: Vec<String> = caches.iter().map(|c| c.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
    let args: Vec<&str> = ["-sk"].into_iter().chain(names.iter().map(String::as_str)).collect();
    let Ok(out) = run("du", &folder, &args) else { return Vec::new() };
    // `du` counts a file hard-linked from two places once, as cargo links each binary it builds.
    out.lines().filter_map(|l| l.split_once('\t')).filter_map(|(kb, slot)| Some(CacheSize { slot: slot.to_string(), bytes: kb.trim().parse::<u64>().ok()? * 1024 })).collect()
}

#[cfg(test)]
mod tests;
