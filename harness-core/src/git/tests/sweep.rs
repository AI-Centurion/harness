use super::*;

#[test]
fn sweep_removes_a_merged_clean_old_worktree() {
    let (dir, wt) = sweep_repo_setup("sweep-merged");
    let notes = sweep_after(&dir, DAY, false, false);
    assert!(!wt.exists(), "{notes:?}");
    assert!(!branch_exists(&dir, "b"));
    assert!(notes.iter().any(|n| n.contains("removed")), "{notes:?}");
}

#[test]
fn sweep_keeps_a_worktree_with_a_commit_not_in_main() {
    let (dir, wt) = sweep_repo_setup("sweep-unmerged");
    commit(&wt, "b.txt", "work\n");
    sweep_after(&dir, DAY, false, false);
    assert!(wt.exists() && branch_exists(&dir, "b"));
}

#[test]
fn sweep_keeps_a_worktree_with_another_untracked_file() {
    let (dir, wt) = sweep_repo_setup("sweep-untracked");
    std::fs::write(wt.join("notes.txt"), "mine").unwrap();
    sweep_after(&dir, DAY, false, false);
    assert!(wt.join("notes.txt").exists() && branch_exists(&dir, "b"));
}

#[test]
fn sweep_keeps_a_worktree_changed_in_the_last_day() {
    let (dir, wt) = sweep_repo_setup("sweep-recent");
    sweep_after(&dir, Duration::ZERO, false, false);
    assert!(wt.exists() && branch_exists(&dir, "b"));
}

#[test]
fn sweep_keeps_a_worktree_in_use_or_with_an_open_pull_request() {
    let (dir, wt) = sweep_repo_setup("sweep-in-use");
    sweep_after(&dir, DAY, true, false);
    assert!(wt.exists());
    sweep_after(&dir, DAY, false, true);
    assert!(wt.exists() && branch_exists(&dir, "b"));
    // An error from either check keeps it too.
    sweep_repo(
        &dir,
        &[],
        SystemTime::now() + DAY,
        &|_| Err("lsof failed".into()),
        &|_| Ok(false),
    );
    sweep_repo(&dir, &[], SystemTime::now() + DAY, &|_| Ok(false), &|_| {
        Err("gh failed".into())
    });
    assert!(wt.exists());
}

#[test]
fn sweep_keeps_a_worktree_that_is_a_project_folder() {
    let (dir, wt) = sweep_repo_setup("sweep-project-folder");
    sweep_repo(
        &dir,
        &[wt.clone()],
        SystemTime::now() + DAY,
        &|_| Ok(false),
        &|_| Ok(false),
    );
    assert!(wt.exists());
}

#[test]
fn sweep_skips_a_slot() {
    let (dir, root) = slot_setup("sweep-slot");
    let slot = take(&dir, &root, Checkout::Branch("s"), NONE_HELD);
    let notes = sweep_after(&dir, DAY, false, false);
    assert!(slot.exists() && branch_exists(&dir, "s"), "{notes:?}");
    assert!(!notes.iter().any(|n| n.contains("wt-1")), "{notes:?}");
}

#[test]
fn worktree_with_only_ds_store_is_removed() {
    let dir = repo("ds-only");
    let wt = worktree_with_ds_store(&dir);
    assert_eq!(remove_worktree(&dir, wt.to_str().unwrap()), Ok(()));
    assert!(!wt.exists());
}

#[test]
fn worktree_with_other_untracked_file_is_kept() {
    let dir = repo("ds-and-other");
    let wt = worktree_with_ds_store(&dir);
    std::fs::write(wt.join("notes.txt"), "mine").unwrap();
    assert!(remove_worktree(&dir, wt.to_str().unwrap()).is_err());
    assert!(wt.join("notes.txt").exists() && wt.join(".DS_Store").exists());
}

#[test]
fn deregistered_leftover_folder_is_removed() {
    let dir = repo("leftover");
    let wt = worktree_with_ds_store(&dir);
    std::fs::remove_file(wt.join(".DS_Store")).unwrap();
    std::fs::remove_file(wt.join("sub/.DS_Store")).unwrap();
    // As after git deregistered it and failed to delete the folder: a plain folder of committed files.
    git(&dir, &["worktree", "remove", wt.to_str().unwrap()]);
    std::fs::create_dir_all(wt.join("sub")).unwrap();
    std::fs::write(wt.join("sub/a.txt"), "a").unwrap();
    assert_eq!(remove_worktree(&dir, wt.to_str().unwrap()), Ok(()));
    assert!(!wt.exists());
}

#[test]
fn branch_whose_extra_commit_is_an_empty_merge_adds_nothing() {
    let dir = repo("empty-merge");
    git(&dir, &["checkout", "-qb", "b"]);
    commit(&dir, "b.txt", "b\n");
    // The pull request is squash-merged into main, then main moves on and is merged into the branch.
    git(&dir, &["checkout", "-q", "main"]);
    git(&dir, &["merge", "-q", "--squash", "b"]);
    git(&dir, &["commit", "-qm", "squash"]);
    commit(&dir, "c.txt", "c\n");
    git(&dir, &["checkout", "-q", "b"]);
    git(&dir, &["merge", "-q", "--no-edit", "main"]);
    assert!(adds_nothing(&dir, "main", "b"));
    commit(&dir, "d.txt", "new work\n");
    assert!(!adds_nothing(&dir, "main", "b"));
}
