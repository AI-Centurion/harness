//! The usage a tail writes from an agent's rate limit events.

use super::*;

#[test]
fn tail_writes_the_accounts_usage_from_the_last_rate_limit_event() {
    let _ = data();
    let agent = data().join("agents/usage-event");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("account"), "events\n").unwrap();
    let event = |used: f64, resets: u64| json!({"type": "rate_limit_event", "rate_limit_info": {"status": "allowed", "unifiedWindows": {
        "five_hour": {"utilization": used, "resetsAt": resets, "status": "allowed"},
        "seven_day": {"utilization": 0.64, "resetsAt": 4_000_000_000u64, "status": "allowed"}}}, "session_id": "s"}).to_string();
    let later = 3_999_999_999;
    std::fs::write(agent.join("outbox.jsonl"), lines(&[&event(0.05, later), RESULT, &event(0.12, later)])).unwrap();
    tail("json:usage-event");
    let usage = data().join("usage");
    assert_eq!(crate::usage::windows(&usage, "events"), vec![(12.0, later, "five-hour"), (64.0, 4_000_000_000, "weekly")]);
    // An event whose five-hour window has reset already leaves the file as it was.
    let mut f = std::fs::OpenOptions::new().append(true).open(agent.join("outbox.jsonl")).unwrap();
    f.write_all(&lines(&[&event(0.9, 1)])).unwrap();
    tail("json:usage-event");
    assert_eq!(crate::usage::windows(&usage, "events")[0], (12.0, later, "five-hour"));
    // One the crate cannot read is still recorded.
    let mut odd: Value = serde_json::from_str(&event(0.2, later)).unwrap();
    odd["session_id"] = json!(5);
    f.write_all(&lines(&[&odd.to_string()])).unwrap();
    tail("json:usage-event");
    assert_eq!(crate::usage::windows(&usage, "events")[0], (20.0, later, "five-hour"));
    assert_eq!(unknown("json:usage-event"), vec![odd]);
}

#[test]
fn tail_writes_no_usage_for_a_deepseek_agent() {
    let _ = data();
    let agent = data().join("agents/usage-deepseek");
    std::fs::create_dir_all(&agent).unwrap();
    std::fs::write(agent.join("account"), "deep").unwrap();
    std::fs::write(agent.join("kind"), "\"deepseek\"").unwrap();
    let event = json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
        "five_hour": {"utilization": 0.5, "resetsAt": 3_999_999_999u64}}}}).to_string();
    std::fs::write(agent.join("outbox.jsonl"), lines(&[&event])).unwrap();
    tail("json:usage-deepseek");
    assert!(crate::usage::windows(&data().join("usage"), "deep").is_empty());
    // An agent started before the kind file was written is a Claude one.
    assert_eq!(kind("json:usage-events-none"), Kind::Claude);
}
