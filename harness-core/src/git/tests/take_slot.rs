use super::*;

#[test]
fn on_branch_needs_the_branch_checked_out_and_nothing_uncommitted() {
    let (dir, root) = slot_setup("on-branch");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    assert!(super::on_branch(&slot, "one"));
    assert!(!super::on_branch(&slot, "two"));
    std::fs::write(slot.join("loose.txt"), "x").unwrap();
    assert!(!super::on_branch(&slot, "one"));
    assert!(!super::on_branch(&root.join("gone"), "one"));
}

#[test]
fn main_checkout_of_a_slot_is_its_repository() {
    let (dir, root) = slot_setup("main-checkout");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    assert_eq!(
        super::main_checkout(&slot).map(|p| super::real(Path::new(&p))),
        Some(super::real(&dir))
    );
    assert_eq!(
        super::main_checkout(&dir).map(|p| super::real(Path::new(&p))),
        Some(super::real(&dir))
    );
    assert_eq!(super::main_checkout(&root.join("gone")), None);
}

#[test]
fn a_fifth_take_waits_and_names_the_holders() {
    let (dir, root) = slot_setup("slot-fifth");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        assert!(
            matches!(holds.take(&dir, &root, &format!("b{n}"), PLAIN), Take::Got(p) if p.ends_with(format!("wt-{n}")))
        );
    }
    let Take::Wait(why) = holds.take(&dir, &root, "b5", PLAIN) else {
        panic!("a fifth slot")
    };
    assert!(
        why.starts_with("all 4 are in use") && why.contains("wt-4"),
        "{why}"
    );
    assert!(!root.join("wt-5").exists());
    // Once one is given back, the next take gets it, with the branch it had kept.
    holds.0.borrow_mut().remove(1);
    let two = super::real(&root.join("wt-2"));
    assert_eq!(release_slot(&root, 4, &two, false), Ok(()));
    assert!(matches!(holds.take(&dir, &root, "b5", PLAIN), Take::Got(p) if super::real(&p) == two));
    assert!(branch_exists(&dir, "b2"));
}

#[test]
fn a_pool_keeps_the_size_it_is_given() {
    let (dir, root) = slot_setup("slot-size");
    let holds = Holds(Default::default());
    let six = Need { size: 6, ..PLAIN };
    for n in 1..=6 {
        assert!(
            matches!(holds.take(&dir, &root, &format!("b{n}"), six), Take::Got(p) if p.ends_with(format!("wt-{n}")))
        );
    }
    let Take::Wait(why) = holds.take(&dir, &root, "b7", six) else {
        panic!("a seventh slot")
    };
    assert!(why.starts_with("all 6 are in use"), "{why}");
    // Once the pool is made smaller, a slot above its size goes when given back, and a free one when swept.
    holds.0.borrow_mut().clear();
    let (three, five) = (root.join("wt-3"), root.join("wt-5"));
    assert_eq!(release_slot(&root, 2, &three, false), Ok(()));
    assert!(!three.exists());
    assert!(sweep_pools(&root, 2, NONE_HELD).is_empty());
    assert!(!five.exists() && root.join("wt-2").exists());
}

#[test]
fn do_it_now_grows_above_four_only_with_ten_gb_free() {
    let (dir, root) = slot_setup("slot-grow");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        holds.take(&dir, &root, &format!("b{n}"), PLAIN);
    }
    let low = Need {
        size: 4,
        grow: true,
        disk: false,
        free: Some(9_000_000_000),
        agent: None,
    };
    let Take::Wait(why) = holds.take(&dir, &root, "now", low) else {
        panic!("grew on a full disk")
    };
    assert!(why.starts_with("the disk is too full"), "{why}");
    let room = Need {
        size: 4,
        grow: true,
        disk: false,
        free: Some(LOW_DISK),
        agent: None,
    };
    let Take::Got(five) = holds.take(&dir, &root, "now", room) else {
        panic!("did not grow")
    };
    assert!(five.ends_with("wt-5"));
    // Given back, a slot above four goes; its branch stays.
    assert_eq!(release_slot(&root, 4, &five, false), Ok(()));
    assert!(!five.exists() && branch_exists(&dir, "now"));
    // A conversation waits on a full disk even with slots free.
    let talk = Need {
        size: 4,
        grow: false,
        disk: true,
        free: Some(1),
        agent: None,
    };
    assert!(
        matches!(holds.take(&dir, &root, "talk", talk), Take::Wait(w) if w.starts_with("the disk is too full"))
    );
}

