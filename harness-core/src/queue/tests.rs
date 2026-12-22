use super::{
    conversations_turn, holder, idle_longest, pool_size, refuse_move, take_idle_tree, tick,
    worker_checkout, worker_in_turn, working_trees_total, SlotHooks, WORKING_TREES_TOTAL,
};
use crate::db::{self, QueueItem};
use serde_json::json;
use std::path::Path;

fn item(id: i64, project: &str, state: &str) -> QueueItem {
    QueueItem {
        id,
        project_id: project.into(),
        position: id,
        state: state.into(),
        ..Default::default()
    }
}

fn merged(number: i64, branch: &str) -> db::MergedPr {
    db::MergedPr {
        number,
        title: String::new(),
        branch: branch.to_string(),
        note: String::new(),
        into_branch: None,
        worktree: None,
        waits_for_user: false,
    }
}

#[test]
fn one_pool_keeps_the_working_trees_total() {
    let c = db::open(":memory:").unwrap();
    // Until set: 8.
    assert_eq!(pool_size(&c).unwrap(), 8);
    db::set_setting(&c, WORKING_TREES_TOTAL, "6").unwrap();
    // A workers' share saved before the pools merged changes nothing.
    db::set_setting(&c, "worker_trees", "2").unwrap();
    assert_eq!(pool_size(&c).unwrap(), 6);
    // A total out of range is clamped to 4 to 16.
    db::set_setting(&c, WORKING_TREES_TOTAL, "40").unwrap();
    assert_eq!(
        (working_trees_total(&c).unwrap(), pool_size(&c).unwrap()),
        (16, 16)
    );
    db::set_setting(&c, WORKING_TREES_TOTAL, "2").unwrap();
    assert_eq!(pool_size(&c).unwrap(), 4);
}

#[test]
fn a_slot_is_held_by_another_live_item_only() {
    let at = |id, state: &str, w: &str| QueueItem {
        worktree: Some(w.into()),
        name: Some(format!("item {id}")),
        ..item(id, "p", state)
    };
    let slot = Path::new("/nowhere/wt-1");
    let items = [
        at(1, "talking", "/nowhere/wt-1"),
        at(2, "done", "/nowhere/wt-2"),
        at(3, "checks", "/nowhere/wt-3"),
    ];
    assert_eq!(holder(&items, 9, slot).as_deref(), Some("T1 item 1"));
    // An item's own slot does not stop it from taking that slot again.
    assert_eq!(holder(&items, 1, slot), None);
    // A finished item holds nothing.
    assert_eq!(holder(&items, 9, Path::new("/nowhere/wt-2")), None);
    assert!(holder(&items, 9, Path::new("/nowhere/wt-3")).is_some());
    // A slot is held under its old name and its name for an agent alike, but not another pool's of that number.
    assert!(holder(&items, 9, Path::new("/nowhere/wt-1-odd-yak")).is_some());
    let named = [at(6, "working", "/nowhere/wt-5-plucky-otter")];
    assert!(holder(&named, 9, Path::new("/nowhere/wt-5")).is_some());
    assert_eq!(
        holder(&named, 9, Path::new("/elsewhere/wt-5-plucky-otter")),
        None
    );
    assert_eq!(
        holder(&named, 9, Path::new("/nowhere/wt-6-plucky-otter")),
        None
    );
    // A conflict item holds each pull request's own working tree it resolves in.
    let own = db::MergedPr {
        worktree: Some("/nowhere/wt-4".into()),
        ..merged(5, "b")
    };
    let conflict = [QueueItem {
        merged_prs: vec![own],
        ..item(4, "p", "working")
    }];
    assert!(holder(&conflict, 9, Path::new("/nowhere/wt-4")).is_some());
    assert_eq!(holder(&conflict, 4, Path::new("/nowhere/wt-4")), None);
}

