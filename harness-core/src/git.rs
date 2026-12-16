//! Working trees, branches and open pull requests of the git repository at a folder. No Tauri.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

#[derive(Serialize)]
pub struct Worktree {
    pub path: String,
    /// The branch checked out there; None when the working tree is detached.
    pub branch: Option<String>,
}

#[derive(Serialize)]
pub struct Branch {
    name: String,
}

/// The repository's linked working trees (less the main one) and its local branches, less the default branch.
#[derive(Serialize)]
pub struct Repo {
    pub worktrees: Vec<Worktree>,
    branches: Vec<Branch>,
}

/// The default branch is the one `origin/HEAD` points at; without that ref (no remote, or never set),
/// `main` and `master` are both taken as default.
pub fn repo(cwd: &Path) -> Result<Repo, String> {
    // Porcelain output is one blank-line-separated block per working tree.
    let worktrees = run("git", cwd, &["worktree", "list", "--porcelain"])?
        .split("\n\n")
        .filter_map(|b| {
            let path = b.lines().find_map(|l| l.strip_prefix("worktree "))?;
            let branch = b.lines().find_map(|l| l.strip_prefix("branch refs/heads/")).map(String::from);
            Some(Worktree { path: path.into(), branch })
        })
        // The first entry is always the main working tree (or the bare directory); only linked ones are listed.
        .skip(1)
        .collect();
    let default = default_branch(cwd);
    let is_default = |l: &str| match &default {
        Some(d) => l == d,
        None => l == "main" || l == "master",
    };
    let branches = run("git", cwd, &["branch", "--format=%(refname:short)"])?
        .lines()
        // Skips the "(HEAD detached at …)" line git adds when no branch is checked out.
        .filter(|l| !l.is_empty() && !l.starts_with('(') && !is_default(l))
        .map(|l| Branch { name: l.into() })
        .collect();
    Ok(Repo { worktrees, branches })
}

/// The branch `origin/HEAD` points at, if that ref is set.
pub fn default_branch(cwd: &Path) -> Option<String> {
    run("git", cwd, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
        .ok()
        .and_then(|r| r.trim().strip_prefix("origin/").map(String::from))
}

/// Open pull requests as `gh` returns them (number, title, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, mergeStateStatus), with `checks` in
/// place of gh's statusCheckRollup, `reviewer`: whether the `gh` user is asked to review it or has reviewed it,
/// `mine`: whether they wrote it, `involved`: either, `awaitingReview`: whether a review is still asked of someone but them, and `dependabot`: whether Dependabot opened it (all false if the login can't be read).
/// At most 30 s old; see `pull_requests_within`.
pub fn pull_requests(cwd: &Path) -> Result<Value, String> {
    pull_requests_within(cwd, Duration::from_secs(30))
}

/// `pull_requests`, answered without a call if the repository's last answer is younger than `max_age`.
/// Every caller (the Mac window, the phone page, a loop on the Mac) and every folder of the repository
/// share that answer. A call costs 5 of GitHub's 5,000 GraphQL points an hour per 100 open pull requests, plus 1 for the merged list.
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
fn cached_pull_requests(cwd: &Path, max_age: Duration) -> Result<Value, String> {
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
static MERGED_HERE: LazyLock<Mutex<HashMap<String, HashSet<u64>>>> = LazyLock::new(Mutex::default);

/// Records that this app merged pull request `number` in the repository at `cwd`, so the cached lists drop it at once.
fn note_merged(cwd: &Path, number: u32) {
    MERGED_HERE.lock().unwrap_or_else(|e| e.into_inner()).entry(repo_key(cwd)).or_default().insert(number.into());
}

/// `list` without the open entries numbered in `merged`. A number `list` has no open entry for is done: GitHub has caught
/// up, so it leaves `merged`. An entry marked MERGED (merged into an open one's branch) stays.
fn leave_out_merged(merged: &mut HashSet<u64>, list: Value) -> Value {
    let Value::Array(list) = list else { return list };
    let open_number = |p: &Value| p["number"].as_u64().filter(|_| p["state"] != "MERGED");
    merged.retain(|n| list.iter().any(|p| open_number(p) == Some(*n)));
    list.into_iter().filter(|p| !open_number(p).is_some_and(|n| merged.contains(&n))).collect()
}

/// Those of the merged pull requests `merged` whose base branch is the head branch of one of the open pull requests `open`.
fn merged_into_open(open: &[Value], merged: Vec<Value>) -> Vec<Value> {
    merged.into_iter().filter(|m| open.iter().any(|o| o["headRefName"] == m["baseRefName"])).collect()
}

/// Whether the review requests `requests` (gh's `reviewRequests`) hold anyone but the user `me`. A team has no login and counts.
/// GitHub drops a reviewer from the requests once they review (approve, request changes or comment).
fn awaiting_review(requests: &Value, me: Option<&str>) -> bool {
    requests.as_array().is_some_and(|a| a.iter().any(|r| me.is_none() || r["login"].as_str() != me))
}

fn fetch_pull_requests(cwd: &Path) -> Result<Value, String> {
    let fields = "number,title,headRefName,headRefOid,baseRefName,url,state,isDraft,mergeable,mergeStateStatus,statusCheckRollup,author,reviewRequests,latestReviews,files";
    // shortcut: at most 200 open pull requests (35 take about 3 s and 120 KB); page if a repository has more.
    let out = run("gh", cwd, &["pr", "list", "--state", "open", "--limit", "200", "--json", fields])?;
    let mut prs: Vec<Value> = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    let me = viewer(cwd).ok();
    let is_me = |v: &Value| me.is_some() && v["login"].as_str() == me.as_deref();
    for pr in &mut prs {
        let mut take = |k: &str| pr.as_object_mut().and_then(|o| o.remove(k)).unwrap_or(Value::Null);
        let (rollup, author, requests, reviews, files) = (take("statusCheckRollup"), take("author"), take("reviewRequests"), take("latestReviews"), take("files"));
        // shortcut: a review requested from a team I am on does not count (a team has no login, and its
        // members cost an API call per team); look them up if that hides pull requests I should see.
        let reviewer = requests.as_array().is_some_and(|a| a.iter().any(is_me))
            || reviews.as_array().is_some_and(|a| a.iter().any(|r| is_me(&r["author"])));
        pr["reviewer"] = reviewer.into();
        pr["awaitingReview"] = awaiting_review(&requests, me.as_deref()).into();
        pr["mine"] = is_me(&author).into();
        pr["dependabot"] = (author["login"] == "app/dependabot").into();
        pr["involved"] = (reviewer || is_me(&author)).into();
        pr["checks"] = checks(rollup.as_array().map_or(&[], |v| v), &pr["headRefOid"]);
        // Paths only: the cached answer and the phone page do not need additions and deletions.
        // shortcut: gh gives at most 100 files per pull request, so a file past those is not seen as shared; read
        // the rest with `gh pr view --json files` if big pull requests get grouped wrongly.
        pr["files"] = files.as_array().map_or(vec![], |a| a.iter().filter_map(|f| f["path"].as_str()).collect::<Vec<_>>()).into();
    }
    if !prs.is_empty() {
        // shortcut: only the 100 latest merges are searched; a sub pull request merged before those drops out of the list.
        // A failure leaves the open list as it is.
        let merged = run("gh", cwd, &["pr", "list", "--state", "merged", "--limit", "100", "--json", "number,title,headRefName,headRefOid,baseRefName,url,state,author"])
            .ok()
            .and_then(|out| serde_json::from_str::<Vec<Value>>(&out).ok())
            .unwrap_or_default();
        for mut pr in merged_into_open(&prs, merged) {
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
static FIRST_SEEN: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

/// How long after a commit is first read no checks still means "not reported yet": GitHub attaches a pushed
/// commit's check runs a few seconds after the push, and until then they would read as none, which counts as ready.
/// shortcut: in a repository without checks a new commit spins this long first; ask GitHub whether the repository
/// runs checks on pull requests if that delay bothers.
const NOT_YET_REPORTED: Duration = Duration::from_secs(120);

/// Reduces a pull request's check runs and commit statuses (on head commit `head`) to `{state, failing, running}`:
/// state is pending, passed, failed or none (no checks, and the commit was first read over `NOT_YET_REPORTED` ago),
/// failing the names of up to three failed checks, running the names of all checks still running. A failure wins over checks still running in
/// `state`: the build is already broken, so it is worth looking at now.
pub fn checks(rollup: &[Value], head: &Value) -> Value {
    let (mut running, mut failing) = (Vec::new(), Vec::new());
    for c in rollup {
        match run_state(c) {
            "running" => running.push(check_name(c)),
            "passed" => {}
            _ => failing.push(check_name(c)),
        }
    }
    let state = match () {
        _ if rollup.is_empty() => {
            let mut seen = FIRST_SEEN.lock().unwrap_or_else(|e| e.into_inner());
            let first = *seen.entry(head.as_str().unwrap_or("").to_string()).or_insert_with(Instant::now);
            if first.elapsed() < NOT_YET_REPORTED { "pending" } else { "none" }
        }
        _ if !failing.is_empty() => "failed",
        _ if !running.is_empty() => "pending",
        _ => "passed",
    };
    failing.truncate(3);
    serde_json::json!({ "state": state, "failing": failing, "running": running })
}

fn check_name(c: &Value) -> String {
    c["name"].as_str().or(c["context"].as_str()).unwrap_or("?").to_string()
}

/// A check run's or commit status's state as GitHub gives it: a commit status has a state; a check run has a
/// status, then a conclusion once completed.
fn raw_state(c: &Value) -> &str {
    let s = |k: &str| c[k].as_str().unwrap_or("");
    if c["__typename"] == "StatusContext" {
        s("state")
    } else if s("status") != "COMPLETED" {
        "PENDING"
    } else {
        s("conclusion")
    }
}

/// A check run's or commit status's state: running, passed or failed.
fn run_state(c: &Value) -> &'static str {
    match raw_state(c) {
        "PENDING" | "EXPECTED" => "running",
        // Neutral, skipped and stale (abandoned by GitHub) checks neither pass nor fail.
        "SUCCESS" | "NEUTRAL" | "SKIPPED" | "STALE" => "passed",
        // FAILURE, ERROR, CANCELLED, TIMED_OUT, ACTION_REQUIRED, STARTUP_FAILURE, or a value
        // GitHub adds later: anything not known to be fine.
        _ => "failed",
    }
}

/// One `{name, state, result, step}` per check run and commit status: state is running, passed or failed; result,
/// for display, also tells skipped (skipped, neutral or stale) and cancelled apart; and step the step a running
/// GitHub Actions job is on, which `step` reads from the job id in its `detailsUrl`; else the name.
pub fn runs(rollup: &[Value], step: impl Fn(&str) -> Option<String>) -> Value {
    rollup
        .iter()
        .map(|c| {
            let (name, state) = (check_name(c), run_state(c));
            let job = c["detailsUrl"].as_str().and_then(|u| u.split("/job/").nth(1)).and_then(|j| j.split(['/', '?', '#']).next());
            let step = job.filter(|j| state == "running" && !j.is_empty() && j.bytes().all(|b| b.is_ascii_digit())).and_then(&step);
            let result = match raw_state(c) {
                "SKIPPED" | "NEUTRAL" | "STALE" => "skipped",
                "CANCELLED" => "cancelled",
                _ => state,
            };
            serde_json::json!({ "name": name, "state": state, "result": result, "step": step.unwrap_or_else(|| name.clone()), "startedAt": c["startedAt"], "completedAt": c["completedAt"] })
        })
        .collect()
}

/// The last answer of each polled `gh` read, under `"{kind} {repository}"`. Each entry has its own lock,
/// held while `gh` runs, so callers that arrive during a call wait for its answer instead of calling again.
type Slot = Arc<Mutex<Option<(Instant, Result<Value, String>)>>>;
static CACHE: LazyLock<Mutex<HashMap<String, Slot>>> = LazyLock::new(Mutex::default);

/// One name for every folder of the same GitHub repository: its remotes' URLs and the remote `gh` was told
/// to use, as git's config lists them (shared by a repository's working trees, equal in two clones of it).
/// A folder without remotes is its own repository.
fn repo_key(cwd: &Path) -> String {
    match run("git", cwd, &["config", "--get-regexp", r"^remote\..*\.(url|gh-resolved)$"]) {
        Ok(out) => {
            let mut lines: Vec<String> = out.lines().map(str::to_lowercase).collect();
            lines.sort();
            lines.join("\n")
        }
        Err(_) => cwd.to_string_lossy().into_owned(),
    }
}

fn slot(cwd: &Path, kind: &str) -> Slot {
    let key = format!("{kind} {}", repo_key(cwd));
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone()
}

/// `fetch`'s answer for the repository at `cwd`, or the last one if it is younger than `max_age`.
/// Errors are kept too (a folder that is not on GitHub stays that way), except GitHub's hourly limit:
/// while it lasts, `limit` answers and nothing is fetched.
fn cached(cwd: &Path, kind: &str, max_age: Duration, fetch: impl FnOnce() -> Result<Value, String>) -> Result<Value, String> {
    limited()?;
    let slot = slot(cwd, kind);
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, value)) = slot.as_ref() {
        if at.elapsed() < max_age {
            return value.clone();
        }
    }
    // A caller that waited for the lock while the limit was reached does not try again.
    limited()?;
    let value = limit(cwd, fetch());
    if limited().is_ok() {
        *slot = Some((Instant::now(), value.clone()));
    }
    value
}

/// Drops the repository's cached pull request list, after the user changed a pull request, so the next
/// poll shows the change.
fn forget(cwd: &Path) {
    let key = format!("prs {}", repo_key(cwd));
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
}

/// Calls `forget` when dropped: at the end of an action that changed a pull request, however it ended.
struct Forget<'a>(&'a Path);

impl Drop for Forget<'_> {
    fn drop(&mut self) {
        forget(self.0)
    }
}

