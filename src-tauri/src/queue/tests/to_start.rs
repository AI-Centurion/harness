//! Which queued items start next, and in what order.

use super::*;

#[test]
fn only_a_queued_item_whose_worker_do_it_now_is_starting_is_marked_starting() {
    let mut items = [
        item(1, "p", "queued"),
        item(2, "p", "queued"),
        item(3, "p", "working"),
    ];
    mark_starting(&mut items, &[1, 3].into_iter().collect());
    assert_eq!(items.map(|i| i.starting), [true, false, false]);
}

#[test]
fn a_saved_merged_clean_up_never_starts_or_holds_the_queue() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let merged = |id, project| QueueItem {
        kind: Some("merged".into()),
        pr_folder: Some("/r".into()),
        ..item(id, project, "queued")
    };
    let items = vec![
        merged(1, "a"),
        merged(2, "b"),
        item(3, "b", "queued"),
        item(4, "c", "queued"),
    ];
    // Project a has only the old clean-up, so b comes first and c, below it, takes the spare places.
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 5, false, &|_| Vec::new(
        )),
        (vec![3, 4], Some(("b".into(), 1)))
    );
}

#[test]
fn spare_places_pass_down_the_projects_in_order() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let items = vec![
        item(1, "a", "queued"),
        item(2, "a", "queued"),
        item(3, "b", "queued"),
        item(4, "c", "queued"),
    ];
    // a's items take places first, then b's, then c's.
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 5, false, &|_| Vec::new(
        )),
        (vec![1, 2, 3, 4], Some(("a".into(), 2)))
    );
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 3, false, &|_| Vec::new(
        )),
        (vec![1, 2, 3], Some(("a".into(), 2)))
    );
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new(
        )),
        (vec![1, 2], Some(("a".into(), 2)))
    );
    // A project with no items between two that have some passes nothing over.
    let gap = vec![item(1, "a", "queued"), item(4, "c", "queued")];
    assert_eq!(
        to_start(&projects, &gap, &|_| usize::MAX, 5, false, &|_| Vec::new()),
        (vec![1, 4], Some(("a".into(), 1)))
    );
}

#[test]
fn a_held_item_in_the_first_project_passes_its_spare_agents_to_the_second_then_the_third() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    let items = vec![
        item(1, "a", "queued"),
        item(2, "a", "hold"),
        item(3, "a", "queued"),
        item(4, "b", "queued"),
        item(5, "c", "queued"),
        item(6, "c", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new(
        )),
        (vec![1, 4, 5, 6], Some(("a".into(), 3)))
    );
    // With fewer agents, the third project gets what the second leaves.
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 3, false, &|_| Vec::new(
        ))
        .0,
        vec![1, 4, 5]
    );
}

#[test]
fn running_workers_take_places_and_an_item_waits_for_the_ones_above_it() {
    let projects = vec!["a".to_string()];
    let items = vec![item(1, "b", "working"), item(2, "a", "queued")];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new(
        ))
        .0,
        vec![2]
    );
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 1, false, &|_| Vec::new(
        ))
        .0,
        Vec::<i64>::new()
    );
    let below = vec![item(1, "a", "working"), item(2, "a", "queued")];
    assert_eq!(
        to_start(&projects, &below, &|_| usize::MAX, 4, false, &|_| Vec::new(
        ))
        .0,
        vec![2]
    );
}

#[test]
fn a_working_item_does_not_stop_the_items_below_it() {
    let projects = vec!["a".to_string()];
    let items = vec![
        item(1, "a", "working"),
        item(2, "a", "queued"),
        item(3, "a", "queued"),
        item(4, "a", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new(
        )),
        (vec![2, 3, 4], Some(("a".into(), 4)))
    );
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new(
        ))
        .0,
        vec![2]
    );
}

#[test]
fn two_queued_items_that_overlap_start_one_at_a_time() {
    let projects = vec!["a".to_string()];
    let items = vec![
        item(1, "a", "queued"),
        item(2, "a", "queued"),
        item(3, "a", "queued"),
    ];
    let files = |id: i64| match id {
        1 | 2 => vec!["src/queue.rs (to_start)".to_string()],
        _ => vec!["src/queue.rs (message)".to_string()],
    };
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 4, false, &files).0,
        vec![1, 3]
    );
    // Once the first runs, the second still waits; when it has gone, the second starts.
    let running = vec![item(1, "a", "working"), item(2, "a", "queued")];
    assert_eq!(
        to_start(&projects, &running, &|_| usize::MAX, 4, false, &files).0,
        Vec::<i64>::new()
    );
    assert_eq!(
        to_start(&projects, &running[1..], &|_| usize::MAX, 4, false, &files).0,
        vec![2]
    );
}