#[test]
fn stale_records_of_a_slot_hold_nothing() {
    let at = |id, state: &str, w: &str| QueueItem {
        worktree: Some(w.into()),
        ..item(id, "p", state)
    };
    // An archived item's worker is closed, whatever state it was archived in.
    let archived = [QueueItem {
        archived_at: Some("2026-12-14T03:39:50Z".into()),
        ..at(1, "checks", "/nowhere/wt-6-windy-calf")
    }];
    assert_eq!(
        holder(&archived, 9, Path::new("/nowhere/wt-6-windy-calf")),
        None
    );
    // A record under another agent's name of the slot: the slot changed hands since, renamed for its new holder.
    let renamed = [at(2, "review", "/nowhere/wt-6-cushy-gecko")];
    assert_eq!(
        holder(&renamed, 9, Path::new("/nowhere/wt-6-noble-sole")),
        None
    );
    assert!(holder(&renamed, 9, Path::new("/nowhere/wt-6-cushy-gecko")).is_some());
}

#[test]
fn a_conversation_takes_a_slot_only_when_no_other_has_waited_longer() {
    let waits = |id, state: &str, since| QueueItem {
        waiting_since: Some(since),
        ..item(id, "p", state)
    };
    let now = 10_000;
    let items = [
        waits(1, "talking", now - 60),
        waits(2, "talking", now - 30),
        item(3, "p", "talking"),
        waits(4, "queued", now - 600),
    ];
    assert!(conversations_turn(&items, 1, now));
    assert!(!conversations_turn(&items, 2, now));
    // One that has not waited yet goes behind both; a worker's wait is another pool's.
    assert!(!conversations_turn(&items, 3, now));
    assert!(conversations_turn(
        &[item(3, "p", "talking"), waits(4, "queued", now - 600)],
        3,
        now
    ));
    // A wait older than half an hour was given up.
    assert!(conversations_turn(
        &[waits(1, "talking", now - 3600), item(3, "p", "talking")],
        3,
        now
    ));
}

#[test]
fn ticks_the_one_box_that_matches_and_nothing_else() {
    let brief = "## Approach\n### Phase 1: base\n- [ ] Add the command\n- [ ] Add the command's tests\n  - [x] Done before\nText - [ ] not a box\n- [ x] not a box\n";
    assert_eq!(
        tick(brief, "Add the command").unwrap(),
        "## Approach\n### Phase 1: base\n- [x] Add the command\n- [ ] Add the command's tests\n  - [x] Done before\nText - [ ] not a box\n- [ x] not a box\n"
    );
    assert_eq!(
        tick(brief, " tests ").unwrap(),
        brief.replacen("- [ ] Add the command's", "- [x] Add the command's", 1)
    );
    assert!(tick(brief, "Add the")
        .unwrap_err()
        .starts_with("2 unticked boxes match"));
    assert_eq!(
        tick(brief, "Missing").unwrap_err(),
        "No unticked box matches \"Missing\"."
    );
    assert_eq!(
        tick(brief, "Done before").unwrap_err(),
        "The box \"Done before\" is ticked already."
    );
    assert!(tick(brief, "").is_err());
    // A file without a final newline keeps it that way.
    assert_eq!(tick("- [ ] one", "one").unwrap(), "- [x] one");
}

#[test]
fn a_tree_is_taken_only_from_an_idle_worker_of_the_pool_the_longest_idle_first() {
    let root = Path::new("/home/harness-harness/worktrees");
    let slot = |n: i64| format!("/home/harness-harness/worktrees/wt-{n}");
    let mut idle = item(1, "p", "checks");
    idle.worktree = Some(slot(1));
    idle.updated_at = "2026-12-13T10:00:00.000Z".into();
    // Nothing waits, or only items at work: no tree to take.
    assert_eq!(idle_longest(&[idle.clone()], 1, root, &|_| false), None);
    let mut working = item(2, "p", "working");
    working.worktree = Some(slot(2));
    assert_eq!(idle_longest(&[working.clone()], 9, root, &|_| false), None);
    let mut review = item(3, "p", "review");
    review.worktree = Some(slot(3));
    review.updated_at = "2026-12-13T09:00:00.000Z".into();
    let mut no_tree = item(4, "p", "checks");
    no_tree.updated_at = "2026-12-13T08:00:00.000Z".into();
    let mut other_pool = item(5, "p", "checks");
    other_pool.worktree = Some("/home/harness-harness/conversation-worktrees/wtc-1".into());
    other_pool.updated_at = "2026-12-13T07:00:00.000Z".into();
    let mut not_slot = item(6, "p", "review");
    not_slot.worktree = Some("/home/harness-harness/worktrees/branch-tree".into());
    not_slot.updated_at = "2026-12-13T06:00:00.000Z".into();
    // A conversation's tree in the same pool is never taken, however long it has been quiet.
    let mut talking = item(7, "p", "talking");
    talking.worktree = Some(slot(7));
    talking.updated_at = "2026-12-13T05:00:00.000Z".into();
    let items = [
        idle.clone(),
        working,
        review,
        no_tree,
        other_pool,
        not_slot,
        talking,
    ];
    assert_eq!(
        idle_longest(&items, 9, root, &|_| false),
        Some((3, slot(3).as_str()))
    );
    assert_eq!(
        idle_longest(&items, 3, root, &|_| false),
        Some((1, slot(1).as_str()))
    );
}

