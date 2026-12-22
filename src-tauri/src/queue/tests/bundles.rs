//! A bundle: one worker does its lead and the tickets nested under it, each on its own stacked pull request.

use super::*;

fn nested(id: i64, lead: i64, state: &str) -> QueueItem {
    QueueItem {
        lead_id: Some(lead),
        ..item(id, "p", state)
    }
}

#[test]
fn a_bundle_takes_its_lead_s_place_and_waits_for_its_tickets_to_be_triaged() {
    let projects = vec!["p".to_string()];
    let items = vec![
        item(1, "p", "queued"),
        nested(2, 1, "queued"),
        item(3, "p", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &items, &|_| usize::MAX, 5, false, &|_| Vec::new(
        ))
        .0,
        vec![1, 3]
    );
    // The lead does not start while one of its tickets is still being triaged.
    let triaging = vec![
        item(1, "p", "queued"),
        nested(2, 1, "triaging"),
        item(3, "p", "queued"),
    ];
    assert_eq!(
        to_start(&projects, &triaging, &|_| usize::MAX, 5, false, &|_| {
            Vec::new()
        })
        .0,
        vec![3]
    );
}

#[test]
fn a_running_bundle_counts_as_one_worker() {
    let items = vec![
        item(1, "p", "working"),
        nested(2, 1, "working"),
        nested(3, 1, "working"),
        item(4, "p", "queued"),
    ];
    let allowed = Allowed {
        agents: 2,
        wip: 2,
        trees: 4,
    };
    assert_eq!(
        full_limits(&items, "p", false, &allowed, &|| Ok(0)),
        Ok(FullLimits::default())
    );
}

#[test]
fn the_prompt_gives_each_ticket_its_branch_and_brief() {
    assert_eq!(bundle_prompt("lead", &[], &|_| String::new()), "");
    let t = QueueItem {
        description: Some("Fix login".into()),
        text: "login breaks".into(),
        images: vec!["/a.png".into()],
        ..item(7, "p", "queued")
    };
    let p = bundle_prompt("lead", &[(t, "fix-login".into())], &|id| {
        format!("brief {id}")
    });
    assert!(p.contains("gh pr create --base lead"), "{p}");
    for part in [
        "Ticket T7, on branch `fix-login`",
        "Description: Fix login",
        "brief 7",
        "login breaks",
        "- /a.png",
        "`T<number> #<pull request>`",
    ] {
        assert!(p.contains(part), "{part} in {p}");
    }
}

#[test]
fn the_report_gives_each_ticket_its_pull_request_or_why_it_failed() {
    let report = "done\n#10\n[T7](https://harness.invalid/queue/7) #11\nT70 #12\nT8 failed: tests would not pass\n";
    assert_eq!(nested_outcome(report, 7), Ok(11));
    assert_eq!(nested_outcome(report, 70), Ok(12));
    assert!(nested_outcome(report, 8)
        .unwrap_err()
        .contains("tests would not pass"));
    assert!(nested_outcome(report, 9)
        .unwrap_err()
        .contains("reported nothing"));
}

#[test]
fn messages_for_a_nested_ticket_go_to_its_lead_s_live_worker() {
    let lead = QueueItem {
        worker_pane: Some("%1".into()),
        ..item(1, "p", "working")
    };
    let n = QueueItem {
        branch: Some("feat-a".into()),
        pr_folder: Some("/repo".into()),
        ..nested(2, 1, "checks")
    };
    let items = vec![lead.clone(), n.clone()];
    assert_eq!(agent_item(&items, &n).map(|i| i.id), Some(1));
    assert_eq!(
        branch_agent(&items, "/repo", "feat-a", |_| None).map(|i| i.id),
        Some(1)
    );
    // Once the lead's worker ended, the nested ticket has no agent.
    let ended = vec![
        QueueItem {
            worker_pane: None,
            ..lead
        },
        n.clone(),
    ];
    assert_eq!(agent_item(&ended, &n).map(|i| i.id), None);
}

