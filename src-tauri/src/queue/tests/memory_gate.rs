//! Holding new workers back while memory is short.

use super::*;

#[test]
fn memory_is_short_at_warning_and_critical_pressure() {
    assert!(!memory_short(1));
    assert!(memory_short(2));
    assert!(memory_short(4));
}

#[test]
fn memory_pressure_reads_a_level_macos_knows() {
    assert!([1, 2, 4].contains(&memory_pressure()));
}

#[test]
fn a_short_memory_pass_starts_nothing_and_marks_what_would_start() {
    let items = [
        item(1, "p", "working"),
        item(2, "p", "queued"),
        item(3, "p", "queued"),
    ];
    let picked = to_start(&["p".into()], &items, &|_| 3, 3, false, &|_| vec![]).0;
    assert_eq!(picked, vec![2, 3]);
    let gate = memory_gate(&picked, &items, true);
    assert_eq!(
        gate,
        MemoryGate {
            start: vec![],
            mark: vec![2, 3],
            clear: vec![]
        }
    );
    // The gate changes no item's state: the running worker is still at work.
    assert_eq!(items[0].state, "working");
}

#[test]
fn a_short_memory_pass_marks_an_item_once_and_clears_one_no_longer_starting() {
    let short = |id| QueueItem {
        waiting: Some(MEMORY_SHORT.into()),
        ..item(id, "p", "queued")
    };
    let items = [short(1), short(2), item(3, "p", "queued")];
    assert_eq!(
        memory_gate(&[1, 3], &items, true),
        MemoryGate {
            start: vec![],
            mark: vec![3],
            clear: vec![2]
        }
    );
}

#[test]
fn items_start_and_lose_the_memory_mark_once_memory_is_back() {
    let tree = QueueItem {
        waiting: Some("all 4 are in use".into()),
        ..item(3, "p", "queued")
    };
    let items = [
        QueueItem {
            waiting: Some(MEMORY_SHORT.into()),
            ..item(1, "p", "queued")
        },
        item(2, "p", "queued"),
        tree,
    ];
    assert_eq!(
        memory_gate(&[1, 2, 3], &items, false),
        MemoryGate {
            start: vec![1, 2, 3],
            mark: vec![],
            clear: vec![1]
        }
    );
}