#[test]
fn a_worker_without_a_session_or_a_tree_counts_as_mid_turn() {
    let claude = Path::new("/nowhere/.claude");
    let mut worker = item(1, "p", "checks");
    worker.worktree = Some("/home/harness-harness/worktrees/wt-1".into());
    assert!(worker_in_turn(claude, &worker));
    worker.worker_session_id = Some("s".into());
    // A session whose transcript cannot be read.
    assert!(worker_in_turn(claude, &worker));
    worker.worktree = None;
    assert!(worker_in_turn(claude, &worker));
}

#[test]
fn a_tree_is_not_taken_from_a_worker_whose_session_is_mid_turn() {
    let root = Path::new("/home/harness-harness/worktrees");
    let checks = |id: i64, at: &str| {
        let mut i = item(id, "p", "checks");
        i.worktree = Some(format!("/home/harness-harness/worktrees/wt-{id}"));
        i.updated_at = at.into();
        i
    };
    let items = [
        checks(1, "2026-12-13T09:00:00.000Z"),
        checks(2, "2026-12-13T10:00:00.000Z"),
    ];
    // The older worker is still in a turn (running a step between two commands): the newer idle one gives its tree.
    let older_busy: &dyn Fn(&QueueItem) -> bool = &|i| i.id == 1;
    assert_eq!(
        idle_longest(&items, 9, root, older_busy),
        Some((2, "/home/harness-harness/worktrees/wt-2"))
    );
    assert_eq!(
        idle_longest(&items, 9, root, &|_| false),
        Some((1, "/home/harness-harness/worktrees/wt-1"))
    );
    assert_eq!(idle_longest(&items, 9, root, &|_| true), None);
}

