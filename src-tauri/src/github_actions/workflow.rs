//! The repository's `claude-worker.yml` workflow, started and listed with `gh` in the repository's folder.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use harness_core::git::run;
use serde::{Deserialize, Serialize};

const WORKFLOW: &str = "claude-worker.yml";
/// The repository secret each run makes its key from (github-runner/key.js).
const RUNNER_SECRET: &str = "HARNESS_RUNNER_SECRET";
/// The repository secret each run's Claude signs in with.
const CLAUDE_TOKEN_SECRET: &str = "CLAUDE_CODE_OAUTH_TOKEN";

/// Whether the repository in `folder` can run a task on GitHub.
pub(crate) fn has_workflow(folder: &Path) -> bool {
    folder.join(".github/workflows").join(WORKFLOW).is_file()
}

/// The repository in `folder`, as `owner/name`.
pub(crate) fn repository(folder: &Path) -> Result<String, String> {
    let name = run("gh", folder, &["repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"])?;
    Ok(name.trim().to_string())
}

/// The organisation that owns the repository in `folder`; None when a person does.
pub(super) fn organization(folder: &Path) -> Result<Option<String>, String> {
    let filter = "if .isInOrganization then .owner.login else \"\" end";
    let login = run("gh", folder, &["repo", "view", "--json", "owner,isInOrganization", "--jq", filter])?;
    Ok(Some(login.trim().to_string()).filter(|l| !l.is_empty()))
}

pub(crate) fn set_runner_secret(folder: &Path, value: &str) -> Result<(), String> {
    set_secret(folder, RUNNER_SECRET, value)
}

/// What became of a secret that is not to be replaced without asking.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SecretResult {
    Saved,
    AlreadyThere,
}

/// Saves `token` as the secret the repository's runs sign in to Claude with; one already there stays unless `replace`.
pub(crate) fn set_claude_token(folder: &Path, token: &str, replace: bool) -> Result<SecretResult, String> {
    if !replace && has_secret(folder, CLAUDE_TOKEN_SECRET)? {
        return Ok(SecretResult::AlreadyThere);
    }
    set_secret(folder, CLAUDE_TOKEN_SECRET, token).map(|()| SecretResult::Saved)
}

fn has_secret(folder: &Path, name: &str) -> Result<bool, String> {
    let listed = run("gh", folder, &["secret", "list", "--json", "name", "--jq", ".[].name"])?;
    Ok(listed.lines().any(|l| l.trim() == name))
}

/// Saves `value` as the repository's secret `name`. It goes to `gh` on stdin, never on a command line.
fn set_secret(folder: &Path, name: &str, value: &str) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("Could not run gh: {e}");
    let mut child = Command::new("gh")
        .args(["secret", "set", name])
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
        return Err(format!("GitHub did not save the secret {name}: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(())
}

/// What a run is told: its id, and how to reach this Mac. None of it is secret.
pub(crate) struct Dispatch<'a> {
    pub(crate) run_id: &'a str,
    pub(crate) relay_origin: &'a str,
    pub(crate) room: &'a str,
    pub(crate) mac_key: &'a str,
    /// Whether the run needs the tools of the code-quality items.
    pub(crate) code_quality: bool,
}

pub(crate) fn start_run(folder: &Path, to: &Dispatch) -> Result<(), String> {
    let inputs = [("run_id", to.run_id), ("relay_origin", to.relay_origin), ("room", to.room), ("mac_key", to.mac_key)]
        .map(|(name, value)| format!("{name}={value}"));
    let mut args = vec!["workflow", "run", WORKFLOW];
    inputs.iter().for_each(|input| args.extend(["-f", input]));
    // Only when needed: GitHub refuses an input that a repository's older copy of the workflow does not have.
    if to.code_quality {
        args.extend(["-f", "code_quality=true"]);
    }
    run("gh", folder, &args).map(drop)
}

/// A run of the workflow as GitHub lists it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkflowRun {
    /// `Claude worker <run id>`, the workflow's `run-name`.
    pub(crate) display_title: String,
    pub(crate) status: String,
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
    let fields = "displayTitle,status,url";
    let listed = run("gh", folder, &["run", "list", "--workflow", WORKFLOW, "--limit", "50", "--json", fields])?;
    serde_json::from_str(&listed).map_err(|e| format!("GitHub's list of runs could not be read: {e}"))
}
