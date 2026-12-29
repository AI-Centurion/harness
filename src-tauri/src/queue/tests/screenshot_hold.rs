//! Holding a pull request that lacks screenshots, in Production projects only.

use super::*;

/// The projects `live`, in Production, and `trial`, a Prototype.
fn projects() -> Vec<db::Project> {
    let conn = db::open(":memory:").unwrap();
    let named = |id: &str, production| db::Project { id: id.into(), production, ..db::create_project(&conn, id).unwrap() };
    vec![named("live", true), named("trial", false)]
}

fn open_pr(body: &str, file: &str) -> Value {
    json!({"number": 5, "state": "OPEN", "headRefOid": "abc", "body": body, "files": [{"path": file}], "changedFiles": 1})
}

#[test]
fn a_production_project_holds_an_interface_change_with_neither_a_picture_nor_a_valid_reason() {
    let projects = projects();
    let held = |project: &str, body: &str, file: &str| lacks_screenshots(&projects, &item(1, project, "checks"), "/nowhere", &open_pr(body, file));
    assert!(held("live", "Done.", "src/App.vue"));
    assert!(!held("live", "![after](https://github.com/o/r/blob/pr-images/a.png?raw=true)", "src/App.vue"));
    assert!(!held("live", "No screenshots: nothing on screen changed.", "src/App.vue"));
    assert!(!held("live", "No screenshots: the attempt failed.\nCommand: npm run dev\nError: port in use", "src/App.vue"));
    assert!(!held("live", "Done.", "src/main.go"));
    assert!(!held("trial", "Done.", "src/App.vue"));
    let merged = json!({"state": "MERGED", "body": "", "files": [{"path": "src/App.vue"}], "changedFiles": 1});
    assert!(!lacks_screenshots(&projects, &item(1, "live", "checks"), "/nowhere", &merged));
}

#[test]
fn a_list_keeps_the_mark_only_for_projects_in_production() {
    let projects = projects();
    let marks = |project: &str| {
        let mut prs = json!([{"lacksScreenshots": true}, {"lacksScreenshots": true, "agentProject": "trial"}, {"lacksScreenshots": true, "agentProject": "live"}, {"lacksScreenshots": false}]);
        hold_only_in_production(&mut prs, &projects, project);
        prs.as_array().unwrap().iter().map(|pr| pr["lacksScreenshots"] == true).collect::<Vec<_>>()
    };
    assert_eq!(marks("live"), [true, false, true, false]);
    assert_eq!(marks("trial"), [false, false, true, false]);
    assert_eq!(marks("unknown"), [false, false, true, false]);
}

#[test]
fn githubs_auto_merge_is_off_while_held_and_on_again_after() {
    let pr = |auto: Value, draft: bool| json!({"state": "OPEN", "isDraft": draft, "autoMergeRequest": auto});
    let (on, off) = (pr(json!({}), false), pr(Value::Null, false));
    assert_eq!(auto_merge_step(&on, true, Some(GITHUB_AUTO_MERGE), false), Some(AutoMergeStep::TurnOff));
    assert_eq!(auto_merge_step(&off, true, Some(GITHUB_AUTO_MERGE_HELD), false), None);
    assert_eq!(auto_merge_step(&off, false, Some(GITHUB_AUTO_MERGE_HELD), false), Some(AutoMergeStep::TurnOnAgain));
    assert_eq!(auto_merge_step(&pr(Value::Null, true), false, Some(GITHUB_AUTO_MERGE_HELD), false), None);
    // Harness turns on only what it turned off.
    assert_eq!(auto_merge_step(&off, false, None, false), None);
    assert_eq!(auto_merge_step(&on, false, Some(GITHUB_AUTO_MERGE), false), None);
    // Nor once the worker stopped the item's automerge.
    assert_eq!(auto_merge_step(&off, false, Some(GITHUB_AUTO_MERGE_HELD), true), None);
}

#[test]
fn a_worker_is_told_once_per_hold() {
    assert_eq!(screenshots_event(true, None), Some("screenshots_missing"));
    assert_eq!(screenshots_event(true, Some("screenshots_missing")), None);
    assert_eq!(screenshots_event(false, Some("screenshots_missing")), Some("screenshots_added"));
    assert_eq!(screenshots_event(true, Some("screenshots_added")), Some("screenshots_missing"));
    assert_eq!(screenshots_event(false, None), None);
    let told = prompts::fill(SCREENSHOTS_MISSING, &[("number", "5")]);
    assert!(told.contains("pull request #5") && told.contains("gh pr edit 5") && !told.contains("{{"), "{told}");
}

#[test]
fn the_reasons_the_worker_is_given_end_the_hold() {
    // The message and the rules both quote the lines the check looks for.
    for text in [SCREENSHOTS_MISSING, include_str!("../../../../prompts/production.md")] {
        for line in ["`No screenshots: nothing on screen changed.`", "`No screenshots: the attempt failed.`", "`Command: <", "`Error: <"] {
            assert!(text.contains(line), "{line}");
        }
    }
}
