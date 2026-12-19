//! What the status line and each hook write, run as Claude Code runs them.

use super::*;

#[test]
fn turn_end_writes_the_time_the_sessions_turn_ended_apart_from_its_failures() {
    let folder = case("turn-end");
    let usage = folder.join("usage");
    let end = |input: &[u8]| harness(&folder, "turn-end", None, input);
    let before = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    assert_eq!(
        end(json!({"session_id": "abc-123"}).to_string().as_bytes()),
        0
    );
    let after = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    let at: f64 = read(usage.join("ends/abc-123")).unwrap().parse().unwrap();
    assert!(before <= at && at <= after, "{at}");
    assert!(
        !usage.join("stops").exists(),
        "a turn's end is not a failure"
    );
    // A session id that cannot be Claude Code's, or input that is not JSON: nothing is written.
    assert_eq!(end(json!({"session_id": "../x"}).to_string().as_bytes()), 0);
    assert_eq!(end(b"{not json"), 0);
    let files: Vec<_> = std::fs::read_dir(usage.join("ends"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(files, ["abc-123"]);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn compact_start_writes_the_time_the_sessions_compaction_started() {
    let folder = case("compact-start");
    let usage = folder.join("usage");
    let start = |input: &[u8]| harness(&folder, "compact-start", None, input);
    let before = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    assert_eq!(
        start(
            json!({"session_id": "abc-123", "trigger": "auto"})
                .to_string()
                .as_bytes()
        ),
        0
    );
    let after = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    let at: f64 = read(usage.join("compacts/abc-123"))
        .unwrap()
        .parse()
        .unwrap();
    assert!(before <= at && at <= after, "{at}");
    assert!(
        !usage.join("ends").exists(),
        "a compaction is no turn's end"
    );
    // A session id that cannot be Claude Code's, or input that is not JSON: nothing is written.
    assert_eq!(
        start(json!({"session_id": "../x"}).to_string().as_bytes()),
        0
    );
    assert_eq!(start(b"{not json"), 0);
    let files: Vec<_> = std::fs::read_dir(usage.join("compacts"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(files, ["abc-123"]);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn stop_failure_writes_the_time_and_error_type_of_the_sessions_failed_turn() {
    let folder = case("stop-failure");
    let stops = folder.join("usage/stops");
    let fail = |session: Value, error: Value| {
        harness(
            &folder,
            "stop-failure",
            None,
            json!({"session_id": session, "error": error})
                .to_string()
                .as_bytes(),
        )
    };
    let before = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    assert_eq!(fail(json!("abc-123"), json!("rate_limit")), 0);
    let after = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    let text = read(stops.join("abc-123")).unwrap();
    let (at, error) = text.split_once(' ').unwrap();
    let at: f64 = at.parse().unwrap();
    assert!(before <= at && at <= after, "{text}");
    assert_eq!(error, "rate_limit");
    // An error type that is empty, missing, too long or has spaces in it is written as `unknown`.
    let forty = "e".repeat(40);
    for (error, written) in [
        (json!(""), "unknown"),
        (json!(null), "unknown"),
        (json!("server error"), "unknown"),
        (json!(format!("{forty}e")), "unknown"),
        (json!(forty), forty.as_str()),
    ] {
        assert_eq!(fail(json!("s"), error.clone()), 0);
        assert_eq!(
            read(stops.join("s")).unwrap().split_once(' ').unwrap().1,
            written,
            "{error}"
        );
    }
    // A session id that cannot be Claude Code's, or input that is not JSON: nothing is written.
    assert_eq!(fail(json!("../x"), json!("rate_limit")), 0);
    assert_eq!(fail(json!(5), json!("rate_limit")), 0);
    assert_eq!(harness(&folder, "stop-failure", None, b"{not json"), 0);
    let mut files: Vec<_> = std::fs::read_dir(&stops)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["abc-123", "s"]);
    assert_eq!(std::fs::read_dir(folder.join("usage")).unwrap().count(), 1);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_deepseek_session_writes_no_usage_and_no_limit() {
    let folder = case("deepseek");
    let dir = folder.join("usage");
    let limits = json!({"cwd": folder, "rate_limits": {"five_hour": {"used_percentage": 1, "resets_at": 1}}}).to_string();
    assert_eq!(
        harness_as(
            &folder,
            "statusline",
            Some("ds"),
            Some("deepseek"),
            limits.as_bytes()
        ),
        0
    );
    assert_eq!(
        harness_as(&folder, "limit-hit", Some("ds"), Some("deepseek"), b""),
        0
    );
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let c = db_of(&folder);
    assert_eq!(limited_until(&c, "ds", now(), HARD_LIMIT).unwrap(), None);
    assert_eq!(windows(&c, "ds").unwrap(), vec![]);
    // Any other kind is a Claude session's.
    assert_eq!(
        harness_as(&folder, "limit-hit", Some("ds"), Some("claude"), b""),
        0
    );
    assert!(crate::db::limit_hit(&c, "ds").unwrap().is_some());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn statusline_records_the_two_windows_and_runs_the_users_status_line() {
    let folder = case("statusline");
    let dir = folder.join("usage");
    let input = json!({"cwd": folder, "rate_limits": {
        "five_hour": {"used_percentage": 12.5, "resets_at": 100, "extra": 1},
        "seven_day": {"used_percentage": 64, "resets_at": 200}, "other": {}}})
    .to_string();
    // With no status line of the user's, nothing runs and it succeeds.
    let c = db_of(&folder);
    let before = now_ms();
    assert_eq!(
        harness(&folder, "statusline", Some("work"), input.as_bytes()),
        0
    );
    let reading = || crate::db::reading(&c, "work").unwrap();
    assert_eq!(reading(), Some((window(12.5, 100), window(64.0, 200))));
    let read_at = || -> i64 {
        c.query_row(
            "SELECT read_at FROM account_usage WHERE account = 'work'",
            [],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert!(
        (before..=now_ms()).contains(&read_at()),
        "timed when the hook ran"
    );
    // A window missing is saved as nothing, a number missing too.
    let input = json!({"cwd": folder, "rate_limits": {"five_hour": {"resets_at": 7}}}).to_string();
    assert_eq!(
        harness(&folder, "statusline", Some("work"), input.as_bytes()),
        0
    );
    assert_eq!(
        reading(),
        Some((
            Window {
                percent: None,
                resets: Some(7)
            },
            Window::default()
        ))
    );
    // No account, a name the app cannot have given, no `rate_limits` or input that is not JSON: no reading.
    let limits = json!({"cwd": folder, "rate_limits": {"five_hour": {"used_percentage": 1, "resets_at": 1}}}).to_string();
    assert_eq!(harness(&folder, "statusline", None, limits.as_bytes()), 0);
    assert_eq!(
        harness(&folder, "statusline", Some("../x"), limits.as_bytes()),
        0
    );
    assert_eq!(
        harness(
            &folder,
            "statusline",
            Some("other"),
            json!({"cwd": folder}).to_string().as_bytes()
        ),
        0
    );
    assert_eq!(
        harness(&folder, "statusline", Some("other"), b"{not json"),
        0
    );
    let accounts: Vec<String> = c
        .prepare("SELECT account FROM account_usage")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(accounts, ["work"]);
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        0,
        "no usage files"
    );
    // The user's status line gets the same input, whatever it is, and its exit code is the run's.
    std::fs::create_dir_all(folder.join("config")).unwrap();
    std::fs::write(
        folder.join("config/settings.json"),
        json!({"statusLine": {"type": "command", "command": "cat > got; exit 3"}}).to_string(),
    )
    .unwrap();
    assert_eq!(
        harness(&folder, "statusline", Some("work"), input.as_bytes()),
        3
    );
    assert_eq!(read(folder.join("got")), Some(input));
    assert_eq!(harness(&folder, "anything else", None, b"{not json"), 3);
    assert_eq!(read(folder.join("got")).unwrap(), "{not json");
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn statusline_records_the_sessions_context_window_size() {
    let folder = case("context-window");
    let dir = folder.join("usage");
    let line = |session: Value, size: Value| {
        harness(&folder, "statusline", None, json!({"cwd": folder, "session_id": session, "context_window": {"context_window_size": size}}).to_string().as_bytes())
    };
    assert_eq!(line(json!("abc-123"), json!(200000)), 0);
    assert_eq!(context_window(&dir, "abc-123"), Some(200000));
    assert_eq!(line(json!("abc-123"), json!(1000000)), 0);
    assert_eq!(context_window(&dir, "abc-123"), Some(1000000));
    // A session id that cannot be Claude Code's, or no size: nothing is written.
    assert_eq!(line(json!("../x"), json!(200000)), 0);
    assert_eq!(line(json!("s"), json!(null)), 0);
    assert_eq!(line(json!("t"), json!(0)), 0);
    let files: Vec<_> = std::fs::read_dir(dir.join("windows"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(files, ["abc-123"]);
    assert_eq!(context_window(&dir, "s"), None);
    std::fs::remove_dir_all(&folder).unwrap();
}
