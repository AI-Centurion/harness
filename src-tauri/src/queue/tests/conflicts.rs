//! Joining new conflicts to the conflict item that can still act on them.

use super::*;

#[test]
fn one_conflict_item_takes_new_conflicts_per_repository() {
    let conflict_item = |id, kind: &str, state, folder: &str, pane: Option<&str>| QueueItem {
        kind: Some(kind.into()),
        pr_folder: Some(folder.into()),
        worker_pane: pane.map(Into::into),
        merged_prs: vec![conflicting(id, "b")],
        ..item(id, "a", state)
    };
    let items = vec![
        conflict_item(1, "conflict", "queued", "/r", None),
        conflict_item(2, "merged", "working", "/r", Some("%2")),
        conflict_item(3, "conflict", "working", "/other", Some("%3")),
        conflict_item(4, "conflict", "checks", "/r", None),
        conflict_item(5, "conflict", "working", "/r", Some("%5")),
    ];
    // The running one first, else the queued one; old merged items and items with no worker that finished never.
    assert_eq!(open_conflict(&items, "/r").map(|i| i.id), Some(5));
    assert_eq!(open_conflict(&items[..4], "/r").map(|i| i.id), Some(1));
    assert_eq!(open_conflict(&items[1..4], "/r").map(|i| i.id), None);
    // A queued item with a worker pane is one whose worker is starting: neither path takes it.
    assert_eq!(
        open_conflict(
            &[conflict_item(6, "conflict", "queued", "/r", Some("%6"))],
            "/r"
        )
        .map(|i| i.id),
        None
    );
    // One with no pull requests is not a repository's conflict item.
    assert_eq!(
        open_conflict(
            &[QueueItem {
                merged_prs: Vec::new(),
                ..conflict_item(7, "conflict", "working", "/r", Some("%7"))
            }],
            "/r"
        )
        .map(|i| i.id),
        None
    );
}

#[test]
fn a_new_conflict_joins_the_item_whose_agent_is_running_and_the_agent_is_told() {
    let (c, id, items) = conflict_db("working", Some("%1"));
    let joining = db::MergedPr {
        worktree: Some("/w2".into()),
        ..conflicting(2, "b2")
    };
    let (joined, brief) = join_conflict(&c, &items, "/r", &joining)
        .unwrap()
        .expect("joins the running item");
    assert_eq!(joined, id);
    let item = db::queue_item(&c, id).unwrap();
    assert_eq!(
        item.merged_prs.iter().map(|p| p.number).collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(
        (item.text.as_str(), item.description.as_deref()),
        (
            CONFLICT_TITLE,
            Some("Pull requests #1, #2: Title 1; Title 2")
        )
    );
    assert_eq!(item.state, "working");
    assert!(
        brief.contains("- #1 (Title 1)")
            && brief.contains(
                "- #2 (Title 2): branch `b2`, base branch `main`, in its own working tree `/w2`"
            ),
        "{brief}"
    );
    let told = db::pending_messages(&c).unwrap();
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].item_id, told[0].harness), (id, true));
    for part in ["#2", "Title 2", "`b2`", "`main`", "`/w2`"] {
        assert!(
            told[0].text.contains(part),
            "{part} missing from {}",
            told[0].text
        );
    }
}

#[test]
fn a_conflict_item_whose_worker_reported_done_goes_back_to_work_when_a_pull_request_joins() {
    for state in ["checks", "review"] {
        let (c, id, items) = conflict_db(state, Some("%1"));
        assert!(
            join_conflict(&c, &items, "/r", &conflicting(2, "b2"))
                .unwrap()
                .is_some(),
            "{state}"
        );
        assert_eq!(db::queue_item(&c, id).unwrap().state, "working", "{state}");
        // With no tree of its own, the agent checks its branch out in its own working tree.
        assert!(
            db::pending_messages(&c).unwrap()[0]
                .text
                .contains("git checkout --detach origin/b2"),
            "{state}"
        );
    }
}

#[test]
fn the_joined_message_leaves_out_a_base_branch_it_does_not_know_and_names_the_item_s_pull_request()
{
    let (c, _, items) = conflict_db("working", Some("%1"));
    join_conflict(
        &c,
        &items,
        "/r",
        &db::MergedPr {
            note: String::new(),
            ..conflicting(2, "b2")
        },
    )
    .unwrap();
    let text = &db::pending_messages(&c).unwrap()[0].text;
    assert!(
        !text.contains("base branch `")
            && text.contains("branch `b2`, with no working tree")
            && text.contains("`done` and #1"),
        "{text}"
    );
}

#[test]
fn a_conflict_joins_the_running_item_before_a_queued_one() {
    let (c, running, _) = conflict_db("working", Some("%1"));
    let p = db::queue_item(&c, running).unwrap().project_id;
    let queued = db::NewFinishing {
        project: &p,
        position: 1,
        kind: "conflict",
        text: "t",
        description: "t",
        model: "opus",
        branch: Some("b3"),
        worktree: None,
        number: 3,
        folder: "/r",
        triager: None,
        merged: Some(&conflicting(3, "b3")),
    };
    let queued = db::add_finishing_item(&c, &queued).unwrap();
    let items = db::queue_items(&c, &p).unwrap();
    assert_eq!(
        join_conflict(&c, &items, "/r", &conflicting(2, "b2"))
            .unwrap()
            .map(|j| j.0),
        Some(running)
    );
    assert_eq!(db::queue_item(&c, queued).unwrap().merged_prs.len(), 1);
}

#[test]
fn a_conflict_joins_a_queued_item_without_telling_anyone() {
    let (c, id, items) = conflict_db("queued", None);
    assert_eq!(
        join_conflict(&c, &items, "/r", &conflicting(2, "b2"))
            .unwrap()
            .map(|j| j.0),
        Some(id)
    );
    assert_eq!(db::queue_item(&c, id).unwrap().merged_prs.len(), 2);
    assert!(db::pending_messages(&c).unwrap().is_empty());
}

#[test]
fn a_conflict_gets_its_own_item_when_the_repository_s_item_cannot_act() {
    // Finished, waiting on its checks with its worker closed, or stopped: a new item is added.
    for (state, pane) in [
        ("checks", None),
        ("review", None),
        ("archived", None),
        ("stopped", None),
        ("triaging", Some("%1")),
    ] {
        let (c, id, items) = conflict_db(state, pane);
        assert_eq!(
            join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap(),
            None,
            "{state}"
        );
        assert_eq!(
            db::queue_item(&c, id).unwrap().merged_prs.len(),
            1,
            "{state}"
        );
    }
}

#[test]
fn a_conflict_gets_its_own_item_when_the_running_worker_closed_in_between() {
    let (c, id, items) = conflict_db("working", Some("%1"));
    c.execute(
        "UPDATE queue_items SET worker_pane = NULL, state = 'review' WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert_eq!(
        join_conflict(&c, &items, "/r", &conflicting(2, "b2")).unwrap(),
        None
    );
    assert!(db::pending_messages(&c).unwrap().is_empty());
}
