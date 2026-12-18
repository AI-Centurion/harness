use super::*;
use serde_json::json;

fn press(step: &str, at: &str) -> (String, String) {
    (step.to_string(), at.to_string())
}

fn states(steps: &[Step]) -> Vec<(&str, bool, bool)> {
    steps
        .iter()
        .map(|s| (s.step, s.ticked, s.enabled))
        .collect()
}

#[test]
fn a_pressed_step_is_ticked_and_off_until_a_later_commit() {
    let presses = [
        press("tests", "2026-12-05T14:03:07.412Z"),
        press("clean", "2026-12-05T15:00:00.000Z"),
    ];
    let commits = [
        "2026-12-05T14:03:07Z".to_string(),
        "2026-12-05T14:30:00Z".to_string(),
    ];
    assert_eq!(
        states(&steps(&presses, &commits, false)),
        [
            ("tests", true, true),
            ("split", false, true),
            ("mutation", false, true),
            ("clean", true, false),
            ("deklonk", false, true)
        ]
    );
    // A commit in the same second as the press is not later.
    assert_eq!(
        states(&steps(&presses, &commits[..1], false))[0],
        ("tests", true, false)
    );
}

#[test]
fn every_step_is_off_while_an_item_is_live() {
    assert!(steps(&[], &[], true)
        .iter()
        .all(|s| !s.enabled && !s.ticked));
}

#[test]
fn reads_oids_and_dates_and_skips_malformed_commits() {
    let view = json!({"commits": [{"oid": "a", "committedDate": "d"}, {"oid": "b"}]});
    assert_eq!(
        commits(&view).collect::<Vec<_>>(),
        [("a".to_string(), "d".to_string())]
    );
    assert_eq!(commits(&json!({})).count(), 0);
}

fn fake_view(n: i64) -> Result<Value, String> {
    match n {
        7 => Ok(json!({"commits": [
            {"oid": "own", "committedDate": "2026-12-05T10:00:00Z"},
            {"oid": "q1", "committedDate": "2026-12-05T11:00:00Z"},
            {"oid": "m1", "committedDate": "2026-12-05T12:00:00Z"},
            {"oid": "late", "committedDate": "2026-12-05T13:00:00Z"}
        ]})),
        12 => Ok(
            json!({"commits": [{"oid": "q1", "committedDate": "2026-12-05T11:00:00Z"}], "mergeCommit": {"oid": "m1"}}),
        ),
        13 => Ok(json!({"commits": [], "mergeCommit": null})),
        _ => Err(format!("no pull request #{n}")),
    }
}

#[test]
fn later_commits_leaves_out_the_quality_prs_commits_and_their_merges() {
    assert_eq!(
        later_commits(7, &[12, 13], fake_view).unwrap(),
        ["2026-12-05T10:00:00Z", "2026-12-05T13:00:00Z"]
    );
    assert_eq!(later_commits(7, &[], fake_view).unwrap().len(), 4);
}

#[test]
fn later_commits_passes_on_a_failed_read() {
    assert_eq!(
        later_commits(7, &[99], fake_view).unwrap_err(),
        "no pull request #99"
    );
    assert_eq!(
        later_commits(98, &[12], fake_view).unwrap_err(),
        "no pull request #98"
    );
}
