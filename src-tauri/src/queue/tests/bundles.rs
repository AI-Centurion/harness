//! A bundle: one worker does its lead and the tickets nested under it, on the lead's branch and in its pull request.

use super::*;

fn nested(id: i64, lead: i64, state: &str) -> QueueItem {
    QueueItem { lead_id: Some(lead), ..item(id, "p", state) }
}

#[test]
fn a_bundle_takes_its_lead_s_place_and_waits_for_its_tickets_to_be_triaged() {
    let projects = vec!["p".to_string()];
    let items = vec![item(1, "p", "queued"), nested(2, 1, "queued"), item(3, "p", "queued")];
    assert_eq!(to_start(&projects, &items, &|_| usize::MAX, 5, false, &|_| Vec::new()).0, vec![1, 3]);
    // The lead does not start while one of its tickets is still being triaged.
    let triaging = vec![item(1, "p", "queued"), nested(2, 1, "triaging"), item(3, "p", "queued")];
    assert_eq!(to_start(&projects, &triaging, &|_| usize::MAX, 5, false, &|_| Vec::new()).0, vec![3]);
}

#[test]
fn a_running_bundle_counts_as_one_worker() {
    let items = vec![item(1, "p", "working"), nested(2, 1, "working"), nested(3, 1, "working"), item(4, "p", "queued")];
    let allowed = Allowed { agents: 2, wip: 2, trees: 4 };
    assert_eq!(full_limits(&items, "p", false, &allowed, &|| Ok(0)), Ok(FullLimits::default()));
}

#[test]
fn the_prompt_puts_every_ticket_on_the_lead_s_branch_with_its_brief() {
    assert_eq!(bundle_prompt(&[], &|_| String::new()), "");
    let t = QueueItem { description: Some("Fix login".into()), text: "login breaks".into(), images: vec!["/a.png".into()], ..item(7, "p", "queued") };
    let p = bundle_prompt(&[t], &|id| format!("brief {id}"));
    assert!(!p.contains("gh pr create"), "{p}");
    for part in ["in its pull request", "`T<number>`", "Ticket T7:", "Description: Fix login", "brief 7", "login breaks", "- /a.png", "`T<number> done`", "`T<number> failed: <why>`"] {
        assert!(p.contains(part), "{part} in {p}");
    }
}

#[test]
fn the_report_puts_each_ticket_in_the_lead_s_pull_request_or_says_why_not() {
    let report = "done\n#10\n[T7](https://harness.invalid/queue/7) done\nT70 done\nT8 failed: tests would not pass\nT6 started\n";
    assert_eq!(nested_outcome(report, 7, Some(10)), Ok(10));
    assert_eq!(nested_outcome(report, 70, Some(10)), Ok(10));
    assert!(nested_outcome(report, 70, None).unwrap_err().contains("no pull request"));
    assert!(nested_outcome(report, 8, Some(10)).unwrap_err().contains("tests would not pass"));
    assert!(nested_outcome(report, 6, Some(10)).unwrap_err().contains("T6 started"));
    assert_eq!(nested_outcome(report, 9, Some(10)), Err(NOTHING_REPORTED.into()));
    // A worker started before bundles shared one pull request reports each ticket's own.
    assert_eq!(nested_outcome("done\n#10\nT7 #11\n", 7, Some(10)), Ok(11));
}

#[test]
fn messages_for_a_nested_ticket_go_to_its_lead_s_live_worker() {
    let lead = QueueItem { worker_pane: Some("%1".into()), ..item(1, "p", "working") };
    let n = QueueItem { branch: Some("feat-a".into()), pr_folder: Some("/repo".into()), ..nested(2, 1, "checks") };
    let items = vec![lead.clone(), n.clone()];
    assert_eq!(agent_item(&items, &n).map(|i| i.id), Some(1));
    assert_eq!(branch_agent(&items, "/repo", "feat-a", |_| None).map(|i| i.id), Some(1));
    // Once the lead's worker ended, the nested ticket has no agent.
    let ended = vec![QueueItem { worker_pane: None, ..lead }, n.clone()];
    assert_eq!(agent_item(&ended, &n).map(|i| i.id), None);
}

