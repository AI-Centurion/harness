use super::*;

fn on_github(repository: &str) -> TimerSettings {
    TimerSettings { repository: Some(repository.into()), secrets: vec!["API_KEY".into()], ..TimerSettings::on_mac("0 * * * *", "Look") }
}

fn on_mac() -> TimerSettings {
    TimerSettings::on_mac("0 * * * *", "Look")
}

/// A timer in `o/a`'s workflow, waiting for nothing.
fn published() -> (Connection, Timer) {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    let added = add_timer(&conn, &p.id, on_github("o/a")).unwrap();
    assert_eq!((added.unpublished_changes, added.secrets.len(), added.runs_on_mac()), (1, 1, false));
    settle_timer(&conn, &added).unwrap();
    let timer = timer(&conn, added.id).unwrap();
    assert!(repositories_with_waiting_timers(&conn).unwrap().is_empty());
    (conn, timer)
}

#[test]
fn a_timer_added_before_keeps_running_on_the_mac() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap();
    conn.execute(&format!("INSERT INTO timers (project, cron, prompt, created) VALUES (?1, '0 * * * *', 'x', {NOW})"), [&p.id]).unwrap();
    let t = &list_timers(&conn, None).unwrap()[0];
    assert!(t.runs_on_mac() && t.secrets.is_empty() && t.unpublished_changes == 0);
}

#[test]
fn a_change_waits_for_its_pull_request_and_then_its_merge() {
    let (conn, t) = published();
    let paused = set_timer_paused(&conn, t.id, true).unwrap();
    assert_eq!(repositories_with_waiting_timers(&conn).unwrap(), ["o/a"]);
    set_timer_publish_error(&conn, t.id, "offline").unwrap();
    set_timer_pull_request(&conn, &paused, "https://pr").unwrap();
    let waiting = timer(&conn, t.id).unwrap();
    assert_eq!((waiting.unpublished_changes, waiting.pull_request.as_deref(), waiting.publish_error.as_deref()), (0, Some("https://pr"), None));
    assert_eq!(repositories_with_waiting_timers(&conn).unwrap(), ["o/a"]);
    settle_timer(&conn, &waiting).unwrap();
    assert_eq!(timer(&conn, t.id).unwrap().pull_request, None);
}

#[test]
fn a_change_made_while_github_was_asked_still_waits() {
    let (conn, t) = published();
    let read = update_timer(&conn, t.id, on_github("o/a")).unwrap();
    update_timer(&conn, t.id, on_github("o/a")).unwrap();
    set_timer_pull_request(&conn, &read, "https://pr").unwrap();
    settle_timer(&conn, &read).unwrap();
    let now = timer(&conn, t.id).unwrap();
    assert_eq!((now.unpublished_changes, now.pull_request), (2, None));
}

#[test]
fn a_removed_timer_stays_until_no_workflow_fires_it() {
    let (conn, t) = published();
    remove_timer(&conn, t.id).unwrap();
    let removed = timer(&conn, t.id).unwrap();
    assert!(removed.removed && !removed.runs_on_mac() && removed.next_fire.is_none());
    settle_timer(&conn, &removed).unwrap();
    assert!(timer(&conn, t.id).is_err());
}

#[test]
fn a_timer_moved_to_the_mac_fires_there_only_once_github_no_longer_does() {
    let (conn, t) = published();
    let moved = update_timer(&conn, t.id, on_mac()).unwrap();
    assert_eq!((moved.repository.as_deref(), moved.leaving_repository.as_deref(), moved.runs_on_mac()), (None, Some("o/a"), false));
    settle_timer(&conn, &moved).unwrap();
    let there = timer(&conn, t.id).unwrap();
    assert!(there.runs_on_mac() && there.last_fired.is_some() && there.unpublished_changes == 0);
}

#[test]
fn a_timer_moved_to_another_repository_goes_there_once_it_left_the_first() {
    let (conn, t) = published();
    update_timer(&conn, t.id, on_github("o/b")).unwrap();
    // Moved on before it was ever in o/b's workflow.
    let moved = update_timer(&conn, t.id, on_github("o/c")).unwrap();
    assert_eq!(moved.leaving_repository.as_deref(), Some("o/a"));
    assert_eq!(repositories_with_waiting_timers(&conn).unwrap(), ["o/a"]);
    assert_eq!(timers_of_repository(&conn, "o/a").unwrap().len(), 1);
    settle_timer(&conn, &moved).unwrap();
    assert_eq!(repositories_with_waiting_timers(&conn).unwrap(), ["o/c"]);
    // Back where it was while it still leaves: nothing is left behind.
    let back = update_timer(&conn, t.id, on_github("o/a")).unwrap();
    assert_eq!(back.leaving_repository.as_deref(), Some("o/c"));
    assert_eq!(update_timer(&conn, t.id, on_github("o/c")).unwrap().leaving_repository, None);
}

#[test]
fn names_that_would_break_the_workflow_or_give_away_harness_secrets_are_refused() {
    let conn = open(":memory:").unwrap();
    let p = create_project(&conn, "p").unwrap().id;
    let add = |repository: &str, secret: &str| add_timer(&conn, &p, TimerSettings { secrets: vec![secret.into()], ..on_github(repository) }).map(drop);
    assert_eq!(add("o/a.b-c", "_KEY_2"), Ok(()));
    for repository in ["o", "o/", "o/a/b", "o/../x", "o/a b"] {
        assert!(add(repository, "KEY").unwrap_err().contains("is not a GitHub repository"), "{repository}");
    }
    for secret in ["", "2KEY", "A B", "A: x", "github_token"] {
        assert!(add("o/a", secret).unwrap_err().contains("cannot be the name"), "{secret}");
    }
    assert!(add("o/a", "claude_code_oauth_token").unwrap_err().contains("Harness's own secret"));
}

#[test]
fn a_timer_in_another_time_zone_has_no_next_fire_here() {
    let (conn, t) = published();
    assert!(t.next_fire.is_some());
    set_timer_timezone(&conn, t.id, "Nowhere/Else").unwrap();
    assert_eq!(timer(&conn, t.id).unwrap().next_fire, None);
}
