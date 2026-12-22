use super::*;

#[test]
fn a_background_task_with_no_notification_is_open() {
    assert!(open_at(
        &[task_started("b1", STARTED, false)],
        "2026-01-01T00:10:00.000Z"
    ));
    assert!(!open_at(&[], STARTED));
}

#[test]
fn a_background_task_moved_there_on_timeout_is_open() {
    assert!(open_at(
        &[task_started("b1", STARTED, true)],
        "2026-01-01T00:10:00.000Z"
    ));
}

#[test]
fn a_background_task_ends_with_its_notification() {
    let now = "2026-01-01T01:00:00.000Z";
    assert!(!open_at(
        &[task_started("b1", STARTED, false), task_ended("b1")],
        now
    ));
    // Another task's notification leaves it open.
    assert!(open_at(
        &[task_started("b1", STARTED, false), task_ended("b2")],
        now
    ));
    // Mid-turn, the notification is a queued command, its prompt a string or text blocks.
    let queued = |prompt: Value| serde_json::json!({"type": "attachment", "attachment": {"type": "queued_command", "prompt": prompt}});
    assert!(!open_at(
        &[
            task_started("b1", STARTED, false),
            queued(notification("b1").into())
        ],
        now
    ));
    assert!(!open_at(
        &[
            task_started("b1", STARTED, false),
            queued(text(&notification("b1")))
        ],
        now
    ));
    // A TaskStop call's result ends it too.
    let stopped = serde_json::json!({"type": "user", "toolUseResult": {"message": "Successfully stopped task: b1", "task_id": "b1", "task_type": "local_bash"}});
    assert!(!open_at(
        &[task_started("b1", STARTED, false), stopped],
        now
    ));
    // A notification's text in another kind of record, such as an answer quoting it, does not.
    let quoted =
        serde_json::json!({"type": "assistant", "message": {"content": text(&notification("b1"))}});
    assert!(open_at(&[task_started("b1", STARTED, false), quoted], now));
}

#[test]
fn a_background_task_stops_counting_two_hours_after_it_started() {
    let started = [task_started("b1", STARTED, false)];
    assert!(open_at(&started, "2026-01-01T01:59:59.000Z"));
    assert!(!open_at(&started, "2026-01-01T02:00:00.000Z"));
    assert!(!open_at(&started, "2026-01-01T05:00:00.000Z"));
    // A start with no time cannot be timed, so it never counts.
    let mut untimed = task_started("b1", STARTED, false);
    untimed.as_object_mut().unwrap().remove("timestamp");
    assert!(!open_at(&[untimed], STARTED));
}

#[test]
fn a_session_waiting_on_its_background_task_is_working_however_quiet() {
    let dir = fresh_dir("background-task");
    let path = dir.join("s.jsonl");
    let start = iso(unix_now() - 30 * 60);
    assert_eq!(unix_secs(&start), Some((unix_now() - 30 * 60) as f64));
    // The turn ended with a question, and nothing was written for an hour.
    let records = [
        task_started("b1", &start, true),
        reply("m", "end_turn".into(), text("Shall I go on?")),
    ];
    write_jsonl(&path, &records);
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, ..) = read_transcript(&dir, "s").unwrap();
    assert!(working);
    assert!(!asking, "a session at work is not asking");
    // Its notification arrives: the session is idle, and its question is waiting.
    write_jsonl(
        &path,
        &[
            &records[..],
            &[
                task_ended("b1"),
                reply("m", "end_turn".into(), text("Shall I go on?")),
            ],
        ]
        .concat(),
    );
    set_age(&path, Duration::from_secs(60 * 60));
    let (_, working, asking, ..) = read_transcript(&dir, "s").unwrap();
    assert!(!working);
    assert!(asking);
    // A rewritten, shorter transcript is read again from its start.
    write_jsonl(&path, &records[..1]);
    set_age(&path, Duration::from_secs(60 * 60));
    assert!(read_transcript(&dir, "s").unwrap().1);
    std::fs::remove_dir_all(&dir).unwrap();
}