#[test]
fn same_part_matches_a_shared_path_and_part_name() {
    let f = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(!same_part(&f(&["src/a.rs (one)"]), &f(&["src/a.rs (two)"])));
    assert!(same_part(
        &f(&["src/a.rs (one, two)"]),
        &f(&["src/a.rs (two)"])
    ));
    assert!(same_part(&f(&["src/a.rs"]), &f(&["src/a.rs (two)"])));
    assert!(!same_part(&f(&["src/a.rs"]), &f(&["src/b.rs"])));
    assert!(!same_part(&[], &f(&["src/a.rs"])));
}

#[test]
fn any_item_left_in_a_project_makes_it_the_first_and_lower_projects_take_the_spare_agents() {
    let projects = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    for state in ["triaging", "working", "checks", "hold", "failed"] {
        let items = vec![item(1, "a", state), item(2, "c", "queued")];
        assert_eq!(
            to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new(
            )),
            (vec![2], Some(("a".into(), 1))),
            "{state}"
        );
    }
    let idle = vec![
        item(1, "a", "hold"),
        item(4, "a", "failed"),
        item(2, "c", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &idle, &|_| usize::MAX, 4, false, &|_| Vec::new()),
        (vec![2], Some(("a".into(), 2)))
    );
}

#[test]
fn a_paused_item_does_not_start_and_the_items_below_it_do() {
    let projects = vec!["a".to_string()];
    let items = vec![
        QueueItem {
            paused: true,
            ..item(1, "a", "queued")
        },
        item(2, "a", "queued"),
        item(3, "a", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new(
        ))
        .0,
        vec![2, 3]
    );
}

#[test]
fn an_untriaged_item_stops_the_items_below_it_and_lower_projects() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let untriaged = vec![
        item(1, "a", "triaging"),
        item(2, "a", "queued"),
        item(3, "b", "queued"),
    ];
    // Lower projects are not stopped.
    assert_eq!(
        to_start(&projects, &untriaged, &|_| usize::MAX, 4, false, &|_| {
            Vec::new()
        }),
        (vec![3], Some(("a".into(), 2)))
    );
    let triaged = vec![
        item(1, "a", "queued"),
        item(2, "a", "queued"),
        item(3, "b", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &triaged, &|_| usize::MAX, 1, false, &|_| {
            Vec::new()
        })
        .0,
        vec![1]
    );
    // Items above it still start.
    let below = vec![
        item(1, "a", "queued"),
        item(2, "a", "triaging"),
        item(3, "a", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &below, &|_| usize::MAX, 4, false, &|_| Vec::new(
        ))
        .0,
        vec![1]
    );
}

#[test]
fn a_held_item_stops_every_item_below_it_and_an_overlapping_one_does_not() {
    let projects = vec!["a".to_string()];
    let overlap = vec![
        item(9, "b", "working"),
        item(1, "a", "queued"),
        item(2, "a", "queued"),
        item(3, "a", "queued"),
    ];
    let files = |id: i64| {
        if id == 9 || id == 1 {
            vec!["src/App.tsx (QueueRow)".to_string()]
        } else {
            Vec::new()
        }
    };
    assert_eq!(
        to_start(&projects, &overlap, &|_| usize::MAX, 4, false, &files).0,
        vec![2, 3]
    );
    let held = vec![
        item(1, "a", "hold"),
        item(2, "a", "queued"),
        item(3, "a", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &held, &|_| usize::MAX, 4, false, &|_| Vec::new()).0,
        Vec::<i64>::new()
    );
    // Once the held item leaves the queue, the items below it start.
    assert_eq!(
        to_start(&projects, &held[1..], &|_| usize::MAX, 4, false, &|_| {
            Vec::new()
        })
        .0,
        vec![2, 3]
    );
}

#[test]
fn a_proposed_item_neither_starts_nor_counts_nor_holds_lower_items() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let only = vec![item(1, "a", "proposed"), item(2, "b", "queued")];
    assert_eq!(
        to_start(&projects, &only, &|_| usize::MAX, 4, false, &|_| Vec::new()),
        (vec![2], Some(("b".into(), 1)))
    );
    let above = vec![
        item(1, "a", "proposed"),
        item(2, "a", "queued"),
        item(3, "a", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &above, &|_| usize::MAX, 2, false, &|_| Vec::new(
        )),
        (vec![2, 3], Some(("a".into(), 2)))
    );
}

