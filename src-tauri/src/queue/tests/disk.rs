//! Restarting agents, and transcripts that ended on a full disk.

use super::*;

#[test]
fn free_trees_are_cleaned_every_half_hour_below_25_gb_and_every_five_minutes_below_10() {
    let minutes = |n: u64| Some(Duration::from_secs(n * 60));
    let (roomy, getting_low, low) = (25_000_000_000, 24_999_999_999, 9_999_999_999);
    assert!(!cleaning_due(roomy, None));
    assert!(cleaning_due(getting_low, None) && cleaning_due(low, None));
    assert!(!cleaning_due(getting_low, minutes(29)) && cleaning_due(getting_low, minutes(31)));
    assert!(!cleaning_due(low, minutes(4)) && cleaning_due(low, minutes(6)));
}

#[test]
fn an_agent_is_restarted_at_most_once_a_minute() {
    let mut restarted = HashMap::new();
    let start = Instant::now();
    assert!(restart_due(&mut restarted, 7, start));
    assert_eq!(restarted.get(&7), Some(&start));
    let just_before = start + RESTART_AGAIN - std::time::Duration::from_millis(1);
    assert!(!restart_due(&mut restarted, 7, just_before));
    assert_eq!(restarted.get(&7), Some(&start));
    assert!(restart_due(&mut restarted, 8, just_before));
    let a_minute_on = start + RESTART_AGAIN;
    assert!(restart_due(&mut restarted, 7, a_minute_on));
    assert_eq!(restarted.get(&7), Some(&a_minute_on));
}

#[test]
fn a_transcript_that_ends_on_a_full_disk_is_picked() {
    let dir = std::env::temp_dir().join(format!("harness-disk-stopped-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (full, fine) = (dir.join("full.jsonl"), dir.join("fine.jsonl"));
    let filler = "{\"type\":\"assistant\",\"text\":\"working\"}\n".repeat(500);
    std::fs::write(&full, format!("{filler}{{\"type\":\"user\",\"content\":\"Error: ENOSPC: No space left on device, write\"}}\n")).unwrap();
    std::fs::write(&fine, format!("{{\"content\":\"No space left on device\"}}\n{filler}")).unwrap();
    assert!(disk_stopped(&full));
    assert!(!disk_stopped(&fine), "only the end of the transcript counts");
    assert!(!disk_stopped(&dir.join("gone.jsonl")));
    let _ = std::fs::remove_dir_all(&dir);
}
