//! Which project a project waits for, and the agent work line.

use super::*;

/// `project_ahead` for project `project`, with briefs that name no files.
fn ahead_of(c: &rusqlite::Connection, project: &str) -> Result<Option<Ahead>, String> {
    super::project_ahead(c, project, &|_| Vec::new())
}

#[test]
fn a_project_none_of_whose_items_would_start_waits_for_the_first_project_above_it_with_items() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[0], "triaging");
    add_item(&c, &p[0], "talking");
    add_item(&c, &p[1], "queued");
    add_item(&c, &p[2], "queued");
    // Two agents: A's queued item and B's take them, so C waits, for A, with its two items that hold.
    db::set_setting(&c, super::AGENTS_AT_ONCE, "2").unwrap();
    assert_eq!(ahead_of(&c, &p[2]), waits("A", 2));
    // With a third agent, C's item starts too: it waits for nothing.
    db::set_setting(&c, super::AGENTS_AT_ONCE, "3").unwrap();
    assert_eq!(ahead_of(&c, &p[2]), Ok(None));
}

#[test]
fn a_project_whose_items_would_start_or_with_none_above_it_waits_for_nothing() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "4").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[1], "queued");
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
    assert_eq!(ahead_of(&c, &p[1]), Ok(None));
    // A's own held item stops it, and no project above has items.
    let (c, p) = projects_db(&["A"]);
    add_item(&c, &p[0], "hold");
    add_item(&c, &p[0], "queued");
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
}

#[test]
fn a_project_with_nothing_queued_or_a_worker_running_waits_for_nothing() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[1], "review");
    add_item(&c, &p[2], "queued");
    add_item(&c, &p[2], "working");
    assert_eq!(ahead_of(&c, &p[1]), Ok(None));
    assert_eq!(ahead_of(&c, &p[2]), Ok(None));
}

#[test]
fn a_project_with_only_overnight_items_queued_waits_for_no_project_above_it() {
    let (c, p) = projects_db(&["A", "B"]);
    add_item(&c, &p[0], "review");
    let id = add_item(&c, &p[1], "queued");
    db::set_queue_overnight(&c, id, true).unwrap();
    assert_eq!(ahead_of(&c, &p[1]), Ok(None));
    // A normal item that cannot start still waits for A.
    db::set_setting(&c, super::AGENTS_AT_ONCE, "1").unwrap();
    add_item(&c, &p[0], "working");
    add_item(&c, &p[1], "queued");
    assert_eq!(ahead_of(&c, &p[1]), waits("A", 2));
}

#[test]
fn a_paused_project_waits_for_nothing_and_holds_no_project_below_it() {
    let (c, p) = projects_db(&["A", "B", "C", "D"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "1").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[1], "queued");
    add_item(&c, &p[3], "queued");
    super::set_paused(&c, &p[0], true).unwrap();
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
    // With A paused, B takes the one agent and D waits for B.
    assert_eq!(ahead_of(&c, &p[3]), waits("B", 1));
}

#[test]
fn an_archived_project_holds_no_project_below_it() {
    let (c, p) = projects_db(&["A", "B", "C", "D"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "1").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[3], "queued");
    assert_eq!(ahead_of(&c, &p[3]), waits("A", 1));
    db::archive_project(&c, &p[0]).unwrap();
    assert_eq!(ahead_of(&c, &p[3]), Ok(None));
}

#[test]
fn a_project_below_the_agent_work_line_is_below_it_and_holds_nothing() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    db::set_setting(&c, super::AGENTS_AT_ONCE, "1").unwrap();
    add_item(&c, &p[0], "queued");
    add_item(&c, &p[2], "queued");
    db::reorder_projects(&c, &p, &[p[0].clone()]).unwrap();
    assert_eq!(ahead_of(&c, &p[0]), Ok(Some(Ahead::BelowLine)));
    // A below the line holds back nobody: C gets the agent.
    assert_eq!(ahead_of(&c, &p[2]), Ok(None));
    // Paused, it says only that it is paused.
    super::set_paused(&c, &p[0], true).unwrap();
    assert_eq!(ahead_of(&c, &p[0]), Ok(None));
}

#[test]
fn only_unpaused_projects_above_the_agent_work_line_get_agents() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    let projects = |c: &rusqlite::Connection| db::list_projects(c, false).unwrap();
    // With no line saved, it sits at the bottom: every project gets agents.
    assert_eq!(agent_projects(&c, &projects(&c)).unwrap(), p);
    db::reorder_projects(&c, &p, &[p[2].clone()]).unwrap();
    super::set_paused(&c, &p[0], true).unwrap();
    assert_eq!(agent_projects(&c, &projects(&c)).unwrap(), vec![p[1].clone()]);
    assert_eq!(super::below_line(&c).unwrap(), vec![p[2].clone()]);
}

#[test]
fn a_project_below_the_line_never_gets_an_item_even_with_free_agents() {
    let (c, p) = projects_db(&["A", "B"]);
    let items = vec![item(1, &p[0], "queued"), item(2, &p[1], "queued")];
    db::reorder_projects(&c, &p, &[p[1].clone()]).unwrap();
    let ids = agent_projects(&c, &db::list_projects(&c, false).unwrap()).unwrap();
    assert_eq!(to_start(&ids, &items, &|_| usize::MAX, 8, false, &|_| Vec::new()).0, vec![1]);
    // Nor at night with an overnight item.
    let night = vec![overnight(3, &p[1], "queued")];
    assert_eq!(to_start(&ids, &night, &|_| usize::MAX, 8, true, &|_| Vec::new()).0, Vec::<i64>::new());
}

#[test]
fn a_paused_project_above_the_line_gets_no_item() {
    let (c, p) = projects_db(&["A", "B"]);
    let items = vec![item(1, &p[0], "queued"), item(2, &p[1], "queued")];
    super::set_paused(&c, &p[0], true).unwrap();
    let ids = agent_projects(&c, &db::list_projects(&c, false).unwrap()).unwrap();
    assert_eq!(to_start(&ids, &items, &|_| usize::MAX, 8, false, &|_| Vec::new()).0, vec![2]);
}

#[test]
fn saving_the_order_puts_the_projects_below_the_line_last() {
    let (c, p) = projects_db(&["A", "B", "C"]);
    // B is dragged below the line though the order names it second.
    db::reorder_projects(&c, &p, &[p[1].clone()]).unwrap();
    let order: Vec<String> = db::list_projects(&c, false).unwrap().into_iter().map(|x| x.id).collect();
    assert_eq!(order, vec![p[0].clone(), p[2].clone(), p[1].clone()]);
    // A new project goes first, above the line, and the line stays above B.
    let d = db::create_project(&c, "D").unwrap().id;
    assert_eq!(agent_projects(&c, &db::list_projects(&c, false).unwrap()).unwrap(), vec![d, p[0].clone(), p[2].clone()]);
}
