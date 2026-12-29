//! The coverage commands a GitHub workflow accepts, run there on the branch's pushed commit; unlike run-on-github, this
//! waits for the runs, as it writes their tables into the pull request itself.

use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::db::StartedGithubRun;
use crate::git;
use crate::run_on_github::{accepting_workflow, agent_message, start_run, PushedCommit, StartFailure, WorkflowInputs};

/// How long to wait for the runs: a coverage workflow measures for up to 30 minutes, then reports.
const RUNS_TIME_LIMIT: Duration = Duration::from_secs(60 * 60);
const POLL_INTERVAL: Duration = Duration::from_secs(20);

/// What each of `commands` that a workflow accepts gave on GitHub, as the coverage script's arguments: `--table <command>
/// <file>` with the table saved in `folder`, or `--not-measured <command> <reason>`. A command no workflow accepts, or
/// one the repository cannot run there, is left for the script to measure here.
pub fn measure(root: &Path, commands: &[&str], pull_request: Option<i64>, folder: &Path) -> Result<Vec<String>, String> {
    let gh = |args: &[&str]| git::run("gh", root, args);
    let github = Github { pushed_commit: &PushedCommit::of, repository: &git::origin_owner_name, start: &start_run, gh: &gh, limit: RUNS_TIME_LIMIT, interval: POLL_INTERVAL };
    measure_with(root, commands, pull_request, folder, &github)
}

/// Starts one command: the repository's root, the workflow file that accepts it, the branch, and its inputs.
type StartRun<'a> = &'a dyn Fn(&Path, &str, &str, WorkflowInputs) -> Result<StartedGithubRun, StartFailure>;

/// What `measure` asks of git and GitHub, and how long it waits for them.
struct Github<'a> {
    pushed_commit: &'a dyn Fn(&Path) -> Result<PushedCommit, String>,
    repository: &'a dyn Fn(&Path) -> Option<String>,
    start: StartRun<'a>,
    gh: &'a dyn Fn(&[&str]) -> Result<String, String>,
    limit: Duration,
    interval: Duration,
}

/// `measure`, with `github` for git and GitHub.
fn measure_with(root: &Path, commands: &[&str], pull_request: Option<i64>, folder: &Path, github: &Github) -> Result<Vec<String>, String> {
    let accepted: Vec<_> = commands.iter().filter_map(|c| accepting_workflow(root, c).map(|a| (c.to_string(), a.workflow))).collect();
    if accepted.is_empty() {
        return Ok(vec![]);
    }
    let mut results = Results::default();
    let commit = match (github.pushed_commit)(root) {
        Ok(commit) => commit,
        Err(reason) => {
            accepted.iter().for_each(|(command, _)| results.not_measured(command, &format!("it could not start on GitHub: {reason}.")));
            return Ok(results.0);
        }
    };
    let repository = (github.repository)(root).ok_or(git::NO_GITHUB_REMOTE)?;
    let runs = start_all(root, &accepted, &commit.branch, pull_request, github.start, &mut results);
    let gh = github.gh;
    let conclusions = wait_for(&runs, &repository, gh, github.limit, github.interval);
    for (run, conclusion) in runs.iter().zip(conclusions) {
        let message = conclusion.and_then(|conclusion| agent_message(run.run_id, &repository, gh).ok_or(format!("the run on GitHub ended in {conclusion} and left no table: {}", run.url)));
        match message.and_then(|message| table_or_reason(&message)) {
            Ok(table) => {
                let file = folder.join(format!("table-{}.md", run.run_id));
                std::fs::write(&file, table).map_err(|e| e.to_string())?;
                results.0.extend(["--table".to_string(), run.command.clone(), file.to_string_lossy().into_owned()]);
            }
            Err(reason) => results.not_measured(&run.command, &reason),
        }
    }
    Ok(results.0)
}

/// Starts each of `accepted` (command, workflow) on `branch`, and gives the runs that started; one that failed to start
/// is noted in `results`, and one the repository cannot run on GitHub is left out, for the script to run here.
fn start_all(root: &Path, accepted: &[(String, String)], branch: &str, pull_request: Option<i64>, start: StartRun, results: &mut Results) -> Vec<StartedGithubRun> {
    let mut runs = vec![];
    for (command, workflow) in accepted {
        let inputs = WorkflowInputs { command, pull_request: pull_request.filter(|_| takes_pull_request(root, workflow)) };
        match start(root, workflow, branch, inputs) {
            Ok(run) => runs.push(run),
            Err(StartFailure::NotAvailable) => {}
            Err(StartFailure::Failed(reason)) => results.not_measured(command, &format!("it could not start on GitHub: {reason}")),
        }
    }
    runs
}

/// The coverage script's arguments.
#[derive(Default)]
struct Results(Vec<String>);

impl Results {
    fn not_measured(&mut self, command: &str, reason: &str) {
        self.0.extend(["--not-measured".to_string(), command.to_string(), reason.to_string()]);
    }
}

