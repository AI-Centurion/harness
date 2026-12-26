//! Watching the runs of workers on GitHub: one whose run is over gets another, or its work is failed, so none is left
//! shown as working with nothing running.

use super::*;
use crate::agent::{self, RemoteRun};
use crate::github_actions::{self, WorkflowRun};

/// How often GitHub is asked about the runs.
const ASK_EVERY: Duration = Duration::from_secs(30);
/// How long a run may take to appear in GitHub's list.
const APPEARS_WITHIN: u64 = 10 * 60;
/// How long GitHub lets a job run before it ends it (`timeout-minutes: 360` in claude-worker-shared.yml).
pub(super) const GITHUB_JOB_TIMEOUT: u64 = 360 * 60;
/// A run this old ended at GitHub's six-hour job limit, not on a fault.
const JOB_LIMIT: u64 = 350 * 60;
/// A worker waiting for checks or the user gets a new run when its last one lasted this long, so one that fails at
/// once is not started over and over.
const WORTH_RESTARTING: u64 = 5 * 60;

static ASKED: Mutex<Option<Instant>> = Mutex::new(None);

pub(super) fn watch_github_workers(app: &AppHandle) {
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if asked.is_some_and(|at| at.elapsed() < ASK_EVERY) {
        return;
    }
    *asked = Some(Instant::now());
    let Ok(items) = with_db(&app.state::<Db>(), db::all_queue_items) else { return };
    let mut listed: HashMap<PathBuf, Result<Vec<WorkflowRun>, String>> = HashMap::new();
    for item in items.iter().filter(|i| matches!(i.state.as_str(), "working" | "checks" | "talking")) {
        let Some((pane, run)) = item.worker_pane.as_deref().and_then(|p| Some((p, agent::remote_run(p)?))) else { continue };
        // One that wrote its report is done.
        if item.state == "working" && run.report.exists() {
            continue;
        }
        let runs = listed.entry(run.repository_folder.clone()).or_insert_with(|| github_actions::recent_runs(&run.repository_folder));
        let found = match runs {
            Ok(runs) => runs.iter().find(|r| r.is_run(&run.id)),
            Err(e) => {
                eprintln!("queue: could not ask GitHub about its runs: {e}");
                continue;
            }
        };
        if let Err(e) = follow(app, item, pane, &run, found) {
            eprintln!("queue: item {}: {e}", item.id);
        }
    }
}

/// Acts on `item`'s run as GitHub lists it (`found`).
fn follow(app: &AppHandle, item: &QueueItem, pane: &str, run: &RemoteRun, found: Option<&WorkflowRun>) -> Result<(), String> {
    let age = now().saturating_sub(run.asked_at);
    if !run.ended && !run_is_over(found, age) || was_replaced(run, agent::remote_run(pane).as_ref()) {
        return Ok(());
    }
    agent::end_remote_run(pane);
    let working = item.state == "working";
    let restarts = gets_new_run(working, age);
    let restarted = if restarts { resume_on_github(app, item, pane, working.then_some(CONTINUE)) } else { Ok(()) };
    if working && (!restarts || restarted.is_err()) {
        let url = found.map_or("GitHub never listed the run", |r| r.url.as_str());
        let why = restarted.as_ref().err().map_or(String::new(), |e| format!(" It could not be started again: {e}"));
        record_usage(app, item);
        remove_worker_files(app, item.id);
        let error = format!("The GitHub run ended without a report: {url}.{why}");
        return with_db(&app.state::<Db>(), |c| db::fail_work(c, item.id, "working", &error));
    }
    restarted
}

/// Whether a run asked for `age` seconds ago, which GitHub lists as `found`, has nothing running any more.
pub(super) fn run_is_over(found: Option<&WorkflowRun>, age: u64) -> bool {
    found.map_or(age > APPEARS_WITHIN, WorkflowRun::is_over)
}

/// Whether another runner took over from `run` while GitHub was asked (`replace_runner`), `on_it` being the item's run
/// now: `run` then ended with no work done.
pub(super) fn was_replaced(run: &RemoteRun, on_it: Option<&RemoteRun>) -> bool {
    on_it.is_some_and(|now| now.id != run.id)
}

/// Whether an item whose run is over gets another: a `working` one only after GitHub's job limit, as ending sooner
/// without a report is a fault.
pub(super) fn gets_new_run(working: bool, age: u64) -> bool {
    age >= JOB_LIMIT || !working && age > WORTH_RESTARTING
}
