use super::*;

#[test]
fn clean_up_removes_a_clean_working_tree_on_the_branch_and_keeps_a_dirty_one() {
    let (dir, head) = merged("worktree");
    let wt = dir.parent().unwrap().join("wt");
    git(&dir, &["worktree", "add", "-q", wt.to_str().unwrap(), "b"]);
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, true),
        Vec::<String>::new()
    );
    assert!(!wt.exists());
    assert!(!has_branch(&dir, "b"));

    let (dir, head) = merged("worktree-dirty");
    let wt = dir.parent().unwrap().join("wt");
    git(&dir, &["worktree", "add", "-q", wt.to_str().unwrap(), "b"]);
    std::fs::write(wt.join("new.txt"), "new\n").unwrap();
    let path = super::real(&wt).display().to_string();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert!(
        notes.len() == 1
            && notes[0].starts_with(&format!("The working tree at {path} was not removed: "))
            && notes[0].ends_with("Its branch `b` was kept."),
        "{notes:?}"
    );
    assert!(wt.join("new.txt").exists());
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_clears_a_clean_slot_on_the_branch_and_stashes_a_dirty_ones_files() {
    let (dir, head) = merged("slot");
    let slot = dir.parent().unwrap().join("wt-1");
    git(
        &dir,
        &["worktree", "add", "-q", slot.to_str().unwrap(), "b"],
    );
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, true),
        Vec::<String>::new()
    );
    assert_eq!(
        git(&slot, &["rev-parse", "HEAD"]),
        git(&dir, &["rev-parse", "origin/main"])
    );
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert!(!has_branch(&dir, "b"));

    let (dir, head) = merged("slot-dirty");
    let slot = dir.parent().unwrap().join("agent-1");
    git(
        &dir,
        &["worktree", "add", "-q", slot.to_str().unwrap(), "b"],
    );
    std::fs::write(slot.join("new.txt"), "new\n").unwrap();
    std::fs::write(slot.join("a.txt"), "changed\n").unwrap();
    assert_eq!(
        super::clean_up(&dir, "b", "main", "main", &head, true),
        Vec::<String>::new()
    );
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert_eq!(
        git(&slot, &["status", "--porcelain", "--untracked-files=all"]),
        ""
    );
    assert!(
        git(&dir, &["stash", "list", "--format=%gs"]).contains(&format!(
            "harness: left in {} on branch b",
            super::real(&slot).display()
        ))
    );
    assert!(git(&dir, &["show", "--name-only", "--format=", "stash@{0}^3"]).contains("new.txt"));
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_frees_the_slot_of_a_branch_merged_into_another_pull_requests_branch() {
    // A deklonk pull request: `b` squash-merged into feature branch `f`, while the worker's slot still has `b` checked
    // out with the untracked files deklonk writes.
    let (dir, head) = merged("deklonk");
    git(&dir, &["push", "-q", "origin", "origin/main:refs/heads/f"]);
    let slot = dir.parent().unwrap().join("wt-2-goose");
    git(
        &dir,
        &["worktree", "add", "-q", slot.to_str().unwrap(), "b"],
    );
    std::fs::create_dir_all(slot.join("tools/.metrics")).unwrap();
    std::fs::write(slot.join("tools/.metrics/crap.edn"), "{}\n").unwrap();
    gh_answers(&dir, &format!("echo {head}"), "true");
    assert_eq!(
        super::clean_up(&dir, "b", "main", "f", &head, false),
        Vec::<String>::new()
    );
    assert_eq!(gh_calls(&dir), [GH_REF, GH_DELETE]);
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert!(!has_branch(&dir, "b"));
}

#[test]
fn clean_up_keeps_the_branch_of_a_slot_git_cannot_free() {
    let (dir, head) = merged("slot-locked-index");
    let slot = dir.parent().unwrap().join("wt-1");
    git(
        &dir,
        &["worktree", "add", "-q", slot.to_str().unwrap(), "b"],
    );
    std::fs::write(slot.join("new.txt"), "new\n").unwrap();
    std::fs::write(dir.join(".git/worktrees/wt-1/index.lock"), "").unwrap();
    let path = super::real(&slot).display().to_string();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with(&format!("The working tree at {path} was not freed: "))
            && notes[0].ends_with(". Its branch `b` was kept."),
        "{notes:?}"
    );
    assert_eq!(git(&slot, &["branch", "--show-current"]), "b");
    assert!(slot.join("new.txt").exists());
    assert!(has_branch(&dir, "b"));
}

#[test]
fn clean_up_names_the_reason_a_locked_working_tree_was_not_removed() {
    let (dir, head) = merged("worktree-locked");
    let wt = dir.parent().unwrap().join("wt");
    git(&dir, &["worktree", "add", "-q", wt.to_str().unwrap(), "b"]);
    git(
        &dir,
        &[
            "worktree",
            "lock",
            "--reason",
            "held by test",
            wt.to_str().unwrap(),
        ],
    );
    let path = super::real(&wt).display().to_string();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with(&format!("The working tree at {path} was not removed: "))
            && notes[0].contains("locked"),
        "{notes:?}"
    );
    assert!(wt.exists());
}

#[test]
fn clean_up_notes_a_local_branch_git_will_not_delete() {
    let (dir, head) = merged("locked");
    std::fs::write(dir.join(".git/refs/heads/b.lock"), "").unwrap();
    let notes = super::clean_up(&dir, "b", "main", "main", &head, true);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with("The local branch `b` was not deleted: "),
        "{notes:?}"
    );
    assert!(has_branch(&dir, "b"));
}
