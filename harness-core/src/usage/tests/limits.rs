//! Usage windows from rate limit events and limit hits, the order readings are kept in, and the thresholds they are
//! read against.

use super::*;

#[test]
fn a_rate_limit_event_is_recorded_as_windows_reads_it() {
    let c = crate::db::open(":memory:").unwrap();
    let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.12,"resetsAt":1797141600,"status":"allowed"},"seven_day":{"utilization":0.64,"resetsAt":1797505200,"status":"allowed"}}},"session_id":"s","written_at":"2026-05-02T10:00:00.250Z"}"#;
    let event = from_rate_limit_event(&serde_json::from_str(line).unwrap()).unwrap();
    assert_eq!(
        event.written_at.as_deref(),
        Some("2026-05-02T10:00:00.250Z")
    );
    assert_eq!(
        crate::db::unix_millis(&c, "2026-05-02T10:00:00.250Z").unwrap(),
        Some(1777716000250)
    );
    assert_eq!(
        crate::db::unix_millis(&c, "2026-05-02T12:00:00.250+02:00").unwrap(),
        Some(1777716000250)
    );
    assert_eq!(crate::db::unix_millis(&c, "yesterday").unwrap(), None);
    crate::usage::record(&c, "work", event.five, event.week, 1).unwrap();
    assert_eq!(
        windows(&c, "work").unwrap(),
        vec![
            (12.0, 1797141600, "five-hour"),
            (64.0, 1797505200, "weekly")
        ]
    );
    // A window the event leaves out is left out of the reading.
    let event = from_rate_limit_event(&json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 0.5, "resetsAt": 9}}}})).unwrap();
    assert_eq!(event.written_at, None);
    crate::usage::record(&c, "work", event.five, event.week, 2).unwrap();
    assert_eq!(windows(&c, "work").unwrap(), vec![(50.0, 9, "weekly")]);
    crate::usage::record(&c, "../x", event.five, event.week, 3).unwrap();
    assert_eq!(windows(&c, "../x").unwrap(), vec![]);
}

#[test]
fn an_older_reading_never_replaces_a_newer_one() {
    let c = crate::db::open(":memory:").unwrap();
    let later = now() + 1000;
    crate::usage::record(&c, "nick", window(80.0, later), window(80.0, later), 2_000).unwrap();
    // Read before the 80%, saved after it: an outbox read again, or a slow hook.
    crate::usage::record(&c, "nick", window(79.0, later), window(79.0, later), 1_000).unwrap();
    crate::usage::record(&c, "nick", window(79.0, later), window(79.0, later), 2_000).unwrap();
    assert_eq!(
        windows(&c, "nick").unwrap(),
        vec![(80.0, later, "five-hour"), (80.0, later, "weekly")]
    );
    // A newer one does.
    crate::usage::record(&c, "nick", window(81.0, later), Window::default(), 2_001).unwrap();
    assert_eq!(
        windows(&c, "nick").unwrap(),
        vec![(81.0, later, "five-hour")]
    );
}

#[test]
fn limit_hit_marks_the_account_limited_until_its_most_used_open_window_resets() {
    let folder = case("limit-hit");
    let c = db_of(&folder);
    let later = now() + 1000;
    crate::usage::record(
        &c,
        "work",
        window(30.0, later),
        window(80.0, later + 500),
        1,
    )
    .unwrap();
    assert_eq!(harness(&folder, "limit-hit", Some("work"), b""), 0);
    assert_eq!(crate::db::limit_hit(&c, "work").unwrap(), Some(later + 500));
    // A window that has reset already does not count, however used.
    crate::usage::record(&c, "work", window(99.0, 1), window(20.0, later), 2).unwrap();
    assert_eq!(harness(&folder, "limit-hit", Some("work"), b"ignored"), 0);
    assert_eq!(crate::db::limit_hit(&c, "work").unwrap(), Some(later));
    assert_eq!(
        limited_until(&c, "work", now(), HARD_LIMIT).unwrap(),
        Some(later)
    );
    // The hit leaves the reading as it was.
    assert_eq!(
        windows(&c, "work").unwrap(),
        vec![(99.0, 1, "five-hour"), (20.0, later, "weekly")]
    );
    // No window known: five hours from now.
    let before = now();
    assert_eq!(harness(&folder, "limit-hit", Some("new"), b""), 0);
    let until = crate::db::limit_hit(&c, "new").unwrap().unwrap();
    assert!(
        (before + UNKNOWN_RESET..=now() + UNKNOWN_RESET).contains(&until),
        "{until}"
    );
    assert_eq!(windows(&c, "new").unwrap(), vec![]);
    // A reading after the hit keeps it.
    crate::usage::record(&c, "new", window(10.0, later), Window::default(), 1).unwrap();
    assert_eq!(
        windows(&c, "new").unwrap(),
        vec![(10.0, later, "five-hour")]
    );
    assert_eq!(crate::db::limit_hit(&c, "new").unwrap(), Some(until));
    // No account, or a name the app cannot have given: nothing is saved.
    assert_eq!(harness(&folder, "limit-hit", None, b""), 0);
    assert_eq!(harness(&folder, "limit-hit", Some("../x"), b""), 0);
    let count: i64 = c
        .query_row("SELECT COUNT(*) FROM account_usage", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 2);
    assert_eq!(
        std::fs::read_dir(folder.join("usage")).unwrap().count(),
        0,
        "no files"
    );
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn limited_until_counts_a_window_at_or_over_the_threshold_it_is_given() {
    let c = crate::db::open(":memory:").unwrap();
    let later = now() + 1000;
    crate::usage::record(
        &c,
        "work",
        window(96.0, later),
        window(40.0, later + 500),
        1,
    )
    .unwrap();
    let until = |now: u64, threshold: f64| limited_until(&c, "work", now, threshold).unwrap();
    assert_eq!(until(now(), HARD_LIMIT), None);
    assert_eq!(until(now(), 96.0), Some(later));
    assert_eq!(until(now(), 95.0), Some(later));
    assert_eq!(until(now(), 30.0), Some(later + 500));
    // A window that has reset already does not count.
    assert_eq!(until(later, 30.0), Some(later + 500));
    assert_eq!(until(later + 500, 1.0), None);
}

#[test]
fn the_old_usage_files_move_into_the_database_once() {
    let folder = case("import");
    let dir = folder.join("usage");
    let c = db_of(&folder);
    std::fs::write(
        dir.join("work.json"),
        json!({"five_hour": {"used_percentage": 12.5, "resets_at": 100}, "seven_day": null})
            .to_string(),
    )
    .unwrap();
    std::fs::write(dir.join("work.hit"), "300").unwrap();
    std::fs::write(
        dir.join("old.json"),
        json!({"five_hour": {"used_percentage": 1, "resets_at": 1}}).to_string(),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("stops")).unwrap();
    // A reading newer than its file is kept.
    crate::usage::record(
        &c,
        "old",
        window(90.0, 5),
        Window::default(),
        now_ms() + 60_000,
    )
    .unwrap();
    import_files(&c, &dir).unwrap();
    assert_eq!(windows(&c, "work").unwrap(), vec![(12.5, 100, "five-hour")]);
    assert_eq!(crate::db::limit_hit(&c, "work").unwrap(), Some(300));
    assert_eq!(windows(&c, "old").unwrap(), vec![(90.0, 5, "five-hour")]);
    // Each file is gone, so the next start imports nothing; other folders stay.
    let left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(left, ["stops"]);
    std::fs::remove_dir_all(&folder).unwrap();
}