/// How each of `runs` of `repository` ended, such as "success" or "failure", in the same order, asking GitHub every
/// `interval`; an error for one that had not ended within `limit`.
fn wait_for(runs: &[StartedGithubRun], repository: &str, gh: &dyn Fn(&[&str]) -> Result<String, String>, limit: Duration, interval: Duration) -> Vec<Result<String, String>> {
    let start = Instant::now();
    let mut conclusions: Vec<Option<String>> = vec![None; runs.len()];
    while conclusions.iter().any(Option::is_none) && start.elapsed() < limit {
        std::thread::sleep(interval);
        for (run, conclusion) in runs.iter().zip(conclusions.iter_mut()).filter(|(_, c)| c.is_none()) {
            *conclusion = gh(&["run", "view", &run.run_id.to_string(), "--repo", repository, "--json", "status,conclusion"]).ok().and_then(|view| ended(&view));
        }
    }
    let minutes = limit.as_secs() / 60;
    runs.iter().zip(conclusions).map(|(run, c)| c.ok_or(format!("the run on GitHub had not ended after {minutes} minutes: {}", run.url))).collect()
}

/// How a run ended, from `gh run view --json status,conclusion`; None while it goes on.
fn ended(view: &str) -> Option<String> {
    let view: Value = serde_json::from_str(view).ok()?;
    (view["status"] == "completed").then(|| view["conclusion"].as_str().unwrap_or("no conclusion").to_string())
}

/// The coverage table in a run's `message`, or why there is none. A run that failed because coverage fell still left
/// its table, so how the run ended does not matter once it left one.
fn table_or_reason(message: &str) -> Result<String, String> {
    let message = message.trim();
    if message.starts_with('|') || message.starts_with("Coverage:") {
        Ok(message.to_string())
    } else {
        Err(message.strip_prefix("The run's message could not be read: ").map_or(message.to_string(), |e| format!("its table on GitHub could not be read: {e}")))
    }
}

