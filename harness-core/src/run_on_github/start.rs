//! Starting one command on GitHub, on the commit the caller has pushed.

use std::path::Path;

use serde_json::Value;

use crate::db::StartedGithubRun;
use crate::git;

/// The branch checked out in a working tree and its commit, which GitHub has too.
#[derive(Debug, PartialEq)]
pub struct PushedCommit {
    pub branch: String,
    pub hash: String,
}

impl PushedCommit {
    /// The commit checked out in `folder`; an error when GitHub would run anything else: no branch is checked out,
    /// files are uncommitted, or the branch on GitHub is at another commit.
    pub fn of(folder: &Path) -> Result<PushedCommit, String> {
        let branch = git::run("git", folder, &["branch", "--show-current"])?
            .trim()
            .to_string();
        if branch.is_empty() {
            return Err("no branch is checked out, and GitHub runs a branch".into());
        }
        if git::dirty(folder) {
            return Err("the working tree has uncommitted files, and GitHub runs what is pushed: commit and push them".into());
        }
        let hash = git::run("git", folder, &["rev-parse", "HEAD"])?
            .trim()
            .to_string();
        let on_github = git::run(
            "git",
            folder,
            &["ls-remote", "origin", &format!("refs/heads/{branch}")],
        )?;
        if on_github.split_whitespace().next() != Some(hash.as_str()) {
            return Err(format!(
                "branch {branch} on GitHub is not at this commit: push it"
            ));
        }
        Ok(PushedCommit { branch, hash })
    }
}

/// Why GitHub did not start a command.
#[derive(Debug, PartialEq)]
pub enum StartFailure {
    /// The workflow cannot run in this repository, as in a fork where Actions are off or for a user who may not start
    /// one, so the command is to be run on this Mac.
    NotAvailable,
    /// Anything else, such as GitHub not answering, with the reason.
    Failed(String),
}

/// Starts `workflow` on `branch` of the repository in `folder` to run `command`.
pub fn start_run(
    folder: &Path,
    workflow: &str,
    branch: &str,
    command: &str,
) -> Result<StartedGithubRun, StartFailure> {
    let path = format!("repos/{{owner}}/{{repo}}/actions/workflows/{workflow}/dispatches");
    let (branch, input) = (
        format!("ref={branch}"),
        format!("inputs[command]={command}"),
    );
    let args = [
        "api",
        "-X",
        "POST",
        &path,
        "-f",
        &branch,
        "-f",
        &input,
        "-F",
        "return_run_details=true",
    ];
    let answer = git::run("gh", folder, &args).map_err(start_failure)?;
    started_run(command, &answer)
        .ok_or_else(|| StartFailure::Failed(format!("GitHub's answer names no run: {answer}")))
}

/// What `gh`'s error `e` for a refused start means.
fn start_failure(e: String) -> StartFailure {
    let not_available = ["(HTTP 403)", "(HTTP 404)", "disabled workflow"]
        .iter()
        .any(|sign| e.contains(sign))
        && !e.contains("rate limit");
    if not_available {
        StartFailure::NotAvailable
    } else {
        StartFailure::Failed(e)
    }
}

/// The run GitHub's `answer` to a start names.
fn started_run(command: &str, answer: &str) -> Option<StartedGithubRun> {
    let answer: Value = serde_json::from_str(answer).ok()?;
    Some(StartedGithubRun {
        run_id: answer["workflow_run_id"].as_i64()?,
        command: command.to_string(),
        url: answer["html_url"].as_str()?.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_gives_the_run_github_names() {
        let answer = r#"{"workflow_run_id":7,"run_url":"https://api.github.com/x","html_url":"https://github.com/a/b/actions/runs/7"}"#;
        let run = StartedGithubRun {
            run_id: 7,
            command: "cargo test".into(),
            url: "https://github.com/a/b/actions/runs/7".into(),
        };
        assert_eq!(started_run("cargo test", answer), Some(run));
        assert_eq!(started_run("cargo test", ""), None);
        assert_eq!(started_run("cargo test", "{}"), None);
    }

    #[test]
    fn only_a_workflow_that_cannot_run_in_the_repository_sends_the_command_back_to_this_mac() {
        for e in [
            "gh: Not Found (HTTP 404)",
            "gh: Must have admin rights to Repository. (HTTP 403)",
            "gh: Cannot trigger a 'workflow_dispatch' on a disabled workflow (HTTP 422)",
        ] {
            assert_eq!(start_failure(e.into()), StartFailure::NotAvailable, "{e}");
        }
        for e in [
            "gh: Server Error (HTTP 502)",
            "gh: API rate limit exceeded for user ID 1. (HTTP 403)",
            "error connecting to api.github.com",
        ] {
            assert_eq!(start_failure(e.into()), StartFailure::Failed(e.into()));
        }
    }
}