#[test]
fn a_worker_and_a_conversation_take_different_free_slots_of_the_same_pool() {
    let (dir, root) = slot_setup("slot-mixed");
    let holds = Holds(Default::default());
    let worker = Need {
        agent: Some("odd-yak"),
        ..PLAIN
    };
    let conversation = Need {
        disk: true,
        free: Some(LOW_DISK),
        agent: Some("calm-lynx"),
        ..PLAIN
    };
    let Take::Got(first) = holds.take(&dir, &root, "work", worker) else {
        panic!("no slot")
    };
    let Take::Got(second) = holds.take(&dir, &root, "talk", conversation) else {
        panic!("no slot")
    };
    assert!(
        first.ends_with("wt-1-odd-yak") && second.ends_with("wt-2-calm-lynx"),
        "{first:?} {second:?}"
    );
    assert_eq!(first.parent(), second.parent());
    // Each takes what the other gave back.
    holds.0.borrow_mut().clear();
    let Take::Got(again) = holds.take(
        &dir,
        &root,
        "talk",
        Need {
            agent: Some("calm-lynx"),
            ..conversation
        },
    ) else {
        panic!("no slot")
    };
    assert!(
        again.ends_with("wt-2-calm-lynx"),
        "the slot with its branch: {again:?}"
    );
}

#[test]
fn another_repositorys_free_slot_is_made_again_for_this_one() {
    let (one, root) = slot_setup("slot-other-a");
    let (two, _) = sweep_repo_setup("slot-other-b");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        holds.take(&one, &root, &format!("a{n}"), PLAIN);
    }
    let slot = take(&two, &root, Checkout::Branch("fresh"), NONE_HELD);
    assert!(slot.ends_with("wt-1"), "{slot:?}");
    assert_eq!(
        super::main_checkout(&slot).map(|p| super::real(Path::new(&p))),
        Some(super::real(&two))
    );
    assert_eq!(git(&slot, &["branch", "--show-current"]), "fresh");
    assert!(branch_exists(&one, "a1"));
    assert!(!git(&one, &["worktree", "list"]).contains("wt-1"));
}

#[test]
fn a_slot_is_named_wt_n_or_wt_n_and_its_agent() {
    for name in [
        "wt-2",
        "wtc-1",
        "agent-3",
        "wt-2-plucky-otter",
        "wtc-10-odd-yak2",
    ] {
        assert!(super::is_slot(Path::new(name)), "{name}");
    }
    for name in [
        "wt-",
        "wt-x",
        "wt-2-",
        "wtc",
        "slots",
        "wt--odd-yak",
        "wt-2x-odd-yak",
    ] {
        assert!(!super::is_slot(Path::new(name)), "{name}");
    }
    assert_eq!(
        super::slot_number(Path::new("/p/wtc-10-odd-yak2")),
        Some(10)
    );
    assert!(same_slot(
        Path::new("/p/wt-2"),
        Path::new("/p/wt-2-odd-yak")
    ));
    assert!(!same_slot(Path::new("/p/wt-2"), Path::new("/q/wt-2")));
    assert!(!same_slot(Path::new("/p/wt-2"), Path::new("/p/wt-3")));
    assert!(!same_slot(Path::new("/p/a"), Path::new("/p/a")));
    // Renamed for another agent, it changed hands.
    assert!(same_slot(
        Path::new("/p/wt-2-odd-yak"),
        Path::new("/p/wt-2-odd-yak")
    ));
    assert!(!same_slot(
        Path::new("/p/wt-2-odd-yak"),
        Path::new("/p/wt-2-calm-lynx")
    ));
}

