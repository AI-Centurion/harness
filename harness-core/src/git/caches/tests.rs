use super::{cache_size, cache_sizes, clear, link_cargo_target, slot_cache, CacheSize};
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A home folder of its own under the temp dir, with a repository at `home/repo` holding `files` (path, text) in one
/// commit; returns the home folder, the repository and the pool.
fn setup(name: &str, files: &[(&str, &str)]) -> (PathBuf, PathBuf, PathBuf) {
    let home =
        std::env::temp_dir().join(format!("harness-cache-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let repo = home.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q"]);
    for (path, text) in files {
        std::fs::write(repo.join(path), text).unwrap();
    }
    git(&repo, &["add", "-A"]);
    git(&repo, &["commit", "-qm", "a", "--allow-empty"]);
    let home = home.canonicalize().unwrap();
    (home.clone(), home.join("repo"), super::super::pool(&home))
}

/// A Rust repository that ignores `target` with `pattern`.
fn rust(name: &str, pattern: &str) -> (PathBuf, PathBuf, PathBuf) {
    setup(
        name,
        &[("Cargo.toml", "[workspace]\n"), (".gitignore", pattern)],
    )
}

/// A working tree of `repo` at `slot` in pool `root`.
fn add_slot(repo: &Path, root: &Path, slot: &str) -> PathBuf {
    let path = root.join(slot);
    std::fs::create_dir_all(root).unwrap();
    git(
        repo,
        &["worktree", "add", "-q", "--detach", &path.to_string_lossy()],
    );
    path
}

/// Where `slot`'s `target` link points, None when it is no link.
fn link_of(slot: &Path) -> Option<PathBuf> {
    std::fs::read_link(slot.join("target")).ok()
}

fn clean(slot: &Path) -> bool {
    let out = Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=all"])
        .current_dir(slot)
        .output()
        .unwrap();
    out.stdout.is_empty()
}

#[test]
fn a_slot_has_one_cache_per_repository_whichever_agent_holds_it() {
    let root = Path::new("/h/harness-harness/worktrees");
    let main = Path::new("/Users/will/workspace/app");
    let cache = Path::new("/h/harness-harness/caches/wt-2/Users-will-workspace-app");
    assert_eq!(
        slot_cache(root, &root.join("wt-2-odd-yak"), main).as_deref(),
        Some(cache)
    );
    assert_eq!(
        slot_cache(root, &root.join("wt-2"), main).as_deref(),
        Some(cache)
    );
    // A tree a conversation still holds in the old pool keeps its own cache until given back.
    let conversations = Path::new("/h/harness-harness/conversation-worktrees");
    let cache = Path::new("/h/harness-harness/caches/wtc-3/Users-will-workspace-app");
    assert_eq!(
        slot_cache(conversations, &conversations.join("wtc-3-calm-lynx"), main).as_deref(),
        Some(cache)
    );
    assert_eq!(
        slot_cache(root, Path::new("/Users/will/workspace/app"), main),
        None,
        "no slot"
    );
    assert_eq!(
        slot_cache(root, &root.join("app/agent-1"), main),
        None,
        "an old pool's slot"
    );
}

#[test]
fn a_rust_slot_builds_into_its_cache() {
    let (home, repo, root) = rust("link", "/target\n");
    let slot = add_slot(&repo, &root, "wt-1-odd-yak");
    link_cargo_target(&root, &slot);
    let cache = home
        .join("harness-harness/caches/wt-1")
        .join(super::folder_key(&repo))
        .join("cargo-target");
    assert_eq!(link_of(&slot), Some(cache.clone()));
    assert!(cache.is_dir());
    assert!(clean(&slot), "the link is ignored");
    // Taken again, the link stays the same.
    link_cargo_target(&root, &slot);
    assert_eq!(link_of(&slot), Some(cache));
}

#[test]
fn a_target_folder_already_in_the_slot_becomes_its_cache() {
    let (home, repo, root) = rust("move", "target\n");
    let slot = add_slot(&repo, &root, "wt-1");
    std::fs::create_dir_all(slot.join("target/debug")).unwrap();
    std::fs::write(slot.join("target/debug/built"), "x").unwrap();
    link_cargo_target(&root, &slot);
    let cache = home
        .join("harness-harness/caches/wt-1")
        .join(super::folder_key(&repo))
        .join("cargo-target");
    assert_eq!(link_of(&slot), Some(cache.clone()));
    assert!(cache.join("debug/built").exists());
    // `cargo clean` leaves a folder again; its build is the newer, so it replaces the cache's.
    std::fs::remove_file(slot.join("target")).unwrap();
    std::fs::create_dir_all(slot.join("target")).unwrap();
    std::fs::write(slot.join("target/newer"), "y").unwrap();
    link_cargo_target(&root, &slot);
    assert!(cache.join("newer").exists());
    assert!(!cache.join("debug/built").exists());
}

