use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, State};

use crate::db;
use crate::{Db, with_db, home};
use crate::{git, queue, sessions, usage, workspace};

/// The tokens spent on the pull request whose branch is `path` (usePoll's name for it) in the repository at `cwd`, as
/// `usage::pull_request_tokens` counts them, in the transcript folders of that repository, its working tree for the branch,
/// and its project's first folder and own folder: the sessions of the queue workers on the branch, and what was written on
/// the branch in the repository or its working trees.
#[tauri::command]
pub(crate) async fn pull_request_tokens(app: AppHandle, cwd: String, path: String) -> Result<[u64; 4], String> {
    let home = home(&app)?;
    let claude = home.join(".claude");
    let projects = with_db(&app.state::<Db>(), |c| db::list_projects(c, false))?;
    let sessions = with_db(&app.state::<Db>(), |c| db::branch_sessions(c, &path))?;
    tauri::async_runtime::spawn_blocking(move || {
        let tree = git::repo(Path::new(&cwd))?.worktrees.into_iter().find(|w| w.branch.as_ref() == Some(&path)).map(|w| w.path);
        let project = projects.iter().find(|p| p.project_contexts.iter().any(|f| f.path == cwd));
        let own = project.map(|p| workspace::root(&home).join(&p.id).to_string_lossy().into_owned());
        let first = project.and_then(|p| p.project_contexts.first()).map(|f| f.path.clone());
        // Both pools, shared by every repository; the branch tells this pull request's sessions apart.
        let trees = harness_core::harness_folder(&home).to_string_lossy().into_owned();
        let dirs: Vec<PathBuf> = [Some(cwd.clone()), tree, first, own].into_iter().flatten().map(|f| sessions::records_dir(&claude, &f)).collect();
        usage::pull_request_tokens(&app.state::<usage::TokenScans>(), &dirs, &cwd, &path, &trees, &sessions)
    })
    .await
    .map_err(|e| e.to_string())?
}

// Async and on a blocking thread, so a slow `git` or `gh` never holds up the window or other commands.
#[tauri::command]
pub(crate) async fn git_repo(cwd: String) -> Result<git::Repo, String> {
    tauri::async_runtime::spawn_blocking(move || git::repo(Path::new(&cwd))).await.map_err(|e| e.to_string())?
}

/// The folder's `origin` remote URL; None when it has no `origin` or is not a git repository.
#[tauri::command]
pub(crate) async fn origin_url(cwd: String) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || git::run("git", Path::new(&cwd), &["remote", "get-url", "origin"]).ok().map(|u| u.trim().to_string()))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub(crate) async fn commented_pull_requests(cwd: String) -> Result<Vec<u64>, String> {
    tauri::async_runtime::spawn_blocking(move || git::commented_pull_requests(Path::new(&cwd))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn pull_requests(app: AppHandle, cwd: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || mark_folder_prs(&app.state::<Db>(), &cwd, git::pull_requests_with_merged(Path::new(&cwd))?))
        .await
        .map_err(|e| e.to_string())?
}

/// `prs` with `readyToMerge` on each (queue.rs `mark_ready`), from the queue as it is now of the project whose folders
/// hold `cwd`, `agentProject` on those a Harness agent opened (queue.rs `mark_agent_projects`), and `lacksScreenshots` only on
/// those of a project in Production (queue.rs `hold_only_in_production`). `prs` is a copy of
/// git.rs's cached list, so the cache never keeps a mark that the queue has since changed.
fn mark_folder_prs(db: &Db, cwd: &str, mut prs: serde_json::Value) -> Result<serde_json::Value, String> {
    let projects = with_db(db, |c| db::list_projects(c, true))?;
    let items = with_db(db, db::all_queue_items)?;
    let project = projects.iter().find(|p| p.project_contexts.iter().any(|f| f.path == cwd)).map_or("", |p| p.id.as_str());
    queue::mark_agent_projects_in(db, cwd, &mut prs)?;
    queue::hold_only_in_production(&mut prs, &projects, project);
    queue::mark_ready(&mut prs, &queue::busy_branches(&items, project));
    Ok(prs)
}

/// The judge's verdicts on open pull requests (queue.rs `judge_prs`), for the 🤖 on those it may merge.
#[tauri::command(async)]
pub(crate) fn pr_verdicts(db: State<'_, Db>) -> Result<Vec<db::Verdict>, String> {
    with_db(&db, db::verdicts)
}

// For the sidebar's sweep of every project: one answer per repository shared for 5 minutes by the Mac and the phone.
#[tauri::command]
pub(crate) async fn swept_pull_requests(app: AppHandle, cwd: String) -> Result<serde_json::Value, String> {
    let age = std::time::Duration::from_secs(300);
    tauri::async_runtime::spawn_blocking(move || mark_folder_prs(&app.state::<Db>(), &cwd, git::pull_requests_within(Path::new(&cwd), age)?))
        .await
        .map_err(|e| e.to_string())?
}

// `number` is a u32, so anything but a whole number is refused before `gh` sees it.
#[tauri::command]
pub(crate) async fn pull_request_diff(app: AppHandle, cwd: String, number: u32) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || fetch_pr_view(&app, &cwd, number)).await.map_err(|e| e.to_string())?
}