#[test]
fn a_slot_takes_its_new_holders_name_and_keeps_it_while_in_use() {
    let (dir, root) = slot_setup("slot-names");
    let holds = Holds(Default::default());
    let yak = Need {
        agent: Some("odd-yak"),
        ..PLAIN
    };
    let Take::Got(first) = holds.take(&dir, &root, "one", yak) else {
        panic!("no slot")
    };
    assert!(first.ends_with("wt-1-odd-yak"), "{first:?}");
    // A new slot takes the lowest number no slot has, whatever its name.
    let Take::Got(second) = holds.take(
        &dir,
        &root,
        "two",
        Need {
            agent: Some("calm-lynx"),
            ..PLAIN
        },
    ) else {
        panic!("no slot")
    };
    assert!(second.ends_with("wt-2-calm-lynx"), "{second:?}");
    // Given back, the slot goes to the next agent under that agent's name, moved by git with its branch kept.
    holds.0.borrow_mut().clear();
    let Take::Got(moved) = holds.take(
        &dir,
        &root,
        "one",
        Need {
            agent: Some("plucky-otter"),
            ..PLAIN
        },
    ) else {
        panic!("no slot")
    };
    assert!(moved.ends_with("wt-1-plucky-otter"), "{moved:?}");
    assert!(!first.exists());
    assert_eq!(git(&moved, &["branch", "--show-current"]), "one");
    assert!(git(&dir, &["worktree", "list"]).contains("wt-1-plucky-otter"));
    // Taken again by the same agent it keeps its name; with no agent it goes back to its number alone.
    assert_eq!(
        rename_slot(&moved, Some("plucky-otter"), true),
        Ok(moved.clone())
    );
    let refused = rename_slot(&moved, Some("odd-yak"), true).unwrap_err();
    assert!(refused.contains("keeps its name"), "{refused}");
    assert!(moved.exists());
    let plain = rename_slot(&moved, None, false).unwrap();
    assert!(plain.ends_with("wt-1") && plain.exists() && !moved.exists());
    assert!(rename_slot(&root, None, false)
        .unwrap_err()
        .contains("not a working tree of a pool"));
    let gone = rename_slot(&root.join("wt-9"), Some("odd-yak"), false).unwrap_err();
    assert!(gone.contains("is gone"), "{gone}");
}

#[test]
fn another_repositorys_free_slot_comes_back_under_the_new_holders_name() {
    let (one, root) = slot_setup("slot-names-a");
    let (two, _) = sweep_repo_setup("slot-names-b");
    let holds = Holds(Default::default());
    for n in 1..=4 {
        holds.take(&one, &root, &format!("a{n}"), PLAIN);
    }
    let held = |p: &Path| (!p.ends_with("wt-3")).then(|| "busy".to_string());
    let Take::Got(slot) = take_slot(
        &two,
        &root,
        Checkout::Branch("fresh"),
        Need {
            agent: Some("odd-yak"),
            ..PLAIN
        },
        &held,
        &|_| Ok(()),
    )
    .unwrap() else {
        panic!("no slot")
    };
    assert!(slot.ends_with("wt-3-odd-yak"), "{slot:?}");
    assert!(!root.join("wt-3").exists());
    assert_eq!(
        super::main_checkout(&slot).map(|p| super::real(Path::new(&p))),
        Some(super::real(&two))
    );
}