#[test]
fn a_slot_whose_repository_ignores_only_a_target_folder_keeps_its_own() {
    let (home, repo, root) = rust("folder-only", "target/\n");
    let slot = add_slot(&repo, &root, "wt-1");
    std::fs::create_dir_all(slot.join("target")).unwrap();
    std::fs::write(slot.join("target/built"), "x").unwrap();
    link_cargo_target(&root, &slot);
    assert_eq!(link_of(&slot), None);
    assert!(slot.join("target/built").exists(), "its folder is put back");
    assert!(clean(&slot));
    // With no folder there, nothing is left either.
    std::fs::remove_dir_all(slot.join("target")).unwrap();
    link_cargo_target(&root, &slot);
    assert!(!slot.join("target").exists());
    assert!(clean(&slot));
    let _ = home;
}

#[test]
fn a_slot_without_cargo_or_with_a_target_file_gets_no_link() {
    let (_, repo, root) = setup("not-rust", &[(".gitignore", "/target\n")]);
    let slot = add_slot(&repo, &root, "wt-1");
    link_cargo_target(&root, &slot);
    assert!(!slot.join("target").exists());
    let (_, repo, root) = rust("target-file", "/target\n");
    let slot = add_slot(&repo, &root, "wt-1");
    std::fs::write(slot.join("target"), "a file").unwrap();
    link_cargo_target(&root, &slot);
    assert_eq!(
        std::fs::read_to_string(slot.join("target")).unwrap(),
        "a file"
    );
    // An old pool's slot has no cache.
    let old = add_slot(&repo, &root.join("app"), "agent-1");
    link_cargo_target(&root.join("app"), &old);
    assert!(!old.join("target").exists());
}

#[test]
fn clearing_keeps_only_the_cache_a_held_slot_builds_in() {
    let (home, repo, root) = rust("clear", "/target\n");
    let held = add_slot(&repo, &root, "wt-1-odd-yak");
    let free = add_slot(&repo, &root, "wt-2");
    let caches = home.join("harness-harness/caches");
    let own = caches.join("wt-1").join(super::folder_key(&repo));
    for cache in [
        own.clone(),
        caches.join("wt-1/other-repo"),
        caches.join("wt-2/x"),
        caches.join("wt-9/x"),
        caches.join("wtc-1/x"),
    ] {
        std::fs::create_dir_all(&cache).unwrap();
    }
    std::fs::write(caches.join("notes"), "").unwrap();
    clear(&root, "wt", &[&held]);
    assert!(own.exists(), "the held slot's own repository");
    assert!(
        !caches.join("wt-1/other-repo").exists(),
        "another repository's, in a held slot"
    );
    assert!(!caches.join("wt-2").exists(), "a free slot's");
    assert!(
        !caches.join("wt-9").exists(),
        "a slot no longer in the pool"
    );
    assert!(
        caches.join("wtc-1/x").exists(),
        "the conversations' old pool's"
    );
    assert!(caches.join("notes").exists(), "no cache");
    let _ = free;
}

#[test]
fn cache_sizes_lists_each_slot_lowest_number_first_and_the_old_conversations_last() {
    let (home, _, _) = setup("sizes", &[]);
    assert_eq!(cache_sizes(&home), []);
    let caches = home.join("harness-harness/caches");
    for (slot, kb) in [("wtc-1", 8), ("wt-10", 4), ("wt-2", 16)] {
        std::fs::create_dir_all(caches.join(slot).join("repo")).unwrap();
        std::fs::write(caches.join(slot).join("repo/file"), vec![b'x'; kb * 1024]).unwrap();
    }
    std::fs::create_dir_all(caches.join("stray")).unwrap();
    let sizes = cache_sizes(&home);
    let slots: Vec<&str> = sizes.iter().map(|s| s.slot.as_str()).collect();
    assert_eq!(slots, ["wt-2", "wt-10", "wtc-1"]);
    assert!(
        sizes[0].bytes >= 16 * 1024 && sizes[0].bytes > sizes[1].bytes,
        "{sizes:?}"
    );
}

#[test]
fn a_du_line_reads_as_a_size_in_bytes_and_anything_else_as_none() {
    assert_eq!(
        cache_size("2048\twt-1"),
        Some(CacheSize {
            slot: "wt-1".into(),
            bytes: 2048 * 1024
        })
    );
    assert_eq!(cache_size("du: wt-1: Permission denied"), None);
    assert_eq!(cache_size("lots\twt-1"), None);
}
