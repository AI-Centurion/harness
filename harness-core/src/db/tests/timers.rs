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
    assert_eq!((t.cron.as_str(), t.prompt.as_str(), t.paused, t.last_fired.as_deref()), ("0 * * * *", "Check the logs.", false, None));
    assert!(t.next_fire.is_some());
    assert_eq!(list_timers(&conn, Some(&t.project)).unwrap(), [t.clone()]);
    assert_eq!(list_timers(&conn, None).unwrap().len(), 1);
    assert!(list_timers(&conn, Some("other")).unwrap().is_empty());
}

#[test]
fn a_bad_cron_string_or_an_empty_prompt_is_refused_on_add_and_on_update() {
    let (conn, t) = with_timer();
    assert!(add_timer(&conn, &t.project, "hourly", "x").unwrap_err().contains("is not a cron string"));
    assert_eq!(add_timer(&conn, &t.project, "* * * * *", " ").unwrap_err(), "The timer's prompt is empty.");
    assert!(update_timer(&conn, t.id, "61 * * * *", "x").is_err());
    let updated = update_timer(&conn, t.id, "*/5 * * * *", "New prompt").unwrap();
    assert_eq!((updated.cron.as_str(), updated.prompt.as_str()), ("*/5 * * * *", "New prompt"));
}

#[test]
fn a_paused_timer_has_no_next_fire_and_resuming_skips_the_times_it_missed() {
    let (conn, t) = with_timer();
    let paused = set_timer_paused(&conn, t.id, true).unwrap();
    assert_eq!((paused.paused, paused.next_fire, paused.last_fired), (true, None, None));
    let resumed = set_timer_paused(&conn, t.id, false).unwrap();
    assert!(!resumed.paused && resumed.next_fire.is_some() && resumed.last_fired.is_some());
}

#[test]
fn a_runs_findings_are_listed_newest_first_with_the_run_and_its_conversation() {
    let (conn, t) = with_timer();
    let run = record_timer_run(&conn, t.id).unwrap();
    assert!(timer(&conn, t.id).unwrap().last_fired.is_some());
    assert_eq!(run_for_item(&conn, 42).unwrap(), None);
    set_run_item(&conn, run, 42).unwrap();
    assert_eq!(run_for_item(&conn, 42).unwrap(), Some(run));
    let first = add_timer_finding(&conn, run, "Disk is 95% full.").unwrap();
    let second = add_timer_finding(&conn, run, " 500s from /login ").unwrap();
    let found = timer_findings(&conn, t.id).unwrap();
    assert_eq!(found.iter().map(|f| f.id).collect::<Vec<_>>(), [second, first]);
    assert_eq!((found[0].text.as_str(), found[0].run, found[0].queue_item), ("500s from /login", run, Some(42)));
    assert_eq!(found[1].text, "Disk is 95% full.");
}

#[test]
fn removing_a_timer_removes_its_runs_and_findings() {
    let (conn, t) = with_timer();
    let run = record_timer_run(&conn, t.id).unwrap();
    add_timer_finding(&conn, run, "x").unwrap();
    remove_timer(&conn, t.id).unwrap();
    assert_eq!(timer(&conn, t.id).unwrap_err(), format!("There is no timer {}.", t.id));
    let left: i64 = conn.query_row("SELECT (SELECT COUNT(*) FROM timer_runs) + (SELECT COUNT(*) FROM timer_findings)", [], |r| r.get(0)).unwrap();
    assert_eq!(left, 0);
    assert_eq!(remove_timer(&conn, t.id).unwrap_err(), format!("There is no timer {}.", t.id));
}