#[test]
fn a_detached_head_with_commits_on_no_branch_is_not_free() {
    let (dir, root) = slot_setup("slot-detached-work");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    git(&slot, &["checkout", "-q", "--detach"]);
    commit(&slot, "lost.txt", "x\n");
    let next = take(&dir, &root, Checkout::Branch("two"), NONE_HELD);
    assert!(next.ends_with("wt-2"), "{next:?}");
    assert!(slot.join("lost.txt").exists());
    assert_eq!(
        release_slot(&root, 4, &slot, false),
        Err("its commits are on no branch".into())
    );
    // Detached on a branch's commit, it is free.
    git(&slot, &["checkout", "-q", "--detach", "one"]);
    assert_eq!(
        super::real(&take(&dir, &root, Checkout::Branch("three"), NONE_HELD)),
        super::real(&slot)
    );
}

#[test]
fn take_slot_checks_out_a_local_branch_at_its_own_commit() {
    let (dir, root) = slot_setup("slot-local-branch");
    git(&dir, &["branch", "kept"]);
    let first = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    commit(&first, "kept.txt", "x\n");
    let tip = git(&first, &["rev-parse", "HEAD"]);
    git(&first, &["checkout", "-q", "--detach", "origin/main"]);
    let slot = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    assert_eq!(super::real(&slot), super::real(&first));
    assert_eq!(git(&slot, &["branch", "--show-current"]), "kept");
    assert_eq!(git(&slot, &["rev-parse", "HEAD"]), tip);
}

#[test]
fn a_branch_left_in_a_free_slot_of_another_pool_moves_to_the_new_slot() {
    let (dir, root) = slot_setup("slot-branch-elsewhere-free");
    let other_pool = dir.parent().unwrap().join("other-slots");
    let left = take_slot(
        &dir,
        &other_pool,
        Checkout::Branch("kept"),
        PLAIN,
        NONE_HELD,
        &|_| Ok(()),
    )
    .unwrap();
    let Take::Got(left) = left else {
        panic!("no slot")
    };
    let slot = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    assert_eq!(git(&slot, &["branch", "--show-current"]), "kept");
    assert_eq!(
        git(&left, &["branch", "--show-current"]),
        "",
        "detached where it was left"
    );
}

#[test]
fn a_branch_open_in_a_held_slot_is_refused_naming_the_holder() {
    let (dir, root) = slot_setup("slot-branch-elsewhere-held");
    let first = take(&dir, &root, Checkout::Branch("kept"), NONE_HELD);
    let held =
        |p: &Path| (super::real(p) == super::real(&first)).then(|| "T6 calm-lynx".to_string());
    let refused = take_slot(&dir, &root, Checkout::Branch("kept"), PLAIN, &held, &|_| {
        Ok(())
    })
    .unwrap_err();
    assert_eq!(
        refused,
        "Branch kept is open in wt-1, kept there by T6 calm-lynx."
    );
    assert_eq!(git(&first, &["branch", "--show-current"]), "kept");
}

#[test]
fn a_branch_checked_out_outside_a_pool_is_refused() {
    let (dir, root) = slot_setup("slot-branch-elsewhere-main");
    git(&dir, &["checkout", "-q", "-b", "kept"]);
    let refused = take_slot(
        &dir,
        &root,
        Checkout::Branch("kept"),
        PLAIN,
        NONE_HELD,
        &|_| Ok(()),
    )
    .unwrap_err();
    assert!(
        refused.starts_with("Branch kept is checked out in ")
            && refused.ends_with("; switch that folder to another branch first."),
        "{refused}"
    );
}

#[test]
fn take_slot_checks_out_a_pull_request_branch_detached() {
    let (dir, root) = slot_setup("slot-detached");
    git(&dir, &["update-ref", "refs/remotes/origin/pr", "main"]);
    let slot = take(&dir, &root, Checkout::Detached("pr"), NONE_HELD);
    assert_eq!(git(&slot, &["branch", "--show-current"]), "");
    assert!(!branch_exists(&dir, "pr"));
}