fn queue_git(d: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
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
        .current_dir(d)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn an_idle_workers_tree_goes_to_the_waiting_item_unless_it_cannot_be_released() {
    let base = std::env::temp_dir().join(format!(
        "harness-queue-test-{}-idle-tree",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, root) = (base.join("repo"), base.join("worktrees"));
    std::fs::create_dir_all(&dir).unwrap();
    queue_git(&dir, &["init", "-q"]);
    queue_git(&dir, &["commit", "-q", "--allow-empty", "-m", "a"]);
    let slot = root.join("wt-1-odd-yak");
    queue_git(
        &dir,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "idle",
            slot.to_str().unwrap(),
        ],
    );
    let claude = base.join("claude");
    let mut idle = item(1, "p", "checks");
    idle.worktree = Some(slot.to_string_lossy().into_owned());
    idle.worker_session_id = Some("s".into());
    let transcript = crate::sessions::records_dir(&claude, &slot.to_string_lossy()).join("s.jsonl");
    std::fs::create_dir_all(transcript.parent().unwrap()).unwrap();
    let turn = |stop: &str| json!({"type": "assistant", "message": {"stop_reason": stop, "content": [{"type": "text", "text": "x"}]}});
    std::fs::write(&transcript, format!("{}\n", turn("tool_use"))).unwrap();
    let took = std::cell::RefCell::new(Vec::new());
    let items = std::cell::RefCell::new(vec![idle]);
    let hooks = SlotHooks {
        items: &|| Ok(items.borrow().clone()),
        hold: &|_| Ok(()),
        took: &|id, slot| Ok(took.borrow_mut().push((id, slot.to_string()))),
    };
    // A worker mid-turn keeps its tree, with nothing to add to the reason.
    assert_eq!(
        take_idle_tree(&root, &claude, 4, 2, &hooks),
        Ok(Err(String::new()))
    );
    assert!(took.borrow().is_empty());
    std::fs::write(&transcript, format!("{}\n", turn("end_turn"))).unwrap();
    // Commits on no branch: the tree stays with its worker.
    queue_git(&slot, &["checkout", "-q", "--detach"]);
    queue_git(&slot, &["commit", "-q", "--allow-empty", "-m", "loose"]);
    assert_eq!(
        take_idle_tree(&root, &claude, 4, 2, &hooks),
        Ok(Err(
            "; T1 is idle but keeps its tree: its commits are on no branch".into()
        ))
    );
    assert!(took.borrow().is_empty());
    // Back on its branch, it is released and recorded as taken from item 1.
    queue_git(&slot, &["checkout", "-q", "-B", "idle"]);
    assert_eq!(take_idle_tree(&root, &claude, 4, 2, &hooks), Ok(Ok(())));
    assert_eq!(
        *took.borrow(),
        vec![(1, slot.to_string_lossy().into_owned())]
    );
    // No idle worker: nothing to add to the reason.
    items.borrow_mut().clear();
    assert_eq!(
        take_idle_tree(&root, &claude, 4, 2, &hooks),
        Ok(Err(String::new()))
    );
    // A queue that cannot be read, or a record that fails, is an error.
    let broken = SlotHooks {
        items: &|| Err("no queue".into()),
        ..hooks
    };
    assert_eq!(
        take_idle_tree(&root, &claude, 4, 2, &broken),
        Err("no queue".into())
    );
    let mut idle = item(1, "p", "review");
    idle.worktree = Some(slot.to_string_lossy().into_owned());
    idle.worker_session_id = Some("s".into());
    let idle = vec![idle];
    let unrecorded = SlotHooks {
        items: &|| Ok(idle.clone()),
        hold: &|_| Ok(()),
        took: &|_, _| Err("locked".into()),
    };
    assert_eq!(
        take_idle_tree(&root, &claude, 4, 2, &unrecorded),
        Err("locked".into())
    );
}

#[test]
fn follow_up_work_on_a_pull_request_has_its_branch_detached_and_new_work_its_own_branch() {
    for kind in [
        "checks", "conflict", "change", "tests", "split", "mutation", "clean", "deklonk",
    ] {
        let follow_up = QueueItem {
            kind: Some(kind.into()),
            ..Default::default()
        };
        assert!(
            matches!(
                worker_checkout(&follow_up, "b"),
                crate::git::Checkout::Detached("b")
            ),
            "{kind}"
        );
    }
    for kind in [Some("review"), None] {
        let new = QueueItem {
            kind: kind.map(str::to_string),
            ..Default::default()
        };
        assert!(
            matches!(
                worker_checkout(&new, "b"),
                crate::git::Checkout::Branch("b")
            ),
            "{kind:?}"
        );
    }
}

#[test]
fn refuse_move_keeps_an_item_out_of_its_own_project_and_away_from_workers() {
    let to = db::create_project(&db::open(":memory:").unwrap(), "Beta").unwrap();
    assert_eq!(
        refuse_move(7, "queued", &to.id, &to),
        Err("Item 7 is already in Beta.".into())
    );
    assert_eq!(
        refuse_move(7, "working", &to.id, &to),
        Err("Item 7 is already in Beta.".into())
    );
    assert_eq!(refuse_move(7, "queued", "other", &to), Ok(()));
    assert_eq!(refuse_move(7, "hold", "other", &to), Ok(()));
    for state in [
        "triaging", "working", "checks", "failed", "proposed", "talking",
    ] {
        assert_eq!(
            refuse_move(7, state, "other", &to),
            Err(format!(
                "Item 7 is {state}: only a queued or held item can be moved."
            ))
        );
    }
}
