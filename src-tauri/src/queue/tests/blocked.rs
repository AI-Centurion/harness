//! Why a worker is blocked, and when its turn has stopped.

use super::*;

/// What `list_all` gives a worker: why it is blocked, from its question, its stop record and whether it can be moved.
fn blocked(
    asking: bool,
    stop: Option<&str>,
    on_auto: bool,
    limited: bool,
    next_limited: bool,
) -> Option<String> {
    super::sessions::blocked_reason(
        asking,
        stop,
        moves_off_limit(on_auto, limited, next_limited),
        false,
    )
}

#[test]
fn a_worker_whose_turn_ended_without_a_report_is_blocked() {
    let reason =
        |asking, stop, stopped| super::sessions::blocked_reason(asking, stop, false, stopped);
    assert_eq!(
        reason(false, None, true).as_deref(),
        Some("Stopped without a report")
    );
    assert_eq!(reason(false, None, false), None);
    // A question or a failed turn says more about why it stopped.
    assert_eq!(
        reason(true, None, true).as_deref(),
        Some("Waiting for your answer")
    );
    assert_eq!(
        reason(false, Some("server_error"), true).as_deref(),
        Some("Stopped by an error (server error)")
    );
    // A worker Harness can move off its usage limit is not blocked by the limit, but it still stopped without a report.
    assert_eq!(
        super::sessions::blocked_reason(false, Some("rate_limit"), true, true),
        None
    );
}

#[test]
fn a_worker_waiting_on_its_background_task_has_not_stopped() {
    let ended = || true;
    assert!(has_stopped(false, false, false, ended));
    // Its turn ended, but a background task it started is still running: it goes on when the task ends.
    assert!(!has_stopped(true, false, false, ended));
    assert!(
        !has_stopped(false, true, false, ended),
        "a question says more"
    );
    assert!(!has_stopped(false, false, true, ended), "it reported");
    assert!(
        !has_stopped(false, false, false, || false),
        "its turn goes on"
    );
    // The turn's end is read only when nothing else settles it.
    assert!(!has_stopped(true, false, false, || unreachable!()));
}

