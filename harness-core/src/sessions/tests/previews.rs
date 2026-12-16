use super::*;

#[test]
fn a_declared_preview_is_not_work_and_shows_its_address() {
    let records = [task_started("b1", STARTED, false), declare("b1", "http://127.0.0.1:8767")];
    assert!(!open_at(&records, LATER));
    assert_eq!(previews_at(&records, LATER), ["http://127.0.0.1:8767"]);
    // Another task still open is still work.
    let both = [&records[..], &[task_started("b2", STARTED, false)]].concat();
    assert!(open_at(&both, LATER));
    assert_eq!(previews_at(&both, LATER), ["http://127.0.0.1:8767"]);
    // An undeclared task is work, with no preview.
    assert!(open_at(&[task_started("b1", STARTED, false)], LATER));
    assert!(previews_at(&[task_started("b1", STARTED, false)], LATER).is_empty());
}

#[test]
fn a_preview_declared_before_its_start_is_read_counts_once_the_task_starts() {
    let records = [declare("b1", "http://localhost:5173/"), task_started("b1", STARTED, false)];
    assert!(!open_at(&records, LATER));
    assert_eq!(previews_at(&records, LATER), ["http://localhost:5173/"]);
    // Declared and never started: nothing shows.
    assert!(previews_at(&records[..1], LATER).is_empty());
    // Declared, then ended before its start was read: the start that follows is work again.
    let ended = [declare("b1", "http://localhost:5173/"), task_ended("b1"), task_started("b1", STARTED, false)];
    assert!(open_at(&ended, LATER));
    assert!(previews_at(&ended, LATER).is_empty());
}

#[test]
fn a_preview_goes_when_its_task_ends_or_two_hours_pass() {
    let records = [task_started("b1", STARTED, false), declare("b1", "http://127.0.0.1:8767")];
    assert!(previews_at(&[&records[..], &[task_ended("b1")]].concat(), LATER).is_empty());
    let stopped = serde_json::json!({"type": "user", "toolUseResult": {"message": "Successfully stopped task: b1", "task_id": "b1", "task_type": "local_bash"}});
    assert!(previews_at(&[&records[..], &[stopped]].concat(), LATER).is_empty());
    assert_eq!(previews_at(&records, "2026-01-01T01:59:59.000Z").len(), 1);
    assert!(previews_at(&records, "2026-01-01T02:00:00.000Z").is_empty());
    assert!(!open_at(&records, "2026-01-01T02:00:00.000Z"));
}

#[test]
fn previews_are_listed_oldest_first_each_address_once() {
    let records = [
        task_started("b2", "2026-01-01T00:05:00.000Z", false),
        task_started("b1", STARTED, false),
        task_started("b3", "2026-01-01T00:06:00.000Z", false),
        declare("b2", "http://b"),
        declare("b1", "http://a"),
        declare("b3", "http://a"),
    ];
    assert_eq!(previews_at(&records, LATER), ["http://a", "http://b"]);
    // A second declaration for a task replaces its address.
    let again = [task_started("b1", STARTED, false), declare("b1", "http://a"), declare("b1", "http://c")];
    assert_eq!(previews_at(&again, LATER), ["http://c"]);
}

#[test]
fn a_preview_declaration_is_read_from_a_bash_call_by_path_or_quoted() {
    let declared = |command: &str| declared_previews(&runs(&[command]));
    let want = vec![("b1".to_string(), "http://127.0.0.1:8767".to_string())];
    assert_eq!(declared("harness preview b1 http://127.0.0.1:8767"), want);
    assert_eq!(declared("harness-command preview b1 http://127.0.0.1:8767"), want);
    assert_eq!(declared("'/Applications/Harness.app/Contents/MacOS/harness-command' preview b1 http://127.0.0.1:8767"), want);
    assert_eq!(declared("'/Applications/Harness.app/Contents/MacOS/harness' preview b1 'http://127.0.0.1:8767'"), want);
    assert_eq!(declared("cd /tmp && harness preview \"b1\" http://127.0.0.1:8767 && echo ok"), want);
    assert_eq!(declared_previews(&runs(&["echo hi", "harness preview b1 http://127.0.0.1:8767"])), want);
    // Not a declaration: another command's preview, too few words, a bad address, or not a Bash call.
    assert!(declared("npm run preview b1 http://x").is_empty());
    assert!(declared("harness preview b1").is_empty());
    assert!(declared("harness preview b1 file:///etc/passwd").is_empty());
    let mut other_tool = runs(&["harness preview b1 http://x"]);
    other_tool["message"]["content"][0]["name"] = "Write".into();
    assert!(declared_previews(&other_tool).is_empty());
    let mut from_user = runs(&["harness preview b1 http://x"]);
    from_user["type"] = "user".into();
    assert!(declared_previews(&from_user).is_empty());
}

#[test]
fn check_preview_takes_a_task_id_and_a_web_address() {
    assert_eq!(check_preview("b1", "http://127.0.0.1:8767"), Ok(()));
    assert_eq!(check_preview("b1", "https://example.com/path?q=1#x"), Ok(()));
    assert_eq!(check_preview("", "http://x"), Err("The task id is empty.".into()));
    for url in ["ftp://x", "localhost:3000", "http://", "https:///path", "http://a b"] {
        assert_eq!(check_preview("b1", url), Err(format!("{url} is not an http or https address.")));
    }
}

#[test]
fn preview_cli_confirms_good_arguments_and_says_how_to_use_it() {
    let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(
        preview_cli(&args(&["b1", "http://127.0.0.1:8767"])),
        Ok("Harness shows http://127.0.0.1:8767 on this agent's row until background task b1 ends.".into())
    );
    let usage = Err("Usage: harness-command preview <task-id> <url>".to_string());
    assert_eq!(preview_cli(&args(&[])), usage);
    assert_eq!(preview_cli(&args(&["b1"])), usage);
    assert_eq!(preview_cli(&args(&["b1", "http://x", "more"])), usage);
    assert_eq!(preview_cli(&args(&["b1", "x"])), Err("x is not an http or https address.".into()));
}

#[test]
fn a_session_with_a_preview_running_stops_working_and_asks() {
    let dir = fresh_dir("background-preview");
    let path = dir.join("s.jsonl");
    let start = iso(unix_now() - 30 * 60);
    let question = reply("m", "end_turn".into(), text("Shall I delete the old branch?"));
    let records = [task_started("b1", &start, false), declare("b1", "http://127.0.0.1:8767"), question.clone()];
    write_jsonl(&path, &records);
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, .., previews) = read_transcript(&dir, "s").unwrap();
    assert!(!working, "a preview is not work");
    assert!(asking);
    assert_eq!(previews, ["http://127.0.0.1:8767"]);
    assert_eq!(turn(&dir, "s"), (false, true, None, None, vec!["http://127.0.0.1:8767".to_string()]));
    // Its task ends: the preview goes.
    write_jsonl(&path, &[&records[..], &[task_ended("b1"), question]].concat());
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, .., previews) = read_transcript(&dir, "s").unwrap();
    assert!(!working);
    assert!(asking);
    assert!(previews.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(turn(&dir, "s"), (false, false, None, None, Vec::new()));
}
