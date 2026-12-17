use super::*;

#[test]
fn merged_changes_read_the_day_and_the_lines_added_and_deleted() {
    let json = r#"[
        {"url": "https://github.com/o/r/pull/2", "mergedAt": "2026-03-02T23:59:00Z", "additions": 10, "deletions": 4},
        {"url": "https://github.com/o/r/pull/1", "mergedAt": null, "additions": 1, "deletions": 1}
    ]"#;
    let want = MergedChange { url: "https://github.com/o/r/pull/2".into(), day: "2026-03-02".into(), lines: 14 };
    assert_eq!(parse_merged_changes(json), Ok(vec![want]));
    assert!(parse_merged_changes("not json").is_err());
}
