//! The build caches of the pool's slots. Slot `wt-<n>` has the folder `caches/wt-<n>` beside the pool,
//! the same whichever agent holds the slot, with a folder per repository in it, so that a slot that goes to another
//! repository and comes back finds its build where it left it, and two repositories never share one. A slot's `target`
//! is a link to its cache's `cargo-target`, so every cargo run in the slot builds there, whatever started it: a worker,
//! a conversation that took the slot mid-session, or a hook or check either of them runs.

use super::{folder_key, main_checkout, run, slot_parts};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The folder holding the build caches of pool `root`'s slots: beside the pool, so the pool's scan (`pool_slots`) never
/// reads a cache as a slot.
fn caches_folder(root: &Path) -> PathBuf {
    root.parent().unwrap_or(root).join("caches")
}

/// The folder holding every slot's build caches under `home`: the folder a slot's `target` link leads to.
pub fn caches_root(home: &Path) -> PathBuf {
    caches_folder(&super::pool(home))
}

/// The build cache of the slot `slot` of pool `root` for the repository whose main checkout is `main`, as
/// `caches/wt-1/Users-will-workspace-harness`. None for a folder that is no slot, or a slot of the old pools of one
/// repository each (`agent-<n>`).
pub(super) fn slot_cache(root: &Path, slot: &Path, main: &Path) -> Option<PathBuf> {
    let (kind, n) = slot_parts(slot).filter(|(kind, _)| *kind != "agent")?;
    Some(
        caches_folder(root)
            .join(format!("{kind}-{n}"))
            .join(folder_key(main)),
    )
}

/// Points `target` in the slot `slot` of pool `root`, just checked out, at its cache's `cargo-target` for the
/// repository it holds (`slot_cache`), when that repository has a `Cargo.toml` at its top and ignores a file named
/// `target`. A `target` folder already there becomes the cache, so its build is kept; one there while the cache has a
/// build too replaces it, as the newer. A build cache only saves time, so failing leaves the slot as it was.
pub(super) fn link_cargo_target(root: &Path, slot: &Path) {
    let Some(cache) = main_checkout(slot).and_then(|m| slot_cache(root, slot, Path::new(&m)))
    else {
        return;
    };
    if slot.join("Cargo.toml").is_file() {
        let _ = link(slot, &cache.join("cargo-target"));
    }
}

/// Makes `slot/target` a link to `cache`, as `link_cargo_target` says; undone when git does not ignore the link.
fn link(slot: &Path, cache: &Path) -> std::io::Result<()> {
    let target = slot.join("target");
    let Some(moved) = make_way(&target, cache)? else {
        return Ok(());
    };
    std::fs::create_dir_all(cache)?;
    std::os::unix::fs::symlink(cache, &target)?;
    // Ignored as a folder (`target/`) is not ignored as a link: the link would make the slot look changed.
    if run("git", slot, &["check-ignore", "-q", "target"]).is_ok() {
        return Ok(());
    }
    std::fs::remove_file(&target)?;
    if moved {
        std::fs::rename(cache, &target)
    } else {
        Ok(())
    }
}

/// Clears `target` for a link to `cache`: an old link is removed, and a folder becomes the cache, replacing any build
/// the cache had. Some(whether a folder was moved), or None when `target` is a file, which stays.
fn make_way(target: &Path, cache: &Path) -> std::io::Result<Option<bool>> {
    match std::fs::symlink_metadata(target) {
        Ok(m) if m.is_symlink() => std::fs::remove_file(target).map(|()| Some(false)),
        Ok(m) if m.is_dir() => {
            if cache.exists() {
                std::fs::remove_dir_all(cache)?;
            }
            std::fs::create_dir_all(cache.parent().unwrap_or(cache))?;
            std::fs::rename(target, cache).map(|()| Some(true))
        }
        Ok(_) => Ok(None),
        Err(_) => Ok(Some(false)),
    }
}

/// Removes the build caches of pool `root`, whose slots' names start with `kind` (`wt`, or `wtc` in the conversations'
/// old pool), that no agent's work can be using: every cache of a slot not among `held` (the slots someone or
/// something keeps, git.rs `busy`), and, of a held slot, those of repositories other than the one it holds.
pub(super) fn clear(root: &Path, kind: &str, held: &[&PathBuf]) {
    for cache in slot_caches(root).filter(|c| slot_parts(c).is_some_and(|(k, _)| k == kind)) {
        match held.iter().find(|s| slot_parts(s) == slot_parts(&cache)) {
            Some(slot) => keep_only(
                &cache,
                main_checkout(slot).map(|m| folder_key(Path::new(&m))),
            ),
            None => drop(std::fs::remove_dir_all(&cache)),
        }
    }
}

/// Removes every repository's folder from the slot cache `cache` but the one named `repo`.
fn keep_only(cache: &Path, repo: Option<String>) {
    for other in
        subfolders(cache).filter(|r| r.file_name().and_then(|n| n.to_str()) != repo.as_deref())
    {
        let _ = std::fs::remove_dir_all(&other);
    }
}

/// The slot caches beside pool `root`, as `caches/wt-1`; none when there is no `caches` folder.
fn slot_caches(root: &Path) -> impl Iterator<Item = PathBuf> {
    subfolders(&caches_folder(root)).filter(|p| slot_parts(p).is_some())
}

/// What the folder `folder` holds; nothing when it cannot be read.
fn subfolders(folder: &Path) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
}

/// The disk space a slot's build caches take (`slot_cache`), for Settings.
#[derive(Debug, PartialEq, Serialize)]
pub struct CacheSize {
    /// The slot's cache folder, as `wt-1`.
    pub slot: String,
    pub bytes: u64,
}

/// The disk space each slot's build caches take, the pool's under `home` (`pool`), lowest number first; none when
/// there are none or `du` fails.
pub fn cache_sizes(home: &Path) -> Vec<CacheSize> {
    let pool = super::pool(home);
    let mut caches: Vec<PathBuf> = slot_caches(&pool).collect();
    if caches.is_empty() {
        return Vec::new();
    }
    caches.sort_by_key(|c| slot_parts(c));
    let names: Vec<String> = caches
        .iter()
        .map(|c| {
            c.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let args: Vec<&str> = ["-sk"]
        .into_iter()
        .chain(names.iter().map(String::as_str))
        .collect();
    // `du` counts a file hard-linked from two places once, as cargo links each binary it builds.
    run("du", &caches_folder(&pool), &args)
        .map(|out| out.lines().filter_map(cache_size).collect())
        .unwrap_or_default()
}

/// A line of `du -sk`'s output, as `2048\twt-1`, read as a cache's size.
fn cache_size(line: &str) -> Option<CacheSize> {
    let (kb, slot) = line.split_once('\t')?;
    Some(CacheSize {
        slot: slot.to_string(),
        bytes: kb.trim().parse::<u64>().ok()? * 1024,
    })
}

#[cfg(test)]
mod tests;