/// Pull request `number`'s state, head and checks from one `gh pr view` call (see `git::pull_request_status`), so a saved
/// view can be checked against GitHub before `pull_request_diff` answers.
#[tauri::command]
pub(crate) async fn pull_request_status(cwd: String, number: u32) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || git::pull_request_status(Path::new(&cwd), number)).await.map_err(|e| e.to_string())?
}

/// One file's whole diff in pull request `number`, past the caps of its view (see `git::pull_request_file_diff`).
#[tauri::command]
pub(crate) async fn pull_request_file_diff(cwd: String, number: u32, path: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || git::pull_request_file_diff(Path::new(&cwd), number, &path)).await.map_err(|e| e.to_string())?
}

/// Fetches pull request `number` in `cwd` as `git::pull_request_diff` does, marked as the list is (`mark_folder_prs`), and saves it for `saved_pull_request_diff`.
/// A failed save is logged, not returned: the fetched view is still good.
pub(crate) fn fetch_pr_view(app: &AppHandle, cwd: &str, number: u32) -> Result<serde_json::Value, String> {
    let pr = git::pull_request_diff(Path::new(cwd), number)?;
    let pr = mark_folder_prs(&app.state::<Db>(), cwd, serde_json::json!([pr]))?[0].take();
    if let Err(e) = with_db(&app.state::<Db>(), |c| db::save_pr_view(c, cwd, number.into(), &pr.to_string())) {
        eprintln!("pull request #{number}: could not save its view: {e}");
    }
    Ok(pr)
}

/// Fetches and saves pull request `number`'s view on a thread of its own, so it opens at once later. Failures are
/// ignored: the view fetches on open as well.
pub(crate) fn prefetch_pr_view(app: &AppHandle, cwd: &str, number: u32) {
    let (app, cwd) = (app.clone(), cwd.to_string());
    std::thread::spawn(move || drop(fetch_pr_view(&app, &cwd, number)));
}

/// The view `pull_request_diff` last saved for pull request `number` in `cwd`, or null; never touches the network.
/// A view saved by an older version has the raw `diff` and no `files`; it is parsed here, so it still draws.
#[tauri::command(async)]
pub(crate) fn saved_pull_request_diff(db: State<'_, Db>, cwd: String, number: u32) -> Result<Option<serde_json::Value>, String> {
    let data = with_db(&db, |c| db::pr_view(c, &cwd, number.into()))?;
    Ok(data.and_then(|d| serde_json::from_str(&d).ok()).map(|mut pr: serde_json::Value| {
        if let Some(diff) = pr.as_object_mut().and_then(|o| o.remove("diff")) {
            pr["files"] = git::files_value(diff.as_str().unwrap_or(""));
        }
        pr
    }))
}

#[tauri::command]
pub(crate) async fn pull_request_image(cwd: String, url: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git::pull_request_image(Path::new(&cwd), &url)).await.map_err(|e| e.to_string())?
}

/// `path` at commit or branch `reference` of the repository in `cwd`, as text (see `git::pull_request_text`).
#[tauri::command]
pub(crate) async fn pull_request_text(cwd: String, reference: String, path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git::pull_request_text(Path::new(&cwd), &reference, &path)).await.map_err(|e| e.to_string())?
}

/// The image at `path` and commit or branch `reference` of the repository in `cwd` (see `git::pull_request_file_image`).
#[tauri::command]
pub(crate) async fn pull_request_file_image(cwd: String, reference: String, path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git::pull_request_file_image(Path::new(&cwd), &reference, &path)).await.map_err(|e| e.to_string())?
}

