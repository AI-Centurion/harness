//! The open pull requests of a repository, cached and fetched from GitHub.

use super::*;

/// Open pull requests as `gh` returns them (number, title, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, mergeStateStatus), with `checks` in
/// place of gh's statusCheckRollup, `reviewer`: whether the `gh` user is asked to review it or has reviewed it,
/// `mine`: whether they wrote it, `involved`: either (both about the `gh` login only: a Harness agent that pushes as a bot account opens pull requests that are neither; src-tauri marks those `agentProject`), `awaitingReview`: whether a review is still asked of someone but them, `openQuestion`: whether its description asks the user something still open (`has_open_question`), `lacksScreenshots`: whether it changes the interface and shows no picture of it (`pr_lacks_screenshots`; src-tauri clears it in projects not in Production), and `dependabot`: whether Dependabot opened it (all false if the login can't be read), and `mergeBlock` as `merge_block_value` gives it.
/// At most 30 s old; see `pull_requests_within`.
pub fn pull_requests(cwd: &Path) -> Result<Value, String> {
    pull_requests_within(cwd, Duration::from_secs(30))
}

/// `pull_requests`, answered without a call if the repository's last answer is younger than `max_age`.
/// Every caller (the Mac window, the phone page, a loop on the Mac) and every folder of the repository
/// share that answer. A call costs 1 of GitHub's 5,000 GraphQL points an hour per page of 25 open pull requests (`PAGE_SIZE`),
/// plus 1 for the merged list and 1 for each further 100 checks of a pull request.
pub fn pull_requests_within(cwd: &Path, max_age: Duration) -> Result<Value, String> {
    let all = cached_pull_requests(cwd, max_age)?;
    Ok(all.as_array().map_or(all.clone(), |a| a.iter().filter(|p| p["state"] != "MERGED").cloned().collect()))
}

/// `pull_requests`, followed by the pull requests merged into the branch of one still open (`state` MERGED), for
/// the page's list, which nests them under it. Those have `checks` state none and `reviewer` false.
pub fn pull_requests_with_merged(cwd: &Path) -> Result<Value, String> {
    cached_pull_requests(cwd, Duration::from_secs(30))
}

/// The repository's cached pull request list (see `cached`), less those this app merged (see `MERGED_HERE`).
pub(super) fn cached_pull_requests(cwd: &Path, max_age: Duration) -> Result<Value, String> {
    let all = cached(cwd, "prs", max_age, || fetch_pull_requests(cwd))?;
    let mut merged = MERGED_HERE.lock().unwrap_or_else(|e| e.into_inner());
    if merged.is_empty() {
        return Ok(all);
    }
    let repo = repo_key(cwd);
    let Some(numbers) = merged.get_mut(&repo) else { return Ok(all) };
    let kept = leave_out_merged(numbers, all);
    if numbers.is_empty() {
        merged.remove(&repo);
    }
    Ok(kept)
}

/// The pull requests this app merged, by repository (`repo_key`). GitHub's list can still show one as open for a
/// moment after the merge, and an answer fetched then would bring it back for as long as it is cached: the 30 s
/// polls and the sweep's 5 minutes. Each is left out of every answer until GitHub's list leaves it out too.
pub(super) static MERGED_HERE: LazyLock<Mutex<HashMap<String, HashSet<u64>>>> = LazyLock::new(Mutex::default);

/// Records that this app merged pull request `number` in the repository at `cwd`, so the cached lists drop it at once.
pub(super) fn note_merged(cwd: &Path, number: u32) {
    MERGED_HERE.lock().unwrap_or_else(|e| e.into_inner()).entry(repo_key(cwd)).or_default().insert(number.into());
}

/// `list` without the open entries numbered in `merged`. A number `list` has no open entry for is done: GitHub has caught
/// up, so it leaves `merged`. An entry marked MERGED (merged into an open one's branch) stays.
pub(super) fn leave_out_merged(merged: &mut HashSet<u64>, list: Value) -> Value {
    let Value::Array(list) = list else { return list };
    let open_number = |p: &Value| p["number"].as_u64().filter(|_| p["state"] != "MERGED");
    merged.retain(|n| list.iter().any(|p| open_number(p) == Some(*n)));
    list.into_iter().filter(|p| !open_number(p).is_some_and(|n| merged.contains(&n))).collect()
}

/// Those of the merged pull requests `merged` whose base branch is the head branch of one of the open pull requests `open`.
pub(super) fn merged_into_open(open: &[Value], merged: Vec<Value>) -> Vec<Value> {
    merged.into_iter().filter(|m| open.iter().any(|o| o["headRefName"] == m["baseRefName"])).collect()
}

/// Whether the review requests `requests` (gh's `reviewRequests`) hold anyone but the user `me`. A team has no login and counts.
/// GitHub drops a reviewer from the requests once they review (approve, request changes or comment).
pub(super) fn awaiting_review(requests: &Value, me: Option<&str>) -> bool {
    requests.as_array().is_some_and(|a| a.iter().any(|r| me.is_none() || r["login"].as_str() != me))
}

