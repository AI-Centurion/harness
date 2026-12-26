//! Merging a pull request when it is ready, and recording its checks run.

use super::*;

/// For each item whose pull request conflicted, the head commit and whether its worker had finished when that was last
/// passed on, so the polls that follow neither tell the same worker again nor add an item after one that failed.
static CONFLICTS_SEEN: LazyLock<Mutex<HashMap<i64, (String, bool)>>> = LazyLock::new(Default::default);

/// Merges open pull request `number` in `folder`, as `gh` gives it in `pr`, once its checks pass (or it has none), it is
/// no draft, its item's worker has `finished` and it is not `held` back, by a question for the user (`note_waiting_for_answer`)
/// or missing screenshots (`lacks_screenshots`); a conflict goes to the front of the queue instead (`add_finishing` adds one item per pull
/// request), once for each head commit and again when the worker of `item` closed without a push.
pub(super) fn merge_when_ready(app: &AppHandle, folder: &str, item: i64, number: i64, pr: &Value, finished: bool, held: bool) -> Result<(), String> {
    let s = |k: &str| pr[k].as_str().unwrap_or_default();
    if pr["mergeable"] == "CONFLICTING" {
        let seen = (s("headRefOid").to_string(), finished);
        if CONFLICTS_SEEN.lock().unwrap_or_else(|e| e.into_inner()).get(&item) != Some(&seen) {
            add_finishing(app, conflict_of(folder, number, pr))?;
            CONFLICTS_SEEN.lock().unwrap_or_else(|e| e.into_inner()).insert(item, seen);
        }
    } else if finished && !held && pr["isDraft"] != true && matches!(pr_checks(pr)["state"].as_str(), Some("passed" | "none")) {
        merge_ready_pr(app, folder, number, s("headRefOid"));
    }
    Ok(())
}

/// Merges pull request `number` in `folder` at `head`, as the Merge button does: its saved view goes, and the open
/// pull requests the merge leaves conflicting each get a conflict item. A failure is logged; the next poll tries again.
pub(super) fn merge_ready_pr(app: &AppHandle, folder: &str, number: i64, head: &str) {
    let merged = match crate::git::merge_pull_request(Path::new(folder), number as u32, head, &agent_project_marker(&app.state::<Db>(), folder)) {
        Ok(r) => r,
        Err(e) => return eprintln!("queue: pull request #{number}: could not merge: {e}"),
    };
    if let Err(e) = with_db(&app.state::<Db>(), |c| db::delete_pr_view(c, folder, number)) {
        eprintln!("queue: pull request #{number}: could not delete its saved view: {e}");
    }
    if let Some(note) = merged["note"].as_str().filter(|n| !n.is_empty()) {
        eprintln!("queue: pull request #{number} merged: {note}");
    }
    for c in merged["conflicts"].as_array().into_iter().flatten() {
        let Some(n) = c["number"].as_i64() else { continue };
        if let Err(e) = add_finishing(app, conflict_of(folder, n, c)) {
            eprintln!("queue: pull request #{n}: could not queue its conflict: {e}");
        }
    }
}

/// Records, once per head commit, the GitHub check runs on `head` of item `id`'s pull request in `folder`.
pub(super) fn record_checks_run(app: &AppHandle, folder: &str, id: i64, head: &str) -> Result<(), String> {
    let db = app.state::<Db>();
    if head.is_empty() || with_db(&db, |c| db::has_checks_run(c, id, head))? {
        return Ok(());
    }
    // `gh api`, not `gh pr checks`, which exits non-zero when a check failed.
    let api = format!("repos/{{owner}}/{{repo}}/commits/{head}/check-runs?per_page=100");
    let out = crate::git::run("gh", Path::new(folder), &["api", &api, "--jq", ".check_runs"])?;
    let runs: Vec<Value> = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    if let Some(run) = checks_run(head, &runs) {
        with_db(&db, |c| db::add_event(c, id, "checks_run", Some(&run.to_string())))?;
    }
    Ok(())
}

/// A head commit's check runs as one `{head, started, finished, passed}`: the first start, the last finish, and
/// whether every run passed. None while any run is unfinished, or with none.
pub(super) fn checks_run(head: &str, runs: &[Value]) -> Option<Value> {
    let times = |k: &str| runs.iter().map(|r| r[k].as_str()).collect::<Option<Vec<_>>>();
    let (started, finished) = (times("started_at")?, times("completed_at")?);
    let passed = runs.iter().all(|r| matches!(r["conclusion"].as_str(), Some("success" | "neutral" | "skipped")));
    Some(serde_json::json!({ "head": head, "started": started.iter().min()?, "finished": finished.iter().max()?, "passed": passed }))
}