#[test]
fn a_clarify_item_neither_starts_nor_counts_nor_holds_lower_items() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let only = vec![item(1, "a", "clarify"), item(2, "b", "queued")];
    assert_eq!(
        to_start(&projects, &only, &|_| usize::MAX, 4, false, &|_| Vec::new()),
        (vec![2], Some(("b".into(), 1)))
    );
    let above = vec![item(1, "a", "clarify"), item(2, "a", "queued")];
    assert_eq!(
        to_start(&projects, &above, &|_| usize::MAX, 4, false, &|_| Vec::new(
        )),
        (vec![2], Some(("a".into(), 1)))
    );
}

#[test]
fn a_project_left_out_of_to_start_neither_starts_nor_holds_lower_projects() {
    // A paused project is left out of `projects`; its running worker still takes a place.
    let projects = vec!["b".to_string()];
    let items = vec![
        item(1, "a", "queued"),
        item(2, "a", "working"),
        item(3, "b", "queued"),
        item(4, "b", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 2, false, &|_| Vec::new(
        )),
        (vec![3], Some(("b".into(), 2)))
    );
}

#[test]
fn waiters_are_served_oldest_first() {
    let waits = |id, since| QueueItem {
        waiting: Some("all 4 are in use".into()),
        waiting_since: Some(since),
        ..item(id, "p", "queued")
    };
    let items = [
        item(1, "p", "queued"),
        waits(2, 200),
        waits(3, 100),
        waits(4, 300),
    ];
    // `to_start` picked 1, 2 and 3 in queue order; "do it now" item 4 waits too.
    assert_eq!(oldest_first(&[1, 2, 3], &[4], &items), vec![3, 2, 4, 1]);
    assert_eq!(oldest_first(&[1, 3], &[3], &items), vec![3, 1]);
}

#[test]
fn an_overnight_item_does_not_block_the_item_below_it() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![overnight(1, "a", "queued"), item(2, "a", "queued")];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 4, true, &|_| Vec::new()),
        (vec![2], Some(("a".into(), 1)))
    );
    // Nor does it hold a lower project.
    let lower = vec![overnight(1, "a", "queued"), item(2, "b", "queued")];
    assert_eq!(
        to_start(&projects, &lower, &|_| usize::MAX, 4, true, &|_| Vec::new()),
        (vec![2], Some(("b".into(), 1)))
    );
}

#[test]
fn an_overnight_item_waits_while_another_item_is_queued_or_working() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let queued = vec![overnight(1, "a", "queued"), item(2, "b", "queued")];
    assert!(
        !to_start(&projects, &queued, &|_| usize::MAX, 4, true, &|_| Vec::new(
        ))
        .0
        .contains(&1)
    );
    let working = vec![overnight(1, "a", "queued"), item(2, "b", "working")];
    assert_eq!(
        to_start(
            &projects,
            &working,
            &|_| usize::MAX,
            4,
            true,
            &|_| Vec::new()
        ),
        (vec![], Some(("b".into(), 1)))
    );
    let triaging = vec![overnight(1, "a", "queued"), item(2, "b", "triaging")];
    assert_eq!(
        to_start(&projects, &triaging, &|_| usize::MAX, 4, true, &|_| {
            Vec::new()
        })
        .0,
        Vec::<i64>::new()
    );
}

#[test]
fn an_overnight_item_starts_at_night_once_the_queues_are_empty() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![
        item(1, "a", "proposed"),
        overnight(2, "b", "queued"),
        overnight(3, "b", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 4, true, &|_| Vec::new()),
        (vec![2], None)
    );
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 4, false, &|_| Vec::new(
        )),
        (vec![], None)
    );
    // A running overnight item does not stop the next one.
    let next = vec![overnight(2, "b", "working"), overnight(3, "b", "queued")];
    assert_eq!(
        to_start(&projects, &next, &|_| usize::MAX, 4, true, &|_| Vec::new()),
        (vec![3], None)
    );
    assert_eq!(
        to_start(&projects, &next, &|_| usize::MAX, 1, true, &|_| Vec::new()),
        (vec![], None)
    );
}

#[test]
fn finishing_items_go_below_the_front_run_and_above_the_rest() {
    assert_eq!(front_position(&[]), 1);
    assert_eq!(front_position(&[(1, false), (2, false)]), 1);
    assert_eq!(front_position(&[(1, true), (2, true), (3, false)]), 3);
    assert_eq!(front_position(&[(1, true), (2, true)]), 3);
    // One dragged down the queue is not part of the front run.
    assert_eq!(front_position(&[(1, true), (2, false), (3, true)]), 2);
}
