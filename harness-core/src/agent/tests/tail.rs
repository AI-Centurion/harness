//! The usage a tail writes from an agent's rate limit events.

use super::*;

/// The windows of `account` the app's database holds.
fn windows(account: &str) -> Vec<(f64, u64, &'static str)> {
    crate::usage::windows(
        &crate::db::open(data().join("harness.db")).unwrap(),
        account,
    )
    .unwrap()
}

#[test]
fn tail_saves_the_accounts_usage_from_the_newest_rate_limit_event() {
    let _ = data();
    let agent = data().join("agents/usage-event");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("account"), "events\n").unwrap();
    let later = 3_999_999_999;
    let event = |used: f64, written: Option<&str>| {
        let mut e = json!({"type": "rate_limit_event", "rate_limit_info": {"status": "allowed", "unifiedWindows": {
            "five_hour": {"utilization": used, "resetsAt": later, "status": "allowed"},
            "seven_day": {"utilization": 0.64, "resetsAt": 4_000_000_000u64, "status": "allowed"}}}, "session_id": "s"});
        if let Some(w) = written {
            e["written_at"] = json!(w);
        }
        e.to_string()
    };
    let at = |second: u32| format!("2020-01-01T00:00:0{second}.000Z");
    std::fs::write(
        agent.join("outbox.jsonl"),
        lines(&[
            &event(0.05, Some(&at(1))),
            RESULT,
            &event(0.12, Some(&at(2))),
        ]),
    )
    .unwrap();
    tail("json:usage-event");
    assert_eq!(
        windows("events"),
        vec![(12.0, later, "five-hour"), (64.0, 4_000_000_000, "weekly")]
    );
    // An event written before the saved reading leaves it as it was, though read after it.
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(agent.join("outbox.jsonl"))
        .unwrap();
    f.write_all(&lines(&[&event(0.9, Some(&at(0)))])).unwrap();
    tail("json:usage-event");
    assert_eq!(windows("events")[0], (12.0, later, "five-hour"));
    // One the crate cannot read is still saved.
    let mut odd: Value = serde_json::from_str(&event(0.2, Some(&at(3)))).unwrap();
    odd["session_id"] = json!(5);
    f.write_all(&lines(&[&odd.to_string()])).unwrap();
    tail("json:usage-event");
    assert_eq!(windows("events")[0], (20.0, later, "five-hour"));
    assert_eq!(unknown("json:usage-event"), vec![odd]);
    // One that does not say when it was written is timed when it is read.
    f.write_all(&lines(&[&event(0.3, None)])).unwrap();
    tail("json:usage-event");
    assert_eq!(windows("events")[0], (30.0, later, "five-hour"));
}

#[test]
fn tail_writes_no_usage_for_a_deepseek_agent() {
    let _ = data();
    let agent = data().join("agents/usage-deepseek");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("account"), "deep").unwrap();
    std::fs::write(agent.join("kind"), "\"deepseek\"").unwrap();
    let event = json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
        "five_hour": {"utilization": 0.5, "resetsAt": 3_999_999_999u64}}}})
    .to_string();
    std::fs::write(agent.join("outbox.jsonl"), lines(&[&event])).unwrap();
    tail("json:usage-deepseek");
    assert!(windows("deep").is_empty());
    // An agent started before the kind file was written is a Claude one.
    assert_eq!(kind("json:usage-events-none"), Kind::Claude);
}