/// Until when (seconds since 1970) GitHub refuses this login's GraphQL calls; 0 when it does not.
static LIMITED_UNTIL: Mutex<u64> = Mutex::new(0);

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Err with the sentence the page shows while GitHub's hourly limit is used up.
fn limited() -> Result<(), String> {
    let until = *LIMITED_UNTIL.lock().unwrap_or_else(|e| e.into_inner());
    if now() >= until {
        return Ok(());
    }
    // `date -r` is the macOS form; the app runs only there.
    let at = run("date", Path::new("/"), &["-r", &until.to_string(), "+%H:%M"]).map(|t| t.trim().to_string());
    let at = at.unwrap_or_else(|_| format!("in {} minutes", (until - now()).div_ceil(60)));
    Err(format!("GitHub's hourly limit for this login is used up; pull requests refresh again at {at}."))
}

/// `result`, except that GitHub's rate-limit refusal stops the polled reads until the limit resets
/// (`limited` then gives the reason).
fn limit<T>(cwd: &Path, result: Result<T, String>) -> Result<T, String> {
    match result {
        Err(e) if e.to_lowercase().contains("rate limit") => {
            let until = limit_reset(cwd).filter(|&t| t > now()).unwrap_or(now() + 60);
            *LIMITED_UNTIL.lock().unwrap_or_else(|e| e.into_inner()) = until;
            Err(limited().err().unwrap_or(e))
        }
        r => r,
    }
}

/// When GitHub's GraphQL limit for this login resets, from the headers of a refused request (free while
/// refused); None if the limit is not used up (another limit, such as too many requests a minute).
fn limit_reset(cwd: &Path) -> Option<u64> {
    let out = Command::new("gh")
        .args(["api", "-i", "graphql", "-f", "query={viewer{login}}"])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .output()
        .ok()?;
    let head = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let header = |name: &str| head.lines().find_map(|l| l.strip_prefix(name)).and_then(|v| v.trim().parse::<u64>().ok());
    (header("x-ratelimit-remaining:")? == 0).then(|| header("x-ratelimit-reset:")).flatten()
}

pub fn run(program: &str, cwd: &Path, args: &[&str]) -> Result<String, String> {
    run_bytes(program, cwd, args).map(|out| String::from_utf8_lossy(&out).into_owned())
}

/// `run`, keeping stdout as bytes, for output that is not text.
fn run_bytes(program: &str, cwd: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound if !cwd.is_dir() => "This folder no longer exists.".to_string(),
            ErrorKind::NotFound => format!("`{program}` is not installed or not on the app's PATH."),
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(if err.contains("not a git repository") {
        "Not a git repository.".into()
    } else if err.contains("gh auth login") {
        "`gh` is not signed in to GitHub.".into()
    } else if err.contains("no git remotes") {
        "No GitHub remote.".into()
    } else {
        err.lines().next().unwrap_or("Failed.").trim().to_string()
    })
}

/// One pull request's number, title, body, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, autoMergeRequest,
/// mergeStateStatus, createdAt and author (`{login, name}`) as `gh pr view` returns them, with `autoMergeAllowed`: whether the
/// repository allows auto-merge, `reviewRequested`: whether review is
/// asked of the `gh` user, `mine`: whether the `gh` user wrote it, `reviewers` as `reviewers` gives it (null if that call failed),
/// `checks` as `pull_requests` gives it, plus `runs` as `runs` gives it, `commits` as `commits` gives it (null if that failed), and
/// `files`: the unified diff `gh pr diff` prints, as `parse_diff` parses it, or when GitHub refuses that for its size,
/// GitHub's list of the files as `listed_files` reads it.
pub fn pull_request_diff(cwd: &Path, number: u32) -> Result<Value, String> {
    let n = number.to_string();
    let fields = "number,title,body,headRefName,headRefOid,baseRefName,url,state,isDraft,mergeable,mergeStateStatus,statusCheckRollup,author,autoMergeRequest,createdAt";
    limited()?;
    let out = limit(cwd, run("gh", cwd, &["pr", "view", &n, "--json", fields]))?;
    let mut pr: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    let rollup = pr.as_object_mut().and_then(|o| o.remove("statusCheckRollup"));
    // If the login can't be read, `mine` is false and GitHub's refusal shows instead.
    pr["mine"] = viewer(cwd).is_ok_and(|me| pr["author"]["login"] == me.as_str()).into();
    pr["reviewers"] = reviewers(cwd, &n).unwrap_or(Value::Null);
    let (base, head) = (pr["baseRefName"].as_str().unwrap_or_default().to_string(), pr["headRefName"].as_str().unwrap_or_default().to_string());
    pr["commits"] = commits(cwd, &n, &base, &head).unwrap_or(Value::Null);
    let rollup = rollup.as_ref().and_then(Value::as_array).map_or(&[][..], |v| v);
    pr["checks"] = checks(rollup, &pr["headRefOid"]);
    // One REST call per running Actions job, for its current step; only here, not in the list poll.
    pr["checks"]["runs"] = runs(rollup, |job| {
        let path = format!("repos/{{owner}}/{{repo}}/actions/jobs/{job}");
        let out = run("gh", cwd, &["api", &path, "--jq", r#"[.steps[]? | select(.status == "in_progress") | .name][0] // """#]).ok()?;
        Some(out.trim().to_string()).filter(|s| !s.is_empty())
    });
    // Fetched after headRefOid, so the diff may be newer than it; then the merge is refused, which is safe.
    // The REST form of `gh pr diff`, which first looks the pull request up with a GraphQL call.
    pr["files"] = match pull_request_diff_text(cwd, &n) {
        Ok(diff) => files_value(&diff),
        // Too large for GitHub's diff: the files one by one, as GitHub lists them.
        Err(e) if diff_too_large(&e) => serde_json::to_value(listed_files(&changed_files(cwd, &n)?, CAPPED)).unwrap_or_default(),
        Err(e) => return Err(e),
    };
    // review-requested also matches a team the user is on; GitHub drops the request once they review.
    // A search for the repository, not this pull request, so a minute's answer serves every one opened.
    let requested = cached(cwd, "requested", Duration::from_secs(60), || {
        let out = run("gh", cwd, &["pr", "list", "--search", "review-requested:@me", "--state", "open", "--json", "number", "--limit", "100"])?;
        serde_json::from_str(&out).map_err(|e| e.to_string())
    });
    // Whether the repository allows auto-merge; a repository setting, so asked once an hour, not per pull request.
    let allowed = cached(cwd, "auto-merge", Duration::from_secs(3600), || {
        // GraphQL, not `gh repo view` (older gh lacks the field) or REST (it leaves allow_auto_merge out for non-admins).
        let query = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){autoMergeAllowed}}";
        let out = run("gh", cwd, &["api", "graphql", "-F", "owner={owner}", "-F", "name={repo}", "-f", &format!("query={query}"), "--jq", ".data.repository.autoMergeAllowed"])?;
        serde_json::from_str(out.trim()).map_err(|e| e.to_string())
    });
    pr["autoMergeAllowed"] = (allowed.ok() == Some(Value::Bool(true))).into();
    pr["reviewRequested"] = requested.ok().and_then(|v| v.as_array().map(|prs| prs.iter().any(|p| p["number"] == number))).unwrap_or(false).into();
    Ok(pr)
}

/// Pull request `n`'s unified diff, as `gh pr diff` prints it: its REST form, as `gh pr diff` first looks the pull
/// request up with a GraphQL call.
fn pull_request_diff_text(cwd: &Path, n: &str) -> Result<String, String> {
    run("gh", cwd, &["api", "-H", "Accept: application/vnd.github.diff", &format!("repos/{{owner}}/{{repo}}/pulls/{n}")])
}

/// Whether `err` is GitHub refusing a pull request's diff for its size (over 300 files or 20,000 lines).
pub fn diff_too_large(err: &str) -> bool {
    err.contains("HTTP 406") || err.contains("exceeded the maximum")
}

/// Pull request `n`'s files as GitHub's `pulls/{n}/files` lists them: `{filename, previous_filename, status, additions,
/// deletions, patch}`, with `patch` missing for a binary file or one too large for GitHub to send.
fn changed_files(cwd: &Path, n: &str) -> Result<Vec<Value>, String> {
    let jq = ".[] | {filename, previous_filename, status, additions, deletions, patch}";
    let out = run("gh", cwd, &["api", "--paginate", &format!("repos/{{owner}}/{{repo}}/pulls/{n}/files"), "--jq", jq])?;
    out.lines().map(|l| serde_json::from_str(l).map_err(|e| e.to_string())).collect()
}

/// The files GitHub lists in `entries` (`changed_files`), parsed as `parse_diff` parses a diff within `caps`. A file
/// whose patch GitHub left out has no lines; its added and removed lines all count as `left` unless none changed,
/// which marks it binary (or a rename and no more).
pub fn listed_files(entries: &[Value], caps: Caps) -> Vec<DiffFile> {
    let text: String = entries.iter().map(patch_text).collect();
    let mut files = parse_diff_within(&text, caps);
    for (f, e) in files.iter_mut().zip(entries).filter(|(_, e)| !e["patch"].is_string()) {
        let count = |key: &str| e[key].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        (f.add, f.del) = (count("additions"), count("deletions"));
        f.left = f.add + f.del;
        f.binary = f.left == 0 && f.status != "renamed";
    }
    files
}

/// One entry of `changed_files` as a file of a unified diff, with the header lines `parse_diff` reads its status from.
fn patch_text(e: &Value) -> String {
    let path = e["filename"].as_str().unwrap_or_default();
    let from = e["previous_filename"].as_str().unwrap_or(path);
    let header = match e["status"].as_str() {
        Some("added") => "new file mode 100644\n".to_string(),
        Some("removed") => "deleted file mode 100644\n".to_string(),
        Some("renamed") => format!("rename from {from}\nrename to {path}\n"),
        _ => String::new(),
    };
    let patch = e["patch"].as_str().map_or(String::new(), |p| format!("{p}\n"));
    format!("diff --git a/{from} b/{path}\n{header}{patch}")
}

/// `{file}`: the whole diff of the file at `path` in pull request `number`, as `parse_diff_whole` gives it, past the
/// caps the pull request's view draws within; null if the pull request does not change it. When GitHub refuses the
/// pull request's diff for its size, the file's patch from GitHub's list of files; when GitHub leaves that out too,
/// the diff from the pull request's base to its head in the repository at `cwd`, if it has their commits.
pub fn pull_request_file_diff(cwd: &Path, number: u32, path: &str) -> Result<Value, String> {
    let n = number.to_string();
    limited()?;
    let file = match limit(cwd, pull_request_diff_text(cwd, &n)) {
        Ok(diff) => parse_diff_whole(&diff).into_iter().find(|f| f.path == path),
        Err(e) if diff_too_large(&e) => listed_file(cwd, &n, path)?,
        Err(e) => return Err(e),
    };
    Ok(serde_json::json!({ "file": file }))
}

