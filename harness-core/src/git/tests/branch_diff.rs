use super::*;

#[test]
fn branch_changes_compare_with_the_default_branch_from_where_the_branch_left_it() {
    let dir = branch_repo("branch-changes-default");
    let changes = branch_changes(&dir, "b").unwrap();
    assert_eq!(
        changes,
        serde_json::json!({ "base": "main", "files": [{ "path": "b.txt", "from": "b.txt", "status": "added" }] })
    );
}

#[test]
fn branch_changes_take_origin_head_and_its_remote_branch_over_the_local_one() {
    let dir = branch_repo("branch-changes-origin");
    // origin/trunk is where b left; the local trunk is at b's tip, so comparing with it would list nothing.
    git(&dir, &["update-ref", "refs/remotes/origin/trunk", "main~1"]);
    git(
        &dir,
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/trunk",
        ],
    );
    git(&dir, &["branch", "trunk", "b"]);
    let changes = branch_changes(&dir, "b").unwrap();
    assert_eq!(changes["base"], "trunk");
    assert_eq!(changes["files"].as_array().unwrap().len(), 1);
}

#[test]
fn branch_changes_fail_without_the_branch_or_a_base() {
    let dir = branch_repo("branch-changes-missing");
    assert_eq!(
        branch_changes(&dir, "nope").unwrap_err(),
        "There is no branch nope here."
    );
    git(&dir, &["branch", "-qm", "main", "other"]);
    assert_eq!(
        branch_changes(&dir, "b").unwrap_err(),
        "This repository has no base branch to compare with."
    );
}

#[test]
fn choose_base_takes_the_pull_requests_base_while_it_is_here() {
    let dir = branch_repo("choose-base");
    git(&dir, &["branch", "parent", "b"]);
    assert_eq!(
        choose_base(&dir, Some("parent".into())).unwrap().name,
        "parent"
    );
    // A base branch deleted after the merge falls back to the default branch; so does `master` without `main`.
    assert_eq!(choose_base(&dir, Some("gone".into())).unwrap().name, "main");
    git(&dir, &["branch", "-qm", "main", "master"]);
    assert_eq!(choose_base(&dir, None).unwrap().name, "master");
}

#[test]
fn name_status_reads_each_kind_of_change() {
    let files = name_status(
        "M\0a.txt\0A\0new.txt\0D\0old.txt\0R087\0was.txt\0is.txt\0C100\0src.txt\0copy.txt\0",
    );
    let shown: Vec<_> = files
        .iter()
        .map(|f| serde_json::to_value(f).unwrap())
        .collect();
    assert_eq!(
        shown,
        [
            serde_json::json!({ "path": "a.txt", "from": "a.txt", "status": "" }),
            serde_json::json!({ "path": "new.txt", "from": "new.txt", "status": "added" }),
            serde_json::json!({ "path": "old.txt", "from": "old.txt", "status": "deleted" }),
            serde_json::json!({ "path": "is.txt", "from": "was.txt", "status": "renamed" }),
            serde_json::json!({ "path": "copy.txt", "from": "src.txt", "status": "" }),
        ]
    );
    assert!(name_status("").is_empty());
}

#[test]
fn branch_file_diff_draws_one_file_since_the_branch_left_its_base() {
    let dir = branch_repo("branch-file-diff");
    let tip = git(&dir, &["rev-parse", "b"]);
    let diff = branch_file_diff(&dir, "b", "b.txt", None).unwrap();
    assert_eq!(diff["base"], "main");
    assert_eq!(
        diff["baseCommit"],
        git(&dir, &["merge-base", "main", "b"]).as_str()
    );
    assert_ne!(
        diff["baseCommit"],
        git(&dir, &["rev-parse", "main"]).as_str()
    );
    assert_eq!(diff["head"], tip.as_str());
    assert_eq!(diff["file"]["status"], "added");
    assert_eq!(
        diff["file"]["lines"][1],
        serde_json::json!({ "kind": "add", "text": "+b", "new": 1 })
    );
    // m.txt changed on main after the branch left it, so the branch did not change it.
    assert_eq!(
        branch_file_diff(&dir, "b", "m.txt", None).unwrap()["file"],
        Value::Null
    );
}

#[test]
fn branch_file_diff_shows_a_rename_with_its_old_path() {
    let dir = branch_repo("branch-file-diff-rename");
    git(&dir, &["checkout", "-q", "b"]);
    git(&dir, &["mv", "a.txt", "z.txt"]);
    git(&dir, &["commit", "-qm", "mv"]);
    let file = &branch_file_diff(&dir, "b", "z.txt", Some("a.txt")).unwrap()["file"];
    assert_eq!(
        (file["status"].as_str(), file["from"].as_str()),
        (Some("renamed"), Some("a.txt"))
    );
    assert_eq!(
        branch_file_diff(&dir, "b", "../z.txt", None).unwrap_err(),
        "Not a file in this repository."
    );
    assert_eq!(
        branch_file_diff(&dir, "b", "z.txt", Some("/a.txt")).unwrap_err(),
        "Not a file in this repository."
    );
}