/// The files `branch` in the repository at `cwd` changed since it left its base branch (see `git::branch_changes`).
#[tauri::command]
pub(crate) async fn branch_changes(cwd: String, branch: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || git::branch_changes(Path::new(&cwd), &branch)).await.map_err(|e| e.to_string())?
}

/// The diff of one file `branch` changed, renamed from `from` if it was (see `git::branch_file_diff`).
#[tauri::command]
pub(crate) async fn branch_file_diff(cwd: String, branch: String, path: String, from: Option<String>) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || git::branch_file_diff(Path::new(&cwd), &branch, &path, from.as_deref())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn merge_pull_request(app: AppHandle, cwd: String, number: u32, head: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || merge_and_clean(&app, &cwd, number, &head)).await.map_err(|e| e.to_string())?
}

/// Squash-merges pull request `number` in `cwd` at `head` (see `git::merge_pull_request`), records it on the queue item
/// that opened it, deletes its saved view and adds a sweep of every project's working trees to the note.
fn merge_and_clean(app: &AppHandle, cwd: &str, number: u32, head: &str) -> Result<serde_json::Value, String> {
    let folders = all_folders(&app.state::<Db>());
    let mark = queue::agent_project_marker(&app.state::<Db>(), cwd);
    git::merge_pull_request(Path::new(cwd), number, head, &mark).map(|mut r| {
        pr_action(app, cwd, number.into(), "merge");
        if let Err(e) = with_db(&app.state::<Db>(), |c| db::delete_pr_view(c, cwd, number.into())) {
            eprintln!("pull request #{number}: could not delete its saved view: {e}");
        }
        r["note"] = swept(r["note"].as_str().unwrap_or(""), &folders).into();
        r
    })
}

/// A merge waiting for its pull request's checks (`wait_to_merge`): the number of the wait that runs it, then its outcome
/// until `pending_merge` hands it over.
enum Pending {
    Waiting(u64),
    Done(serde_json::Value),
}

/// The merges `wait_to_merge` started, by repository folder and pull request number.
#[derive(Default)]
pub(crate) struct PendingMerges(Mutex<HashMap<(String, u32), Pending>>);

impl PendingMerges {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<(String, u32), Pending>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn waiting(&self, key: &(String, u32), wait: u64) -> bool {
        matches!(self.lock().get(key), Some(Pending::Waiting(w)) if *w == wait)
    }
}

/// Merges pull request `number` in `cwd` once GitHub allows it with its checks done, on a thread of its own, so the wait
/// goes on when the view closes. Every 5 seconds it fetches the pull request as `pull_request_diff` does and applies
/// `merge_head`; a failed fetch waits for the next one. `after_head` is the head commit before "Update and merge"
/// updated the branch, empty if it did not: until GitHub shows a newer one, the state it shows is stale.
/// Conflicts the merge leaves are queued here, as the view may be closed. The pull request's item records the wait
/// (`queue::HARNESS_WAIT`) from the start, and keeps it once merged; a failure clears it, unless the wait was cancelled
/// first, which cleared it then: so a cancelled wait never clears a later one.
#[tauri::command(async)]
pub(crate) fn wait_to_merge(app: AppHandle, pending: State<'_, PendingMerges>, cwd: String, number: u32, after_head: String) {
    static WAITS: AtomicU64 = AtomicU64::new(0);
    let wait = WAITS.fetch_add(1, Ordering::Relaxed);
    let key = (cwd.clone(), number);
    start_wait(&app.state::<Db>(), &mut pending.lock(), &key, wait);
    std::thread::spawn(move || {
        let pending = app.state::<PendingMerges>();
        let outcome = loop {
            if !pending.waiting(&key, wait) {
                return;
            }
            let head = match fetch_pr_view(&app, &cwd, number).map(|pr| merge_head(&pr, &after_head)) {
                Ok(Ok(Some(head))) => head,
                Ok(Err(e)) => break serde_json::json!({ "state": "failed", "error": e }),
                Ok(Ok(None)) | Err(_) => {
                    std::thread::sleep(Duration::from_secs(5));
                    continue;
                }
            };
            // Cancelled while the fetch ran.
            if !pending.waiting(&key, wait) {
                return;
            }
            break match merge_and_clean(&app, &cwd, number, &head) {
                Ok(mut r) => {
                    for c in r["conflicts"].as_array().into_iter().flatten() {
                        let Some(n) = c["number"].as_i64() else { continue };
                        if let Err(e) = queue::add_finishing(&app, queue::conflict_of(&cwd, n, c)) {
                            eprintln!("queue: pull request #{n}: could not queue its conflict: {e}");
                        }
                    }
                    r["state"] = "merged".into();
                    r
                }
                Err(e) => serde_json::json!({ "state": "failed", "error": e }),
            };
        };
        finish_wait(&app.state::<Db>(), &mut pending.lock(), key, wait, outcome);
    });
}

