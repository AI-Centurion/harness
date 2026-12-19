use super::*;

#[test]
fn release_stashes_uncommitted_files_and_keeps_build_folders() {
    let (dir, root) = slot_setup("slot-dirty");
    commit(&dir, ".gitignore", "target\n");
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    let slot = take(&dir, &root, Checkout::Branch("left"), NONE_HELD);
    std::fs::write(slot.join("a.txt"), "changed\n").unwrap();
    std::fs::write(slot.join("new.txt"), "new\n").unwrap();
    std::fs::create_dir_all(slot.join("target")).unwrap();
    std::fs::write(slot.join("target/build"), "x").unwrap();
    assert!(
        release_slot(&root, 4, &slot, true).is_err(),
        "a program runs in it"
    );
    assert_eq!(release_slot(&root, 4, &slot, false), Ok(()));
    assert_eq!(git(&slot, &["status", "--porcelain"]), "");
    assert!(slot.join("target/build").exists(), "ignored files stay");
    assert!(git(&dir, &["stash", "list"]).contains("on branch left"));
    assert_eq!(
        super::real(&take(&dir, &root, Checkout::Branch("next"), NONE_HELD)),
        super::real(&slot)
    );
    assert!(slot.join("target/build").exists());
    // Cleaning the free slots for disk space takes the build folders.
    clean_pools(&root, NONE_HELD);
    assert!(!slot.join("target").exists());
}

#[test]
fn a_taken_rust_slot_builds_into_its_cache_which_cleaning_the_free_slots_removes() {
    let (dir, root) = slot_setup("slot-cache");
    commit(&dir, ".gitignore", "/target\n");
    commit(&dir, "Cargo.toml", "[workspace]\n");
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    let slot = take(&dir, &root, Checkout::Branch("cached"), NONE_HELD);
    let cache = super::caches::slot_cache(&root, &slot, &super::real(&dir))
        .unwrap()
        .join("cargo-target");
    assert_eq!(std::fs::read_link(slot.join("target")).unwrap(), cache);
    std::fs::write(cache.join("build"), "x").unwrap();
    // Held, its cache stays.
    clean_pools(&root, &|_| Some("T1".into()));
    assert!(cache.join("build").exists());
    clean_pools(&root, NONE_HELD);
    assert!(!slot.join("target").exists());
    assert!(!cache.exists());
}

#[test]
fn files_stashed_when_a_tree_was_taken_come_back_in_the_next_one() {
    let (dir, root) = slot_setup("slot-pop");
    let holds = Holds(Default::default());
    let Take::Got(first) = holds.take(
        &dir,
        &root,
        "mine",
        Need {
            agent: Some("odd-yak"),
            ..PLAIN
        },
    ) else {
        panic!("no slot")
    };
    std::fs::write(first.join("a.txt"), "mine\n").unwrap();
    let mark = format!("harness: left in {} on ", first.display());
    assert_eq!(release_slot(&root, 4, &first, false), Ok(()));
    holds.0.borrow_mut().clear();
    // Another item takes it meanwhile, so the next tree is another slot.
    let Take::Got(other) = holds.take(
        &dir,
        &root,
        "theirs",
        Need {
            agent: Some("calm-lynx"),
            ..PLAIN
        },
    ) else {
        panic!("no slot")
    };
    assert!(other.ends_with("wt-1-calm-lynx"), "{other:?}");
    // A stash made since moves the found one's number.
    std::fs::write(dir.join("a.txt"), "someone else's\n").unwrap();
    git(&dir, &["stash", "push", "-q", "-m", "someone else's"]);
    let Take::Got(next) = holds.take(
        &dir,
        &root,
        "mine",
        Need {
            agent: Some("odd-yak"),
            ..PLAIN
        },
    ) else {
        panic!("no slot")
    };
    assert!(next.ends_with("wt-2-odd-yak"), "{next:?}");
    assert_eq!(pop_stash(&next, &mark), Ok(true));
    assert_eq!(
        std::fs::read_to_string(next.join("a.txt")).unwrap(),
        "mine\n"
    );
    let left = git(&dir, &["stash", "list"]);
    assert!(
        !left.contains(&mark) && left.contains("someone else's"),
        "{left}"
    );
    assert_eq!(pop_stash(&next, &mark), Ok(false));
    // A stash that does not apply stays.
    git(&next, &["commit", "-qam", "mine"]);
    std::fs::write(next.join("a.txt"), "again\n").unwrap();
    git(
        &next,
        &["stash", "push", "-q", "-m", &format!("{mark}branch mine")],
    );
    std::fs::write(next.join("a.txt"), "clash\n").unwrap();
    assert!(pop_stash(&next, &mark).is_err());
    assert!(git(&dir, &["stash", "list"]).contains(&mark));
}

#[test]
fn sweep_pools_removes_old_per_repository_slots_that_are_free() {
    let (dir, root) = slot_setup("slot-sweep");
    let old = root.join("repo");
    let holds = Holds(Default::default());
    let (Take::Got(free), Take::Got(held)) = (
        holds.take(&dir, &old, "f", PLAIN),
        holds.take(&dir, &old, "h", PLAIN),
    ) else {
        panic!("waits")
    };
    let held_real = super::real(&held);
    let notes = sweep_pools(&root, 4, &|p| {
        (super::real(p) == held_real).then(|| "#1".into())
    });
    assert!(notes.is_empty(), "{notes:?}");
    assert!(!free.exists() && held.exists() && branch_exists(&dir, "f"));
}

#[test]
fn the_conversations_old_pool_goes_once_its_trees_come_free() {
    let (dir, root) = slot_setup("slot-retire");
    let old = root.parent().unwrap().join("conversation-worktrees");
    assert!(
        retire_pool(&old, NONE_HELD).is_empty(),
        "no folder, nothing to do"
    );
    let (free, held) = (old.join("wtc-1-odd-yak"), old.join("wtc-2-calm-lynx"));
    std::fs::create_dir_all(&old).unwrap();
    for slot in [&free, &held] {
        git(
            &dir,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                &slot.to_string_lossy(),
                "main",
            ],
        );
    }
    let caches = root.parent().unwrap().join("caches");
    for cache in ["wtc-1/x", "wtc-2/x", "wt-1/x"] {
        std::fs::create_dir_all(caches.join(cache)).unwrap();
    }
    // A conversation still holds wtc-2: it stays with its cache, and so does the folder.
    let held_real = super::real(&held);
    assert!(retire_pool(&old, &|p| (super::real(p) == held_real)
        .then(|| "T3 calm-lynx".into()))
    .is_empty());
    assert!(!free.exists() && held.exists() && old.exists());
    assert!(!caches.join("wtc-1").exists() && caches.join("wtc-2").exists());
    // Given back, it goes, with its cache and the folder; the pool's caches stay.
    assert!(retire_pool(&old, NONE_HELD).is_empty());
    assert!(!old.exists() && !caches.join("wtc-2").exists());
    assert!(caches.join("wt-1/x").exists());
}
