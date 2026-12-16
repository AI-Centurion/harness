//! Usage windows from rate limit events and limit hits, and the thresholds they are read against.

use super::*;

#[test]
fn a_rate_limit_event_is_recorded_as_windows_reads_it() {
    let dir = std::env::temp_dir().join(format!("harness-usage-event-{}", std::process::id()));
    let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","rateLimitType":"five_hour","unifiedWindows":{"five_hour":{"utilization":0.12,"resetsAt":1797141600,"status":"allowed"},"seven_day":{"utilization":0.64,"resetsAt":1797505200,"status":"allowed"}}},"session_id":"s"}"#;
    let (five, seven) = from_rate_limit_event(&serde_json::from_str(line).unwrap()).unwrap();
    crate::usage::record(&dir, "work", five, seven);
    assert_eq!(windows(&dir, "work"), vec![(12.0, 1797141600, "five-hour"), (64.0, 1797505200, "weekly")]);
    // A window the event leaves out is left out of the file.
    let (five, seven) = from_rate_limit_event(&json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 0.5, "resetsAt": 9}}}})).unwrap();
    crate::usage::record(&dir, "work", five, seven);
    assert_eq!(windows(&dir, "work"), vec![(50.0, 9, "weekly")]);
    crate::usage::record(&dir, "../x", None, None);
    assert!(!dir.with_file_name("x.json").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn limit_hit_marks_the_account_limited_until_its_most_used_open_window_resets() {
    let folder = case("limit-hit");
    let dir = folder.join("usage");
    let later = now() + 1000;
    crate::usage::record(&dir, "work", Some(json!({"used_percentage": 30.0, "resets_at": later})), Some(json!({"used_percentage": 80.0, "resets_at": later + 500})));
    assert_eq!(harness(&folder, "limit-hit", Some("work"), b""), 0);
    assert_eq!(read(dir.join("work.hit")), Some((later + 500).to_string()));
    // A window that has reset already does not count, however used.
    crate::usage::record(&dir, "work", Some(json!({"used_percentage": 99.0, "resets_at": 1})), Some(json!({"used_percentage": 20.0, "resets_at": later})));
    assert_eq!(harness(&folder, "limit-hit", Some("work"), b"ignored"), 0);
    assert_eq!(read(dir.join("work.hit")), Some(later.to_string()));
    // No window known: five hours from now.
    let before = now();
    assert_eq!(harness(&folder, "limit-hit", Some("new"), b""), 0);
    let until: u64 = read(dir.join("new.hit")).unwrap().parse().unwrap();
    assert!((before + UNKNOWN_RESET..=now() + UNKNOWN_RESET).contains(&until), "{until}");
    // No account, or a name the app cannot have given: nothing is written.
    assert_eq!(harness(&folder, "limit-hit", None, b""), 0);
    assert_eq!(harness(&folder, "limit-hit", Some("../x"), b""), 0);
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    files.sort();
    assert_eq!(files, ["new.hit", "work.hit", "work.json"]);
    assert!(!folder.join("x.hit").exists());
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn limited_until_counts_a_window_at_or_over_the_threshold_it_is_given() {
    let dir = case("threshold").join("usage");
    let later = now() + 1000;
    crate::usage::record(&dir, "work", Some(json!({"used_percentage": 96.0, "resets_at": later})), Some(json!({"used_percentage": 40.0, "resets_at": later + 500})));
    assert_eq!(limited_until(&dir, "work", now(), HARD_LIMIT), None);
    assert_eq!(limited_until(&dir, "work", now(), 96.0), Some(later));
    assert_eq!(limited_until(&dir, "work", now(), 95.0), Some(later));
    assert_eq!(limited_until(&dir, "work", now(), 30.0), Some(later + 500));
    // A window that has reset already does not count.
    assert_eq!(limited_until(&dir, "work", later, 30.0), Some(later + 500));
    assert_eq!(limited_until(&dir, "work", later + 500, 1.0), None);
}
