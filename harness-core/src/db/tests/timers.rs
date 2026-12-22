use super::*;

fn with_timer() -> (Connection, Timer) {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let timer = add_timer(&conn, &p.id, " 0 * * * * ", "  Check the logs.\n").unwrap();
    (conn, timer)
}

#[test]
fn a_timer_is_saved_trimmed_unpaused_and_with_its_next_fire() {
    let (conn, t) = with_timer();
    assert_eq!(
        (
            t.cron.as_str(),
            t.prompt.as_str(),
            t.paused,
            t.last_fired.as_deref()
        ),
        ("0 * * * *", "Check the logs.", false, None)
    );
    assert!(t.next_fire.is_some());
    assert_eq!(list_timers(&conn, Some(&t.project)).unwrap(), [t.clone()]);
    assert_eq!(list_timers(&conn, None).unwrap().len(), 1);
    assert!(list_timers(&conn, Some("other")).unwrap().is_empty());
}

#[test]
fn a_bad_cron_string_or_an_empty_prompt_is_refused_on_add_and_on_update() {
    let (conn, t) = with_timer();
    assert!(add_timer(&conn, &t.project, "hourly", "x")
        .unwrap_err()
        .contains("is not a cron string"));
    assert_eq!(
        add_timer(&conn, &t.project, "* * * * *", " ").unwrap_err(),
        "The timer's prompt is empty."
    );
    assert!(update_timer(&conn, t.id, "61 * * * *", "x").is_err());
    let updated = update_timer(&conn, t.id, "*/5 * * * *", "New prompt").unwrap();
    assert_eq!(
        (updated.cron.as_str(), updated.prompt.as_str()),
        ("*/5 * * * *", "New prompt")
    );
}

#[test]
fn a_paused_timer_has_no_next_fire_and_resuming_skips_the_times_it_missed() {
    let (conn, t) = with_timer();
    let paused = set_timer_paused(&conn, t.id, true).unwrap();
    assert_eq!(
        (paused.paused, paused.next_fire, paused.last_fired),
        (true, None, None)
    );
    let resumed = set_timer_paused(&conn, t.id, false).unwrap();
    assert!(!resumed.paused && resumed.next_fire.is_some() && resumed.last_fired.is_some());
}

#[test]
fn every_run_is_listed_newest_first_with_its_conversation_answer_and_findings() {
    let (conn, t) = with_timer();
    let first = record_timer_run(&conn, t.id).unwrap();
    assert!(timer(&conn, t.id).unwrap().last_fired.is_some());
    assert_eq!(run_for_item(&conn, 42).unwrap(), None);
    set_run_item(&conn, first, 42).unwrap();
    assert_eq!(run_for_item(&conn, 42).unwrap(), Some(first));
    set_run_answer(&conn, first, "NEEDS ATTENTION: disk").unwrap();
    let disk = add_timer_finding(&conn, first, "Disk is 95% full.").unwrap();
    let login = add_timer_finding(&conn, first, " 500s from /login ").unwrap();
    let second = record_timer_run(&conn, t.id).unwrap();
    let runs = timer_runs(&conn, t.id).unwrap();
    assert_eq!(
        runs.iter().map(|r| r.id).collect::<Vec<_>>(),
        [second, first]
    );
    assert_eq!(
        (
            runs[0].queue_item,
            runs[0].answer.as_deref(),
            runs[0].findings.len()
        ),
        (None, None, 0)
    );
    assert_eq!(
        (runs[1].queue_item, runs[1].answer.as_deref()),
        (Some(42), Some("NEEDS ATTENTION: disk"))
    );
    assert_eq!(
        runs[1]
            .findings
            .iter()
            .map(|f| (f.id, f.text.as_str(), f.ticket))
            .collect::<Vec<_>>(),
        [
            (disk, "Disk is 95% full.", None),
            (login, "500s from /login", None)
        ]
    );
}

#[test]
fn a_finding_remembers_the_ticket_made_from_it() {
    let (conn, t) = with_timer();
    let run = record_timer_run(&conn, t.id).unwrap();
    let f = add_timer_finding(&conn, run, "Disk is full.").unwrap();
    set_finding_ticket(&conn, f, 77).unwrap();
    assert_eq!(timer_finding(&conn, f).unwrap().ticket, Some(77));
    assert_eq!(
        timer_runs(&conn, t.id).unwrap()[0].findings[0].ticket,
        Some(77)
    );
    assert_eq!(
        timer_finding(&conn, 999).unwrap_err(),
        "There is no finding 999."
    );
}

#[test]
fn removing_a_timer_removes_its_runs_and_findings() {
    let (conn, t) = with_timer();
    let run = record_timer_run(&conn, t.id).unwrap();
    add_timer_finding(&conn, run, "x").unwrap();
    remove_timer(&conn, t.id).unwrap();
    assert_eq!(
        timer(&conn, t.id).unwrap_err(),
        format!("There is no timer {}.", t.id)
    );
    let left: i64 = conn
        .query_row(
            "SELECT (SELECT COUNT(*) FROM timer_runs) + (SELECT COUNT(*) FROM timer_findings)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
    assert_eq!(
        remove_timer(&conn, t.id).unwrap_err(),
        format!("There is no timer {}.", t.id)
    );
}

#[test]
fn a_run_with_the_marker_or_a_finding_counts_as_unread_until_it_is_seen() {
    let (conn, t) = with_timer();
    let unread = |conn: &Connection| timer(conn, t.id).unwrap().unread;
    let flagged = record_timer_run(&conn, t.id).unwrap();
    set_run_answer(&conn, flagged, "\n  NEEDS ATTENTION\n1. Disk").unwrap();
    let found = record_timer_run(&conn, t.id).unwrap();
    set_run_answer(&conn, found, "All fine.").unwrap();
    let quiet = record_timer_run(&conn, t.id).unwrap();
    set_run_answer(&conn, quiet, "needs attention? no, all fine.").unwrap();
    assert_eq!(unread(&conn), 1);
    let f = add_timer_finding(&conn, found, "Disk is full.").unwrap();
    assert_eq!(unread(&conn), 2);
    set_finding_ticket(&conn, f, 77).unwrap();
    assert_eq!(unread(&conn), 2);
    assert_eq!(list_timers(&conn, None).unwrap()[0].unread, 2);
    set_run_seen(&conn, flagged).unwrap();
    assert_eq!(unread(&conn), 1);
    assert_eq!(
        timer_runs(&conn, t.id)
            .unwrap()
            .iter()
            .map(|r| (r.id, r.seen))
            .collect::<Vec<_>>(),
        [(quiet, false), (found, false), (flagged, true)]
    );
    set_run_seen(&conn, found).unwrap();
    assert_eq!(unread(&conn), 0);
}