/// One plain sentence for GitHub refusing a pull request query as too large, which happens only when even a page of
/// one pull request is too large; other errors stay as they are.
pub(super) fn plain_list_error(error: String) -> String {
    if error.contains("Resource limits for this query exceeded") {
        "GitHub could not load the pull requests: one of them is too large to ask for.".to_string()
    } else {
        error
    }
}

pub(super) fn fetch_pull_requests(cwd: &Path) -> Result<Value, String> {
    // Every open pull request, a page of `PAGE_SIZE` at a time (a page of 25 takes about 1 to 6 s).
    let mut prs = open_pull_requests(cwd)?;
    let me = viewer(cwd).ok();
    let is_me = |v: &Value| me.is_some() && v["login"].as_str() == me.as_deref();
    for pr in &mut prs {
        pr["lacksScreenshots"] = pr_lacks_screenshots(cwd, pr).into();
        let mut take = |k: &str| pr.as_object_mut().and_then(|o| o.remove(k)).unwrap_or(Value::Null);
        let (rollup, author, requests, reviews, files, review) = (take("statusCheckRollup"), take("author"), take("reviewRequests"), take("latestReviews"), take("files"), take("reviewDecision"));
        take("changedFiles");
        // The description is read only for its open question (true when it cannot be read) and its pictures: the cached list and the phone page do not carry it.
        let description = take("body");
        // shortcut: a review requested from a team I am on does not count (a team has no login, and its
        // members cost an API call per team); look them up if that hides pull requests I should see.
        let reviewer = requests.as_array().is_some_and(|a| a.iter().any(is_me))
            || reviews.as_array().is_some_and(|a| a.iter().any(|r| is_me(&r["author"])));
        pr["reviewer"] = reviewer.into();
        pr["awaitingReview"] = awaiting_review(&requests, me.as_deref()).into();
        pr["mine"] = is_me(&author).into();
        pr["dependabot"] = (author["login"] == "app/dependabot").into();
        pr["involved"] = (reviewer || is_me(&author)).into();
        pr["openQuestion"] = description.as_str().is_none_or(has_open_question).into();
        pr["checks"] = checks(rollup.as_array().map_or(&[], |v| v), &pr["headRefOid"]);
        // Paths only: the cached answer and the phone page do not need additions and deletions.
        // shortcut: gh gives at most 100 files per pull request, so a file past those is not seen as shared; read
        // the rest with `gh pr view --json files` if big pull requests get grouped wrongly.
        pr["files"] = files.as_array().map_or(vec![], |a| a.iter().filter_map(|f| f["path"].as_str()).collect::<Vec<_>>()).into();
        let paths = files.as_array().into_iter().flatten().filter_map(|f| f["path"].as_str());
        pr["mergeBlock"] = merge_block_value(cwd, pr, review.as_str().unwrap_or_default(), rollup.as_array().map_or(&[], |v| v), paths);
    }
    if !prs.is_empty() {
        // shortcut: only the 100 latest merges are searched; a sub pull request merged before those drops out of the list.
        // A failure leaves the open list as it is.
        let merged = run("gh", cwd, &["pr", "list", "--state", "merged", "--limit", "100", "--json", "number,title,headRefName,headRefOid,baseRefName,url,state,author"])
            .ok()
            .and_then(|out| serde_json::from_str::<Vec<Value>>(&out).ok())
            .unwrap_or_default();
        let merged = merged_into_open(&prs, merged);
        // A pull request that merged between the two requests is in both answers: keep only its merged entry.
        // This comes after `merged_into_open`, which matches against the open entries' head branches.
        prs.retain(|open| !merged.iter().any(|m| m["number"] == open["number"]));
        for mut pr in merged {
            let author = pr.as_object_mut().and_then(|o| o.remove("author")).unwrap_or(Value::Null);
            pr["reviewer"] = false.into();
            pr["awaitingReview"] = false.into();
            pr["mine"] = is_me(&author).into();
            pr["dependabot"] = (author["login"] == "app/dependabot").into();
            pr["involved"] = is_me(&author).into();
            pr["checks"] = serde_json::json!({ "state": "none", "failing": [], "running": [] });
            prs.push(pr);
        }
    }
    Ok(Value::Array(prs))
}

/// When each head commit (`headRefOid`) was first read; see `NOT_YET_REPORTED`.
pub(super) static FIRST_SEEN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// How long after a commit is first read no checks still means "not reported yet": GitHub attaches a pushed
/// commit's check runs a few seconds after the push, and until then they would read as none, which counts as ready.
/// shortcut: in a repository without checks a new commit spins this long first; ask GitHub whether the repository
/// runs checks on pull requests if that delay bothers.
pub(super) const NOT_YET_REPORTED: Duration = Duration::from_secs(120);
