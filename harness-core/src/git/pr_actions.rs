//! Updating, approving, reviewing and merging a pull request.

use super::*;

/// Everyone who has reviewed the pull request, with their latest review's state (APPROVED, CHANGES_REQUESTED, COMMENTED or
/// DISMISSED), then everyone asked to review who has not, with a null state: `[{login, name, state}]`; a team has only a name.
/// One GraphQL call, about 0.5 s: `gh pr view` gives reviewers' logins but not their names.
pub(super) fn reviewers(cwd: &Path, n: &str) -> Result<Value, String> {
    const QUERY: &str = "query=query($owner: String!, $repo: String!, $n: Int!) { repository(owner: $owner, name: $repo) { pullRequest(number: $n) { \
        latestReviews(first: 100) { nodes { state author { login ... on User { name } } } } \
        reviewRequests(first: 100) { nodes { requestedReviewer { ... on User { login name } ... on Bot { login } ... on Mannequin { login } ... on Team { name } } } } } } }";
    let out = run(
        "gh",
        cwd,
        &[
            "api",
            "graphql",
            "-F",
            "owner={owner}",
            "-F",
            "repo={repo}",
            "-F",
            &format!("n={n}"),
            "-f",
            QUERY,
        ],
    )?;
    let data: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    let pr = &data["data"]["repository"]["pullRequest"];
    let nodes = |k: &str| pr[k]["nodes"].as_array().cloned().unwrap_or_default();
    let person = |p: &Value, state: &Value| serde_json::json!({ "login": p["login"], "name": p["name"], "state": state });
    let mut people: Vec<Value> = nodes("latestReviews")
        .iter()
        .map(|r| person(&r["author"], &r["state"]))
        .collect();
    for r in nodes("reviewRequests") {
        let p = &r["requestedReviewer"];
        // Asked again after reviewing: listed once, with the review. A team has no login, so it is never a duplicate.
        if p["login"].is_null() || !people.iter().any(|q| q["login"] == p["login"]) {
            people.push(person(p, &Value::Null));
        }
    }
    Ok(people.into())
}

/// Merges the base branch into the pull request's branch on GitHub, for a base branch whose rules
/// require pull requests to be up to date before they merge.
pub fn update_pull_request_branch(cwd: &Path, number: u32) -> Result<(), String> {
    let _forget = Forget(cwd);
    run("gh", cwd, &["pr", "update-branch", &number.to_string()]).map(|_| ())
}

