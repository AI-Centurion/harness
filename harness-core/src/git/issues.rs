//! GitHub issues labelled `triage`: listing them, reading one, and the changes the issue pane and the queue make to them.

use super::*;

/// The label that puts an issue in the sidebar's GH Issues list.
pub const TRIAGE_LABEL: &str = "triage";
/// The label an issue gets once it is a Harness ticket, made in the repository if it has none.
pub const IN_PROGRESS_LABEL: &str = "in progress";
/// The `cached` kind of the issue lists.
const ISSUES: &str = "issues";

/// The open issues labelled `triage` of the repository at `cwd`: `[{number, title, url}]`. GitHub is asked at most
/// every 30 s per repository, as for the pull request list.
pub fn triage_issues(cwd: &Path) -> Result<Value, String> {
    cached(cwd, ISSUES, Duration::from_secs(30), || {
        let listed = gh_on_origin(
            cwd,
            &[
                "issue",
                "list",
                "--label",
                TRIAGE_LABEL,
                "--state",
                "open",
                "--json",
                "number,title,url",
            ],
        );
        let out = match listed {
            Err(e) if issues_disabled(&e) => return Ok(Value::Array(vec![])),
            other => other?,
        };
        serde_json::from_str(&out).map_err(|e| e.to_string())
    })
}

/// Runs `gh` with `args` on the repository `cwd`'s `origin` remote names. Named, not left to `gh`: in a clone of a
/// fork `gh` acts on the fork's parent, while the sidebar lists each folder's issues under its `origin`'s name. A
/// folder without `origin` leaves the choice to `gh`.
fn gh_on_origin(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let origin = run("git", cwd, &["remote", "get-url", "origin"]).ok();
    run("gh", cwd, &on_repo(args, origin.as_deref().map(str::trim)))
}

/// `args` with `--repo <repo>` after them when there is one. `gh` takes a remote's whole address as a repository.
pub(super) fn on_repo<'a>(args: &[&'a str], repo: Option<&'a str>) -> Vec<&'a str> {
    let mut all = args.to_vec();
    if let Some(repo) = repo.filter(|r| !r.is_empty()) {
        all.extend(["--repo", repo]);
    }
    all
}

/// Whether `gh`'s error says the repository has GitHub issues turned off, which is the same as having none.
pub(super) fn issues_disabled(err: &str) -> bool {
    err.contains("has disabled issues")
}

/// Issue `number` of the repository at `cwd` (see `shape_issue`).
pub fn issue_detail(cwd: &Path, number: u32) -> Result<Value, String> {
    read_issue(cwd, &number.to_string())
}

/// The issue at `url` (see `shape_issue`).
pub fn issue_at(url: &str) -> Result<Value, String> {
    read_issue(&std::env::temp_dir(), url)
}

/// `issue` is a number in the repository at `cwd`, or a URL.
fn read_issue(cwd: &Path, issue: &str) -> Result<Value, String> {
    let out = gh_on_origin(
        cwd,
        &[
            "issue",
            "view",
            issue,
            "--json",
            "number,title,url,body,labels,comments",
        ],
    )?;
    let raw: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    Ok(shape_issue(&raw))
}

/// `gh issue view`'s answer as the pane reads it: `{number, title, url, body, labels: [name], comments: [{author, body,
/// url}], text}`, where a comment's `url` ends `#issuecomment-<id>` and `text` is the whole issue as one message
/// (`issue_text`).
pub(super) fn shape_issue(raw: &Value) -> Value {
    let list = |k: &str| raw[k].as_array().cloned().unwrap_or_default();
    let labels: Vec<Value> = list("labels").iter().map(|l| l["name"].clone()).collect();
    let comments: Vec<Value> =
        list("comments").iter().map(|c| serde_json::json!({ "author": c["author"]["login"], "body": c["body"], "url": c["url"] })).collect();
    let mut issue = serde_json::json!({
        "number": raw["number"], "title": raw["title"], "url": raw["url"], "body": raw["body"], "labels": labels, "comments": comments,
    });
    issue["text"] = issue_text(&issue).into();
    issue
}

/// The issue as one message for a chat or a ticket: its title, link, labels, description, then each comment with its author.
pub fn issue_text(issue: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().trim().to_string();
    let labels: Vec<String> = issue["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .map(s)
        .collect();
    let mut text = format!(
        "GitHub issue #{}: {}\n{}\n",
        issue["number"],
        s(&issue["title"]),
        s(&issue["url"])
    );
    if !labels.is_empty() {
        text += &format!("Labels: {}\n", labels.join(", "));
    }
    text += &format!("\n{}\n", s(&issue["body"]));
    for c in issue["comments"].as_array().into_iter().flatten() {
        text += &format!("\nComment by {}:\n{}\n", s(&c["author"]), s(&c["body"]));
    }
    text
}

/// Marks issue `number` of the repository at `cwd` as taken on: swaps `triage` for `in progress` (making that label
/// when the repository has none) and posts `comment`. The issue list is asked again at its next poll.
pub fn take_on_issue(cwd: &Path, number: u32, comment: &str) -> Result<(), String> {
    let n = number.to_string();
    let relabel = || {
        gh_on_origin(
            cwd,
            &[
                "issue",
                "edit",
                &n,
                "--remove-label",
                TRIAGE_LABEL,
                "--add-label",
                IN_PROGRESS_LABEL,
            ],
        )
    };
    let relabelled = relabel().or_else(|e| {
        if !e.contains("not found") {
            return Err(e);
        }
        gh_on_origin(
            cwd,
            &[
                "label",
                "create",
                IN_PROGRESS_LABEL,
                "--description",
                "A Harness ticket is working on it",
            ],
        )?;
        relabel()
    });
    forget_kind(cwd, ISSUES);
    relabelled?;
    gh_on_origin(cwd, &["issue", "comment", &n, "--body", comment]).map(|_| ())
}

/// Closes `issue` (a number in the repository at `cwd`, or a URL) as not planned or completed, with `comment` if given.
pub fn close_issue(
    cwd: &Path,
    issue: &str,
    comment: Option<&str>,
    not_planned: bool,
) -> Result<(), String> {
    let mut args = vec![
        "issue",
        "close",
        issue,
        "--reason",
        if not_planned {
            "not planned"
        } else {
            "completed"
        },
    ];
    if let Some(c) = comment {
        args.extend(["--comment", c]);
    }
    let closed = gh_on_origin(cwd, &args).map(|_| ());
    forget_kind(cwd, ISSUES);
    closed
}

/// Replaces the description of the issue at `url` with `body`.
pub fn set_issue_body(url: &str, body: &str) -> Result<(), String> {
    run(
        "gh",
        &std::env::temp_dir(),
        &["issue", "edit", url, "--body", body],
    )
    .map(|_| ())
}