/// Whether `workflow` in `root` has a `pull-request` input, which GitHub refuses for others.
fn takes_pull_request(root: &Path, workflow: &str) -> bool {
    std::fs::read_to_string(root.join(".github/workflows").join(workflow)).is_ok_and(|text| text.lines().any(|line| line.trim() == "pull-request:"))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_run_has_ended_only_once_completed() {
        assert_eq!(ended(r#"{"status":"completed","conclusion":"failure"}"#), Some("failure".into()));
        assert_eq!(ended(r#"{"status":"in_progress","conclusion":""}"#), None);
        assert_eq!(ended("not json"), None);
    }

    #[test]
    fn a_table_is_used_however_the_run_ended_and_anything_else_is_the_reason() {
        let table = "| File | Before | After | Change |\n|---|---|---|---|\n| `a.rs` | 1% | 2% | +1% |\n";
        assert_eq!(table_or_reason(table), Ok(table.trim().to_string()));
        let none = "Coverage: none of the changed files holds code this command measures.";
        assert_eq!(table_or_reason(none), Ok(none.to_string()));
        assert_eq!(table_or_reason("The run's message could not be read: gone"), Err("its table on GitHub could not be read: gone".into()));
    }

    #[test]
    fn only_a_workflow_with_a_pull_request_input_is_given_the_number() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert!(takes_pull_request(root, "deklonk.yml"));
        assert!(!takes_pull_request(root, "cargo-coverage.yml"));
        assert!(!takes_pull_request(root, "missing.yml"));
    }

    #[test]
    fn no_command_a_workflow_accepts_leaves_every_one_to_the_script() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(measure(root, &["npx jest --coverage"], Some(1), root), Ok(vec![]));
    }

    #[test]
    fn each_run_gives_how_it_ended_or_that_it_had_not_within_the_limit() {
        let run = |id| StartedGithubRun { run_id: id, command: "npm run coverage".into(), url: format!("https://github.com/a/b/actions/runs/{id}") };
        let gh = |args: &[&str]| {
            assert_eq!(args[3..], ["--repo", "a/b", "--json", "status,conclusion"]);
            Ok(if args[2] == "1" { r#"{"status":"completed","conclusion":"success"}"# } else { r#"{"status":"queued","conclusion":""}"# }.to_string())
        };
        let ended = wait_for(&[run(1), run(2)], "a/b", &gh, Duration::from_millis(20), Duration::from_millis(1));
        assert_eq!(ended, [Ok("success".to_string()), Err("the run on GitHub had not ended after 0 minutes: https://github.com/a/b/actions/runs/2".to_string())]);
    }

    /// A repository root whose workflows accept two coverage commands, one of them with a `pull-request` input.
    fn workflows(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("harness-coverage-github-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".github/workflows")).unwrap();
        let workflow = |input: &str, options: &[&str]| {
            let options: String = options.iter().map(|o| format!("          - {o}\n")).collect();
            format!("on:\n  workflow_dispatch:\n    inputs:\n{input}      command:\n        options:\n{options}")
        };
        std::fs::write(root.join(".github/workflows/a.yml"), workflow("", &["npm run coverage", "npx vitest run --coverage", "npx jest --coverage"])).unwrap();
        std::fs::write(root.join(".github/workflows/b.yml"), workflow("      pull-request:\n        type: string\n", &["cargo llvm-cov --workspace"])).unwrap();
        root
    }

    fn pushed(_: &Path) -> Result<PushedCommit, String> {
        Ok(PushedCommit { branch: "feature".into(), hash: "abc".into() })
    }

    fn github_repository(_: &Path) -> Option<String> {
        Some("a/b".into())
    }

    fn started(id: i64, command: &str) -> StartedGithubRun {
        StartedGithubRun { run_id: id, command: command.into(), url: format!("https://github.com/a/b/actions/runs/{id}") }
    }

    const TABLE: &str = "| File | Before | After | Change |\n|---|---|---|---|\n| `a.rs` | 1% | 2% | +1% |";

    /// A `gh` whose runs have all ended in `conclusion`; the download of run `with_table` leaves TABLE.
    fn gh_with(conclusion: &'static str, with_table: i64) -> impl Fn(&[&str]) -> Result<String, String> {
        move |args: &[&str]| match args[1] {
            "view" => Ok(format!(r#"{{"status":"completed","conclusion":"{conclusion}"}}"#)),
            "download" if args[2] == with_table.to_string() => {
                std::fs::create_dir_all(args[8]).unwrap();
                std::fs::write(Path::new(args[8]).join("message.md"), TABLE).unwrap();
                Ok(String::new())
            }
            _ => Err("no artifact matches any of the names or patterns provided".into()),
        }
    }

    #[test]
    fn each_command_gives_its_table_its_reason_or_is_left_to_run_here() {
        let root = workflows("all");
        let inputs = std::cell::RefCell::new(vec![]);
        let start = |_: &Path, workflow: &str, branch: &str, inputs_given: WorkflowInputs| {
            inputs.borrow_mut().push((workflow.to_string(), branch.to_string(), inputs_given.command.to_string(), inputs_given.pull_request));
            match inputs_given.command {
                "cargo llvm-cov --workspace" => Ok(started(1, "cargo llvm-cov --workspace")),
                "npm run coverage" => Ok(started(2, "npm run coverage")),
                "npx vitest run --coverage" => Err(StartFailure::Failed("GitHub is down".into())),
                _ => Err(StartFailure::NotAvailable),
            }
        };
        let gh = gh_with("failure", 1);
        let github = Github { pushed_commit: &pushed, repository: &github_repository, start: &start, gh: &gh, limit: Duration::from_secs(5), interval: Duration::ZERO };
        let commands = ["cargo llvm-cov --workspace", "npm run coverage", "npx vitest run --coverage", "npx jest --coverage"];
        let results = measure_with(&root, &commands, Some(9), &root, &github).unwrap();
        let table = root.join("table-1.md").to_string_lossy().into_owned();
        assert_eq!(
            results,
            [
                "--not-measured",
                "npx vitest run --coverage",
                "it could not start on GitHub: GitHub is down",
                "--table",
                "cargo llvm-cov --workspace",
                &table,
                "--not-measured",
                "npm run coverage",
                "the run on GitHub ended in failure and left no table: https://github.com/a/b/actions/runs/2",
            ]
        );
        assert_eq!(std::fs::read_to_string(&table).unwrap(), TABLE);
        let given: Vec<_> = inputs.borrow().iter().map(|(w, b, c, p)| format!("{w} {b} {c} {p:?}")).collect();
        assert_eq!(given, ["b.yml feature cargo llvm-cov --workspace Some(9)", "a.yml feature npm run coverage None", "a.yml feature npx vitest run --coverage None", "a.yml feature npx jest --coverage None"]);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_commit_github_does_not_have_measures_nothing_there_and_says_why() {
        let root = workflows("unpushed");
        let unpushed = |_: &Path| Err("branch feature on GitHub is not at this commit: push it".to_string());
        let never = |_: &Path, _: &str, _: &str, _: WorkflowInputs| -> Result<StartedGithubRun, StartFailure> { panic!("started") };
        let gh = |_: &[&str]| -> Result<String, String> { panic!("asked gh") };
        let github = Github { pushed_commit: &unpushed, repository: &github_repository, start: &never, gh: &gh, limit: Duration::ZERO, interval: Duration::ZERO };
        let results = measure_with(&root, &["npm run coverage"], None, &root, &github).unwrap();
        assert_eq!(results, ["--not-measured", "npm run coverage", "it could not start on GitHub: branch feature on GitHub is not at this commit: push it."]);
        let no_remote = Github { pushed_commit: &pushed, repository: &|_| None, ..github };
        assert_eq!(measure_with(&root, &["npm run coverage"], None, &root, &no_remote), Err(git::NO_GITHUB_REMOTE.to_string()));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_table_that_cannot_be_saved_is_an_error() {
        let root = workflows("unsaved");
        let start = |_: &Path, _: &str, _: &str, _: WorkflowInputs| Ok(started(7, "npm run coverage"));
        let gh = gh_with("success", 7);
        let github = Github { pushed_commit: &pushed, repository: &github_repository, start: &start, gh: &gh, limit: Duration::from_secs(5), interval: Duration::ZERO };
        let error = measure_with(&root, &["npm run coverage"], None, &root.join("missing"), &github).unwrap_err();
        assert!(error.contains("No such file"), "{error}");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