/// A database with lead `lead` working in a pane and tickets nested under it started with it; returns the ids.
fn running_bundle(nested: usize) -> (rusqlite::Connection, i64, Vec<i64>) {
    let (c, p) = projects_db(&["A"]);
    let lead = add_item(&c, &p[0], "queued");
    let ids: Vec<i64> = (0..nested).map(|_| add_item(&c, &p[0], "queued")).collect();
    for id in &ids {
        db::nest_item(&c, *id, lead).unwrap();
        assert!(db::start_nested(&c, *id).unwrap());
    }
    c.execute("UPDATE queue_items SET state = 'working', worker_pane = '%1' WHERE id = ?1", [lead]).unwrap();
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
    // A lead queued to start again takes it back to Todo, still in the bundle, with no branch of its own.
    c.execute("UPDATE queue_items SET state = 'queued', worker_pane = NULL WHERE id = ?1", [lead]).unwrap();
    follow_lead(&c, &n, lead).unwrap();
    assert_eq!(state(&c, n.id), ("queued".into(), Some(lead)));
    assert_eq!(db::queue_item(&c, n.id).unwrap().branch, None);
}

#[test]
fn a_lead_that_finished_without_a_word_on_a_ticket_sends_it_back_to_todo_with_why() {
    let (c, lead, ids) = running_bundle(1);
    c.execute("UPDATE queue_items SET state = 'checks', worker_pane = NULL WHERE id = ?1", [lead]).unwrap();
    follow_lead(&c, &db::queue_item(&c, ids[0]).unwrap(), lead).unwrap();
    let n = db::queue_item(&c, ids[0]).unwrap();
    assert_eq!((n.state.as_str(), n.lead_id, n.error.as_deref()), ("queued", None, Some(NOTHING_REPORTED)));
}

#[test]
fn a_lead_that_stopped_sends_its_tickets_back_to_todo_out_of_the_bundle() {
    let (c, lead, ids) = running_bundle(1);
    c.execute("UPDATE queue_items SET state = 'failed', worker_pane = NULL WHERE id = ?1", [lead]).unwrap();
    follow_lead(&c, &db::queue_item(&c, ids[0]).unwrap(), lead).unwrap();
    assert_eq!(state(&c, ids[0]), ("queued".into(), None));
}

#[test]
fn a_finished_bundle_puts_done_tickets_in_the_lead_s_pull_request_and_the_rest_back_in_todo() {
    let (c, lead, ids) = running_bundle(3);
    let report = format!("done\n#10\nT{} done\nT{} failed: no room\n", ids[0], ids[1]);
    finish_bundle(&c, lead, true, &report, Some(10), Some("/repo")).unwrap();
    let first = db::queue_item(&c, ids[0]).unwrap();
    assert_eq!((first.state.as_str(), first.pr_number, first.pr_folder.as_deref(), first.lead_id), ("checks", Some(10), Some("/repo"), Some(lead)));
    let failed = db::queue_item(&c, ids[1]).unwrap();
    assert_eq!((failed.state.as_str(), failed.lead_id), ("queued", None));
    assert!(failed.error.unwrap().contains("no room"));
    // The ticket the report leaves out goes back to Todo too, and its next worker is told why.
    let unmentioned = db::queue_item(&c, ids[2]).unwrap();
    assert_eq!((unmentioned.state.as_str(), unmentioned.error.as_deref()), ("queued", Some(NOTHING_REPORTED)));
    assert!(worker_prompt(&unmentioned, "b", false, "").contains(NOTHING_REPORTED));
    // A report other than done sends them all back to Todo.
    let (c, lead, ids) = running_bundle(1);
    finish_bundle(&c, lead, false, "failed\nno", None, Some("/repo")).unwrap();
    assert_eq!(state(&c, ids[0]), ("queued".into(), None));
}