/// `update_pull_request_branch`, then asks GitHub to squash-merge it with auto-merge, which merges at once if nothing is pending
/// and otherwise when the requirements are met, so the merge happens even if the app is closed.
/// `head` is the head commit the view showed. Returns "merged" with the clean-up note (see
/// `merge_pull_request`) and conflicts, "scheduled" if GitHub will merge it later, or "wait" if the repository
/// does not allow auto-merge, so the view starts `wait_to_merge`.
pub fn update_and_merge(cwd: &Path, number: u32, head: &str) -> Result<Value, String> {
    let n = number.to_string();
    update_pull_request_branch(cwd, number)?;
    let _forget = Forget(cwd);
    let not_scheduled =
        |e: String| format!("The branch was updated but the merge was not scheduled: {e}");
    // GitHub may take a moment to show the commit the update made.
    let mut new_head = String::new();
    for _ in 0..10 {
        new_head = run(
            "gh",
            cwd,
            &[
                "pr",
                "view",
                &n,
                "--json",
                "headRefOid",
                "--jq",
                ".headRefOid",
            ],
        )
        .map_err(not_scheduled)?
        .trim()
        .to_string();
        if new_head != head {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    if new_head == head {
        return Err(not_scheduled(
            "GitHub still shows the old head commit.".into(),
        ));
    }
    if let Err(e) = run(
        "gh",
        cwd,
        &[
            "pr",
            "merge",
            &n,
            "--squash",
            "--auto",
            "--match-head-commit",
            &new_head,
        ],
    ) {
        // GraphQL: "Auto merge is not allowed for this repository".
        let l = e.to_lowercase();
        return if l.contains("auto") && l.contains("not allowed") {
            Ok(serde_json::json!({ "state": "wait" }))
        } else {
            Err(not_scheduled(e))
        };
    }
    let pr = run(
        "gh",
        cwd,
        &[
            "pr",
            "view",
            &n,
            "--json",
            "state,headRefName,baseRefName,isCrossRepository",
        ],
    )
    .ok()
    .and_then(|out| serde_json::from_str::<Value>(&out).ok());
    Ok(match pr {
        Some(pr) if pr["state"] == "MERGED" => {
            note_merged(cwd, number);
            let (note, conflicts) = clean_up_pull_request(cwd, number, &pr, &new_head);
            serde_json::json!({ "state": "merged", "note": note, "conflicts": conflicts })
        }
        // Not merged yet (or unknown): the pull request list tidies up once GitHub has merged it.
        _ => serde_json::json!({ "state": "scheduled" }),
    })
}

/// Marks a draft pull request as ready for review.
pub fn ready_pull_request(cwd: &Path, number: u32) -> Result<(), String> {
    let _forget = Forget(cwd);
    run("gh", cwd, &["pr", "ready", &number.to_string()]).map(|_| ())
}

/// Turns on GitHub's auto-merge, squashing: GitHub merges the pull request once its checks pass and the base branch's
/// other requirements are met. `head` is the commit whose diff was shown; GitHub refuses if the branch has moved past it.
pub fn enable_auto_merge(cwd: &Path, number: u32, head: &str) -> Result<(), String> {
    check_head(head)?;
    let _forget = Forget(cwd);
    run(
        "gh",
        cwd,
        &[
            "pr",
            "merge",
            &number.to_string(),
            "--squash",
            "--auto",
            "--match-head-commit",
            head,
        ],
    )
    .map(|_| ())
    .map_err(moved)
}

/// Refuses anything but a full commit hash, before `gh` sees it.
pub(super) fn check_head(head: &str) -> Result<(), String> {
    if !matches!(head.len(), 40 | 64) || !head.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid head commit.".into());
    }
    Ok(())
}

/// GitHub's refusal of a merge whose `--match-head-commit` is no longer the branch's tip, in plain words.
pub(super) fn moved(e: String) -> String {
    if e.contains("Head branch was modified") {
        "The branch has new commits. Review the updated changes, then merge again.".to_string()
    } else {
        e
    }
}

/// Turns off GitHub's auto-merge for the pull request.
pub fn disable_auto_merge(cwd: &Path, number: u32) -> Result<(), String> {
    let _forget = Forget(cwd);
    run(
        "gh",
        cwd,
        &["pr", "merge", &number.to_string(), "--disable-auto"],
    )
    .map(|_| ())
}

/// Approves the pull request on GitHub with the body "LGTM".
pub fn approve_pull_request(cwd: &Path, number: u32) -> Result<(), String> {
    let _forget = Forget(cwd);
    run(
        "gh",
        cwd,
        &[
            "pr",
            "review",
            &number.to_string(),
            "--approve",
            "--body",
            "LGTM",
        ],
    )
    .map(|_| ())
}

/// Numbers of the open pull requests the `gh` user has commented on, in the conversation or in a submitted review.
/// One GraphQL search (1 point of the 5,000 an hour; not the REST search API's 30 a minute), about 1 s,
/// shared by every caller for a minute.
pub fn commented_pull_requests(cwd: &Path) -> Result<Vec<u64>, String> {
    let numbers = cached(cwd, "commented", Duration::from_secs(60), || {
        let out = run(
            "gh",
            cwd,
            &[
                "pr",
                "list",
                "--state",
                "open",
                "--search",
                "commenter:@me",
                "--limit",
                "200",
                "--json",
                "number",
                "--jq",
                "[.[].number]",
            ],
        )?;
        serde_json::from_str(&out).map_err(|e| e.to_string())
    })?;
    serde_json::from_value(numbers).map_err(|e| e.to_string())
}

/// The login `gh` is signed in as, looked up once per app run (again after a failure).
/// shortcut: signing in as another user with `gh auth` takes effect after an app restart.
pub(super) fn viewer(cwd: &Path) -> Result<String, String> {
    static LOGIN: OnceLock<String> = OnceLock::new();
    if let Some(me) = LOGIN.get() {
        return Ok(me.clone());
    }
    let me = run("gh", cwd, &["api", "user", "--jq", ".login"])?
        .trim()
        .to_string();
    Ok(LOGIN.get_or_init(|| me).clone())
}

/// Adds the `gh` user as a reviewer of the pull request, then approves it with the body "LGTM".
/// `gh pr edit --add-reviewer` takes no "@me", so the login is looked up first.
pub fn add_reviewer_and_approve(cwd: &Path, number: u32) -> Result<(), String> {
    add_reviewer(cwd, &number.to_string(), &viewer(cwd)?)?;
    approve_pull_request(cwd, number)
}

pub(super) fn add_reviewer(cwd: &Path, n: &str, login: &str) -> Result<(), String> {
    run("gh", cwd, &["pr", "edit", n, "--add-reviewer", login]).map(|_| ())
}

/// Adds the `gh` user as a reviewer of the pull request unless they wrote it (GitHub refuses that)
/// or have already reviewed it or been asked to. Returns why it failed, empty if it did not.
pub(super) fn add_me_as_reviewer(cwd: &Path, n: &str) -> String {
    let added = viewer(cwd).and_then(|me| {
        let out = run(
            "gh",
            cwd,
            &[
                "pr",
                "view",
                n,
                "--json",
                "author,reviewRequests,latestReviews",
            ],
        )?;
        let pr: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
        let logins = |k: &str, login: fn(&Value) -> &Value| {
            pr[k]
                .as_array()
                .into_iter()
                .flatten()
                .any(|v| login(v).as_str() == Some(me.as_str()))
        };
        if pr["author"]["login"] == me.as_str()
            || logins("reviewRequests", |v| &v["login"])
            || logins("latestReviews", |v| &v["author"]["login"])
        {
            return Ok(());
        }
        add_reviewer(cwd, n, &me)
    });
    match added {
        Ok(()) => String::new(),
        Err(e) => {
            format!(
                "You were not added as a reviewer: {}",
                e.trim_end_matches('.')
            ) + "."
        }
    }
}

/// Adds the `gh` user as a reviewer (see `add_me_as_reviewer`), squash-merges the pull request on
/// GitHub, then tidies the local repository (see `clean_up`) and updates the other open pull requests (see
/// `update_open`). Returns `reviewer`, why the user was not added, `note`, whatever clean-up was left undone, each
/// empty if none, and `conflicts`, the open pull requests that conflict with the base branch. `head` is the commit whose
/// diff was shown; GitHub refuses the merge if the branch has moved past it.
///
/// Not `gh pr merge --delete-branch`: it deletes the local branch with `git branch -D` even when that
/// branch has commits the pull request lacks.
pub fn merge_pull_request(cwd: &Path, number: u32, head: &str) -> Result<Value, String> {
    check_head(head)?;
    let n = number.to_string();
    let _forget = Forget(cwd);
    // A failure here does not stop the merge; it is reported beside it.
    let reviewer = add_me_as_reviewer(cwd, &n);
    run(
        "gh",
        cwd,
        &["pr", "merge", &n, "--squash", "--match-head-commit", head],
    )
    .map_err(moved)?;
    note_merged(cwd, number);
    // The merge is done; from here on a failure only adds to the note.
    let pr = run(
        "gh",
        cwd,
        &[
            "pr",
            "view",
            &n,
            "--json",
            "headRefName,baseRefName,isCrossRepository",
        ],
    )
    .ok()
    .and_then(|out| serde_json::from_str::<Value>(&out).ok());
    let (note, conflicts) = match pr {
        Some(pr) => clean_up_pull_request(cwd, number, &pr, head),
        None => (
            "The branch was not cleaned up: GitHub did not say which branch it was.".into(),
            Vec::new(),
        ),
    };
    Ok(serde_json::json!({ "reviewer": reviewer, "note": note, "conflicts": conflicts }))
}