#[test]
fn a_turns_end_counts_until_its_transcript_goes_on() {
    let dir = std::env::temp_dir().join(format!("harness-end-{}", uuid::Uuid::new_v4()));
    let (usage, records) = (dir.join("usage"), dir.join("records"));
    std::fs::create_dir_all(usage.join("ends")).unwrap();
    std::fs::create_dir_all(&records).unwrap();
    let id = "0f6c2b1e-0000-4000-8000-000000000002";
    let line = |kind: &str, time: &str| {
        json!({"type": kind, "timestamp": time, "message": {"model": "claude-opus", "content": "x"}}).to_string() + "\n"
    };
    // No record: the turn has not ended.
    assert!(!crate::usage::turn_ended(&usage, &records, id));
    // 2026-01-01T00:00:00Z is 1767225600.
    let transcript =
        line("user", "2026-01-01T00:00:00Z") + &line("assistant", "2026-01-01T00:00:10Z");
    std::fs::write(records.join(format!("{id}.jsonl")), &transcript).unwrap();
    std::fs::write(usage.join("ends").join(id), "1767225611.5").unwrap();
    assert!(crate::usage::turn_ended(&usage, &records, id));
    assert!(
        crate::usage::turn_ended(&usage, &records, id),
        "reading the record keeps it"
    );
    // The next prompt is written after the turn's end: the record is forgotten.
    std::fs::write(
        records.join(format!("{id}.jsonl")),
        transcript + &line("user", "2026-01-01T00:01:00Z"),
    )
    .unwrap();
    assert!(!crate::usage::turn_ended(&usage, &records, id));
    assert!(!usage.join("ends").join(id).exists());
    // A restart on another account forgets it too.
    std::fs::write(usage.join("ends").join(id), "1767225700").unwrap();
    crate::usage::clear_stop(&usage, id);
    assert!(!usage.join("ends").join(id).exists());
    // A name that is not a session id is never read.
    assert!(!crate::usage::turn_ended(&usage, &records, "../x"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_turn_that_answers_the_user_is_not_a_stop() {
    let dir = std::env::temp_dir().join(format!("harness-reply-{}", uuid::Uuid::new_v4()));
    let (usage, records) = (dir.join("usage"), dir.join("records"));
    std::fs::create_dir_all(usage.join("ends")).unwrap();
    std::fs::create_dir_all(&records).unwrap();
    let id = "0f6c2b1e-0000-4000-8000-000000000003";
    let prompt = |text: &str, time: &str| {
        json!({"type": "user", "timestamp": time, "message": {"content": text}}).to_string() + "\n"
    };
    let reply = |time: &str| {
        json!({"type": "assistant", "timestamp": time, "message": {"model": "claude-opus", "content": [{"type": "text", "text": "Done."}]}}).to_string() + "\n"
    };
    let brief =
        prompt("\u{1f434} Item number: 1", "2026-01-01T00:00:00Z") + &reply("2026-01-01T00:00:10Z");
    let ended = |transcript: &str| {
        std::fs::write(records.join(format!("{id}.jsonl")), transcript).unwrap();
        std::fs::write(usage.join("ends").join(id), "1767225700").unwrap();
        turn_stopped(&usage, &records, id)
    };
    assert!(ended(&brief), "its turn on the brief ended with no report");
    let user = brief.clone()
        + &prompt("shut down colima", "2026-01-01T00:01:00Z")
        + &reply("2026-01-01T00:01:10Z");
    assert!(!ended(&user), "it answered the user's message");
    let nudge = user
        + &prompt("\u{1f434} Checks failed.", "2026-01-01T00:01:20Z")
        + &reply("2026-01-01T00:01:30Z");
    assert!(
        ended(&nudge),
        "its turn on Harness's message ended with no report"
    );
    std::fs::remove_file(usage.join("ends").join(id)).unwrap();
    assert!(
        !turn_stopped(&usage, &records, id),
        "its turn has not ended"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_worker_asking_a_question_is_blocked() {
    assert_eq!(
        blocked(true, None, true, false, false).as_deref(),
        Some("Waiting for your answer")
    );
    assert_eq!(blocked(false, None, true, false, false), None);
}

#[test]
fn a_worker_stopped_by_a_failed_turn_is_blocked_until_its_transcript_goes_on() {
    let dir = std::env::temp_dir().join(format!("harness-stop-{}", uuid::Uuid::new_v4()));
    let (usage, records) = (dir.join("usage"), dir.join("records"));
    std::fs::create_dir_all(usage.join("stops")).unwrap();
    std::fs::create_dir_all(&records).unwrap();
    let id = "0f6c2b1e-0000-4000-8000-000000000001";
    let line = |kind: &str, model: &str, time: &str| {
        json!({"type": kind, "timestamp": time, "message": {"model": model, "content": "x"}})
            .to_string()
            + "\n"
    };
    // 2026-01-01T00:00:00Z is 1767225600.
    let transcript = line("user", "", "2026-01-01T00:00:00Z")
        + &line("assistant", "<synthetic>", "2026-01-01T00:00:10Z");
    std::fs::write(records.join(format!("{id}.jsonl")), &transcript).unwrap();
    std::fs::write(usage.join("stops").join(id), "1767225605.5 server_error").unwrap();
    let stop = crate::usage::stop_failure(&usage, &records, id);
    assert_eq!(stop.as_deref(), Some("server_error"));
    assert_eq!(
        blocked(false, stop.as_deref(), true, false, false).as_deref(),
        Some("Stopped by an error (server error)")
    );
    // The user's next prompt is written after the failure: the record is forgotten.
    std::fs::write(
        records.join(format!("{id}.jsonl")),
        transcript + &line("user", "", "2026-01-01T00:01:00Z"),
    )
    .unwrap();
    assert_eq!(crate::usage::stop_failure(&usage, &records, id), None);
    assert!(!usage.join("stops").join(id).exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_usage_limit_stop_on_automatic_with_another_account_free_is_not_blocked() {
    assert_eq!(blocked(false, Some("rate_limit"), true, true, false), None);
}

#[test]
fn a_usage_limit_stop_is_blocked_once_no_account_is_free_or_the_project_is_not_on_automatic() {
    let stuck = Some("Stopped at its usage limit");
    // Every account at its limit.
    assert_eq!(
        blocked(false, Some("rate_limit"), true, true, true).as_deref(),
        stuck
    );
    // Not on Automatic, though another account is free.
    assert_eq!(
        blocked(false, Some("rate_limit"), false, true, false).as_deref(),
        stuck
    );
    // Its account's limit has reset, so Harness does not move it, but it stays stopped.
    assert_eq!(
        blocked(false, Some("rate_limit"), true, false, false).as_deref(),
        stuck
    );
}

#[test]
fn an_agent_without_a_terminal_waits_for_an_open_request_or_a_reply_ending_in_a_question() {
    assert!(
        json_asking(true, false, false),
        "a text reply ending in a question"
    );
    assert!(json_asking(false, false, true), "an open request");
    assert!(
        json_asking(true, true, true),
        "an open request beside an AskUserQuestion"
    );
    assert!(
        !json_asking(true, true, false),
        "an AskUserQuestion with no open request"
    );
    assert!(!json_asking(false, false, false), "nothing to answer");
}