/// Starts wait `wait` for the pull request `key` names, and records it on its item.
fn start_wait(db: &Db, pending: &mut HashMap<(String, u32), Pending>, key: &(String, u32), wait: u64) {
    record_merge_request(db, &key.0, key.1, queue::HARNESS_WAIT);
    pending.insert(key.clone(), Pending::Waiting(wait));
}

/// Ends wait `wait` with `outcome`. A failure clears the item's record only while that wait is still the one running:
/// a cancelled wait's thread, ending late, leaves a later wait's record alone.
fn finish_wait(db: &Db, pending: &mut HashMap<(String, u32), Pending>, key: (String, u32), wait: u64, outcome: serde_json::Value) {
    if outcome["state"] == "failed" && matches!(pending.get(&key), Some(Pending::Waiting(w)) if *w == wait) {
        clear_merge_request(db, &key.0, key.1, queue::HARNESS_WAIT);
    }
    pending.insert(key, Pending::Done(outcome));
}

/// Stops the wait for the pull request `key` names, if one is running, and clears its item's record.
fn cancel_wait(db: &Db, pending: &mut HashMap<(String, u32), Pending>, key: &(String, u32)) {
    if let Some(Pending::Waiting(_)) = pending.get(key) {
        clear_merge_request(db, &key.0, key.1, queue::HARNESS_WAIT);
        pending.remove(key);
    }
}

/// Records on the item of pull request `number` in `cwd` that the user's merge goes on without them, as `how`
/// (`db::set_merge_requested`); the queue shows it at its next 2-second load.
fn record_merge_request(db: &Db, cwd: &str, number: u32, how: &str) {
    log_merge_request_failure(number, with_db(db, |c| db::set_merge_requested(c, cwd, number.into(), how)));
}

/// Clears what `record_merge_request` recorded as `how` (`db::clear_merge_requested`).
fn clear_merge_request(db: &Db, cwd: &str, number: u32, how: &str) {
    log_merge_request_failure(number, with_db(db, |c| db::clear_merge_requested(c, cwd, number.into(), how)));
}

/// Logs a failure to record or clear a merge; the merge itself goes on.
fn log_merge_request_failure(number: u32, recorded: Result<(), String>) {
    if let Err(e) = recorded {
        eprintln!("queue: pull request #{number}: could not record the merge: {e}");
    }
}

/// What a wait to merge does with the pull request `pr` as `pull_request_diff` shows it: merge at the head commit it
/// returns, wait (None), or stop with the reason it returns. Checks that are done leave a BLOCKED or BEHIND state as it is.
fn merge_head(pr: &serde_json::Value, after_head: &str) -> Result<Option<String>, String> {
    let head = pr["headRefOid"].as_str().unwrap_or_default();
    if head == after_head {
        return Ok(None);
    }
    if let Some(why) = refuse_unmergeable(pr) {
        return Err(why.into());
    }
    wait_for_github(pr, head)
}

/// Why the pull request `pr` can no longer merge at all: closed, a draft again, or in conflict; None while it can.
fn refuse_unmergeable(pr: &serde_json::Value) -> Option<&'static str> {
    let s = |k: &str| pr[k].as_str().unwrap_or_default();
    if s("state") != "OPEN" {
        return Some("The pull request was closed.");
    }
    if pr["isDraft"] == true {
        return Some("It was turned back into a draft.");
    }
    (s("mergeable") == "CONFLICTING" || s("mergeStateStatus") == "DIRTY").then_some("It has conflicts.")
}

/// What `merge_head` does with the open, mergeable pull request `pr` at `head`, from its checks and GitHub's merge state.
fn wait_for_github(pr: &serde_json::Value, head: &str) -> Result<Option<String>, String> {
    match (pr["checks"]["state"].as_str().unwrap_or_default(), pr["mergeStateStatus"].as_str().unwrap_or_default()) {
        ("failed", _) => Err("Checks are failing.".into()),
        // Its worker was told to add them (queue.rs `worker_adds_screenshots`).
        _ if pr["lacksScreenshots"] == true => Ok(None),
        ("pending", _) | (_, "UNKNOWN") => Ok(None),
        (_, "BLOCKED") => Err(blocked_message(&pr["mergeBlock"]).into()),
        (_, "BEHIND") => Err("The base branch moved on; update the branch first.".into()),
        _ => Ok(Some(head.to_string())),
    }
}

