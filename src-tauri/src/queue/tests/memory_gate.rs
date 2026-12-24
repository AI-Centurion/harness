//! Holding new workers back while memory is short.

use super::*;

/// A pass clears the marks before its checks, so this is all that a pass whose checks fail does about them.
#[test]
fn the_memory_marks_go_with_the_hold_and_other_reasons_to_wait_stay() {
    let (c, projects) = projects_db(&["p"]);
    let [held, on_tree] = [MEMORY_SHORT, "all 4 are in use"].map(|reason| {
        let id = add_item(&c, &projects[0], "queued");
        db::set_waiting(&c, id, Some(reason)).unwrap();
        id
    });
    let waiting = |id| db::all_queue_items(&c).unwrap().into_iter().find(|i| i.id == id).unwrap().waiting;
    clear_memory_marks(&c, true).unwrap();
    assert_eq!(waiting(held).as_deref(), Some(MEMORY_SHORT));
    clear_memory_marks(&c, false).unwrap();
    assert_eq!(waiting(held), None);
    assert_eq!(waiting(on_tree).as_deref(), Some("all 4 are in use"));
}

#[test]
fn a_short_memory_pass_starts_nothing_and_marks_what_would_start() {
    let items = [item(1, "p", "working"), item(2, "p", "queued"), item(3, "p", "queued")];
    let picked = to_start(&["p".into()], &items, &|_| 3, 3, false, &|_| vec![]).0;
    assert_eq!(picked, vec![2, 3]);
    let gate = memory_gate(&picked, &items, true);
    assert_eq!(gate, MemoryGate { start: vec![], mark: vec![2, 3], clear: vec![] });
    // The gate changes no item's state: the running worker is still at work.
    assert_eq!(items[0].state, "working");
}

#[test]
fn a_short_memory_pass_marks_an_item_once_and_clears_one_no_longer_starting() {
    let short = |id| QueueItem { waiting: Some(MEMORY_SHORT.into()), ..item(id, "p", "queued") };
    let items = [short(1), short(2), item(3, "p", "queued")];
    assert_eq!(memory_gate(&[1, 3], &items, true), MemoryGate { start: vec![], mark: vec![3], clear: vec![2] });
}

#[test]
fn items_start_and_lose_the_memory_mark_once_memory_is_back() {
    let tree = QueueItem { waiting: Some("all 4 are in use".into()), ..item(3, "p", "queued") };
    let items = [QueueItem { waiting: Some(MEMORY_SHORT.into()), ..item(1, "p", "queued") }, item(2, "p", "queued"), tree];
    assert_eq!(memory_gate(&[1, 2, 3], &items, false), MemoryGate { start: vec![1, 2, 3], mark: vec![], clear: vec![1] });
}
