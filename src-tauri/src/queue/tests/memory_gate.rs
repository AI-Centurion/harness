//! Holding new workers back while memory is short.

use super::*;

fn at(level: u32, percent_free: u32) -> MemoryReading {
    MemoryReading { level, percent_free }
}

#[test]
fn critical_pressure_always_holds_workers_and_normal_never_does() {
    for held in [false, true] {
        for percent_free in [0, 14, 15, 24, 25, 100] {
            assert!(holds_workers(at(4, percent_free), held));
            assert!(!holds_workers(at(1, percent_free), held));
        }
    }
}

#[test]
fn a_mac_that_sits_at_warning_starts_workers() {
    // What an 8 GB Mac that never left warning had free.
    for percent_free in 31..=41 {
        assert!(!holds_workers(at(2, percent_free), false));
        assert!(!holds_workers(at(2, percent_free), true));
    }
}

#[test]
fn at_warning_the_hold_starts_low_and_ends_higher() {
    let readings = [15, 14, 15, 24, 14, 25, 24, 15, 14];
    let mut held = false;
    let held_after_each: Vec<bool> = readings.iter().map(|&percent_free| { held = holds_workers(at(2, percent_free), held); held }).collect();
    assert_eq!(held_after_each, [false, true, true, true, true, false, false, false, true]);
}

#[test]
fn a_hold_from_critical_pressure_lasts_until_enough_memory_is_free() {
    assert!(holds_workers(at(2, 24), true));
    assert!(!holds_workers(at(2, 25), true));
    assert!(!holds_workers(at(1, 10), true));
}

#[cfg(target_os = "macos")]
#[test]
fn macos_gives_its_pressure_level_and_percent_free() {
    assert!([1, 2, 4].contains(&read_system_number(c"kern.memorystatus_vm_pressure_level").unwrap()));
    assert!((0..=100).contains(&read_system_number(c"kern.memorystatus_level").unwrap()));
    assert_eq!(read_system_number(c"kern.no_such_name"), None);
}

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
