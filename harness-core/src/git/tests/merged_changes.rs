use super::*;

#[test]
fn merged_changes_read_the_merge_time_and_the_lines_added_and_deleted() {
    let json = r#"[
        {"url": "https://github.com/o/r/pull/2", "mergedAt": "2026-03-02T23:59:00Z", "additions": 10, "deletions": 4},
        {"url": "https://github.com/o/r/pull/1", "mergedAt": null, "additions": 1, "deletions": 1}
    ]"#;
    let want = MergedChange {
        url: "https://github.com/o/r/pull/2".into(),
        merged_at: "2026-03-02T23:59:00Z".into(),
        lines: 14,
    };
    assert_eq!(parse_merged_changes(json), Ok(vec![want]));
    assert!(parse_merged_changes("not json").is_err());
}

#[test]
fn a_span_whose_search_reaches_the_cap_is_asked_again_in_halves() {
    let days: Vec<String> = ["01", "02", "03", "04"]
        .iter()
        .map(|d| format!("2026-03-{d}"))
        .collect();
    let asked = Mutex::new(vec![]);
    let change = |n: usize| MergedChange {
        url: format!("u/{n}"),
        merged_at: "2026-03-01T00:00:00Z".into(),
        lines: 1,
    };
    // Every span of more than one day is full; a single day has two.
    let found = merged_on_days(&days, &|from, to| {
        asked.lock().unwrap().push(format!("{from}..{to}"));
        Ok((0..if from == to { 2 } else { SEARCH_CAP })
            .map(change)
            .collect())
    })
    .unwrap();
    assert_eq!(found.len(), 8);
    assert_eq!(
        *asked.lock().unwrap(),
        [
            "2026-03-01..2026-03-04",
            "2026-03-01..2026-03-02",
            "2026-03-01..2026-03-01",
            "2026-03-02..2026-03-02",
            "2026-03-03..2026-03-04",
            "2026-03-03..2026-03-03",
            "2026-03-04..2026-03-04"
        ]
    );
    assert_eq!(merged_on_days(&[], &|_, _| panic!("asked")), Ok(vec![]));
}