#[test]
fn a_ticket_that_cannot_run_on_github_leaves_a_bundle_whose_lead_runs_there() {
    let (c, lead, ids) = running_bundle(2);
    c.execute("UPDATE queue_items SET state = 'queued' WHERE lead_id = ?1", [lead]).unwrap();
    c.execute("UPDATE queue_items SET github_blocker = 'needs the Mac' WHERE id = ?1", [ids[1]]).unwrap();
    let db: Db = std::sync::Mutex::new(c);
    let on_mac = with_db(&db, |c| db::queue_item(c, lead)).unwrap();
    assert_eq!(waiting_nested(&db, &on_mac).unwrap().len(), 2);
    let on_github = QueueItem { text: format!("{}\nWorker location: GitHub", on_mac.text), ..on_mac };
    let kept = waiting_nested(&db, &on_github).unwrap();
    assert_eq!(kept.iter().map(|n| n.id).collect::<Vec<_>>(), [ids[0]]);
    let c = db.lock().unwrap();
    let out = db::queue_item(&c, ids[1]).unwrap();
    assert_eq!((out.state.as_str(), out.lead_id), ("queued", None));
    assert!(out.error.unwrap().contains("needs the Mac"));
}

#[test]
fn a_ticket_in_its_lead_s_pull_request_takes_the_lead_s_state() {
    let lead = QueueItem { pr_number: Some(10), ..item(1, "p", "review") };
    let (c, p) = projects_db(&["A"]);
    let (l, n) = (add_item(&c, &p[0], "queued"), add_item(&c, &p[0], "queued"));
    db::nest_item(&c, n, l).unwrap();
    c.execute("UPDATE queue_items SET state = 'checks', pr_number = 10, pr_folder = '/repo' WHERE id IN (?1, ?2)", [l, n]).unwrap();
    let ticket = db::queue_item(&c, n).unwrap();
    let lead = QueueItem { id: l, ..lead };
    assert!(shares_pr(&ticket, &lead));
    assert_eq!(shared_pr_lead(&c, &ticket).map(|x| x.id), Some(l));
    let now = |c: &rusqlite::Connection| db::queue_item(c, n).unwrap();
    follow_shared_pr(&c, &ticket, &lead).unwrap();
    assert_eq!(now(&c).state, "review");
    follow_shared_pr(&c, &now(&c), &QueueItem { state: "checks".into(), ..lead.clone() }).unwrap();
    assert_eq!(now(&c).state, "checks");
    follow_shared_pr(&c, &now(&c), &QueueItem { state: "stopped".into(), ..lead.clone() }).unwrap();
    assert_eq!(now(&c).state, "stopped");
    // One with a pull request of its own, stacked on the lead's, checks it itself.
    assert!(!shares_pr(&QueueItem { pr_number: Some(11), ..ticket }, &lead));
}

#[test]
fn a_ticket_with_automerge_off_holds_its_lead_s_pull_request() {
    let (c, p) = projects_db(&["A"]);
    let (l, n) = (add_item(&c, &p[0], "queued"), add_item(&c, &p[0], "queued"));
    db::nest_item(&c, n, l).unwrap();
    c.execute("UPDATE queue_items SET state = 'checks', pr_number = 10, pr_folder = '/repo', automerge = 1 WHERE id IN (?1, ?2)", [l, n]).unwrap();
    let lead = db::queue_item(&c, l).unwrap();
    assert!(!nested_holds_merge(&c, &lead).unwrap());
    c.execute("UPDATE queue_items SET automerge = 0 WHERE id = ?1", [n]).unwrap();
    assert!(nested_holds_merge(&c, &lead).unwrap());
    assert!(db::merge_left_to_user(&c, "/repo", 10).unwrap());
}

