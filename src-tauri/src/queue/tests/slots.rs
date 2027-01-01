//! Finished items whose slot in the pool is gone.

use super::*;

#[test]
fn only_finished_items_whose_slot_in_the_pool_is_gone_lose_it() {
    let root = std::env::temp_dir().join(format!("harness-removed-slots-{}", std::process::id()));
    let kept = root.join("agent-1");
    std::fs::create_dir_all(&kept).unwrap();
    let gone = root.join("agent-2").to_string_lossy().into_owned();
    let at = |id, state: &str, w: &str| QueueItem { worktree: Some(w.into()), ..item(id, "p", state) };
    let items = [
        at(1, "done", &gone),
        at(2, "failed", &gone),
        at(3, "queued", &gone),
        at(4, "working", &gone),
        at(5, "checks", &gone),
        at(6, "talking", &gone),
        at(7, "done", &kept.to_string_lossy()),
        at(8, "done", "/nowhere/agent-2"),
        at(9, "done", "/nowhere/main-checkout"),
        item(10, "p", "done"),
    ];
    assert_eq!(removed_slot_holders(&items), vec![1, 2, 8]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_finished_item_forgets_its_slot_once_the_slot_is_gone() {
    let conn = db::open(":memory:").unwrap();
    let project = db::create_project(&conn, "p").unwrap().id;
    let add = |state: &str| {
        let id = db::add_queue_item(&conn, &project, "text", &[], "", false).unwrap().id;
        db::set_queue_state(&conn, id, state).unwrap();
        db::set_worktree(&conn, id, Some("/nowhere/wt-2")).unwrap();
        id
    };
    let (done, working) = (add("done"), add("working"));
    let db: crate::Db = std::sync::Mutex::new(conn);

    forget_removed_slots(&db);

    let items = with_db(&db, db::all_queue_items).unwrap();
    let worktree = |id: i64| items.iter().find(|i| i.id == id).unwrap().worktree.clone();
    assert_eq!(worktree(done), None);
    assert_eq!(worktree(working).as_deref(), Some("/nowhere/wt-2"));
}
