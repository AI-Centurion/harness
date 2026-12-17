use super::*;
use serde_json::json;

fn press(step: &str, at: &str) -> (String, String) {
    (step.to_string(), at.to_string())
}

fn states(steps: &[Step]) -> Vec<(&str, bool, bool)> {
    steps.iter().map(|s| (s.step, s.ticked, s.enabled)).collect()
}

#[test]
fn a_pressed_step_is_ticked_and_off_until_a_later_commit() {
    let presses = [press("tests", "2026-12-05T14:03:07.412Z"), press("clean", "2026-12-05T15:00:00.000Z")];
    let commits = ["2026-12-05T14:03:07Z".to_string(), "2026-12-05T14:30:00Z".to_string()];
    assert_eq!(
        states(&steps(&presses, &commits, false)),
        [("tests", true, true), ("split", false, true), ("mutation", false, true), ("clean", true, false), ("deklonk", false, true)]
    );
    // A commit in the same second as the press is not later.
    assert_eq!(states(&steps(&presses, &commits[..1], false))[0], ("tests", true, false));
}

#[test]
fn every_step_is_off_while_an_item_is_live() {
    assert!(steps(&[], &[], true).iter().all(|s| !s.enabled && !s.ticked));
}

#[test]
fn reads_oids_and_dates_and_skips_malformed_commits() {
    let view = json!({"commits": [{"oid": "a", "committedDate": "d"}, {"oid": "b"}]});
    assert_eq!(commits(&view).collect::<Vec<_>>(), [("a".to_string(), "d".to_string())]);
    assert_eq!(commits(&json!({})).count(), 0);
}
