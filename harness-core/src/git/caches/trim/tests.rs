use super::super::tests::{add_slot, rust};
use super::super::link_cargo_target;
use super::*;

const NO_LIMIT: u64 = u64::MAX;

/// A pool with the slot `wt-1-odd-yak` of a Rust repository, its cache holding one 8 KB build file; returns the pool,
/// the slot and the repository's cache.
fn built_slot(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let (_, repo, root) = rust(name, "/target\n");
    let slot = add_slot(&repo, &root, "wt-1-odd-yak");
    link_cargo_target(&root, &slot);
    std::fs::write(slot.join("target/build"), vec![1u8; 8192]).unwrap();
    let cache = super::super::slot_cache(&root, &slot, &repo).unwrap();
    (root, slot, cache)
}

/// The cache of slot `wt-1` for a repository it does not hold, with a build in it.
fn left_cache(held: &Path) -> PathBuf {
    let left = held.with_file_name("other-repo");
    std::fs::create_dir_all(left.join("cargo-target/debug")).unwrap();
    left
}

#[test]
fn the_cache_of_a_repository_the_slot_left_goes_once_it_was_seen_gone_for_the_time_given() {
    let (root, _, held) = built_slot("trim-left");
    let left = left_cache(&held);
    assert!(trim_caches(&root, Duration::ZERO, NO_LIMIT).is_empty(), "first seen now");
    assert!(trim_caches(&root, Duration::from_secs(3600), NO_LIMIT).is_empty(), "within the hour");
    assert!(left.exists());
    let said = trim_caches(&root, Duration::ZERO, NO_LIMIT);
    assert_eq!(said, [format!("Removed the build cache {}: its working tree holds another repository.", left.display())]);
    assert!(!left.exists());
    assert!(held.join("cargo-target/build").exists(), "the one it holds stays");
    assert_eq!(std::fs::read_dir(held.parent().unwrap()).unwrap().count(), 1, "nothing is left beside it");
}

#[test]
fn a_slot_that_comes_back_to_a_repository_starts_its_hour_again() {
    let (root, _, held) = built_slot("trim-back");
    std::fs::write(held.join(LEFT_MARKER), "").unwrap();
    assert!(trim_caches(&root, Duration::ZERO, NO_LIMIT).is_empty());
    assert!(!held.join(LEFT_MARKER).exists());
    assert!(held.join("cargo-target/build").exists());
}

#[test]
fn a_cache_over_the_limit_is_emptied_and_the_slot_can_still_build() {
    let (root, slot, _) = built_slot("trim-big");
    let said = trim_caches(&root, Duration::ZERO, 1000);
    assert!(said.len() == 1 && said[0].contains("0.0 GB, over 0 GB"), "{said:?}");
    assert!(slot.join("target").is_dir(), "the link still leads to a folder");
    assert!(!slot.join("target/build").exists());
}

#[test]
fn a_cache_with_an_open_file_stays() {
    let (root, slot, held) = built_slot("trim-open");
    let left = left_cache(&held);
    let _in_held = std::fs::File::open(slot.join("target/build")).unwrap();
    let _in_left = std::fs::File::create(left.join("cargo-target/debug/.cargo-lock")).unwrap();
    trim_caches(&root, Duration::ZERO, 1000);
    assert!(trim_caches(&root, Duration::ZERO, 1000).is_empty());
    assert!(slot.join("target/build").exists() && left.exists());
}

#[test]
fn a_slot_git_cannot_read_keeps_its_caches() {
    let (root, slot, held) = built_slot("trim-unreadable");
    std::fs::write(slot.join(".git"), "gitdir: /nowhere").unwrap();
    trim_caches(&root, Duration::ZERO, 1000);
    assert!(trim_caches(&root, Duration::ZERO, 1000).is_empty());
    assert!(held.join("cargo-target/build").exists());
}

#[test]
fn the_caches_of_a_slot_that_is_gone_go_and_those_of_the_old_pool_stay() {
    let (root, _, held) = built_slot("trim-gone");
    let caches = held.parent().unwrap().parent().unwrap();
    let (gone, old_pool) = (caches.join("wt-9/repo"), caches.join("wtc-1/repo"));
    std::fs::create_dir_all(&gone).unwrap();
    std::fs::create_dir_all(&old_pool).unwrap();
    trim_caches(&root, Duration::ZERO, NO_LIMIT);
    trim_caches(&root, Duration::ZERO, NO_LIMIT);
    assert!(!gone.exists() && old_pool.exists());
}
