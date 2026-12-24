//! What happens after a pull request merges: updating the others and cleaning up.

use super::*;

/// For a pull request merged anywhere (GitHub's website, `gh`, someone else): if `gh` says it is merged,
/// tidies the local repository as `merge_pull_request` does, with its last head commit as the merged
/// one. Returns `{note, conflicts}` as `merge_pull_request` does, or None if it is not merged
/// (a closed pull request keeps its branch). `mark_agent_projects` sets `agentProject` on a list of `cwd`'s pull
/// requests, as `update_open` needs.
pub fn clean_up_merged(cwd: &Path, number: u32, mark_agent_projects: &dyn Fn(&mut Value)) -> Result<Option<Value>, String> {
    let fields = "state,headRefOid,headRefName,baseRefName,isCrossRepository";
    let out = run("gh", cwd, &["pr", "view", &number.to_string(), "--json", fields])?;
    let pr: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    if pr["state"] != "MERGED" {
        return Ok(None);
    }
    let (note, conflicts) = clean_up_pull_request(cwd, number, &pr, pr["headRefOid"].as_str().unwrap_or(""), mark_agent_projects);
    Ok(Some(serde_json::json!({ "note": note, "conflicts": conflicts })))
}

/// Clean-ups run one at a time: the Merge button and the pull request list both start one for the same
/// merge, and two at once both see the branch, so the slower one reports git's "not found".
pub(super) static CLEAN_UP: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The merged pull requests whose `update_open` has run (repository and number), so the Merge button and the pull
/// request list, which both clean up after the same merge, update the others once.
pub(super) static UPDATED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Pull requests merged since `take_merges` last ran (folder and number), once each, for the context map to update.
pub(super) static MERGES: Mutex<Vec<(PathBuf, u32)>> = Mutex::new(Vec::new());

/// The pull requests merged since the last call, oldest first (context_map.rs `step`).
pub fn take_merges() -> Vec<(PathBuf, u32)> {
    std::mem::take(&mut *MERGES.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `clean_up` for pull request `number` as `gh pr view` gives headRefName, baseRefName and isCrossRepository, then
/// `update_open` for its base branch, once per merge. Returns the note and the conflicting pull requests.
pub(super) fn clean_up_pull_request(cwd: &Path, number: u32, pr: &Value, head: &str, mark_agent_projects: &dyn Fn(&mut Value)) -> (String, Vec<Value>) {
    let _one_at_a_time = CLEAN_UP.lock().unwrap_or_else(|e| e.into_inner());
    let s = |k: &str| pr[k].as_str().unwrap_or("").to_string();
    // Without origin/HEAD, the branch the pull request went into stands in for the default branch.
    let default = default_branch(cwd).unwrap_or_else(|| s("baseRefName"));
    // A pull request into another pull request's branch merged into that branch, not the default one.
    let into = Some(s("baseRefName")).filter(|b| !b.is_empty()).unwrap_or_else(|| default.clone());
    let mut notes = clean_up(cwd, &s("headRefName"), &default, &into, head, pr["isCrossRepository"] == true);
    let mut conflicts = Vec::new();
    let first = UPDATED.lock().unwrap_or_else(|e| e.into_inner()).insert(format!("{}\n{number}", repo_key(cwd)));
    if first {
        MERGES.lock().unwrap_or_else(|e| e.into_inner()).push((cwd.to_path_buf(), number));
    }
    if first && !s("baseRefName").is_empty() {
        conflicts = update_open(cwd, &s("baseRefName"), &mut notes, mark_agent_projects);
    }
    (notes.join(" "), conflicts)
}

/// Whether the `gh` user (`mine`) or a Harness agent (`agentProject`) opened pull request `pr`. An agent may push as a
/// bot account, which `mine` does not count.
pub fn opened_by_user_or_agent(pr: &Value) -> bool {
    pr["mine"] == true || pr["agentProject"].is_string()
}

/// The open pull requests `prs` (as `pull_requests` gives them, with `agentProject` marked) that the `gh` user or a
/// Harness agent opened on branch `base`, sorted by GitHub's `mergeable`: (to update, conflicting, not worked out yet).
/// Others are left out.
pub(super) fn sort_open<'a>(prs: &'a [Value], base: &str) -> (Vec<&'a Value>, Vec<&'a Value>, Vec<&'a Value>) {
    let mut sorted = (Vec::new(), Vec::new(), Vec::new());
    for pr in prs.iter().filter(|p| opened_by_user_or_agent(p) && p["baseRefName"] == base) {
        match pr["mergeable"].as_str() {
            Some("MERGEABLE") => sorted.0.push(pr),
            Some("CONFLICTING") => sorted.1.push(pr),
            _ => sorted.2.push(pr),
        }
    }
    sorted
}

/// The open pull requests the `gh` user or a Harness agent opened that conflict with their base branch, whatever it is,
/// as `pull_requests` gives them with `agentProject` set by `mark_agent_projects` (an answer up to `max_age` old will
/// do); none when `gh` cannot say. Updates nothing.
pub fn conflicting_open(cwd: &Path, max_age: Duration, mark_agent_projects: &dyn Fn(&mut Value)) -> Vec<Value> {
    let Ok(mut prs) = pull_requests_within(cwd, max_age) else { return Vec::new() };
    mark_agent_projects(&mut prs);
    prs.as_array().into_iter().flatten().filter(|p| opened_by_user_or_agent(p) && p["mergeable"] == "CONFLICTING").cloned().collect()
}

/// After a merge into `base`: merges `base` into each other open pull request on it that the `gh` user or a Harness agent
/// opened (`agentProject`, set by `mark_agent_projects`), on GitHub
/// (`update_pull_request_branch`), then fast-forwards a clean local working tree that has its branch checked out. One
/// GitHub has not worked out yet is read again once after a few seconds, then left for the next merge. Returns the
/// conflicting ones (`{number, title, headRefName, baseRefName}`), untouched; a failure on one adds to `notes`.
pub(super) fn update_open(cwd: &Path, base: &str, notes: &mut Vec<String>, mark_agent_projects: &dyn Fn(&mut Value)) -> Vec<Value> {
    let read = || {
        pull_requests_within(cwd, Duration::ZERO).map(|mut v| {
            mark_agent_projects(&mut v);
            v.as_array().cloned().unwrap_or_default()
        })
    };
    let mut prs = match read() {
        Ok(prs) => prs,
        Err(e) => {
            notes.push(format!("The other open pull requests were not updated: {e}"));
            return Vec::new();
        }
    };
    let mut conflicts = Vec::new();
    for again in [false, true] {
        let (update, conflicting, unknown) = sort_open(&prs, base);
        for pr in update {
            let Some(n) = pr["number"].as_u64().and_then(|n| u32::try_from(n).ok()) else { continue };
            if let Err(e) = update_pull_request_branch(cwd, n) {
                notes.push(format!("Pull request #{n} was not updated: {e}"));
                continue;
            }
            if let Some(note) = fast_forward_worktree(cwd, pr["headRefName"].as_str().unwrap_or("")) {
                notes.push(note);
            }
        }
        conflicts.extend(conflicting.into_iter().map(|p| {
            serde_json::json!({ "number": p["number"], "title": p["title"], "headRefName": p["headRefName"], "baseRefName": p["baseRefName"] })
        }));
        let waiting: Vec<Value> = unknown.into_iter().cloned().collect();
        if again || waiting.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_secs(5));
        match read() {
            Ok(fresh) => prs = fresh.into_iter().filter(|p| waiting.iter().any(|w| w["number"] == p["number"])).collect(),
            Err(_) => break,
        }
    }
    conflicts
}