/// Why a wait to merge stopped on a BLOCKED pull request, from its `mergeBlock` (`git::MergeBlock`); missing from a
/// view cached by an older version, which counts as unknown.
fn blocked_message(reason: &serde_json::Value) -> &'static str {
    match reason.as_str() {
        Some("rule") => "Checks passed, but GitHub's branch rules still block the merge.",
        Some("workflow_scope") => "Checks passed, but GitHub blocks the merge: the GitHub login may lack permission to merge workflow changes. Run gh auth refresh -h github.com -s workflow, then try again.",
        _ => "Checks passed, but GitHub reports the merge as blocked.",
    }
}

/// Stops the wait to merge pull request `number` in `cwd`; its thread ends on its next check.
#[tauri::command(async)]
pub(crate) fn cancel_wait_to_merge(app: AppHandle, pending: State<'_, PendingMerges>, cwd: String, number: u32) {
    cancel_wait(&app.state::<Db>(), &mut pending.lock(), &(cwd, number));
}

/// The wait to merge pull request `number` in `cwd`: null if there is none, `{state: "waiting"}`, or once it has ended,
/// `{state: "merged", reviewer, note, conflicts}` or `{state: "failed", error}`, handed over once.
#[tauri::command(async)]
pub(crate) fn pending_merge(pending: State<'_, PendingMerges>, cwd: String, number: u32) -> Option<serde_json::Value> {
    let mut pending = pending.lock();
    match pending.get(&(cwd.clone(), number))? {
        Pending::Waiting(_) => Some(serde_json::json!({ "state": "waiting" })),
        Pending::Done(_) => match pending.remove(&(cwd, number)) {
            Some(Pending::Done(outcome)) => Some(outcome),
            _ => None,
        },
    }
}

/// Records what the user did to pull request `number` in `cwd` on the queue item that opened it, if one did.
pub(crate) fn pr_action(app: &AppHandle, cwd: &str, number: i64, action: &str) {
    let recorded = with_db(&app.state::<Db>(), |c| match db::item_for_pr(c, cwd, number)? {
        Some(id) => db::add_event(c, id, "action", Some(action)),
        None => Ok(()),
    });
    if let Err(e) = recorded {
        eprintln!("queue: pull request #{number}: {e}");
    }
}

/// Records what the user did to the queue item or conversation in tmux pane `pane`, if one runs there.
pub(crate) fn pane_action(app: &AppHandle, pane: &str, action: &str) {
    if let Err(e) = with_db(&app.state::<Db>(), |c| db::pane_action(c, pane, action)) {
        eprintln!("queue: pane {pane}: {e}");
    }
}

/// Every folder of every project, archived ones too, for `git::sweep`. Empty if the database cannot be read.
pub(crate) fn all_folders(db: &Db) -> Vec<String> {
    with_db(db, |c| db::list_projects(c, true)).unwrap_or_default().into_iter().flat_map(|p| p.project_contexts.into_iter().map(|f| f.path)).collect()
}

