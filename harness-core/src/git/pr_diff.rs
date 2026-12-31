//! A pull request's diff, files and commits.

use super::*;

/// The fields of `gh pr view` that `pull_request_status` returns, plus the check rollup it reads `checks` from.
const STATUS_FIELDS: &str = "number,title,body,headRefName,headRefOid,baseRefName,url,state,isDraft,mergeable,mergeStateStatus,statusCheckRollup,autoMergeRequest";

/// Pull request `n` as one `gh pr view` call gives `fields`, stopped while GitHub's rate limit is used up.
fn view_pull_request(cwd: &Path, n: &str, fields: &str) -> Result<Value, String> {
    limited()?;
    let out = limit(cwd, run("gh", cwd, &["pr", "view", n, "--json", fields]))?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

/// What one `gh pr view` call tells of pull request `number`, in about a second: number, title, body, headRefName, headRefOid,
/// baseRefName, url, state, isDraft, mergeable, mergeStateStatus and autoMergeRequest as `gh pr view` returns them, and
/// `checks` as `pull_request_diff` gives them, with each running job's name for its step.
pub fn pull_request_status(cwd: &Path, number: u32) -> Result<Value, String> {
    let mut pr = view_pull_request(cwd, &number.to_string(), STATUS_FIELDS)?;
    let rollup = pr.as_object_mut().and_then(|o| o.remove("statusCheckRollup"));
    let rollup = rollup.as_ref().and_then(Value::as_array).map_or(&[][..], |v| v);
    pr["checks"] = checks(rollup, &pr["headRefOid"]);
    pr["checks"]["runs"] = runs(rollup, |_| None);
    Ok(pr)
}

/// One pull request's number, title, body, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, autoMergeRequest,
/// mergeStateStatus, createdAt and author (`{login, name}`) as `gh pr view` returns them, with `autoMergeAllowed`: whether the
/// repository allows auto-merge, `reviewRequested`: whether review is
/// asked of the `gh` user, `mine`: whether the `gh` user wrote it, `reviewers` as `reviewers` gives it (null if that call failed),
/// `checks` as `pull_requests` gives it, plus `runs` as `runs` gives it, `commits` as `commits` gives it (null if that failed), and
/// `files`: the unified diff `gh pr diff` prints, as `parse_diff` parses it, or when GitHub refuses that for its size,
/// GitHub's list of the files as `listed_files` reads it, `lacksScreenshots` as `pull_requests` gives it, and `mergeBlock` as `merge_block_value` gives it.
/// After the first `gh pr view`, the calls that do not depend on each other run at once.
pub fn pull_request_diff(cwd: &Path, number: u32) -> Result<Value, String> {
    let n = number.to_string();
    let fields = "number,title,body,headRefName,headRefOid,baseRefName,url,state,isDraft,mergeable,mergeStateStatus,statusCheckRollup,author,autoMergeRequest,createdAt,reviewDecision";
    let mut pr = view_pull_request(cwd, &n, fields)?;
    let rollup = pr.as_object_mut().and_then(|o| o.remove("statusCheckRollup"));
    let rollup = rollup.as_ref().and_then(Value::as_array).map_or(&[][..], |v| v);
    let review = pr.as_object_mut().and_then(|o| o.remove("reviewDecision")).unwrap_or_default();
    let (base, head) = (pr["baseRefName"].as_str().unwrap_or_default(), pr["headRefName"].as_str().unwrap_or_default());
    let view = &pr;
    let (mine, reviewers, commits, runs, requested, allowed, files) = std::thread::scope(|s| {
        // If the login can't be read, `mine` is false and GitHub's refusal shows instead.
        let mine = s.spawn(|| viewer(cwd).is_ok_and(|me| view["author"]["login"] == me.as_str()));
        let reviewers = s.spawn(|| reviewers(cwd, &n).unwrap_or(Value::Null));
        let commits = s.spawn(|| commits(cwd, &n, base, head).unwrap_or(Value::Null));
        // One REST call per running Actions job, for its current step; only here, not in the list poll.
        let runs = s.spawn(|| runs(rollup, |job| read_running_step(cwd, job)));
        let requested = s.spawn(|| ask_review_requested(cwd, number));
        let allowed = s.spawn(|| ask_auto_merge_allowed(cwd));
        // Fetched after headRefOid, so the diff may be newer than it; then the merge is refused, which is safe.
        let files = read_files_and_merge_block(cwd, &n, view, review.as_str().unwrap_or_default(), rollup);
        (joined(mine), joined(reviewers), joined(commits), joined(runs), joined(requested), joined(allowed), files)
    });
    let (lacks_screenshots, merge_block, files) = files?;
    pr["mine"] = mine.into();
    pr["reviewers"] = reviewers;
    pr["commits"] = commits;
    pr["checks"] = checks(rollup, &pr["headRefOid"]);
    pr["checks"]["runs"] = runs;
    pr["files"] = files;
    pr["lacksScreenshots"] = lacks_screenshots.into();
    pr["mergeBlock"] = merge_block;
    pr["autoMergeAllowed"] = allowed.into();
    pr["reviewRequested"] = requested.into();
    Ok(pr)
}

/// `(lacksScreenshots, mergeBlock, files)` of pull request `n`, `pr` (`gh pr view`'s answer, whose `reviewDecision` is `review`
/// and status rollup `rollup`): the files as `read_diff_files` gives them, then what needs them.
fn read_files_and_merge_block(cwd: &Path, n: &str, pr: &Value, review: &str, rollup: &[Value]) -> Result<(bool, Value, Value), String> {
    let files = read_diff_files(cwd, n)?;
    // A renamed file counts under its old path too.
    let paths = files.as_array().into_iter().flatten().flat_map(|f| [&f["path"], &f["from"]]).filter_map(Value::as_str);
    let merge_block = merge_block_value(cwd, pr, review, rollup, paths);
    Ok((needs_screenshots(&files, pr["body"].as_str().unwrap_or_default()), merge_block, files))
}

/// What the thread `handle` returned, or its panic carried on.
fn joined<T>(handle: std::thread::ScopedJoinHandle<'_, T>) -> T {
    handle.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

/// The step that running Actions job `job` is at, or None when it has none or cannot be read: one REST call per job.
fn read_running_step(cwd: &Path, job: &str) -> Option<String> {
    let path = format!("repos/{{owner}}/{{repo}}/actions/jobs/{job}");
    let out = run("gh", cwd, &["api", &path, "--jq", r#"[.steps[]? | select(.status == "in_progress") | .name][0] // """#]).ok()?;
    Some(out.trim().to_string()).filter(|s| !s.is_empty())
}

/// Pull request `n`'s files for `pull_request_diff`: its unified diff, parsed, through the REST form of `gh pr diff`, which
/// first looks the pull request up with a GraphQL call.
fn read_diff_files(cwd: &Path, n: &str) -> Result<Value, String> {
    match pull_request_diff_text(cwd, n) {
        Ok(diff) => Ok(files_value(&diff)),
        // Too large for GitHub's diff: the files one by one, as GitHub lists them.
        Err(e) if diff_too_large(&e) => Ok(serde_json::to_value(listed_files(&changed_files(cwd, n)?, CAPPED)).unwrap_or_default()),
        Err(e) => Err(e),
    }
}

/// Whether a pull request with `files`, as `read_diff_files` gives them, changes an interface file and its `body` neither
/// shows it nor says why not.
fn needs_screenshots(files: &Value, body: &str) -> bool {
    let changes_ui = files.as_array().into_iter().flatten().filter_map(|f| f["path"].as_str()).any(is_ui_file);
    changes_ui && !shows_or_explains(body)
}

/// Whether review of pull request `number` is asked of the `gh` user. review-requested also matches a team the user is on;
/// GitHub drops the request once they review. A search for the repository, not this pull request, so a minute's answer
/// serves every one opened.
fn ask_review_requested(cwd: &Path, number: u32) -> bool {
    let requested = cached(cwd, "requested", Duration::from_secs(60), || {
        let out = run("gh", cwd, &["pr", "list", "--search", "review-requested:@me", "--state", "open", "--json", "number", "--limit", "100"])?;
        serde_json::from_str(&out).map_err(|e| e.to_string())
    });
    requested.ok().and_then(|v| v.as_array().map(|prs| prs.iter().any(|p| p["number"] == number))).unwrap_or(false)
}

/// Whether the repository allows auto-merge; a repository setting, so asked once an hour, not per pull request.
fn ask_auto_merge_allowed(cwd: &Path) -> bool {
    let allowed = cached(cwd, "auto-merge", Duration::from_secs(3600), || {
        // GraphQL, not `gh repo view` (older gh lacks the field) or REST (it leaves allow_auto_merge out for non-admins).
        let query = "query($owner:String!,$name:String!){repository(owner:$owner,name:$name){autoMergeAllowed}}";
        let out = run("gh", cwd, &["api", "graphql", "-F", "owner={owner}", "-F", "name={repo}", "-f", &format!("query={query}"), "--jq", ".data.repository.autoMergeAllowed"])?;
        serde_json::from_str(out.trim()).map_err(|e| e.to_string())
    });
    allowed.ok() == Some(Value::Bool(true))
}

/// Pull request `n`'s unified diff, as `gh pr diff` prints it: its REST form, as `gh pr diff` first looks the pull
/// request up with a GraphQL call.
pub(super) fn pull_request_diff_text(cwd: &Path, n: &str) -> Result<String, String> {
    run("gh", cwd, &["api", "-H", "Accept: application/vnd.github.diff", &format!("repos/{{owner}}/{{repo}}/pulls/{n}")])
}

/// Whether `err` is GitHub refusing a pull request's diff for its size (over 300 files or 20,000 lines).
pub fn diff_too_large(err: &str) -> bool {
    http_status(err) == Some(406) || err.contains("exceeded the maximum")
}

/// Pull request `n`'s files as GitHub's `pulls/{n}/files` lists them: `{filename, previous_filename, status, additions,
/// deletions, patch}`, with `patch` missing for a binary file or one too large for GitHub to send.
pub(super) fn changed_files(cwd: &Path, n: &str) -> Result<Vec<Value>, String> {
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
pub(super) fn patch_text(e: &Value) -> String {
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
pub(super) fn listed_file(cwd: &Path, n: &str, path: &str) -> Result<Option<DiffFile>, String> {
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
pub(super) fn commits(cwd: &Path, n: &str, base: &str, head: &str) -> Result<Value, String> {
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