#[test]
fn a_pull_request_stacked_on_its_lead_s_waits_for_the_lead_to_merge() {
    let on = |i: QueueItem, b: &str, pr: i64| QueueItem { branch: Some(b.into()), pr_number: Some(pr), ..i };
    let lead = on(item(1, "p", "review"), "lead", 10);
    let n = on(nested(2, 1, "review"), "nest", 11);
    assert_eq!(busy_branches(&[lead.clone(), n.clone()], "p"), ["nest"]);
    // Once the lead merged and left the queue, the stacked pull request may merge.
    assert!(busy_branches(std::slice::from_ref(&n), "p").is_empty());
    // A ticket done in the lead's pull request holds nothing back.
    let shared = QueueItem { pr_number: Some(10), ..n };
    assert!(busy_branches(&[lead, shared], "p").is_empty());
}

#[test]
fn a_lead_starts_with_its_waiting_tickets_and_keeps_those_in_its_pull_request() {
    let (c, p) = projects_db(&["A"]);
    let lead = add_item(&c, &p[0], "queued");
    let ids: Vec<i64> = (0..3).map(|_| add_item(&c, &p[0], "queued")).collect();
    ids.iter().for_each(|id| db::nest_item(&c, *id, lead).unwrap());
    c.execute("UPDATE queue_items SET state = 'checks', pr_number = 10 WHERE id = ?1", [ids[1]]).unwrap();
    c.execute("UPDATE queue_items SET state = 'stopped' WHERE id = ?1", [ids[2]]).unwrap();
    let db: Db = std::sync::Mutex::new(c);
    let lead_item = with_db(&db, |c| db::queue_item(c, lead)).unwrap();
    let bundle = waiting_nested(&db, &lead_item).unwrap();
    assert_eq!(bundle.iter().map(|n| n.id).collect::<Vec<_>>(), [ids[0]]);
    let c = db.lock().unwrap();
    assert_eq!(state(&c, ids[1]), ("checks".into(), Some(lead)));
    assert_eq!(state(&c, ids[2]), ("stopped".into(), None));
    start_bundle(&c, &bundle).unwrap();
    assert_eq!(state(&c, ids[0]), ("working".into(), Some(lead)));
}

#[test]
fn a_done_ticket_with_no_folder_for_the_pull_request_goes_back_to_todo() {
    let (c, lead, ids) = running_bundle(1);
    finish_bundle(&c, lead, true, &format!("done\n#10\nT{} done\n", ids[0]), Some(10), None).unwrap();
    let n = db::queue_item(&c, ids[0]).unwrap();
    assert_eq!((n.state.as_str(), n.lead_id, n.error.as_deref()), ("queued", None, Some("Harness found no folder for the bundle's pull request.")));
}

#[test]
fn a_ticket_in_its_lead_s_pull_request_stays_while_the_lead_waits_with_it() {
    let (c, p) = projects_db(&["A"]);
    let (l, n) = (add_item(&c, &p[0], "queued"), add_item(&c, &p[0], "queued"));
    db::nest_item(&c, n, l).unwrap();
    c.execute("UPDATE queue_items SET state = 'checks', pr_number = 10 WHERE id IN (?1, ?2)", [l, n]).unwrap();
    let (lead, ticket) = (db::queue_item(&c, l).unwrap(), db::queue_item(&c, n).unwrap());
    follow_shared_pr(&c, &ticket, &lead).unwrap();
    assert_eq!(db::queue_item(&c, n).unwrap().state, "checks");
}

#[test]
fn a_lead_s_report_leaves_alone_a_ticket_still_waiting_in_todo() {
    let (c, lead, ids) = running_bundle(1);
    db::requeue_nested(&c, ids[0]).unwrap();
    finish_bundle(&c, lead, true, "done\n#10\n", Some(10), Some("/repo")).unwrap();
    let n = db::queue_item(&c, ids[0]).unwrap();
    assert_eq!((n.state.as_str(), n.lead_id, n.error), ("queued", Some(lead), None));
}
