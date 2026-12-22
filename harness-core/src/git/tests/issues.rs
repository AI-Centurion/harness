use super::*;

fn raw_issue() -> Value {
    serde_json::json!({
        "number": 7, "title": " Dark mode ", "url": "https://github.com/o/r/issues/7", "body": "Add a dark theme.\n",
        "labels": [{ "name": "triage", "color": "fff" }, { "name": "ui" }],
        "comments": [{ "author": { "login": "ann" }, "body": "Please.", "url": "https://github.com/o/r/issues/7#issuecomment-11", "id": "IC_1" }],
    })
}

#[test]
fn an_issue_keeps_label_names_and_each_comment_author_body_and_link() {
    let issue = shape_issue(&raw_issue());
    assert_eq!(issue["labels"], serde_json::json!(["triage", "ui"]));
    assert_eq!(
        issue["comments"],
        serde_json::json!([{ "author": "ann", "body": "Please.", "url": "https://github.com/o/r/issues/7#issuecomment-11" }])
    );
    assert_eq!(issue["number"], 7);
}

#[test]
fn an_issue_as_one_message_holds_title_link_labels_body_and_comments() {
    let text = shape_issue(&raw_issue())["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(
        text,
        "GitHub issue #7: Dark mode\nhttps://github.com/o/r/issues/7\nLabels: triage, ui\n\nAdd a dark theme.\n\nComment by ann:\nPlease.\n"
    );
}

#[test]
fn an_issue_without_labels_or_comments_leaves_those_lines_out() {
    let raw = serde_json::json!({ "number": 2, "title": "T", "url": "u", "body": "", "labels": [], "comments": [] });
    assert_eq!(
        issue_text(&shape_issue(&raw)),
        "GitHub issue #2: T\nu\n\n\n"
    );
}

#[test]
fn only_the_disabled_issues_error_counts_as_issues_being_off() {
    assert!(issues_disabled("the 'o/r' repository has disabled issues"));
    assert!(!issues_disabled("HTTP 401: Bad credentials"));
}

#[test]
fn gh_is_told_the_repository_when_the_folder_has_an_origin() {
    assert_eq!(
        on_repo(&["issue", "list"], Some("git@github.com:o/fork.git")),
        ["issue", "list", "--repo", "git@github.com:o/fork.git"]
    );
    assert_eq!(on_repo(&["issue", "list"], None), ["issue", "list"]);
    assert_eq!(on_repo(&["issue", "list"], Some("")), ["issue", "list"]);
}