/// A database with lead `lead` working in a pane and tickets nested under it started with it; returns the ids.
fn running_bundle(nested: usize) -> (rusqlite::Connection, i64, Vec<i64>) {
    let (c, p) = projects_db(&["A"]);
    let lead = add_item(&c, &p[0], "queued");
    let ids: Vec<i64> = (0..nested).map(|_| add_item(&c, &p[0], "queued")).collect();
    for (k, id) in ids.iter().enumerate() {
        db::nest_item(&c, *id, lead).unwrap();
        assert!(db::start_nested(&c, *id, &format!("b{k}")).unwrap());
    }
    c.execute(
        "UPDATE queue_items SET state = 'working', worker_pane = '%1' WHERE id = ?1",
        [lead],
    )
    .unwrap();
    (c, lead, ids)
}

fn state(c: &rusqlite::Connection, id: i64) -> (String, Option<i64>) {
    let i = db::queue_item(c, id).unwrap();
    (i.state, i.lead_id)
}

#[test]
fn a_nested_ticket_follows_its_lead() {
    let (c, lead, ids) = running_bundle(1);
    let n = db::queue_item(&c, ids[0]).unwrap();
    assert_eq!(agent_of(&c, n.clone()).id, lead);
    follow_lead(&c, &n, lead).unwrap();
    assert_eq!(state(&c, n.id), ("working".into(), Some(lead)));
    // A lead queued to start again takes it back to Todo, still in the bundle and on its branch.
    c.execute(
        "UPDATE queue_items SET state = 'queued', worker_pane = NULL WHERE id = ?1",
        [lead],
    )
    .unwrap();
    follow_lead(&c, &n, lead).unwrap();
    assert_eq!(state(&c, n.id), ("queued".into(), Some(lead)));
    assert_eq!(
        db::queue_item(&c, n.id).unwrap().branch.as_deref(),
        Some("b0")
    );
}

#[test]
fn a_lead_that_stopped_sends_its_tickets_back_to_todo_out_of_the_bundle() {
    let (c, lead, ids) = running_bundle(1);
    c.execute(
        "UPDATE queue_items SET state = 'failed', worker_pane = NULL WHERE id = ?1",
        [lead],
    )
    .unwrap();
    follow_lead(&c, &db::queue_item(&c, ids[0]).unwrap(), lead).unwrap();
    assert_eq!(state(&c, ids[0]), ("queued".into(), None));
}

#[test]
fn a_finished_bundle_sends_each_ticket_to_its_checks_or_to_work_failed() {
    let (c, lead, ids) = running_bundle(2);
    let report = format!("done\n#10\nT{} #11\nT{} failed: no room\n", ids[0], ids[1]);
    finish_bundle(&c, lead, true, &report, Some("/repo")).unwrap();
    let first = db::queue_item(&c, ids[0]).unwrap();
    assert_eq!(
        (first.state.as_str(), first.pr_number, first.lead_id),
        ("checks", Some(11), Some(lead))
    );
    assert_eq!(state(&c, ids[1]), ("work_failed".into(), None));
    // A report other than done sends them all back to Todo.
    let (c, lead, ids) = running_bundle(1);
    finish_bundle(&c, lead, false, "failed\nno", Some("/repo")).unwrap();
    assert_eq!(state(&c, ids[0]), ("queued".into(), None));
}

#[test]
fn a_nested_pull_request_waits_for_its_lead_to_merge() {
    let on = |i: QueueItem, b: &str| QueueItem {
        branch: Some(b.into()),
        ..i
    };
    let lead = on(item(1, "p", "review"), "lead");
    let n = on(nested(2, 1, "review"), "nest");
    assert_eq!(busy_branches(&[lead, n.clone()], "p"), ["nest"]);
    // Once the lead merged and left the queue, the nested pull request may merge.
    assert!(busy_branches(&[n], "p").is_empty());
}
