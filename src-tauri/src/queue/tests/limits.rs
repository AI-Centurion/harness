//! Each project's work in progress limit, and the recommended agents and trees.

use super::*;

#[test]
fn each_project_saves_its_own_work_in_progress_limit() {
    let c = db::open(":memory:").unwrap();
    assert_eq!(working_limit(&c, "a", 4).unwrap(), 4);
    set_working_limit(&c, "a", 9, 4).unwrap();
    assert_eq!(working_limit(&c, "a", 4).unwrap(), 4);
    set_working_limit(&c, "a", 3, 4).unwrap();
    // "Agents in parallel" lowered below the limit wins.
    assert_eq!(working_limit(&c, "a", 2).unwrap(), 2);
    // Another project's limit is its own.
    set_working_limit(&c, "b", 1, 4).unwrap();
    assert_eq!(
        (
            working_limit(&c, "a", 4).unwrap(),
            working_limit(&c, "b", 4).unwrap()
        ),
        (3, 1)
    );
}

#[test]
fn a_project_with_no_saved_limit_starts_from_the_old_global_one() {
    let c = db::open(":memory:").unwrap();
    db::set_setting(&c, "queue_working_limit", "2").unwrap();
    assert_eq!(working_limit(&c, "a", 4).unwrap(), 2);
    assert_eq!(working_limit(&c, "a", 1).unwrap(), 1);
    set_working_limit(&c, "a", 3, 4).unwrap();
    assert_eq!(
        (
            working_limit(&c, "a", 4).unwrap(),
            working_limit(&c, "b", 4).unwrap()
        ),
        (3, 2)
    );
}

#[test]
fn the_work_in_progress_limit_caps_how_many_of_a_project_s_items_start() {
    let projects = vec!["a".to_string()];
    let items = vec![item(1, "a", "queued"), item(2, "a", "queued")];
    assert_eq!(
        to_start(&projects, &items, &|_| 1, 4, false, &|_| Vec::new()).0,
        vec![1]
    );
    assert_eq!(
        to_start(&projects, &items, &|_| 0, 4, false, &|_| Vec::new()).0,
        Vec::<i64>::new()
    );
}

#[test]
fn a_project_at_its_limit_does_not_stop_another_project_s_items() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![
        item(1, "a", "working"),
        item(2, "a", "queued"),
        item(3, "b", "queued"),
        item(4, "b", "queued"),
    ];
    let limit = |p: &str| if p == "a" { 1 } else { 4 };
    assert_eq!(
        to_start(&projects, &items, &limit, 4, false, &|_| Vec::new()).0,
        vec![3, 4]
    );
    // b's own limit counts only b's items.
    assert_eq!(
        to_start(&projects, &items, &|_| 1, 4, false, &|_| Vec::new()).0,
        vec![3]
    );
}

#[test]
fn with_every_agent_busy_no_project_starts_an_item() {
    let projects = vec!["a".to_string(), "b".to_string()];
    let items = vec![
        item(1, "a", "working"),
        item(2, "b", "working"),
        item(3, "a", "queued"),
        item(4, "b", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &items, &|_| 4, 2, false, &|_| Vec::new()).0,
        Vec::<i64>::new()
    );
    // One more agent: the first project's item takes it.
    assert_eq!(
        to_start(&projects, &items, &|_| 4, 3, false, &|_| Vec::new()).0,
        vec![3]
    );
}

#[test]
fn recommendations_give_one_agent_and_one_working_tree_per_4_gb() {
    assert_eq!(recommended_agents(36), 9);
    assert_eq!(recommended_agents(2), 1);
    assert_eq!(recommended_trees(123), 30);
    assert_eq!(recommended_trees(3), 0);
}