/// `reuse_slot` of `slot` for `branch`, where `held` names other holders: what it gave, and whether it called `hold`.
fn reuse(
    dir: &Path,
    root: &Path,
    slot: &Path,
    branch: &str,
    held: &dyn Fn(&Path) -> Option<String>,
) -> (Option<Take>, bool) {
    let recorded = std::cell::Cell::new(false);
    let hold = |p: &Path| {
        assert_eq!(p, slot);
        recorded.set(true);
        Ok(())
    };
    let got = reuse_slot(dir, root, slot, branch, held, &hold).unwrap();
    (got, recorded.get())
}

#[test]
fn a_held_clean_slot_is_reused_for_a_new_branch_from_the_default_branch_while_a_program_runs_there()
{
    let (dir, root) = slot_setup("reuse-clean");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    commit(&slot, "one.txt", "x\n");
    let mut program = Command::new("sleep")
        .arg("60")
        .current_dir(&slot)
        .spawn()
        .unwrap();
    let got = reuse(&dir, &root, &slot, "two", NONE_HELD);
    program.kill().unwrap();
    program.wait().unwrap();
    assert_eq!(got, (Some(Take::Got(slot.clone())), true));
    assert_eq!(git(&slot, &["branch", "--show-current"]), "two");
    assert_eq!(
        git(&slot, &["rev-parse", "HEAD"]),
        git(&dir, &["rev-parse", "origin/main"])
    );
    assert!(branch_exists(&dir, "one"));
}

#[test]
fn a_held_slot_already_on_the_branch_is_given_back_with_its_uncommitted_files() {
    let (dir, root) = slot_setup("reuse-same-branch");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    std::fs::write(slot.join("loose.txt"), "x").unwrap();
    assert_eq!(
        reuse(&dir, &root, &slot, "one", NONE_HELD),
        (Some(Take::Got(slot.clone())), true)
    );
    assert!(slot.join("loose.txt").exists());
}

#[test]
fn a_held_slot_with_uncommitted_files_is_left_as_it_was() {
    let (dir, root) = slot_setup("reuse-dirty");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    std::fs::write(slot.join("a.txt"), "changed\n").unwrap();
    std::fs::write(slot.join("loose.txt"), "x").unwrap();
    let before = git(&slot, &["status", "--porcelain"]);
    assert_eq!(reuse(&dir, &root, &slot, "two", NONE_HELD), (None, false));
    assert_eq!(git(&slot, &["status", "--porcelain"]), before);
    assert_eq!(git(&slot, &["branch", "--show-current"]), "one");
    assert_eq!(git(&dir, &["stash", "list"]), "");
    assert!(!branch_exists(&dir, "two"));
}

#[test]
fn a_held_slot_with_commits_on_no_branch_is_left_as_it_was() {
    let (dir, root) = slot_setup("reuse-lost-commits");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    git(&slot, &["checkout", "-q", "--detach"]);
    let tip = commit(&slot, "lost.txt", "x\n");
    assert_eq!(reuse(&dir, &root, &slot, "two", NONE_HELD), (None, false));
    assert_eq!(git(&slot, &["rev-parse", "HEAD"]), tip);
    assert!(!branch_exists(&dir, "two"));
}

#[test]
fn only_a_slot_of_this_pool_and_repository_that_no_other_item_holds_is_reused() {
    let (dir, root) = slot_setup("reuse-refused");
    let slot = take(&dir, &root, Checkout::Branch("one"), NONE_HELD);
    let (other, _) = sweep_repo_setup("reuse-refused-other");
    assert_eq!(
        reuse(&dir, &root, &slot, "two", &|_| Some("T6 calm-lynx".into())),
        (None, false)
    );
    assert_eq!(reuse(&other, &root, &slot, "two", NONE_HELD), (None, false));
    assert_eq!(
        reuse(&dir, &root.join("elsewhere"), &slot, "two", NONE_HELD),
        (None, false)
    );
    assert_eq!(
        reuse(&dir, &root, &root.join("wt-9"), "two", NONE_HELD),
        (None, false)
    );
    assert_eq!(git(&slot, &["branch", "--show-current"]), "one");
}
