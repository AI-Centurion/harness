use super::*;

#[test]
fn diff_too_large_knows_githubs_refusal_of_a_large_diff() {
    assert!(super::diff_too_large("gh: Sorry, the diff exceeded the maximum number of files (300). (HTTP 406)"));
    assert!(super::diff_too_large("HTTP 406: Not Acceptable"));
    assert!(super::diff_too_large("Sorry, the diff exceeded the maximum number of lines (20000)"));
    assert!(!super::diff_too_large("HTTP 404: Not Found"));
}

#[test]
fn listed_files_read_githubs_list_as_a_diff() {
    let entries = [
        serde_json::json!({ "filename": "a.rs", "status": "modified", "additions": 1, "deletions": 1, "patch": "@@ -1 +1 @@\n-p\n+q" }),
        serde_json::json!({ "filename": "new.rs", "status": "added", "additions": 1, "deletions": 0, "patch": "@@ -0,0 +1 @@\n+n" }),
        serde_json::json!({ "filename": "old.rs", "status": "removed", "additions": 0, "deletions": 1, "patch": "@@ -1 +0,0 @@\n-o" }),
        serde_json::json!({ "filename": "is.rs", "previous_filename": "was.rs", "status": "renamed", "additions": 0, "deletions": 0 }),
        serde_json::json!({ "filename": "big.rs", "status": "modified", "additions": 9000, "deletions": 1000 }),
        serde_json::json!({ "filename": "logo.png", "status": "added", "additions": 0, "deletions": 0 }),
    ];
    let files = super::listed_files(&entries, super::CAPPED);
    let shown: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.from.as_str(), f.status, f.binary, f.add, f.del, f.lines.len(), f.left)).collect();
    assert_eq!(
        shown,
        [
            ("a.rs", "a.rs", "", false, 1, 1, 3, 0),
            ("new.rs", "new.rs", "added", false, 1, 0, 2, 0),
            ("old.rs", "old.rs", "deleted", false, 0, 1, 2, 0),
            ("is.rs", "was.rs", "renamed", false, 0, 0, 0, 0),
            ("big.rs", "big.rs", "", false, 9000, 1000, 0, 10000),
            ("logo.png", "logo.png", "added", true, 0, 0, 0, 0),
        ]
    );
    assert_eq!(files[0].lines[2], line("add", "+q", None, Some(1)));
}

#[test]
fn listed_files_draw_within_the_caps_they_are_given() {
    let patch = format!("@@ -1 +1,600 @@\n{}", "+x\n".repeat(600));
    let entries = [serde_json::json!({ "filename": "f", "status": "modified", "additions": 600, "deletions": 0, "patch": patch })];
    assert_eq!(super::listed_files(&entries, super::CAPPED)[0].left, 101);
    assert_eq!(super::listed_files(&entries, super::WHOLE)[0].left, 0);
}

/// A repository whose fake `gh` runs `script` (shell, with `gh`'s arguments in `$*`) for every call but a deletion.
pub(super) fn gh_repo(name: &str, script: &str) -> PathBuf {
    fake_gh_on_path();
    let dir = branch_repo(name);
    std::fs::write(dir.join(".git/gh-ref"), script).unwrap();
    dir
}

/// `n` added lines of a file `f` in a unified diff.
fn long_diff(n: usize) -> String {
    format!("diff --git a/f b/f\n@@ -0,0 +1,{n} @@\n{}", "+x\n".repeat(n))
}

#[test]
fn pull_request_file_diff_gives_every_line_of_one_file() {
    let diff = format!("diff --git a/a b/a\n@@ -1 +1 @@\n-p\n+q\n{}", long_diff(600));
    let dir = gh_repo("pr-file-diff", &format!("cat <<'END'\n{diff}END\n"));
    let file = &super::pull_request_file_diff(&dir, 5, "f").unwrap()["file"];
    assert_eq!((file["lines"].as_array().unwrap().len(), &file["left"]), (601, &Value::from(0)));
    assert_eq!(super::pull_request_file_diff(&dir, 5, "none").unwrap()["file"], Value::Null);
    assert_eq!(gh_calls(&dir)[0], "api -H Accept: application/vnd.github.diff repos/{owner}/{repo}/pulls/5");
}

#[test]
fn pull_request_file_diff_passes_on_any_other_failure() {
    let dir = gh_repo("pr-file-diff-fails", "echo 'HTTP 404: Not Found' >&2; exit 1\n");
    assert_eq!(super::pull_request_file_diff(&dir, 5, "f").unwrap_err(), "HTTP 404: Not Found");
}

