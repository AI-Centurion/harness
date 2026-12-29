//! `harness-command run-on-github`: starts commands on GitHub in this Mac's place. Each command a workflow of the
//! repository accepts (workflows.rs) runs there on the caller's pushed commit (start.rs); the app watches the runs and
//! sends the caller one message with their results (result.rs, src-tauri queue/github_runs.rs). While
//! they go on, the item's page shows their steps and logs (steps.rs).

mod agent_message;
mod result;
mod start;
mod steps;
mod workflows;

use std::path::Path;

use rusqlite::Connection;

pub use result::{read_result, results_message};
pub use steps::{read_jobs, read_step_log, RunJob};
pub use workflows::{accepting_workflow, AcceptedCommand};
pub(crate) use agent_message::agent_message;
pub(crate) use start::{start_run, PushedCommit, StartFailure, WorkflowInputs};

use crate::db::{self, StartedGithubRun};
use crate::shell_text::chained_commands;
use crate::{cli, git};

/// `harness-command run-on-github [--pull-request <number>] "<command>" ...`: starts the commands GitHub workflows
/// accept and says which of the others to run on this Mac. Returns without waiting for a run. An error when nothing was
/// started and something should have been, for no command, and for one that is more than one.
pub fn run_on_github(args: &[String]) -> Result<String, String> {
    let (pull_request, commands) = take_pull_request(args)?;
    let folder = std::env::current_dir().map_err(|e| e.to_string())?;
    run_from(&folder, commands, pull_request, &cli::calling_item, &start_run)
}

/// The number after a leading `--pull-request` in `args`, and the commands that follow.
fn take_pull_request(args: &[String]) -> Result<(Option<i64>, &[String]), String> {
    match args {
        [flag, rest @ ..] if flag == "--pull-request" => {
            let (number, commands) = rest.split_first().ok_or_else(|| crate::usage("run-on-github"))?;
            Ok((Some(number.parse().map_err(|_| crate::usage("run-on-github"))?), commands))
        }
        _ => Ok((None, args)),
    }
}

/// Starts one command: the folder it is run from, the workflow file that accepts it, the branch, and its inputs.
type StartRun<'a> = &'a dyn Fn(&Path, &str, &str, WorkflowInputs) -> Result<StartedGithubRun, StartFailure>;

/// `run_on_github` from `folder`, for the item `calling_item` gives with the app's database.
fn run_from(
    folder: &Path,
    commands: &[String],
    pull_request: Option<i64>,
    calling_item: &dyn Fn() -> Result<(Connection, i64), String>,
    start: StartRun,
) -> Result<String, String> {
    if commands.is_empty() {
        return Err(crate::usage("run-on-github"));
    }
    if let Some(command) = commands.iter().find(|c| !is_one_command(c)) {
        return Err(format!(
            "Give each command on its own, in its own quotes, from the folder it runs in: \"{command}\" is not one command."
        ));
    }
    let mut answer = Answer::default();
    let mut accepted = vec![];
    for command in commands {
        match accepting_workflow(folder, command) {
            Some(workflow) => accepted.push(workflow),
            None => answer.not_accepted.push(command.clone()),
        }
    }
    if !accepted.is_empty() {
        if let Err(reason) = start_all(folder, &accepted, pull_request, calling_item, start, &mut answer) {
            answer.not_started.extend(accepted.iter().map(|a| format!("{}: {reason}", a.command)));
        }
    }
    answer.into_result()
}

/// Starts each of `accepted` that is not already running for the caller on this commit, and saves the runs. An error
/// when none could be tried.
fn start_all(
    folder: &Path,
    accepted: &[AcceptedCommand],
    pull_request: Option<i64>,
    calling_item: &dyn Fn() -> Result<(Connection, i64), String>,
    start: StartRun,
    answer: &mut Answer,
) -> Result<(), String> {
    let (conn, item_id) = calling_item()?;
    let repository = git::origin_owner_name(folder).ok_or(git::NO_GITHUB_REMOTE)?;
    let commit = PushedCommit::of(folder)?;
    let mut runs = vec![];
    for AcceptedCommand { command, workflow } in accepted {
        if db::awaits_github_command(&conn, item_id, command, &commit.hash)? {
            answer.started.push(format!("{command}  (started before, on the same commit)"));
            continue;
        }
        match start(folder, workflow, &commit.branch, WorkflowInputs { command, pull_request }) {
            Ok(run) => {
                answer.started.push(format!("{command}  {}", run.url));
                runs.push(run);
            }
            Err(StartFailure::NotAvailable) => answer.not_accepted.push(command.clone()),
            Err(StartFailure::Failed(reason)) => answer.not_started.push(format!("{command}: {reason}")),
        }
    }
    let request = db::GithubRequest { item_id, repository, branch: commit.branch, commit: commit.hash };
    // The runs go on without a record, but nobody would hear of them.
    db::add_github_runs(&conn, &request, &runs).map_err(|e| format!("the runs started, but Harness could not save them, so no result will come: {e}"))
}

/// What became of each command, a line for each.
#[derive(Default)]
struct Answer {
    started: Vec<String>,
    not_started: Vec<String>,
    not_accepted: Vec<String>,
}

impl Answer {
    fn into_result(self) -> Result<String, String> {
        let failed = self.started.is_empty() && !self.not_started.is_empty();
        let parts = [
            (
                self.started,
                "Running on GitHub. Do not wait for these or run them here: go on with other work, or end your turn. Harness sends you one message with the results when all have finished:",
            ),
            (self.not_started, "Not started. Do not run these on this Mac: put right what is named, then give them to `harness-command run-on-github`:"),
            (self.not_accepted, "No GitHub workflow accepts these commands. Run them on this Mac:"),
        ];
        let text: Vec<String> = parts.into_iter().filter(|(lines, _)| !lines.is_empty()).map(|(lines, title)| format!("{title}\n  {}", lines.join("\n  "))).collect();
        let text = text.join("\n\n");
        if failed { Err(text) } else { Ok(text) }
    }
}

fn is_one_command(text: &str) -> bool {
    let commands = chained_commands(text);
    // Compared with the text too, as `npm test &` holds one command and a separator.
    commands.len() == 1 && commands[0] == text.trim()
}

#[cfg(test)]
mod tests;