/// A merge clean-up's `note` with the lines of a sweep of every project's working trees (see `git::sweep`) added.
fn swept(note: &str, folders: &[String]) -> String {
    std::iter::once(note.to_string()).chain(git::sweep(folders)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

#[tauri::command]
pub(crate) async fn ready_pull_request(cwd: String, number: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git::ready_pull_request(Path::new(&cwd), number)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn update_and_merge(app: AppHandle, db: State<'_, Db>, cwd: String, number: u32, head: String) -> Result<serde_json::Value, String> {
    let folders = all_folders(&db);
    let mark = queue::agent_project_marker(&db, &cwd);
    tauri::async_runtime::spawn_blocking(move || {
        git::update_and_merge(Path::new(&cwd), number, &head, &mark).map(|mut r| {
            if r["state"] == "merged" {
                pr_action(&app, &cwd, number.into(), "merge");
                if let Err(e) = with_db(&app.state::<Db>(), |c| db::delete_pr_view(c, &cwd, number.into())) {
                    eprintln!("pull request #{number}: could not delete its saved view: {e}");
                }
                r["note"] = swept(r["note"].as_str().unwrap_or(""), &folders).into();
            }
            r
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn update_pull_request_branch(cwd: String, number: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git::update_pull_request_branch(Path::new(&cwd), number)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn enable_auto_merge(app: AppHandle, cwd: String, number: u32, head: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        git::enable_auto_merge(Path::new(&cwd), number, &head)?;
        record_merge_request(&app.state::<Db>(), &cwd, number, queue::GITHUB_AUTO_MERGE);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn disable_auto_merge(app: AppHandle, cwd: String, number: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        git::disable_auto_merge(Path::new(&cwd), number)?;
        clear_merge_request(&app.state::<Db>(), &cwd, number, queue::GITHUB_AUTO_MERGE);
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn clean_up_merged(db: State<'_, Db>, cwd: String, number: u32) -> Result<Option<serde_json::Value>, String> {
    let folders = all_folders(&db);
    let mark = queue::agent_project_marker(&db, &cwd);
    tauri::async_runtime::spawn_blocking(move || {
        git::clean_up_merged(Path::new(&cwd), number, &mark).map(|r| {
            r.map(|mut r| {
                r["note"] = swept(r["note"].as_str().unwrap_or(""), &folders).into();
                r
            })
        })
    })
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn approve_pull_request(cwd: String, number: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git::approve_pull_request(Path::new(&cwd), number)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn add_reviewer_and_approve(cwd: String, number: u32) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || git::add_reviewer_and_approve(Path::new(&cwd), number)).await.map_err(|e| e.to_string())?
}

// For a phone, which opens the pull request itself rather than on the Mac's screen.
#[tauri::command]
pub(crate) async fn pull_request_url(cwd: String, number: u32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || git::pull_request_url(Path::new(&cwd), number)).await.map_err(|e| e.to_string())?
}

// Called from Rust only, like the dialog, so the webview needs no opener permission.
#[tauri::command]
pub(crate) async fn open_pull_request(app: AppHandle, cwd: String, number: u32) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = tauri::async_runtime::spawn_blocking(move || git::pull_request_url(Path::new(&cwd), number))
        .await
        .map_err(|e| e.to_string())??;
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Pending, cancel_wait, finish_wait, mark_folder_prs, merge_head, record_merge_request, start_wait};
    use crate::queue;
    use std::collections::HashMap;
    use crate::db;
    use serde_json::json;
    use std::sync::Mutex;

    fn list() -> serde_json::Value {
        let pr = |b: &str| json!({"headRefName": b, "checks": {"state": "passed"}, "isDraft": false, "mergeable": "MERGEABLE"});
        json!([pr("worked"), pr("free")])
    }

    fn marks(v: &serde_json::Value) -> Vec<serde_json::Value> {
        v.as_array().unwrap().iter().map(|p| p["readyToMerge"].clone()).collect()
    }

    #[test]
    fn marks_each_pull_request_from_the_queue_of_the_project_that_holds_the_folder() {
        let conn = db::open(":memory:").unwrap();
        let (a, b) = (db::create_project(&conn, "a").unwrap(), db::create_project(&conn, "b").unwrap());
        db::add_project_context(&conn, &a.id, "/repo-a").unwrap();
        db::add_project_context(&conn, &b.id, "/repo-b").unwrap();
        let item = db::add_queue_item(&conn, &a.id, "t", &[], "s", false).unwrap().id;
        conn.execute("UPDATE queue_items SET state = 'working', branch = 'worked' WHERE id = ?1", [item]).unwrap();
        let db = Mutex::new(conn);
        assert_eq!(marks(&mark_folder_prs(&db, "/repo-a", list()).unwrap()), [json!(false), json!(true)]);
        // Another project's worker, or a folder no project holds, holds nothing back.
        assert_eq!(marks(&mark_folder_prs(&db, "/repo-b", list()).unwrap()), [json!(true), json!(true)]);
        assert_eq!(marks(&mark_folder_prs(&db, "/elsewhere", list()).unwrap()), [json!(true), json!(true)]);
    }

    #[test]
    fn pull_request_status_passes_on_what_github_answers() {
        let answer = tauri::async_runtime::block_on(super::pull_request_status("/no/such/folder".into(), 5));
        assert_eq!(answer, Err(crate::git::FOLDER_GONE.to_string()));
    }

    #[test]
    fn a_database_that_cannot_be_read_is_an_error() {
        let db = Mutex::new(rusqlite::Connection::open_in_memory().unwrap());
        assert!(mark_folder_prs(&db, "/repo-a", list()).unwrap_err().contains("no such table: projects"));
        let conn = db::open(":memory:").unwrap();
        conn.execute("DROP TABLE queue_items", []).unwrap();
        assert!(mark_folder_prs(&Mutex::new(conn), "/repo-a", list()).unwrap_err().contains("no such table: queue_items"));
    }

    #[test]
    fn missing_screenshots_hold_a_wait_until_the_description_has_them() {
        let head = |lacks: bool, checks: &str| {
            let pr = json!({"headRefOid": "b", "state": "OPEN", "isDraft": false, "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "checks": {"state": checks}, "lacksScreenshots": lacks});
            merge_head(&pr, "a")
        };
        assert_eq!(head(true, "passed"), Ok(None));
        assert_eq!(head(false, "passed"), Ok(Some("b".into())));
        assert_eq!(head(true, "failed"), Err("Checks are failing.".into()));
    }

    #[test]
    fn a_wait_merges_a_new_head_once_github_is_done_and_stops_on_what_cannot_merge() {
        let head = |change: serde_json::Value| {
            let mut pr = json!({"headRefOid": "b", "state": "OPEN", "isDraft": false, "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "checks": {"state": "passed"}});
            pr.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
            merge_head(&pr, "a")
        };
        assert_eq!(head(json!({})), Ok(Some("b".into())));
        // The head the wait started after is not merged again.
        assert_eq!(head(json!({"headRefOid": "a", "state": "CLOSED"})), Ok(None));
        assert_eq!(head(json!({"headRefOid": serde_json::Value::Null})), Ok(Some(String::new())));
        assert_eq!(head(json!({"state": "CLOSED"})), Err("The pull request was closed.".into()));
        assert_eq!(head(json!({"state": "MERGED"})), Err("The pull request was closed.".into()));
        assert_eq!(head(json!({"isDraft": true})), Err("It was turned back into a draft.".into()));
        assert_eq!(head(json!({"mergeable": "CONFLICTING"})), Err("It has conflicts.".into()));
        assert_eq!(head(json!({"mergeStateStatus": "DIRTY"})), Err("It has conflicts.".into()));
        assert_eq!(head(json!({"checks": {"state": "pending"}})), Ok(None));
        assert_eq!(head(json!({"mergeStateStatus": "UNKNOWN"})), Ok(None));
        assert_eq!(head(json!({"mergeStateStatus": "BEHIND"})), Err("The base branch moved on; update the branch first.".into()));
        assert_eq!(head(json!({"mergeStateStatus": "BEHIND", "checks": {"state": "pending"}})), Ok(None));
        assert_eq!(head(json!({"mergeStateStatus": "BLOCKED", "checks": {"state": "pending"}})), Ok(None));
        assert_eq!(head(json!({"mergeStateStatus": "BLOCKED", "lacksScreenshots": true})), Ok(None));
        assert_eq!(head(json!({"mergeStateStatus": "BEHIND", "checks": {"state": "failed"}})), Err("Checks are failing.".into()));
        assert_eq!(head(json!({"checks": {}})), Ok(Some("b".into())));
        assert_eq!(head(json!({"lacksScreenshots": false, "mergeStateStatus": "HAS_HOOKS"})), Ok(Some("b".into())));
    }

    #[test]
    fn a_list_marks_missing_screenshots_only_in_production_and_holds_those_from_ready() {
        let conn = db::open(":memory:").unwrap();
        let (live, trial) = (db::create_project(&conn, "live").unwrap(), db::create_project(&conn, "trial").unwrap());
        db::set_setting(&conn, &db::production_key(&live.id), "1").unwrap();
        db::add_project_context(&conn, &live.id, "/live").unwrap();
        db::add_project_context(&conn, &trial.id, "/trial").unwrap();
        let db = Mutex::new(conn);
        let prs = || json!([{"headRefName": "a", "checks": {"state": "passed"}, "lacksScreenshots": true}, {"headRefName": "b", "checks": {"state": "passed"}}]);
        let shown = |folder: &str| {
            let marked = mark_folder_prs(&db, folder, prs()).unwrap();
            marked.as_array().unwrap().iter().map(|p| (p["lacksScreenshots"].clone(), p["readyToMerge"].clone())).collect::<Vec<_>>()
        };
        assert_eq!(shown("/live"), [(json!(true), json!(false)), (serde_json::Value::Null, json!(true))]);
        assert_eq!(shown("/trial"), [(json!(false), json!(true)), (serde_json::Value::Null, json!(true))]);
        // An archived project still holds its folders.
        db::archive_project(&db.lock().unwrap(), &live.id).unwrap();
        assert_eq!(shown("/live"), [(json!(true), json!(false)), (serde_json::Value::Null, json!(true))]);
    }

    #[test]
    fn a_blocked_pull_request_stops_the_wait_with_its_reason() {
        let blocked = |reason: serde_json::Value| {
            let pr = json!({"headRefOid": "b", "state": "OPEN", "isDraft": false, "mergeable": "MERGEABLE", "mergeStateStatus": "BLOCKED", "checks": {"state": "passed"}, "mergeBlock": reason});
            merge_head(&pr, "a").unwrap_err()
        };
        assert_eq!(blocked(json!("rule")), "Checks passed, but GitHub's branch rules still block the merge.");
        assert!(blocked(json!("workflow_scope")).contains("may lack permission to merge workflow changes. Run gh auth refresh -h github.com -s workflow"));
        // Unknown, or missing from a view cached by an older version.
        assert_eq!(blocked(json!("unknown")), "Checks passed, but GitHub reports the merge as blocked.");
        assert_eq!(blocked(serde_json::Value::Null), "Checks passed, but GitHub reports the merge as blocked.");
    }

    /// A database with item 1 owning pull request 7 in `/repo`.
    fn db_with_pr() -> super::Db {
        let conn = db::open(":memory:").unwrap();
        let project = db::create_project(&conn, "p").unwrap().id;
        let item = db::add_queue_item(&conn, &project, "t", &[], "s", false).unwrap().id;
        conn.execute("UPDATE queue_items SET pr_folder = '/repo', pr_number = 7 WHERE id = ?1", [item]).unwrap();
        Mutex::new(conn)
    }

    fn merge_requested(db: &super::Db) -> Option<String> {
        db.lock().unwrap().query_row("SELECT merge_requested FROM queue_items", [], |r| r.get(0)).unwrap()
    }

    fn key() -> (String, u32) {
        ("/repo".into(), 7)
    }

    #[test]
    fn a_wait_is_recorded_while_it_runs_and_kept_once_merged() {
        let (db, mut pending) = (db_with_pr(), HashMap::new());
        start_wait(&db, &mut pending, &key(), 1);
        assert_eq!(merge_requested(&db).as_deref(), Some(queue::HARNESS_WAIT));
        finish_wait(&db, &mut pending, key(), 1, json!({"state": "merged"}));
        assert_eq!(merge_requested(&db).as_deref(), Some(queue::HARNESS_WAIT));
        assert!(matches!(pending.get(&key()), Some(Pending::Done(_))));
    }

    #[test]
    fn a_failed_or_cancelled_wait_clears_its_record() {
        let (db, mut pending) = (db_with_pr(), HashMap::new());
        start_wait(&db, &mut pending, &key(), 1);
        finish_wait(&db, &mut pending, key(), 1, json!({"state": "failed", "error": "e"}));
        assert_eq!(merge_requested(&db), None);
        start_wait(&db, &mut pending, &key(), 2);
        cancel_wait(&db, &mut pending, &key());
        assert_eq!(merge_requested(&db), None);
        assert!(pending.is_empty());
    }

    #[test]
    fn a_cancelled_wait_ending_late_leaves_the_next_wait_recorded() {
        let (db, mut pending) = (db_with_pr(), HashMap::new());
        start_wait(&db, &mut pending, &key(), 1);
        cancel_wait(&db, &mut pending, &key());
        start_wait(&db, &mut pending, &key(), 2);
        finish_wait(&db, &mut pending, key(), 1, json!({"state": "failed", "error": "e"}));
        assert_eq!(merge_requested(&db).as_deref(), Some(queue::HARNESS_WAIT));
    }

    #[test]
    fn cancelling_with_no_wait_running_leaves_github_auto_merge_recorded() {
        let db = db_with_pr();
        record_merge_request(&db, "/repo", 7, queue::GITHUB_AUTO_MERGE);
        cancel_wait(&db, &mut HashMap::new(), &key());
        assert_eq!(merge_requested(&db).as_deref(), Some(queue::GITHUB_AUTO_MERGE));
    }

    #[test]
    fn a_record_that_cannot_be_written_leaves_the_wait_running() {
        let db = Mutex::new(rusqlite::Connection::open_in_memory().unwrap());
        let mut pending = HashMap::new();
        start_wait(&db, &mut pending, &key(), 1);
        assert!(matches!(pending.get(&key()), Some(Pending::Waiting(1))));
    }
}