/// A fake `gh` refusing the pull request's diff for its size, listing `files` (JSON lines) and answering `refs` for
/// the pull request's base and head.
fn too_large(files: &str, refs: &str) -> String {
    format!(
        "case \"$*\" in\n*vnd.github.diff*) echo 'Sorry, the diff exceeded the maximum number of files (300). (HTTP 406)' >&2; exit 1 ;;\n\
*pulls/5/files*) cat <<'END'\n{files}\nEND\n;;\n*pulls/5*) echo '{refs}' ;;\nesac\n"
    )
}

#[test]
fn pull_request_file_diff_takes_the_patch_from_the_file_list_of_a_diff_too_large() {
    let patch = format!("@@ -0,0 +1,600 @@{}", "\\n+x".repeat(600));
    let files = format!(r#"{{"filename":"f","status":"added","additions":600,"deletions":0,"patch":"{patch}"}}"#);
    let dir = gh_repo("pr-file-diff-listed", &too_large(&files, ""));
    let file = &super::pull_request_file_diff(&dir, 5, "f").unwrap()["file"];
    assert_eq!((file["status"].as_str(), file["lines"].as_array().unwrap().len()), (Some("added"), 601));
    assert_eq!(super::pull_request_file_diff(&dir, 5, "none").unwrap()["file"], Value::Null);
}

#[test]
fn pull_request_file_diff_reads_a_file_github_sends_no_patch_for_from_the_repository() {
    let entry = r#"{"filename":"b.txt","status":"added","additions":1,"deletions":0}"#;
    let dir = gh_repo("pr-file-diff-local", "");
    let (base, head) = (git(&dir, &["rev-parse", "main"]), git(&dir, &["rev-parse", "b"]));
    std::fs::write(dir.join(".git/gh-ref"), too_large(entry, &format!("{base}...{head}"))).unwrap();
    let file = &super::pull_request_file_diff(&dir, 5, "b.txt").unwrap()["file"];
    assert_eq!(file["lines"][1], serde_json::json!({ "kind": "add", "text": "+b", "new": 1 }));
    // A file with nothing to draw needs no lines from the repository.
    let png = r#"{"filename":"logo.png","status":"added","additions":0,"deletions":0}"#;
    std::fs::write(dir.join(".git/gh-ref"), too_large(png, "")).unwrap();
    assert_eq!(super::pull_request_file_diff(&dir, 5, "logo.png").unwrap()["file"]["binary"], true);
}

#[test]
fn pull_request_file_diff_says_when_the_repository_lacks_the_commits() {
    let entry = r#"{"filename":"b.txt","status":"added","additions":1,"deletions":0}"#;
    let dir = gh_repo("pr-file-diff-missing", &too_large(entry, &format!("{0}...{0}", "ab".repeat(20))));
    assert!(super::pull_request_file_diff(&dir, 5, "b.txt").unwrap_err().starts_with("GitHub does not send the diff of a file this large"));
    std::fs::write(dir.join(".git/gh-ref"), too_large(entry, "--output=x")).unwrap();
    assert_eq!(super::pull_request_file_diff(&dir, 5, "b.txt").unwrap_err(), "GitHub gave an odd base and head: --output=x");
}

#[test]
fn pull_request_diff_lists_the_files_of_a_diff_too_large() {
    let files = r#"{"filename":"a.rs","status":"modified","additions":1,"deletions":0,"patch":"@@ -1 +1,2 @@\n a\n+b"}"#;
    let view = r#"{"number":5,"headRefOid":"abc","baseRefName":"main","headRefName":"b","author":{"login":"x"}}"#;
    let script = too_large(files, "").replace("case \"$*\" in\n", &format!("case \"$*\" in\n\"pr view\"*) echo '{view}' ;;\n"));
    let dir = gh_repo("pr-diff-too-large", &script);
    let pr = super::pull_request_diff(&dir, 5).unwrap();
    assert_eq!(pr["files"][0]["path"], "a.rs");
    assert_eq!(pr["files"][0]["lines"][2], serde_json::json!({ "kind": "add", "text": "+b", "new": 2 }));
    // Any other failure of the diff fails the view.
    let other = script.replace("Sorry, the diff exceeded the maximum number of files (300). (HTTP 406)", "HTTP 500: Server Error");
    std::fs::write(dir.join(".git/gh-ref"), other).unwrap();
    assert_eq!(super::pull_request_diff(&dir, 5).unwrap_err(), "HTTP 500: Server Error");
}

#[test]
fn the_http_status_is_read_from_both_ways_gh_writes_it() {
    assert_eq!(super::http_status("gh: Not Found (HTTP 404)"), Some(404));
    assert_eq!(super::http_status("HTTP 422: No commit found for SHA: x"), Some(422));
    assert_eq!(super::http_status("HTTP request refused (HTTP 403)"), Some(403));
    assert_eq!(super::http_status("error connecting to api.github.com"), None);
    assert_eq!(super::http_status("HTTP 4"), None);
}

/// A fake `gh` for `pull_request_diff` of #5: `view` for `gh pr view`, a running job 77 at step "Build", a job 78 with no
/// step, a job 79 that cannot be read, and `diff` as the pull request's diff.
fn viewed(view: &str, diff: &str) -> String {
    format!(
        "case \"$*\" in\n\"pr view\"*) echo '{view}' ;;\n*actions/jobs/77*) echo Build ;;\n*actions/jobs/78*) echo ;;\n*actions/jobs/79*) exit 1 ;;\n\
*vnd.github.diff*) printf '{diff}' ;;\nesac\n"
    )
}

#[test]
fn pull_request_diff_reads_the_diff_the_running_steps_and_the_missing_screenshots() {
    let job = |n: u32| format!(r#"{{"__typename":"CheckRun","name":"job{n}","status":"IN_PROGRESS","conclusion":"","detailsUrl":"https://github.com/o/r/actions/runs/1/job/{n}"}}"#);
    let view = |body: &str| format!(r#"{{"number":5,"body":"{body}","headRefOid":"abc","baseRefName":"main","headRefName":"b","state":"OPEN","mergeStateStatus":"CLEAN","author":{{"login":"x"}},"statusCheckRollup":[{},{},{}]}}"#, job(77), job(78), job(79));
    let ui = "diff --git a/src/App.tsx b/src/App.tsx\\n@@ -1 +1 @@\\n-a\\n+b\\n";
    let dir = gh_repo("pr-diff-runs", &viewed(&view("Text"), ui));
    let pr = super::pull_request_diff(&dir, 5).unwrap();
    let steps: Vec<_> = pr["checks"]["runs"].as_array().unwrap().iter().map(|r| r["step"].as_str().unwrap().to_string()).collect();
    assert_eq!(steps, ["Build", "job78", "job79"]);
    assert_eq!(pr["checks"]["state"], "pending");
    assert_eq!(pr["files"][0]["path"], "src/App.tsx");
    assert_eq!(pr["files"][0]["lines"].as_array().unwrap().len(), 3);
    assert_eq!(pr["lacksScreenshots"], true);
    assert_eq!(pr["mergeBlock"], Value::Null);
    assert!(pr.get("statusCheckRollup").is_none() && pr.get("reviewDecision").is_none());
    // A picture in the description shows the change; a change to no interface file needs none.
    std::fs::write(dir.join(".git/gh-ref"), viewed(&view("![after](https://example.com/after.png)"), ui)).unwrap();
    assert_eq!(super::pull_request_diff(&dir, 5).unwrap()["lacksScreenshots"], false);
    std::fs::write(dir.join(".git/gh-ref"), viewed(&view("Text"), &ui.replace("src/App.tsx", "src/lib.rs"))).unwrap();
    assert_eq!(super::pull_request_diff(&dir, 5).unwrap()["lacksScreenshots"], false);
}

#[test]
fn pull_request_diff_without_checks_or_a_body_needs_no_screenshots_of_no_interface_file() {
    let view = r#"{"number":5,"headRefOid":"none-yet","baseRefName":"main","headRefName":"b","state":"OPEN","author":{"login":"x"}}"#;
    let dir = gh_repo("pr-diff-bare", &viewed(view, "diff --git a/src/App.tsx b/src/App.tsx\\n@@ -1 +1 @@\\n-a\\n+b\\n"));
    let pr = super::pull_request_diff(&dir, 5).unwrap();
    assert_eq!(pr["checks"]["runs"], serde_json::json!([]));
    assert_eq!(pr["lacksScreenshots"], true);
    assert_eq!(super::pull_request_diff(&gh_repo("pr-diff-fails", "exit 1\n"), 5).unwrap_err(), "Failed.");
}

#[test]
fn pull_request_diff_says_whose_it_is_whether_review_is_asked_and_whether_auto_merge_is_allowed() {
    let dir = gh_repo("pr-diff-asks", "echo me\n");
    let me = super::viewer(&dir).unwrap();
    let script = |author: &str, requested: u32, allowed: &str| {
        let view = format!(r#"{{"number":5,"body":"","headRefOid":"abc","baseRefName":"main","headRefName":"b","state":"OPEN","author":{{"login":"{author}"}}}}"#);
        viewed(&view, "").replace("esac", &format!("*review-requested*) echo '[{{\"number\":{requested}}}]' ;;\n*autoMergeAllowed*) echo {allowed} ;;\nesac"))
    };
    std::fs::write(dir.join(".git/gh-ref"), script(&me, 5, "true")).unwrap();
    let pr = super::pull_request_diff(&dir, 5).unwrap();
    assert_eq!((&pr["mine"], &pr["reviewRequested"], &pr["autoMergeAllowed"]), (&Value::Bool(true), &Value::Bool(true), &Value::Bool(true)));
    // Both answers are kept for a while per repository, so another one asks again.
    let other = gh_repo("pr-diff-asks-other", &script(&format!("{me}-not"), 6, "false"));
    let pr = super::pull_request_diff(&other, 5).unwrap();
    assert_eq!((&pr["mine"], &pr["reviewRequested"], &pr["autoMergeAllowed"]), (&Value::Bool(false), &Value::Bool(false), &Value::Bool(false)));
    // A search that fails asks nothing of the user.
    let failing = gh_repo("pr-diff-asks-failing", &script(&me, 5, "true").replace("echo '[{\"number\":5}]'", "exit 1"));
    assert_eq!(super::pull_request_diff(&failing, 5).unwrap()["reviewRequested"], false);
}

#[test]
fn pull_request_status_gives_one_views_fields_and_checks_with_each_running_jobs_name_for_its_step() {
    let job = r#"{"__typename":"CheckRun","name":"build","status":"IN_PROGRESS","conclusion":"","detailsUrl":"https://github.com/o/r/actions/runs/1/job/77"}"#;
    let view = format!(r#"{{"number":5,"title":"T","headRefOid":"abc","state":"MERGED","statusCheckRollup":[{job}]}}"#);
    // A call for the running step would print "Build"; the status makes none.
    let dir = gh_repo("pr-status", &format!("case \"$*\" in\n\"pr view 5 --json number,title,\"*autoMergeRequest) echo '{view}' ;;\n*actions/jobs/77*) echo Build ;;\n*) exit 1 ;;\nesac\n"));
    let pr = super::pull_request_status(&dir, 5).unwrap();
    assert_eq!((&pr["number"], &pr["title"], &pr["state"]), (&Value::from(5), &Value::from("T"), &Value::from("MERGED")));
    assert_eq!(pr["checks"]["state"], "pending");
    assert_eq!(pr["checks"]["runs"][0]["step"], "build");
    assert!(pr.get("statusCheckRollup").is_none() && pr.get("files").is_none());
    assert_eq!(super::pull_request_status(&gh_repo("pr-status-fails", "exit 1\n"), 5).unwrap_err(), "Failed.");
    let odd = gh_repo("pr-status-odd", "echo not-json\n");
    assert!(super::pull_request_status(&odd, 5).unwrap_err().contains("expected"));
}

#[test]
fn pull_request_diff_lists_the_commits_with_the_base_merged_in_and_the_pull_requests_merged_in() {
    let view = r#"{"number":5,"body":"","headRefOid":"abc","baseRefName":"main","headRefName":"b","state":"OPEN","author":{"login":"x"}}"#;
    let commit = |sha: &str, message: &str, merged: &str| format!(r#"{{"oid":"{sha}","message":"{message}","date":"d","merged":{merged}}}"#);
    let commits = [commit("c1", "Add", "null"), commit("c2", "Merge main", r#""m1""#), commit("c3", "Merge part", r#""m2""#), commit("c4", "Merge other", r#""m3""#)].join("\\n");
    let pulls = r#"{"number":7,"title":"Part","url":"https://github.com/o/r/pull/7"}"#;
    let script = viewed(view, "").replace(
        "esac",
        &format!("*pulls/5/commits*) printf '{commits}\\n' ;;\n*compare/main...m1*) echo behind ;;\n*compare/main...*) echo ahead ;;\n*commits/m2/pulls*) echo '{pulls}' ;;\n*commits/m3/pulls*) exit 1 ;;\nesac"),
    );
    let pr = super::pull_request_diff(&gh_repo("pr-diff-commits", &script), 5).unwrap();
    let want = serde_json::json!([
        { "oid": "c1", "message": "Add", "date": "d", "fromBase": null, "pr": null },
        { "oid": "c2", "message": "Merge main", "date": "d", "fromBase": "main", "pr": null },
        { "oid": "c3", "message": "Merge part", "date": "d", "fromBase": null, "pr": { "number": 7, "title": "Part", "url": "https://github.com/o/r/pull/7" } },
        { "oid": "c4", "message": "Merge other", "date": "d", "fromBase": null, "pr": null },
    ]);
    assert_eq!(pr["commits"], want);
}