/// The file at `path` in GitHub's list of pull request `n`'s files, read from the repository at `cwd` when GitHub
/// leaves its patch out.
fn listed_file(cwd: &Path, n: &str, path: &str) -> Result<Option<DiffFile>, String> {
    let entries = changed_files(cwd, n)?;
    let Some(entry) = entries.iter().find(|e| e["filename"] == path) else { return Ok(None) };
    let file = listed_files(std::slice::from_ref(entry), WHOLE).pop();
    if file.as_ref().is_none_or(|f| f.left == 0) {
        return Ok(file);
    }
    let out = run("gh", cwd, &["api", &format!("repos/{{owner}}/{{repo}}/pulls/{n}"), "--jq", r#".base.sha + "..." + .head.sha"#])?;
    let range = out.trim();
    if !range.chars().all(|c| c.is_ascii_hexdigit() || c == '.') {
        return Err(format!("GitHub gave an odd base and head: {range}"));
    }
    range_file_diff(cwd, range, path, entry["previous_filename"].as_str(), WHOLE).map_err(|_| {
        "GitHub does not send the diff of a file this large, and this repository does not have the pull request's commits; fetch them to see it here.".to_string()
    })
}

/// The pull request's commits, oldest first: `[{oid, message, date, fromBase, pr}]`, with the message's first line and the
/// commit date. For a merge commit whose second parent is already in `base`, `fromBase` is `base` and `pr` is null: the
/// base branch merged in. For any other merge commit, `fromBase` is null and `pr` is `{number, title, url}` of the pull
/// request into `head` behind the branch merged in (its second parent), as GitHub finds it; null if there is none (a
/// pull request that went into another branch on its own is left out) or the lookup fails. REST, not `gh pr view`'s
/// commits, which lack the parents.
fn commits(cwd: &Path, n: &str, base: &str, head: &str) -> Result<Value, String> {
    let jq = r#".[] | {oid: .sha, message: (.commit.message | split("\n")[0]), date: .commit.committer.date, merged: .parents[1].sha}"#;
    let out = run("gh", cwd, &["api", "--paginate", &format!("repos/{{owner}}/{{repo}}/pulls/{n}/commits"), "--jq", jq])?;
    // `gh api --jq` takes no variables, so the head branch goes into the filter as a JSON string.
    let head = serde_json::to_string(head).map_err(|e| e.to_string())?;
    out.lines()
        .map(|line| {
            let mut c: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
            let merged = c.as_object_mut().and_then(|o| o.remove("merged"));
            let merged = merged.as_ref().and_then(Value::as_str);
            // Up to two calls per merge commit; a pull request rarely has more than a few.
            let from_base = merged.is_some_and(|sha| {
                let path = format!("repos/{{owner}}/{{repo}}/compare/{base}...{sha}");
                run("gh", cwd, &["api", &path, "--jq", ".status"]).is_ok_and(|s| matches!(s.trim(), "behind" | "identical"))
            });
            c["fromBase"] = if from_base { base.into() } else { Value::Null };
            c["pr"] = merged.filter(|_| !from_base).and_then(|sha| {
                let jq = format!("[.[] | select(.base.ref == {head})][0] | select(.) | {{number, title, url: .html_url}}");
                let out = run("gh", cwd, &["api", &format!("repos/{{owner}}/{{repo}}/commits/{sha}/pulls"), "--jq", &jq]).ok()?;
                serde_json::from_str(out.trim()).ok()
            }).unwrap_or(Value::Null);
            Ok(c)
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Value::from)
}

/// One line of a diff as the front end draws it: `kind` is hunk, add, del or ctx; `old` and `new` are its line numbers
/// in the old and new file, missing where it has none.
#[derive(Serialize, Debug, PartialEq)]
pub struct DiffLine {
    kind: &'static str,
    text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    old: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    new: Option<u32>,
}

/// One file of a diff: `status` is "", added, deleted or renamed; `from` is its old path; `add` and `del` count its
/// added and removed lines, all of them; `left` counts the lines past the caps, counted but not drawn.
#[derive(Serialize, Debug, PartialEq)]
pub struct DiffFile {
    path: String,
    from: String,
    status: &'static str,
    binary: bool,
    add: u32,
    del: u32,
    lines: Vec<DiffLine>,
    left: u32,
}

/// The most lines a parse draws: `file` of each file and `total` in all; the rest count as each file's `left`.
#[derive(Clone, Copy)]
pub struct Caps {
    file: usize,
    total: usize,
}

const FILE_LINES: usize = 500;
const TOTAL_LINES: usize = 3000;
/// A pull request's view draws at most 500 lines of a file and 3000 in all, so a huge pull request cannot freeze the
/// window; the view loads a file's other lines when asked (`pull_request_file_diff`).
const CAPPED: Caps = Caps { file: FILE_LINES, total: TOTAL_LINES };
/// No caps, for one file's whole diff.
const WHOLE: Caps = Caps { file: usize::MAX, total: usize::MAX };

/// `parse_diff` of `text` as JSON, for a pull request's view.
pub fn files_value(text: &str) -> Value {
    serde_json::to_value(parse_diff(text)).unwrap_or_default()
}

/// The files of the unified diff `text`, with their lines numbered, as the front end draws them, within the view's caps.
pub fn parse_diff(text: &str) -> Vec<DiffFile> {
    parse_diff_within(text, CAPPED)
}

/// `parse_diff` with every line drawn.
pub fn parse_diff_whole(text: &str) -> Vec<DiffFile> {
    parse_diff_within(text, WHOLE)
}

/// The files of the unified diff `text`, with their lines numbered, drawing no more lines than `caps`.
// shortcut: paths git quotes (with tabs, quotes or non-ASCII) show as git wrote them.
fn parse_diff_within(text: &str, caps: Caps) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut in_hunk = false;
    let (mut old_n, mut new_n) = (0, 0);
    let mut drawn = 0;
    for l in text.split('\n') {
        if l.starts_with("diff --git ") {
            let (from, path) = l.strip_prefix("diff --git a/").and_then(|r| r.rsplit_once(" b/")).unwrap_or((l, l));
            files.push(DiffFile { path: path.into(), from: from.into(), status: "", binary: false, add: 0, del: 0, lines: Vec::new(), left: 0 });
            in_hunk = false;
            continue;
        }
        let Some(f) = files.last_mut() else { continue };
        let line = if l.starts_with("@@") {
            (old_n, new_n) = hunk_start(l).unwrap_or((0, 0));
            in_hunk = true;
            DiffLine { kind: "hunk", text: l.into(), old: None, new: None }
        } else if !in_hunk {
            header_line(f, l);
            continue;
        } else if let Some(line) = number_hunk_line(f, l, &mut old_n, &mut new_n) {
            line
        } else {
            continue;
        };
        if f.lines.len() < caps.file && drawn < caps.total {
            f.lines.push(line);
            drawn += 1;
        } else {
            f.left += 1;
        }
    }
    files
}

/// The added, removed or context line `l` of a hunk in `f`, numbered from `old_n` and `new_n`, which it advances, and
/// counted in `f`'s `add` and `del`.
fn number_hunk_line(f: &mut DiffFile, l: &str, old_n: &mut u32, new_n: &mut u32) -> Option<DiffLine> {
    let text = l.to_string();
    match l.chars().next() {
        Some('+') => {
            f.add += 1;
            Some(DiffLine { kind: "add", text, old: None, new: Some(take_next(new_n)) })
        }
        Some('-') => {
            f.del += 1;
            Some(DiffLine { kind: "del", text, old: Some(take_next(old_n)), new: None })
        }
        Some(' ') => Some(DiffLine { kind: "ctx", text, old: Some(take_next(old_n)), new: Some(take_next(new_n)) }),
        _ => None, // "\ No newline at end of file", and the empty string after the last newline.
    }
}

/// `n`, which then moves on to the next line's number.
fn take_next(n: &mut u32) -> u32 {
    *n += 1;
    *n - 1
}

/// Applies one of a file's header lines, before its first hunk, to `f`.
fn header_line(f: &mut DiffFile, l: &str) {
    if l.starts_with("new file") {
        f.status = "added";
    } else if l.starts_with("deleted file") {
        f.status = "deleted";
    } else if let Some(from) = l.strip_prefix("rename from ") {
        f.status = "renamed";
        f.from = from.into();
    } else if let Some(to) = l.strip_prefix("rename to ") {
        f.path = to.into();
    } else if l.starts_with("Binary files ") || l == "GIT binary patch" {
        f.binary = true;
    } else if let Some(from) = l.strip_prefix("--- a/") {
        f.from = from.into();
    } else if let Some(to) = l.strip_prefix("+++ b/") {
        f.path = to.into();
    }
}

/// The old and new start lines of a hunk header `@@ -o[,c] +n...`, or None if it is not one.
fn hunk_start(l: &str) -> Option<(u32, u32)> {
    let digits = |s: &str| s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let rest = l.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_at(digits(rest));
    let rest = match rest.strip_prefix(',') {
        Some(r) if digits(r) > 0 => r.split_at(digits(r)).1,
        _ => rest,
    };
    let rest = rest.strip_prefix(" +")?;
    let new = &rest[..digits(rest)];
    Some((old.parse().ok()?, new.parse().ok()?))
}

/// The branch a branch's changes are compared with: `name`, as the page shows it, and `rev`, the commit git compares at.
pub struct Base {
    name: String,
    rev: String,
}

/// The base branch of `branch`'s latest pull request, open or closed, if GitHub has one; None without a remote, without
/// `gh`, or while GitHub's hourly limit lasts. Kept 5 minutes, so opening a branch's files one after another asks once.
fn pull_request_base(cwd: &Path, branch: &str) -> Option<String> {
    let base = cached(cwd, &format!("base {branch}"), Duration::from_secs(300), || {
        let out = run("gh", cwd, &["pr", "list", "--head", branch, "--state", "all", "--limit", "1", "--json", "baseRefName", "--jq", r#".[0].baseRefName // """#])?;
        Ok(out.trim().into())
    });
    base.ok().and_then(|v| v.as_str().map(String::from)).filter(|b| !b.is_empty())
}

/// `pr_base`, else the default branch (`main`, then `master`, when `origin/HEAD` is not set): the first of them that
/// is here. Each is read from `origin/<name>` before the local branch, which may be behind it.
pub fn choose_base(cwd: &Path, pr_base: Option<String>) -> Result<Base, String> {
    let defaults = default_branch(cwd).map_or_else(|| vec!["main".to_string(), "master".to_string()], |d| vec![d]);
    pr_base
        .into_iter()
        .chain(defaults)
        .find_map(|name| {
            let rev = commit_of(cwd, &format!("refs/remotes/origin/{name}")).or_else(|| commit_of(cwd, &format!("refs/heads/{name}")))?;
            Some(Base { name, rev })
        })
        .ok_or_else(|| "This repository has no base branch to compare with.".into())
}

/// The commit `reference` points at, or None if it names none.
fn commit_of(cwd: &Path, reference: &str) -> Option<String> {
    run("git", cwd, &["rev-parse", "--verify", "--quiet", &format!("{reference}^{{commit}}")]).ok().map(|s| s.trim().to_string())
}

/// What `branch`'s changes are read against: its `base` (`choose_base`), the commit at its `tip`, and git's `base...tip`
/// `range`, the changes on the branch since it left the base, leaving out what the base gained since.
struct BranchRange {
    base: Base,
    tip: String,
    range: String,
}

fn branch_range(cwd: &Path, branch: &str) -> Result<BranchRange, String> {
    let tip = commit_of(cwd, &format!("refs/heads/{branch}")).ok_or_else(|| format!("There is no branch {branch} here."))?;
    let base = choose_base(cwd, pull_request_base(cwd, branch))?;
    let range = format!("{}...{tip}", base.rev);
    Ok(BranchRange { base, tip, range })
}

/// A file a branch changed: `status` is "", added, deleted or renamed, as `DiffFile` has it; `from` is its old path.
#[derive(Serialize, Debug, PartialEq)]
pub struct ChangedFile {
    path: String,
    from: String,
    status: &'static str,
}

/// The files of `git diff --name-status -z` output: a status, then one path, or two for a rename or copy.
pub fn name_status(out: &str) -> Vec<ChangedFile> {
    let mut parts = out.split('\0');
    let mut files = Vec::new();
    while let (Some(code), Some(first)) = (parts.next(), parts.next()) {
        let two = code.starts_with('R') || code.starts_with('C');
        let path = if two { parts.next().unwrap_or(first) } else { first };
        let status = match code.chars().next() {
            Some('A') => "added",
            Some('D') => "deleted",
            Some('R') => "renamed",
            _ => "",
        };
        files.push(ChangedFile { path: path.into(), from: first.into(), status });
    }
    files
}

/// `{base, files}`: the name of the branch `branch` is compared with (`choose_base`) and the files it changed since it
/// left that branch, as `name_status` lists them.
pub fn branch_changes(cwd: &Path, branch: &str) -> Result<Value, String> {
    let BranchRange { base, range, .. } = branch_range(cwd, branch)?;
    let out = run("git", cwd, &["diff", "--no-ext-diff", "--name-status", "-z", "-M", &range])?;
    Ok(serde_json::json!({ "base": base.name, "files": name_status(&out) }))
}

/// `{base, head, file}`: the name of the branch `branch` is compared with, the commit at its tip, and the diff of the
/// file at `path` (renamed from `from`) since the branch left its base, as `parse_diff` gives it; null if it is unchanged.
pub fn branch_file_diff(cwd: &Path, branch: &str, path: &str, from: Option<&str>) -> Result<Value, String> {
    if !repo_path_ok(path) || from.is_some_and(|f| !repo_path_ok(f)) {
        return Err("Not a file in this repository.".into());
    }
    let BranchRange { base, tip, range } = branch_range(cwd, branch)?;
    let file = range_file_diff(cwd, &range, path, from, CAPPED)?;
    Ok(serde_json::json!({ "base": base.name, "head": tip, "file": file }))
}

/// The diff over git's `range` in the repository at `cwd` of the file at `path` (renamed from `from`), drawn within
/// `caps`; None if the range does not change it.
fn range_file_diff(cwd: &Path, range: &str, path: &str, from: Option<&str>, caps: Caps) -> Result<Option<DiffFile>, String> {
    // Paths from the repository's top, taken as written, not as patterns.
    let specs: Vec<String> = [Some(path), from].into_iter().flatten().map(|p| format!(":(top,literal){p}")).collect();
    let mut args = vec!["diff", "--no-ext-diff", "--no-color", "-M", range, "--"];
    args.extend(specs.iter().map(String::as_str));
    let out = run("git", cwd, &args)?;
    Ok(parse_diff_within(&out, caps).into_iter().find(|f| f.path == path))
}

/// Largest image `pull_request_image` returns.
const IMAGE_MAX: usize = 10 << 20;

/// The `(owner, repo, ref, path)` of a file a GitHub image link points at, or None for any other link:
/// `https://github.com/OWNER/REPO/blob/REF/PATH`, `.../raw/REF/PATH` or `https://raw.githubusercontent.com/OWNER/REPO/REF/PATH`,
/// with a query or fragment ignored. REF is one segment (a commit or a branch without `/`); every segment is letters, digits,
/// `-`, `_`, `.` or `%20`, and none is `.` or `..`, so the path can only name a file in that repository.
fn image_link(url: &str) -> Option<(&str, &str, &str, String)> {
    let url = url.split(['?', '#']).next()?;
    let (host, rest) = url.strip_prefix("https://")?.split_once('/')?;
    let seg: Vec<&str> = rest.split('/').collect();
    let ok = |s: &str| {
        !s.is_empty() && s != "." && s != ".." && s.replace("%20", "").chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    if !seg.iter().copied().all(ok) {
        return None;
    }
    let (owner, repo, reference, path) = match (host, seg.as_slice()) {
        ("github.com", [o, r, "blob" | "raw", f, path @ ..]) if !path.is_empty() => (*o, *r, *f, path),
        ("raw.githubusercontent.com", [o, r, f, path @ ..]) if !path.is_empty() => (*o, *r, *f, path),
        _ => return None,
    };
    Some((owner, repo, reference, path.join("/")))
}

/// A PNG, JPEG, GIF or WebP image in the GitHub repository of `cwd`, as a `data:` URL, fetched with `gh` and so with the user's
/// GitHub sign-in, for a pull request description's image links. Any link `image_link` refuses, or one into another repository,
/// is refused before `gh` runs. SVG is not shown.
pub fn pull_request_image(cwd: &Path, url: &str) -> Result<String, String> {
    let refused = || "Only PNG, JPEG, GIF and WebP files stored in this repository are shown.".to_string();
    let (owner, repo, reference, path) = image_link(url).ok_or_else(refused)?;
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "gif", "webp"].contains(&ext.as_str()) {
        return Err(refused());
    }
    let this = run("gh", cwd, &["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"])?;
    if !this.trim().eq_ignore_ascii_case(&format!("{owner}/{repo}")) {
        return Err(refused());
    }
    let endpoint = format!("repos/{owner}/{repo}/contents/{path}?ref={reference}");
    let bytes = run_bytes("gh", cwd, &["api", "-H", "Accept: application/vnd.github.raw", &endpoint])?;
    if bytes.len() > IMAGE_MAX {
        return Err(format!("The image is larger than {} MB.", IMAGE_MAX >> 20));
    }
    data_url(&bytes)
}

/// Largest text file `pull_request_text` returns.
const TEXT_MAX: usize = 2 << 20;

/// Whether `reference` can name a commit or branch: letters, digits, `-`, `_`, `.` and `/`, with no empty, `.` or `..` part.
fn reference_ok(reference: &str) -> bool {
    reference.split('/').all(|s| !s.is_empty() && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)))
}

/// Whether `path` names a file inside a repository: relative, with no empty, `.` or `..` part and no control character.
fn repo_path_ok(path: &str) -> bool {
    path.split('/').all(|s| !s.is_empty() && s != "." && s != "..") && !path.chars().any(char::is_control)
}

/// `s` percent-encoded but for letters, digits, `-`, `_`, `.` and `~`, so it reaches GitHub's API as one URL part
/// (and `gh` sees no `{owner}`-style placeholder in it).
fn percent_encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The bytes of `path` at commit or branch `reference` in the GitHub repository of `cwd`, fetched with `gh` and so with
/// the user's GitHub sign-in. A reference or path that `reference_ok` or `repo_path_ok` refuses is refused before `gh` runs.
fn repo_file(cwd: &Path, reference: &str, path: &str) -> Result<Vec<u8>, String> {
    if !reference_ok(reference) || !repo_path_ok(path) {
        return Err("Not a file in this repository.".into());
    }
    let path = path.split('/').map(percent_encode).collect::<Vec<_>>().join("/");
    let endpoint = format!("repos/{{owner}}/{{repo}}/contents/{path}?ref={}", percent_encode(reference));
    run_bytes("gh", cwd, &["api", "-H", "Accept: application/vnd.github.raw", &endpoint])
}

/// A pull request's text file at `reference`, for the document view of a Markdown file; bytes that are not UTF-8 show as �.
pub fn pull_request_text(cwd: &Path, reference: &str, path: &str) -> Result<String, String> {
    let bytes = repo_file(cwd, reference, path)?;
    if bytes.len() > TEXT_MAX {
        return Err(format!("The file is larger than {} MB.", TEXT_MAX >> 20));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// A pull request's PNG, JPEG, GIF or WebP file at `reference`, as a `data:` URL: an image file in its diff, or one a
/// Markdown file in it links to.
pub fn pull_request_file_image(cwd: &Path, reference: &str, path: &str) -> Result<String, String> {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    if !["png", "jpg", "jpeg", "gif", "webp"].contains(&ext.as_str()) {
        return Err("Only PNG, JPEG, GIF and WebP files are shown.".into());
    }
    let bytes = repo_file(cwd, reference, path)?;
    if bytes.len() > IMAGE_MAX {
        return Err(format!("The image is larger than {} MB.", IMAGE_MAX >> 20));
    }
    data_url(&bytes)
}

/// An image's bytes as a `data:` URL, its type read from the bytes, not the name.
pub fn data_url(bytes: &[u8]) -> Result<String, String> {
    let mime = match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => return Err("The file is not a PNG, JPEG, GIF or WebP image.".into()),
    };
    Ok(format!("data:{mime};base64,{}", base64(bytes)))
}

pub fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = ((c[0] as u32) << 16) | ((*c.get(1).unwrap_or(&0) as u32) << 8) | (*c.get(2).unwrap_or(&0) as u32);
        for i in 0..4 {
            out.push(if i <= c.len() { A[((n >> (18 - 6 * i)) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// Everyone who has reviewed the pull request, with their latest review's state (APPROVED, CHANGES_REQUESTED, COMMENTED or
/// DISMISSED), then everyone asked to review who has not, with a null state: `[{login, name, state}]`; a team has only a name.
/// One GraphQL call, about 0.5 s: `gh pr view` gives reviewers' logins but not their names.
fn reviewers(cwd: &Path, n: &str) -> Result<Value, String> {
    const QUERY: &str = "query=query($owner: String!, $repo: String!, $n: Int!) { repository(owner: $owner, name: $repo) { pullRequest(number: $n) { \
        latestReviews(first: 100) { nodes { state author { login ... on User { name } } } } \
        reviewRequests(first: 100) { nodes { requestedReviewer { ... on User { login name } ... on Bot { login } ... on Mannequin { login } ... on Team { name } } } } } } }";
    let out = run("gh", cwd, &["api", "graphql", "-F", "owner={owner}", "-F", "repo={repo}", "-F", &format!("n={n}"), "-f", QUERY])?;
    let data: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    let pr = &data["data"]["repository"]["pullRequest"];
    let nodes = |k: &str| pr[k]["nodes"].as_array().cloned().unwrap_or_default();
    let person = |p: &Value, state: &Value| serde_json::json!({ "login": p["login"], "name": p["name"], "state": state });
    let mut people: Vec<Value> = nodes("latestReviews").iter().map(|r| person(&r["author"], &r["state"])).collect();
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
    let not_scheduled = |e: String| format!("The branch was updated but the merge was not scheduled: {e}");
    // GitHub may take a moment to show the commit the update made.
    let mut new_head = String::new();
    for _ in 0..10 {
        new_head = run("gh", cwd, &["pr", "view", &n, "--json", "headRefOid", "--jq", ".headRefOid"]).map_err(not_scheduled)?.trim().to_string();
        if new_head != head {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    if new_head == head {
        return Err(not_scheduled("GitHub still shows the old head commit.".into()));
    }
    if let Err(e) = run("gh", cwd, &["pr", "merge", &n, "--squash", "--auto", "--match-head-commit", &new_head]) {
        // GraphQL: "Auto merge is not allowed for this repository".
        let l = e.to_lowercase();
        return if l.contains("auto") && l.contains("not allowed") { Ok(serde_json::json!({ "state": "wait" })) } else { Err(not_scheduled(e)) };
    }
    let pr = run("gh", cwd, &["pr", "view", &n, "--json", "state,headRefName,baseRefName,isCrossRepository"])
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
    run("gh", cwd, &["pr", "merge", &number.to_string(), "--squash", "--auto", "--match-head-commit", head]).map(|_| ()).map_err(moved)
}

/// Refuses anything but a full commit hash, before `gh` sees it.
fn check_head(head: &str) -> Result<(), String> {
    if !matches!(head.len(), 40 | 64) || !head.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid head commit.".into());
    }
    Ok(())
}

/// GitHub's refusal of a merge whose `--match-head-commit` is no longer the branch's tip, in plain words.
fn moved(e: String) -> String {
    if e.contains("Head branch was modified") {
        "The branch has new commits. Review the updated changes, then merge again.".to_string()
    } else {
        e
    }
}

/// Turns off GitHub's auto-merge for the pull request.
pub fn disable_auto_merge(cwd: &Path, number: u32) -> Result<(), String> {
    let _forget = Forget(cwd);
    run("gh", cwd, &["pr", "merge", &number.to_string(), "--disable-auto"]).map(|_| ())
}

/// Approves the pull request on GitHub with the body "LGTM".
pub fn approve_pull_request(cwd: &Path, number: u32) -> Result<(), String> {
    let _forget = Forget(cwd);
    run("gh", cwd, &["pr", "review", &number.to_string(), "--approve", "--body", "LGTM"]).map(|_| ())
}

/// Numbers of the open pull requests the `gh` user has commented on, in the conversation or in a submitted review.
/// One GraphQL search (1 point of the 5,000 an hour; not the REST search API's 30 a minute), about 1 s,
/// shared by every caller for a minute.
pub fn commented_pull_requests(cwd: &Path) -> Result<Vec<u64>, String> {
    let numbers = cached(cwd, "commented", Duration::from_secs(60), || {
        let out = run("gh", cwd, &["pr", "list", "--state", "open", "--search", "commenter:@me", "--limit", "200", "--json", "number", "--jq", "[.[].number]"])?;
        serde_json::from_str(&out).map_err(|e| e.to_string())
    })?;
    serde_json::from_value(numbers).map_err(|e| e.to_string())
}

/// The login `gh` is signed in as, looked up once per app run (again after a failure).
/// shortcut: signing in as another user with `gh auth` takes effect after an app restart.
fn viewer(cwd: &Path) -> Result<String, String> {
    static LOGIN: OnceLock<String> = OnceLock::new();
    if let Some(me) = LOGIN.get() {
        return Ok(me.clone());
    }
    let me = run("gh", cwd, &["api", "user", "--jq", ".login"])?.trim().to_string();
    Ok(LOGIN.get_or_init(|| me).clone())
}

/// Adds the `gh` user as a reviewer of the pull request, then approves it with the body "LGTM".
/// `gh pr edit --add-reviewer` takes no "@me", so the login is looked up first.
pub fn add_reviewer_and_approve(cwd: &Path, number: u32) -> Result<(), String> {
    add_reviewer(cwd, &number.to_string(), &viewer(cwd)?)?;
    approve_pull_request(cwd, number)
}

fn add_reviewer(cwd: &Path, n: &str, login: &str) -> Result<(), String> {
    run("gh", cwd, &["pr", "edit", n, "--add-reviewer", login]).map(|_| ())
}

/// Adds the `gh` user as a reviewer of the pull request unless they wrote it (GitHub refuses that)
/// or have already reviewed it or been asked to. Returns why it failed, empty if it did not.
fn add_me_as_reviewer(cwd: &Path, n: &str) -> String {
    let added = viewer(cwd).and_then(|me| {
        let out = run("gh", cwd, &["pr", "view", n, "--json", "author,reviewRequests,latestReviews"])?;
        let pr: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
        let logins = |k: &str, login: fn(&Value) -> &Value| pr[k].as_array().into_iter().flatten().any(|v| login(v).as_str() == Some(me.as_str()));
        if pr["author"]["login"] == me.as_str() || logins("reviewRequests", |v| &v["login"]) || logins("latestReviews", |v| &v["author"]["login"]) {
            return Ok(());
        }
        add_reviewer(cwd, n, &me)
    });
    match added {
        Ok(()) => String::new(),
        Err(e) => format!("You were not added as a reviewer: {}", e.trim_end_matches('.')) + ".",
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
    run("gh", cwd, &["pr", "merge", &n, "--squash", "--match-head-commit", head]).map_err(moved)?;
    note_merged(cwd, number);
    // The merge is done; from here on a failure only adds to the note.
    let pr = run("gh", cwd, &["pr", "view", &n, "--json", "headRefName,baseRefName,isCrossRepository"])
        .ok()
        .and_then(|out| serde_json::from_str::<Value>(&out).ok());
    let (note, conflicts) = match pr {
        Some(pr) => clean_up_pull_request(cwd, number, &pr, head),
        None => ("The branch was not cleaned up: GitHub did not say which branch it was.".into(), Vec::new()),
    };
    Ok(serde_json::json!({ "reviewer": reviewer, "note": note, "conflicts": conflicts }))
}

/// For a pull request merged anywhere (GitHub's website, `gh`, someone else): if `gh` says it is merged,
/// tidies the local repository as `merge_pull_request` does, with its last head commit as the merged
/// one. Returns `{note, conflicts}` as `merge_pull_request` does, or None if it is not merged
/// (a closed pull request keeps its branch).
pub fn clean_up_merged(cwd: &Path, number: u32) -> Result<Option<Value>, String> {
    let fields = "state,headRefOid,headRefName,baseRefName,isCrossRepository";
    let out = run("gh", cwd, &["pr", "view", &number.to_string(), "--json", fields])?;
    let pr: Value = serde_json::from_str(&out).map_err(|e| e.to_string())?;
    if pr["state"] != "MERGED" {
        return Ok(None);
    }
    let (note, conflicts) = clean_up_pull_request(cwd, number, &pr, pr["headRefOid"].as_str().unwrap_or(""));
    Ok(Some(serde_json::json!({ "note": note, "conflicts": conflicts })))
}

/// Clean-ups run one at a time: the Merge button and the pull request list both start one for the same
/// merge, and two at once both see the branch, so the slower one reports git's "not found".
static CLEAN_UP: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The merged pull requests whose `update_open` has run (repository and number), so the Merge button and the pull
/// request list, which both clean up after the same merge, update the others once.
static UPDATED: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

/// Pull requests merged since `take_merges` last ran (folder and number), once each, for the context map to update.
static MERGES: Mutex<Vec<(PathBuf, u32)>> = Mutex::new(Vec::new());

/// The pull requests merged since the last call, oldest first (context_map.rs `step`).
pub fn take_merges() -> Vec<(PathBuf, u32)> {
    std::mem::take(&mut *MERGES.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `clean_up` for pull request `number` as `gh pr view` gives headRefName, baseRefName and isCrossRepository, then
/// `update_open` for its base branch, once per merge. Returns the note and the conflicting pull requests.
fn clean_up_pull_request(cwd: &Path, number: u32, pr: &Value, head: &str) -> (String, Vec<Value>) {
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
        conflicts = update_open(cwd, &s("baseRefName"), &mut notes);
    }
    (notes.join(" "), conflicts)
}

/// The open pull requests `prs` (as `pull_requests` gives them) that the `gh` user wrote on branch `base`, sorted by
/// GitHub's `mergeable`: (to update, conflicting, not worked out yet). Others are left out.
fn sort_open<'a>(prs: &'a [Value], base: &str) -> (Vec<&'a Value>, Vec<&'a Value>, Vec<&'a Value>) {
    let mut sorted = (Vec::new(), Vec::new(), Vec::new());
    for pr in prs.iter().filter(|p| p["mine"] == true && p["baseRefName"] == base) {
        match pr["mergeable"].as_str() {
            Some("MERGEABLE") => sorted.0.push(pr),
            Some("CONFLICTING") => sorted.1.push(pr),
            _ => sorted.2.push(pr),
        }
    }
    sorted
}

/// The open pull requests the `gh` user wrote that conflict with their base branch, whatever it is, as `pull_requests`
/// gives them (an answer up to `max_age` old will do); none when `gh` cannot say. Updates nothing.
pub fn conflicting_open(cwd: &Path, max_age: Duration) -> Vec<Value> {
    let prs = pull_requests_within(cwd, max_age).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
    prs.into_iter().filter(|p| p["mine"] == true && p["mergeable"] == "CONFLICTING").collect()
}

/// After a merge into `base`: merges `base` into each other open pull request on it that the `gh` user wrote, on GitHub
/// (`update_pull_request_branch`), then fast-forwards a clean local working tree that has its branch checked out. One
/// GitHub has not worked out yet is read again once after a few seconds, then left for the next merge. Returns the
/// conflicting ones (`{number, title, headRefName, baseRefName}`), untouched; a failure on one adds to `notes`.
fn update_open(cwd: &Path, base: &str, notes: &mut Vec<String>) -> Vec<Value> {
    let read = || pull_requests_within(cwd, Duration::ZERO).map(|v| v.as_array().cloned().unwrap_or_default());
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

/// Fast-forwards the clean local working tree that has `branch` checked out to GitHub's tip of it. None if there is
/// no such tree or it moved; else a note on why it did not (uncommitted changes, or the branch diverged).
fn fast_forward_worktree(cwd: &Path, branch: &str) -> Option<String> {
    let list = run("git", cwd, &["worktree", "list", "--porcelain"]).ok()?;
    let target = format!("branch refs/heads/{branch}");
    let entry = list.split("\n\n").find(|e| e.lines().any(|l| l == target))?;
    let dir = Path::new(entry.lines().find_map(|l| l.strip_prefix("worktree "))?);
    if !run("git", dir, &["status", "--porcelain", "--untracked-files=no"]).is_ok_and(|s| s.is_empty()) {
        return Some(format!("The working tree at {} was not updated: it has uncommitted changes.", dir.display()));
    }
    fast_forward(dir, branch).err().map(|e| format!("The working tree at {} was not updated: {e}", dir.display()))
}

/// `git fetch origin <branch>`, then `git merge --ff-only origin/<branch>` in `dir`: never a merge commit.
fn fast_forward(dir: &Path, branch: &str) -> Result<String, String> {
    run("git", dir, &["fetch", "origin", branch]).and_then(|_| run("git", dir, &["merge", "--ff-only", &format!("origin/{branch}")]))
}

/// After the merge of `branch` at `head` into `into` (the default branch, or another pull request's branch): fast-forwards
/// the local default branch, deletes `branch` on
/// GitHub if its tip there is still `head`, removes a clean working tree that has it checked out (a slot is freed, its files
/// stashed), and deletes the local branch if its
/// tip is `head` or an ancestor of it (no commits of its own). A tip, here or on GitHub, whose merge into `into`
/// would change nothing counts as merged too. A folder on `branch` is switched to the default branch only then. Never forces anything, so uncommitted or unmerged work stays. Returns a note
/// for each step left undone.
fn clean_up(cwd: &Path, branch: &str, default: &str, into: &str, head: &str, from_fork: bool) -> Vec<String> {
    if branch.is_empty() || default.is_empty() || branch == default {
        return vec!["The branch was not cleaned up: its name or the default branch's is unknown.".into()];
    }
    // None if there is no local branch. Checked before anything else, so a branch with commits made
    // after the merge is never switched away from.
    let tip = run("git", cwd, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).ok();
    let tip_merged = tip.as_deref().is_some_and(|t| tip_is_merged(cwd, into, head, t.trim()));
    let mut notes = Vec::new();
    notes.extend(update_default_branch(cwd, branch, default, tip_merged));
    if !from_fork {
        notes.extend(delete_merged_branch_on_github(cwd, branch, into, head));
    }
    if tip.is_some() {
        notes.extend(delete_merged_local_branch(cwd, branch, default, tip_merged));
    }
    notes
}

/// Whether commit `sha` is in `cwd`, fetching it from origin by id (so a fork's works too) when it is not.
fn has_commit(cwd: &Path, sha: &str) -> bool {
    run("git", cwd, &["cat-file", "-e", &format!("{sha}^{{commit}}")]).is_ok() || run("git", cwd, &["fetch", "--quiet", "origin", sha]).is_ok()
}

/// Whether merging commit `sha` into GitHub's `default` would change nothing (such as a merge of the default branch
/// into the pull request's branch, made after the merge).
fn adds_nothing_to_default(cwd: &Path, default: &str, sha: &str) -> bool {
    let _ = run("git", cwd, &["fetch", "--quiet", "origin", default]);
    has_commit(cwd, sha) && adds_nothing(cwd, &format!("origin/{default}"), sha)
}

/// Whether the local branch's `tip` is the merged commit `head`, an ancestor of it, or adds nothing to `default`.
/// After "Update and merge" the tip is behind `head`, a commit GitHub made, so `head` is fetched; if that fails, only
/// an equal tip counts.
fn tip_is_merged(cwd: &Path, default: &str, head: &str, tip: &str) -> bool {
    !head.is_empty()
        && (tip.eq_ignore_ascii_case(head)
            || has_commit(cwd, head) && run("git", cwd, &["merge-base", "--is-ancestor", tip, head]).is_ok()
            || adds_nothing_to_default(cwd, default, tip))
}

/// Step 1 of `clean_up`: fast-forwards the local `default` (never a merge commit), switching to it first from a clean
/// `branch` whose tip is merged. A note if it could not.
fn update_default_branch(cwd: &Path, branch: &str, default: &str, tip_merged: bool) -> Option<String> {
    let git = |args: &[&str]| run("git", cwd, args);
    let current = git(&["branch", "--show-current"]).unwrap_or_default().trim().to_string();
    let clean = git(&["status", "--porcelain", "--untracked-files=no"]).is_ok_and(|s| s.is_empty());
    let updated = if current == default {
        fast_forward(cwd, default)
    } else if current == branch && clean && tip_merged {
        git(&["fetch", "origin", default])
            .and_then(|_| git(&["checkout", default]))
            .and_then(|_| git(&["merge", "--ff-only", &format!("origin/{default}")]))
    } else {
        // Refused by git if the default branch is checked out in another working tree or has diverged.
        git(&["fetch", "origin", &format!("{default}:{default}")])
    };
    updated.err().map(|e| format!("The local `{default}` was not updated (it may have diverged from GitHub's or be checked out elsewhere): {e}"))
}

/// Step 2 of `clean_up`: deletes `branch` on GitHub, only if its tip there is the merged commit `head` or adds nothing
/// to `default`, so commits pushed after the merge stay. GitHub may already have deleted it (404). A note if it is kept.
fn delete_merged_branch_on_github(cwd: &Path, branch: &str, default: &str, head: &str) -> Option<String> {
    let encoded = url_path(branch);
    match run("gh", cwd, &["api", &format!("repos/{{owner}}/{{repo}}/git/ref/heads/{encoded}"), "--jq", ".object.sha"]) {
        Err(e) if e.contains("Not Found") => None,
        Err(e) => Some(format!("The branch `{branch}` was not deleted on GitHub: {e}")),
        Ok(sha) if head.is_empty() || !sha.trim().eq_ignore_ascii_case(head) && !adds_nothing_to_default(cwd, default, sha.trim()) => {
            Some(format!("The branch `{branch}` was kept on GitHub: it has commits pushed after the merge."))
        }
        Ok(_) => delete_branch_on_github(cwd, branch, &encoded),
    }
}

/// Deletes `branch` (`encoded` for a URL) on GitHub; one already gone counts as deleted. A note if it failed.
fn delete_branch_on_github(cwd: &Path, branch: &str, encoded: &str) -> Option<String> {
    let path = format!("repos/{{owner}}/{{repo}}/git/refs/heads/{encoded}");
    let e = run("gh", cwd, &["api", "-X", "DELETE", &path]).err()?;
    (!e.contains("Reference does not exist")).then(|| format!("The branch `{branch}` was not deleted on GitHub: {e}"))
}

/// Steps 3 and 4 of `clean_up`: deletes the local `branch` once its tip is merged and no folder has it checked out,
/// first freeing each linked working tree on it. A note on why it was kept.
fn delete_merged_local_branch(cwd: &Path, branch: &str, default: &str, tip_merged: bool) -> Option<String> {
    let git = |args: &[&str]| run("git", cwd, args);
    if !tip_merged {
        return Some(format!("The local branch `{branch}` was kept: it has commits that are not in the pull request."));
    }
    if git(&["branch", "--show-current"]).unwrap_or_default().trim() == branch {
        return Some(format!("The local branch `{branch}` was kept: it is still checked out in this folder."));
    }
    if let Some(note) = free_worktrees_on(cwd, branch, default) {
        return Some(note);
    }
    let e = git(&["branch", "-D", branch]).err()?;
    // Another git process may have deleted it since the check above; that is not a failure.
    git(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")])
        .is_ok()
        .then(|| format!("The local branch `{branch}` was not deleted: {e}"))
}

/// Frees each linked working tree with `branch` checked out (the first entry, the main working tree, never), stopping
/// at the first that is kept, with a note on why.
fn free_worktrees_on(cwd: &Path, branch: &str, default: &str) -> Option<String> {
    let list = run("git", cwd, &["worktree", "list", "--porcelain"]).unwrap_or_default();
    let target = format!("branch refs/heads/{branch}");
    list.split("

")
        .skip(1)
        .filter(|e| e.lines().any(|l| l == target))
        .filter_map(|e| e.lines().find_map(|l| l.strip_prefix("worktree ")))
        .find_map(|path| clear_or_remove_worktree(cwd, path, default).err())
        .map(|note| format!("{note} Its branch `{branch}` was kept."))
}

/// Frees the working tree at `path`: a slot is cleared to `origin/<default>` for the next session, its uncommitted and
/// untracked files stashed under a message naming the slot and the branch, as when Harness hands a slot on (`clear_slot`);
/// any other is removed, and kept if it has uncommitted or untracked files.
fn clear_or_remove_worktree(cwd: &Path, path: &str, default: &str) -> Result<(), String> {
    let dir = Path::new(path);
    if !is_slot(dir) {
        return remove_worktree(cwd, path);
    }
    clear_slot(dir, &format!("origin/{default}")).map_err(|e| format!("The working tree at {path} was not freed: {}.", e.trim().trim_end_matches('.')))
}

/// Removes the linked working tree at `path`, never forcing. Untracked `.DS_Store` files (Finder writes them into any
/// folder it shows) are deleted first if they are all that is not committed. Err is a note on why it was kept.
fn remove_worktree(cwd: &Path, path: &str) -> Result<(), String> {
    let status = run("git", Path::new(path), &["status", "--porcelain", "-z", "--untracked-files=all"]).unwrap_or_default();
    let entries: Vec<&str> = status.split('\0').filter(|e| !e.is_empty()).collect();
    if !entries.is_empty() && entries.iter().all(|e| is_ds_store(e)) {
        for e in &entries {
            let _ = std::fs::remove_file(Path::new(path).join(&e[3..]));
        }
    }
    let removed = run("git", cwd, &["worktree", "remove", path]);
    if removed.is_ok() || !Path::new(path).exists() {
        return Ok(()); // Gone anyway (another git process removed it first) counts as removed.
    }
    // git checks the tree is clean, deregisters it, then deletes the folder; a file Finder writes meanwhile makes that
    // last step fail. A folder git no longer lists held only committed files, so it goes.
    let listed = run("git", cwd, &["worktree", "list", "--porcelain"]);
    if listed.is_ok_and(|l| !l.lines().filter_map(|l| l.strip_prefix("worktree ")).any(|w| real(Path::new(w)) == real(Path::new(path)))) {
        return std::fs::remove_dir_all(path).map_err(|e| format!("The folder {path} was left behind: {e}."));
    }
    Err(format!("The working tree at {path} was not removed: {}.", removed.err().unwrap_or_default().trim().trim_end_matches('.')))
}

/// Whether a `git status --porcelain` entry is an untracked `.DS_Store` file, which Finder writes into any folder it shows.
fn is_ds_store(entry: &str) -> bool {
    entry.strip_prefix("?? ").is_some_and(|f| Path::new(f).ends_with(".DS_Store"))
}

/// Whether the working tree at `path` has uncommitted changes or untracked files other than `.DS_Store`; true if git
/// cannot tell.
pub fn dirty(path: &Path) -> bool {
    run("git", path, &["status", "--porcelain", "-z", "--untracked-files=all"]).map_or(true, |s| s.split('\0').any(|e| !e.is_empty() && !is_ds_store(e)))
}

/// Whether the working tree `path` exists, has `branch` checked out and nothing uncommitted.
pub fn on_branch(path: &Path, branch: &str) -> bool {
    path.is_dir() && run("git", path, &["branch", "--show-current"]).is_ok_and(|b| b.trim() == branch) && !dirty(path)
}

/// The main checkout of the repository that holds `path`, also when `path` is a linked working tree.
pub fn main_checkout(path: &Path) -> Option<String> {
    let common = run("git", path, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).ok()?;
    Some(Path::new(common.trim()).parent()?.to_string_lossy().into_owned())
}

/// Whether `path` is a slot of a pool (`take_slot`): its folder is named `wt-<n>` or `wtc-<n>`, either followed by
/// `-<agent name>` (`slot_name`), or `agent-<n>` as in the old pools of one repository each (`sweep_pools`).
pub fn is_slot(path: &Path) -> bool {
    slot_number(path).is_some()
}

/// The `<n>` of a slot's name (`is_slot`).
fn slot_number(path: &Path) -> Option<usize> {
    slot_parts(path).map(|(_, n)| n)
}

/// The kind and the `<n>` of a slot's name (`is_slot`): `("wt", 2)` for `wt-2-odd-yak`, `("wtc", 1)` for `wtc-1`.
fn slot_parts(path: &Path) -> Option<(&'static str, usize)> {
    let name = path.file_name()?.to_str()?;
    ["wt", "wtc", "agent"].into_iter().find_map(|kind| {
        let rest = name.strip_prefix(kind)?.strip_prefix('-')?;
        let (n, agent) = rest.split_once('-').map_or((rest, None), |(n, a)| (n, Some(a)));
        let numbered = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
        (numbered && agent != Some("")).then(|| Some((kind, n.parse().ok()?))).flatten()
    })
}

/// Whether `a` and `b` are the same slot: the same pool folder and number, and the same agent's name or no agent's name
/// on one of them, as when a holder's record has the slot's name from before slots were named for agents. Under two
/// agents' names it changed hands in between (`rename_slot`), so the older name's record is stale.
pub fn same_slot(a: &Path, b: &Path) -> bool {
    let number = slot_number(a);
    let agents = [a, b].map(slot_agent);
    let agent_fits = agents[0].is_none() || agents[1].is_none() || agents[0] == agents[1];
    number.is_some() && number == slot_number(b) && agent_fits && a.parent().map(real) == b.parent().map(real)
}

/// The agent's name in a slot's name (`slot_name`), as `odd-yak` in `wt-2-odd-yak`; None for none.
fn slot_agent(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()?.splitn(3, '-').nth(2)
}

/// Free disk space below which Settings warn (macOS has quit the VPN app the phone connects through to free space at a
/// few GB free), conversations wait for a working tree and a pool grows no further.
pub const LOW_DISK: u64 = 10_000_000_000;

/// Bytes free to an ordinary user on the disk holding `path`.
pub fn free_space(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: a NUL-terminated path, and a zeroed struct that statvfs fills.
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(path.as_ptr(), &mut s) } == 0).then(|| u64::from(s.f_bavail) * u64::from(s.f_frsize))
}

/// The pool of the queue's workers, shared by every repository: `wt-<n>` folders (`slot_name`).
pub fn worker_pool(home: &Path) -> PathBuf {
    home.join("harness-harness/worktrees")
}

/// The pool of conversations (`harness worktree`), shared by every repository: `wtc-<n>` folders (`slot_name`).
pub fn conversation_pool(home: &Path) -> PathBuf {
    home.join("harness-harness/conversation-worktrees")
}

/// Where triagers read repository `main`: a detached working tree of it under `home`, named for its path.
pub fn triage_copy(home: &Path, main: &Path) -> PathBuf {
    home.join("harness-harness/triage").join(folder_key(main))
}

/// A folder name for the repository whose main checkout is `main`: its path with `/` as `-`, as
/// `Users-will-workspace-harness` for `/Users/will/workspace/harness`.
fn folder_key(main: &Path) -> String {
    main.to_string_lossy().trim_start_matches('/').replace('/', "-")
}

/// Puts the triage copy of repository `main` (`triage_copy`) at GitHub's default branch, making it first. Locked, so
/// `sweep_repo` never removes it. Nothing when `main` is no git repository with an `origin`.
pub fn update_triage_copy(home: &Path, main: &Path) -> Result<(), String> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let Some(default) = default_branch(main) else { return Ok(()) };
    let _one = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let copy = triage_copy(home, main);
    let target = format!("origin/{default}");
    run("git", main, &["fetch", "--quiet", "origin", &default])?;
    if copy.join(".git").exists() {
        run("git", &copy, &["checkout", "--quiet", "--force", "--detach", &target]).map(drop)
    } else {
        // A folder left from a removed working tree would make `worktree add` fail.
        let _ = run("git", main, &["worktree", "prune"]);
        run("git", main, &["worktree", "add", "--quiet", "--lock", "--detach", &copy.to_string_lossy(), &target]).map(drop)
    }
}

/// The name of the slot numbered `n` in pool `root` for the agent called `agent` (names.rs), as `wt-2-plucky-otter`;
/// `wt-2` for none.
fn slot_name(root: &Path, n: usize, agent: Option<&str>) -> PathBuf {
    let prefix = pool_kind(root);
    root.join(agent.map_or_else(|| format!("{prefix}-{n}"), |a| format!("{prefix}-{n}-{a}")))
}

/// The start of the names of pool `root`'s slots: `wtc` for the conversations' pool, `wt` for any other.
fn pool_kind(root: &Path) -> &'static str {
    if root.ends_with("conversation-worktrees") { "wtc" } else { "wt" }
}

/// Renames the slot at `slot` for its new holder, the agent called `agent` (`slot_name`), with `git worktree move`, and
/// returns its path. Refused while a program runs in it (`in_use`): that program's folder would vanish.
pub fn rename_slot(slot: &Path, agent: Option<&str>, in_use: bool) -> Result<PathBuf, String> {
    let (Some(n), Some(parent)) = (slot_number(slot), slot.parent()) else { return Err(format!("{} is not a working tree of a pool.", slot.display())) };
    let to = slot_name(parent, n, agent);
    if to == slot {
        return Ok(to);
    }
    if in_use {
        return Err(format!("A program is running in {}, so it keeps its name.", slot.display()));
    }
    let repo = main_checkout(slot).ok_or_else(|| format!("The repository of {} is gone.", slot.display()))?;
    run("git", Path::new(&repo), &["worktree", "move", &slot.to_string_lossy(), &to.to_string_lossy()])?;
    Ok(to)
}

/// The slots in pool `root`, lowest number first.
fn pool_slots(root: &Path) -> Vec<PathBuf> {
    let mut slots: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && is_slot(p)).collect();
    slots.sort_by_key(|p| slot_number(p));
    slots
}

/// Whether HEAD of the working tree at `path` is on a branch, local or GitHub's (`origin/…`): its commits are not
/// lost when the folder goes.
fn head_on_a_branch(path: &Path) -> bool {
    run("git", path, &["branch", "-a", "--contains", "HEAD", "--format=%(refname)"]).is_ok_and(|o| o.lines().any(|l| l.starts_with("refs/")))
}

/// Who or what keeps the slot at `slot` from being free, or None when it is free: a session `held` names, a process
/// running in it (`folders`, from `process_folders`), uncommitted files, or commits on no branch.
fn busy(slot: &Path, folders: &[PathBuf], held: &dyn Fn(&Path) -> Option<String>) -> Option<String> {
    let name = slot.file_name().unwrap_or_default().to_string_lossy();
    if let Some(who) = held(slot) {
        return Some(who);
    }
    if runs_in(folders, slot) {
        return Some(format!("a program running in {name}"));
    }
    if dirty(slot) {
        return Some(format!("uncommitted files in {name}"));
    }
    (!head_on_a_branch(slot)).then(|| format!("commits on no branch in {name}"))
}

/// What a take may do besides use a free slot, and for whom.
#[derive(Clone, Copy)]
pub struct Need<'a> {
    /// How many slots the pool keeps (Settings' Working trees, queue.rs `worker_pool_size` and
    /// `conversation_pool_size`); only a "do it now" take adds more.
    pub size: usize,
    /// "Do it now": add a slot above `size` when none is free, if the disk has `LOW_DISK` free.
    pub grow: bool,
    /// A conversation: wait while the disk has less than `LOW_DISK` free.
    pub disk: bool,
    /// The disk's free bytes now; None when unknown, which counts as enough.
    pub free: Option<u64>,
    /// The name of the agent the slot is for (names.rs), which the slot's folder takes (`slot_name`); None for none.
    pub agent: Option<&'a str>,
}

/// What a take gives: a slot, or why there is none yet.
#[derive(Debug, PartialEq)]
pub enum Take {
    Got(PathBuf),
    Wait(String),
}

/// Why a take waits for disk space, with `free` bytes left.
fn too_full(free: Option<u64>) -> String {
    format!("the disk is too full: {:.1} GB free, {} GB needed", free.unwrap_or(0) as f64 / 1e9, LOW_DISK / 1_000_000_000)
}

/// Takes a slot of pool `root` (shared by every repository) for the repository at `cwd`, checks `checkout` out there
/// and calls `hold` with it while the pool is still locked, so that `held` in the next take sees it. In order: a free
/// slot that last held this repository (the one with the wanted branch first), cleared with its build folders kept
/// (`clear_slot`); a new slot while the pool has fewer than `need.size`; a free slot of another repository, removed
/// there and added here; a slot above `need.size` when `need.grow` and the disk has room. Otherwise it waits, saying
/// who holds the slots or that the disk is too full. A slot is free when `busy` finds nothing. The slot is named for
/// `need.agent` (`slot_name`), renamed when it had another name.
pub fn take_slot(cwd: &Path, root: &Path, checkout: Checkout, need: Need, held: &dyn Fn(&Path) -> Option<String>, hold: &dyn Fn(&Path) -> Result<(), String>) -> Result<Take, String> {
    let room = need.free.is_none_or(|f| f >= LOW_DISK);
    if need.disk && !room {
        return Ok(Take::Wait(too_full(need.free)));
    }
    let _pool = lock_pool(root)?;
    let (slots, holders) = pool_holders(root, held)?;
    let default = default_branch(cwd).ok_or("The repository has no `origin/HEAD`, so its default branch is unknown.")?;
    let Some(slot) = choose_slot(cwd, root, &slots, &holders, checkout, &default, Need { grow: need.grow && room, ..need })? else {
        return Ok(Take::Wait(explain_wait(need, &holders)));
    };
    let take = check_out_and_hold(slot, checkout, &format!("origin/{default}"), held, hold)?;
    if let Take::Got(slot) = &take {
        caches::link_cargo_target(root, slot);
    }
    Ok(take)
}

/// Why a take that found no slot waits: the disk is too full for a growing take (`need.grow`), else who or what holds
/// each slot (`holders`).
fn explain_wait(need: Need, holders: &[Option<String>]) -> String {
    if need.grow { too_full(need.free) } else { all_in_use(holders) }
}

/// Frees local branch `branch` for `slot`, as git lets one working tree only have a branch
/// checked out: detaches it in the slot of a pool that has it, when that slot is free (`busy`). Err says who keeps it
/// there, or that a folder outside the pools has it.
fn detach_branch_elsewhere(slot: &Path, branch: &str, held: &dyn Fn(&Path) -> Option<String>) -> Result<(), String> {
    let Some(other) = find_tree_with_branch(slot, branch) else { return Ok(()) };
    if !is_slot(&other) {
        return Err(format!("Branch {branch} is checked out in {}; switch that folder to another branch first.", other.display()));
    }
    if let Some(who) = busy(&other, &process_folders()?, held) {
        let name = other.file_name().unwrap_or_default().to_string_lossy();
        return Err(format!("Branch {branch} is open in {name}, kept there by {who}."));
    }
    run("git", &other, &["checkout", "--quiet", "--detach"]).map(drop)
}

/// The working tree of `slot`'s repository, other than `slot`, that has local branch `branch` checked out.
fn find_tree_with_branch(slot: &Path, branch: &str) -> Option<PathBuf> {
    let list = run("git", slot, &["worktree", "list", "--porcelain"]).ok()?;
    let head = format!("branch refs/heads/{branch}");
    list.split("\n\n")
        .filter(|tree| tree.lines().any(|l| l == head))
        .filter_map(|tree| tree.lines().next()?.strip_prefix("worktree ").map(PathBuf::from))
        .find(|p| real(p) != real(slot))
}

/// Checks `checkout` out in `slot` (`check_out_in_slot`), a local branch first freed where another slot has it
/// (`detach_branch_elsewhere`, which asks `held` who keeps that slot), and calls `hold` with it.
fn check_out_and_hold(slot: PathBuf, checkout: Checkout, base: &str, held: &dyn Fn(&Path) -> Option<String>, hold: &dyn Fn(&Path) -> Result<(), String>) -> Result<Take, String> {
    if let Checkout::Branch(branch) = checkout {
        detach_branch_elsewhere(&slot, branch, held)?;
    }
    check_out_in_slot(&slot, checkout, base)?;
    hold(&slot)?;
    Ok(Take::Got(slot))
}

/// The slots of pool `root`, lowest number first, and who or what keeps each from being free (`busy`), None when free.
fn pool_holders(root: &Path, held: &dyn Fn(&Path) -> Option<String>) -> Result<(Vec<PathBuf>, Vec<Option<String>>), String> {
    let folders = process_folders()?;
    let slots = pool_slots(root);
    let holders = slots.iter().map(|s| busy(s, &folders, held)).collect();
    Ok((slots, holders))
}

/// How many slots of pool `root` are not free, by the same test a take uses (`busy`).
pub fn slots_in_use(root: &Path, held: &dyn Fn(&Path) -> Option<String>) -> Result<usize, String> {
    Ok(pool_holders(root, held)?.1.iter().flatten().count())
}

/// Why a take waits when every slot is held, naming who or what holds each (`holders`, from `busy`).
fn all_in_use(holders: &[Option<String>]) -> String {
    let names: Vec<&str> = holders.iter().flatten().map(String::as_str).collect();
    format!("all {} are in use: {}", holders.len(), names.join(", "))
}

/// Picks and readies the slot of pool `root` a take of the repository at `cwd` gets, in `take_slot`'s order, or None
/// when it must wait. `holders` is `busy`'s answer for each of `slots`; `need.grow`: a slot above `need.size` may be
/// added. A free slot is free of programs (`busy`), so it may be renamed for `need.agent`.
fn choose_slot(cwd: &Path, root: &Path, slots: &[PathBuf], holders: &[Option<String>], checkout: Checkout, default: &str, need: Need) -> Result<Option<PathBuf>, String> {
    let free: Vec<&PathBuf> = slots.iter().zip(holders).filter(|(_, h)| h.is_none()).map(|(s, _)| s).collect();
    if let Some(s) = own_free_slot(cwd, &free, checkout) {
        fetch_default(cwd, default);
        clear_slot(s, &format!("origin/{default}"))?;
        return rename_slot(s, need.agent, false).map(Some);
    }
    let named = |s: &Path| slot_number(s).map(|n| slot_name(root, n, need.agent)).unwrap_or_default();
    if let Some(s) = free.first().filter(|_| slots.len() >= need.size) {
        let path = named(s);
        move_slot_here(cwd, s, &path, default)?;
        return Ok(Some(path));
    }
    if slots.len() >= need.size && !need.grow {
        return Ok(None);
    }
    let taken: Vec<usize> = slots.iter().filter_map(|s| slot_number(s)).collect();
    let n = (1..).find(|n| !taken.contains(n) && !slot_name(root, *n, None).exists()).unwrap_or_default();
    let path = slot_name(root, n, need.agent);
    add_slot(cwd, &path, default)?;
    Ok(Some(path))
}

/// The slot of `free` whose repository is the one at `cwd`, the one with `checkout`'s branch checked out first.
fn own_free_slot<'a>(cwd: &Path, free: &[&'a PathBuf], checkout: Checkout) -> Option<&'a PathBuf> {
    let repo = real(cwd);
    let wanted = match checkout {
        Checkout::Branch(b) => Some(b),
        Checkout::Detached(_) => None,
    };
    let current = |s: &Path| run("git", s, &["branch", "--show-current"]).ok().map(|b| b.trim().to_string());
    free.iter().copied().filter(|s| main_checkout(s).is_some_and(|m| real(Path::new(&m)) == repo)).min_by_key(|s| current(s).as_deref() != wanted)
}

/// Removes the free slot `slot` from the repository it holds and adds it again to the one at `cwd`, as `path` (its name
/// for its new holder).
fn move_slot_here(cwd: &Path, slot: &Path, path: &Path, default: &str) -> Result<(), String> {
    let other = main_checkout(slot).ok_or_else(|| format!("The repository of {} is gone.", slot.display()))?;
    remove_worktree(Path::new(&other), &slot.to_string_lossy())?;
    add_slot(cwd, path, default)
}

/// Adds a working tree of the repository at `cwd` at `path`, detached at GitHub's tip of its `default` branch.
fn add_slot(cwd: &Path, path: &Path, default: &str) -> Result<(), String> {
    fetch_default(cwd, default);
    let _ = run("git", cwd, &["worktree", "prune"]);
    run("git", cwd, &["worktree", "add", "--quiet", "--detach", &path.to_string_lossy(), &format!("origin/{default}")]).map(drop)
}

/// Fetches the `default` branch of the repository at `cwd`; failing is fine. Only once a slot is chosen: a waiting take
/// tries again every few seconds.
fn fetch_default(cwd: &Path, default: &str) {
    let _ = run("git", cwd, &["fetch", "--quiet", "origin", default]);
}

/// Checks `checkout` out in `slot`: a pull request's branch detached at GitHub's tip; a local branch as it is; a new
/// branch from GitHub's of that name, or from `base` when GitHub has none.
fn check_out_in_slot(slot: &Path, checkout: Checkout, base: &str) -> Result<(), String> {
    let git = |args: &[&str]| run("git", slot, args);
    match checkout {
        Checkout::Detached(b) => {
            let _ = git(&["fetch", "--quiet", "origin", b]);
            git(&["checkout", "--quiet", "--detach", &format!("origin/{b}")])?;
        }
        Checkout::Branch(b) if git(&["rev-parse", "--verify", "--quiet", &format!("refs/heads/{b}")]).is_ok() => {
            git(&["checkout", "--quiet", b])?;
        }
        Checkout::Branch(b) => {
            let _ = git(&["fetch", "--quiet", "origin", b]);
            let remote = format!("refs/remotes/origin/{b}");
            let from = if git(&["rev-parse", "--verify", "--quiet", &remote]).is_ok() { remote.as_str() } else { base };
            git(&["checkout", "--quiet", "--no-track", "-b", b, from])?;
        }
    }
    Ok(())
}

/// Gives back the slot at `slot` for the next take, when no process runs in it (`in_use`) and its commits are on a
/// branch. Uncommitted files are stashed first (`clear_slot`, at the commit it is on). A slot numbered above `size`
/// (how many slots pool `root` keeps), or not in pool `root` (an old pool's), is removed. Err says why it was kept.
pub fn release_slot(root: &Path, size: usize, slot: &Path, in_use: bool) -> Result<(), String> {
    if in_use {
        return Err("a program is running in it, or Harness could not tell".into());
    }
    if dirty(slot) {
        clear_slot(slot, "HEAD")?;
    }
    if !head_on_a_branch(slot) {
        return Err("its commits are on no branch".into());
    }
    let parent = slot.parent().ok_or("A slot has a parent folder.")?;
    if stays_in_pool(root, size, parent, slot) {
        return Ok(());
    }
    remove_slot(parent, slot)
}

/// Whether the slot at `slot`, in folder `parent`, is one of the first `size` slots of pool `root`.
fn stays_in_pool(root: &Path, size: usize, parent: &Path, slot: &Path) -> bool {
    real(parent) == real(root) && slot_number(slot).is_some_and(|n| n <= size)
}

/// Removes the slot at `slot` of the pool in `parent` from its repository, holding that pool.
fn remove_slot(parent: &Path, slot: &Path) -> Result<(), String> {
    let _pool = lock_pool(parent)?;
    let repo = main_checkout(slot).ok_or("Its repository is gone.")?;
    remove_worktree(Path::new(&repo), &slot.to_string_lossy())
}

/// Runs `git clean -fdX` (ignored files only: build folders) in every free slot of the pools `roots`, and removes the
/// build caches no held slot works with (`caches::clear`). Returns the disk's free bytes before and after.
pub fn clean_pools(roots: &[PathBuf], held: &dyn Fn(&Path) -> Option<String>) -> (Option<u64>, Option<u64>) {
    let disk = roots.first().and_then(|r| r.ancestors().find(|a| a.exists())).map(Path::to_path_buf).unwrap_or_default();
    let before = free_space(&disk);
    let folders = process_folders().unwrap_or_default();
    for root in roots {
        let Ok(_pool) = lock_pool(root) else { continue };
        let slots = pool_slots(root);
        let (kept, free): (Vec<&PathBuf>, Vec<&PathBuf>) = slots.iter().partition(|s| busy(s, &folders, held).is_some());
        for slot in free {
            let _ = run("git", slot, &["clean", "-fdXq"]);
        }
        caches::clear(root, &kept);
    }
    (before, free_space(&disk))
}

/// Removes the free slots that are not to stay: in pool `root`, those numbered above `size`; and every free slot
/// of the old pools of one repository each (`root/<repository>/wt-<n>` or `agent-<n>`), with the old pool's folder once
/// empty. A held one goes when it is given back (`release_slot`). Returns a line for each slot that failed to go.
pub fn sweep_pools(root: &Path, size: usize, held: &dyn Fn(&Path) -> Option<String>) -> Vec<String> {
    let folders = process_folders().unwrap_or_default();
    let old: Vec<PathBuf> = std::fs::read_dir(root).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir() && !is_slot(p)).collect();
    let mut notes = Vec::new();
    let mut sweep = |pool: &Path, slots: Vec<PathBuf>| {
        let Ok(_pool) = lock_pool(pool) else { return };
        for slot in slots.iter().filter(|s| busy(s, &folders, held).is_none()) {
            if let Err(e) = main_checkout(slot).ok_or("Its repository is gone.".to_string()).and_then(|r| remove_worktree(Path::new(&r), &slot.to_string_lossy())) {
                notes.push(e);
            }
        }
    };
    sweep(root, pool_slots(root).into_iter().filter(|s| slot_number(s).is_some_and(|n| n > size)).collect());
    for dir in old {
        sweep(&dir, pool_slots(&dir));
        let _ = std::fs::remove_file(dir.join(".slots.lock"));
        let _ = std::fs::remove_dir(&dir);
    }
    notes
}

/// Holds the pool of `root` for one take or release at a time, across processes (the app and `harness` commands);
/// let go when the file is dropped.
fn lock_pool(root: &Path) -> Result<std::fs::File, String> {
    use std::os::fd::AsRawFd;
    std::fs::create_dir_all(root).map_err(|e| format!("Could not make {}: {e}", root.display()))?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(root.join(".slots.lock")).map_err(|e| e.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(format!("Could not lock the working trees in {}.", root.display()));
    }
    Ok(file)
}

/// The current folder of every process of this user, from one `lsof`.
pub fn process_folders() -> Result<Vec<PathBuf>, String> {
    run("lsof", Path::new("/"), &["-a", "-d", "cwd", "-Fn"]).map(|o| o.lines().filter_map(|l| l.strip_prefix('n')).map(PathBuf::from).collect())
}

/// Whether any of `folders` (as `process_folders` gives them) is `path` or inside it.
pub fn runs_in(folders: &[PathBuf], path: &Path) -> bool {
    let path = real(path);
    folders.iter().any(|f| f.starts_with(&path))
}

/// Detaches the slot at `slot` onto `base` and removes its untracked files, keeping ignored ones (build folders such as
/// `src-tauri/target` and `node_modules`) for the next session. Uncommitted work is stashed first, under a message that
/// names the branch; commits stay on their branch.
fn clear_slot(slot: &Path, base: &str) -> Result<(), String> {
    let git = |args: &[&str]| run("git", slot, args);
    if dirty(slot) {
        let on = git(&["branch", "--show-current"]).ok().map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
        let on = on.map_or_else(|| "a detached HEAD".to_string(), |b| format!("branch {b}"));
        git(&["stash", "push", "-u", "-m", &format!("harness: left in {} on {on}", slot.display())])?;
    }
    git(&["checkout", "--quiet", "--detach", base])?;
    git(&["clean", "-fdq"]).map(|_| ())
}

/// Applies, in the working tree `slot`, the newest stash whose message contains `mark` (as `clear_slot` names it), then
/// drops it. Ok(false) when there is none; Err when it does not apply cleanly, and the stash stays.
pub fn pop_stash(slot: &Path, mark: &str) -> Result<bool, String> {
    let list = || run("git", slot, &["stash", "list", "--format=%gd %H %gs"]);
    let found = list()?.lines().find(|l| l.contains(mark)).and_then(|l| l.split(' ').nth(1)).map(str::to_string);
    let Some(sha) = found else { return Ok(false) };
    run("git", slot, &["stash", "apply", "--quiet", &sha])?;
    // Found again by its commit: another session may have stashed meanwhile and moved its number.
    if let Some(entry) = list()?.lines().find(|l| l.split(' ').nth(1) == Some(&sha)).and_then(|l| l.split(' ').next()) {
        run("git", slot, &["stash", "drop", "--quiet", entry])?;
    }
    Ok(true)
}

/// What a slot is taken for: a branch checked out there (made from the default branch if it does not exist), or a
/// branch on GitHub checked out detached, for a session working on a pull request whose branch may be checked out in
/// another working tree.
#[derive(Clone, Copy)]
pub enum Checkout<'a> {
    Branch(&'a str),
    Detached(&'a str),
}

/// Whether merging `tip` into `base` would change nothing: everything on `tip` is already in `base`.
fn adds_nothing(cwd: &Path, base: &str, tip: &str) -> bool {
    let git = |args: &[&str]| run("git", cwd, args);
    let (Ok(merged), Ok(tree)) = (git(&["merge-tree", "--write-tree", base, tip]), git(&["rev-parse", &format!("{base}^{{tree}}")])) else {
        return false; // Conflicts exit non-zero.
    };
    merged.lines().next() == Some(tree.trim())
}

/// Removes every linked working tree of the git repositories at `folders` that loses nothing, is merged into the default
/// branch, has not changed for a day, is not in use and has no open pull request; and its local branch. Local only:
/// nothing on GitHub changes. A working tree that is one of `folders` stays. Returns a line for each tree removed and for
/// each merged one kept.
pub fn sweep(folders: &[String]) -> Vec<String> {
    let _one_at_a_time = CLEAN_UP.lock().unwrap_or_else(|e| e.into_inner());
    let keep: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
    // One lsof for the whole sweep.
    let cwds = process_folders();
    let in_use = |p: &Path| cwds.as_ref().map(|c| runs_in(c, p)).map_err(Clone::clone);
    let mut repos = Vec::new();
    let mut notes = Vec::new();
    for folder in folders {
        let cwd = Path::new(folder);
        // Each repository once, however many of its folders are listed.
        let Ok(common) = run("git", cwd, &["rev-parse", "--path-format=absolute", "--git-common-dir"]) else { continue };
        if repos.contains(&common) {
            continue;
        }
        repos.push(common);
        let prs = std::cell::OnceCell::new();
        let open_pr = |branch: &str| {
            prs.get_or_init(|| run("gh", cwd, &["pr", "list", "--state", "open", "--limit", "1000", "--json", "headRefName", "--jq", ".[].headRefName"]))
                .clone()
                .map(|o| o.lines().any(|l| l == branch))
        };
        notes.extend(sweep_repo(cwd, &keep, SystemTime::now(), &in_use, &open_pr));
    }
    notes
}

/// One repository's part of `sweep`. `keep`: folders never removed. `in_use(path)` and `open_pr(branch)`: an Err keeps the tree.
fn sweep_repo(
    cwd: &Path,
    keep: &[PathBuf],
    now: SystemTime,
    in_use: &dyn Fn(&Path) -> Result<bool, String>,
    open_pr: &dyn Fn(&str) -> Result<bool, String>,
) -> Vec<String> {
    let git = |args: &[&str]| run("git", cwd, args);
    let Some(default) = default_branch(cwd) else { return Vec::new() };
    let _ = git(&["fetch", "--quiet", "origin", &default]);
    let base = format!("origin/{default}");
    let mut notes = Vec::new();
    // The first entry is the main working tree, never removed.
    for entry in git(&["worktree", "list", "--porcelain"]).unwrap_or_default().split("\n\n").skip(1) {
        let field = |k: &str| entry.lines().find_map(|l| l.strip_prefix(k));
        let (Some(path), Some(sha)) = (field("worktree "), field("HEAD ")) else { continue };
        let branch = field("branch refs/heads/");
        let p = Path::new(path);
        // Slots are reused, not swept: see `take_slot` and `release_slot`.
        if !p.is_dir() || field("locked").is_some() || is_slot(p) || keep.iter().any(|k| real(k) == real(p)) {
            continue;
        }
        // A detached working tree counts by its commit.
        if git(&["merge-base", "--is-ancestor", sha, &base]).is_err() && !adds_nothing(cwd, &base, sha) {
            continue; // Work not yet merged: no note.
        }
        let name = branch.map_or_else(|| format!("The working tree at {path}"), |b| format!("The working tree at {path} (branch `{b}`)"));
        let kept = if !quiet_for_a_day(p, now) {
            Some("it changed in the last 24 hours".to_string())
        } else if in_use(p) != Ok(false) {
            Some("a program has it open, or Harness could not tell".into())
        } else if branch.is_some_and(|b| open_pr(b) != Ok(false)) {
            Some("its branch has an open pull request, or Harness could not tell".into())
        } else {
            remove_worktree(cwd, path).err()
        };
        match kept {
            Some(why) => notes.push(format!("{name} is merged into `{default}` but was kept: {why}")),
            None => {
                let _ = branch.map(|b| git(&["branch", "-D", b]));
                notes.push(format!("{name} was removed: it was merged into `{default}` and unused for a day."));
            }
        }
    }
    notes
}

/// Whether the working tree at `path` has not changed for 24 hours before `now`, by its git files: HEAD, index and the
/// log of HEAD. False if that cannot be read.
fn quiet_for_a_day(path: &Path, now: SystemTime) -> bool {
    let Ok(dir) = run("git", path, &["rev-parse", "--absolute-git-dir"]) else { return false };
    let newest = ["HEAD", "index", "logs/HEAD"].iter().filter_map(|f| std::fs::metadata(Path::new(dir.trim()).join(f)).and_then(|m| m.modified()).ok()).max();
    newest.is_some_and(|t| now.duration_since(t).is_ok_and(|d| d >= Duration::from_secs(24 * 3600)))
}

/// `p` with symbolic links resolved (on macOS /var is /private/var), or as given if it does not exist.
pub fn real(p: &Path) -> PathBuf {
    p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
}

/// `text` for a URL path: `/` kept between segments, every other byte outside the unreserved set percent-encoded,
/// since git allows `#`, `%` and `?` in a branch name.
fn url_path(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The pull request's GitHub page, asked of `gh` rather than taken from the window, so only that is opened.
pub fn pull_request_url(cwd: &Path, number: u32) -> Result<String, String> {
    let url = run("gh", cwd, &["pr", "view", &number.to_string(), "--json", "url", "--jq", ".url"])?;
    let url = url.trim();
    if !url.starts_with("https://") {
        return Err("This pull request has no web address.".into());
    }
    Ok(url.into())
}

/// `owner/name` of every GitHub repository the signed-in `gh` user owns, then of each of their
/// organisations. An organisation whose list fails (SSO not authorised, say) is skipped.
///
/// shortcut: at most 200 repositories per owner, fetched one owner after another, once each time the
/// dialog opens; page through them or cache the list if someone has more or it gets slow.
pub fn repo_suggestions(home: &Path) -> Result<Vec<String>, String> {
    let list = |owner: Option<&str>| {
        let mut args = vec!["repo", "list"];
        args.extend(owner);
        args.extend(["--limit", "200", "--json", "nameWithOwner", "--jq", ".[].nameWithOwner"]);
        run("gh", home, &args)
    };
    let mut out = list(None)?;
    for org in run("gh", home, &["org", "list"])?.lines().filter(|l| !l.is_empty()) {
        out += &list(Some(org)).unwrap_or_default();
    }
    Ok(out.lines().map(String::from).collect())
}

/// Restricted edit distance: insertions, deletions, substitutions and swaps of neighbours.
fn edit_distance(a: &[char], b: &[char]) -> usize {
    let mut d: Vec<Vec<usize>> = (0..=a.len()).map(|i| (0..=b.len()).map(|j| if i == 0 { j } else if j == 0 { i } else { 0 }).collect()).collect();
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// How many typos a query of `len` letters may hold and still match: none under 3 letters, one under 5, two from 5.
fn count_allowed_typos(len: usize) -> usize {
    match len {
        0..3 => 0,
        3..5 => 1,
        _ => 2,
    }
}

/// Whether every letter of `query` appears in `text`, in order, with gaps allowed.
fn has_letters_in_order(query: &[char], text: &[char]) -> bool {
    let mut rest = text.iter();
    query.iter().all(|c| rest.any(|t| t == c))
}

/// Whether the start of `text`, cut to the length of `query` or one letter either side, is at most
/// `max_typos` edits from `query`.
fn starts_within_typos(query: &[char], text: &[char], max_typos: usize) -> bool {
    let n = query.len();
    [n.saturating_sub(1), n, n + 1].iter().any(|&len| edit_distance(query, &text[..len.min(text.len())]) <= max_typos)
}

/// How well `repo` matches the lowercase `query`, 0 best, or `None` when it does not match at all.
fn rate_repo(query: &str, repo: &str) -> Option<u8> {
    let full = repo.to_lowercase();
    let name = full.split_once('/').map_or(full.as_str(), |(_, n)| n);
    let query_chars: Vec<char> = query.chars().collect();
    let full_chars: Vec<char> = full.chars().collect();
    if name.starts_with(query) {
        return Some(0);
    }
    if full.contains(query) {
        return Some(1);
    }
    if has_letters_in_order(&query_chars, &full_chars) {
        return Some(2);
    }
    let max_typos = count_allowed_typos(query_chars.len());
    let name_chars: Vec<char> = name.chars().collect();
    let starts_near = |text: &[char]| starts_within_typos(&query_chars, text, max_typos);
    (max_typos > 0 && (starts_near(&full_chars) || starts_near(&name_chars))).then_some(3)
}

/// The repositories in `repos` that match `query`, best first, ignoring case: the name starts with the
/// query; owner/name contains it; its letters appear in order with gaps; or owner/name or the name
/// starts within a few typos of it (see `count_allowed_typos`). Ties keep the order of `repos`.
pub fn rank_repos(query: &str, repos: Vec<String>) -> Vec<String> {
    let query = query.to_lowercase();
    let mut ranked: Vec<(u8, String)> = repos.into_iter().filter_map(|repo| Some((rate_repo(&query, &repo)?, repo))).collect();
    // Stable, so ties keep the input order.
    ranked.sort_by_key(|(tier, _)| *tier);
    ranked.into_iter().map(|(_, repo)| repo).collect()
}

/// The folder name a clone of `repo` gets, if `repo` is `owner/name` or an https, git@ or ssh clone
/// URL. Anything else, including text starting with `-` or holding whitespace, is refused.
pub fn repo_name(repo: &str) -> Result<&str, String> {
    let bad = || format!("Enter owner/name or a clone URL (https://, git@ or ssh://), not \"{repo}\".");
    let word = |s: &str| !s.is_empty() && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    if repo.starts_with('-') || repo.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(bad());
    }
    let name = if ["https://", "git@", "ssh://"].iter().any(|p| repo.starts_with(p)) {
        let last = repo.trim_end_matches('/').rsplit(['/', ':']).next().unwrap_or("");
        last.strip_suffix(".git").unwrap_or(last)
    } else {
        match repo.split_once('/') {
            Some((owner, name)) if word(owner) && word(name) => name,
            _ => return Err(bad()),
        }
    };
    if word(name) { Ok(name) } else { Err(bad()) }
}

/// Whether the `origin` remote of the repository at `cwd` is GitHub's `repo` (`owner/name`, any case),
/// in https, git@ or ssh form, with or without `.git`.
pub fn origin_is(cwd: &Path, repo: &str) -> bool {
    origin_owner_name(cwd).is_some_and(|o| o.eq_ignore_ascii_case(repo))
}

/// `owner/name` of the `origin` remote of the repository at `cwd`; `None` when there is no such remote.
pub fn origin_owner_name(cwd: &Path) -> Option<String> {
    let url = run("git", cwd, &["remote", "get-url", "origin"]).ok()?;
    let o = owner_name(&url);
    o.split_once('/').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()).then_some(o)
}

/// `owner/name` of a GitHub remote URL in https, git@ or ssh form, with or without `.git`.
pub fn owner_name(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let mut parts = url.rsplit(['/', ':']);
    let (name, owner) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    format!("{owner}/{name}")
}

/// Clones `repo` into `dest` with `gh repo clone`, never waiting for input: no stdin, no gh or git
/// prompts, and ssh in batch mode. A failure gives the last line gh or git printed.
pub fn clone(repo: &str, dest: &Path) -> Result<(), String> {
    let out = Command::new("gh")
        .arg("repo")
        .arg("clone")
        .arg("--")
        .arg(repo)
        .arg(dest)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes")
        .output()
        .map_err(|e| match e.kind() {
            ErrorKind::NotFound => "`gh` is not installed or not on the app's PATH.".to_string(),
            _ => e.to_string(),
        })?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("Cloning failed.").trim().to_string())
}

mod caches;
pub use caches::{cache_sizes, slot_cache, CacheSize};

#[cfg(test)]
mod tests;
