//! The repository's `claude-worker.yml` workflow, started, listed and cancelled with `gh` in the repository's folder.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use harness_core::git::run;
use serde::Deserialize;

const WORKFLOW: &str = "claude-worker.yml";
/// The repository secret each run makes its key from (github-runner/key.js).
const RUNNER_SECRET: &str = "HARNESS_RUNNER_SECRET";

/// Whether the repository in `folder` can run a task on GitHub.
pub(crate) fn has_workflow(folder: &Path) -> bool {
    folder.join(".github/workflows").join(WORKFLOW).is_file()
}

/// The repository in `folder`, as `owner/name`.
pub(crate) fn repository(folder: &Path) -> Result<String, String> {
    let name = run("gh", folder, &["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"])?;
    Ok(name.trim().to_string())
}

/// Saves `value` as the repository's runner secret. It goes to `gh` on stdin, never on a command line.
pub(crate) fn set_runner_secret(folder: &Path, value: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("Could not run gh: {e}");
    let mut child = Command::new("gh")
        .args(["secret", "set", RUNNER_SECRET])
        .current_dir(folder)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    child.stdin.take().map(|mut s| s.write_all(value.as_bytes())).transpose().map_err(failed)?;
    let out = child.wait_with_output().map_err(failed)?;
    if !out.status.success() {
        return Err(format!("GitHub did not save the runner secret: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// What a run is told: its id, and how to reach this Mac. None of it is secret.
pub(crate) struct Dispatch<'a> {
    pub(crate) run_id: &'a str,
    pub(crate) relay_origin: &'a str,
    pub(crate) room: &'a str,
    pub(crate) mac_key: &'a str,
}

pub(crate) fn start_run(folder: &Path, to: &Dispatch) -> Result<(), String> {
    let inputs = [("run_id", to.run_id), ("relay_origin", to.relay_origin), ("room", to.room), ("mac_key", to.mac_key)]
        .map(|(name, value)| format!("{name}={value}"));
    let mut args = vec!["workflow", "run", WORKFLOW];
    inputs.iter().for_each(|input| args.extend(["-f", input]));
    run("gh", folder, &args).map(drop)
}

/// A run of the workflow as GitHub lists it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkflowRun {
    /// `Claude worker <run id>`, the workflow's `run-name`.
    pub(crate) display_title: String,
    pub(crate) status: String,
    pub(crate) database_id: u64,
    pub(crate) url: String,
}

impl WorkflowRun {
    pub(crate) fn is_over(&self) -> bool {
        self.status == "completed"
    }

    pub(crate) fn is_run(&self, run_id: &str) -> bool {
        self.display_title.split_whitespace().last() == Some(run_id)
    }
}

/// The repository's latest runs of the workflow, newest first.
pub(crate) fn recent_runs(folder: &Path) -> Result<Vec<WorkflowRun>, String> {
    let fields = "displayTitle,status,databaseId,url";
    let listed = run("gh", folder, &["run", "list", "--workflow", WORKFLOW, "--limit", "50", "--json", fields])?;
    serde_json::from_str(&listed).map_err(|e| format!("GitHub's list of runs could not be read: {e}"))
}

pub(crate) fn cancel_run(folder: &Path, database_id: u64) -> Result<(), String> {
    run("gh", folder, &["run", "cancel", &database_id.to_string()]).map(drop)
}
