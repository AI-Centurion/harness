use std::path::PathBuf;
use std::process::Command;

use super::*;

const WORKFLOW: &str = "on:\n  workflow_dispatch:\n    inputs:\n      command:\n        options:\n          - cargo test\n          - go test\n";

fn git(folder: &Path, args: &[&str]) {
    let config = ["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"];
    assert!(Command::new("git").args(config).args(args).current_dir(folder).output().unwrap().status.success(), "{args:?}");
}

/// A repository on branch `fix`, pushed to an origin named `a/b` as on GitHub, with a workflow that accepts
/// `cargo test` and `go test`.
fn pushed_repository(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("harness-run-on-github-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (origin, folder) = (root.join("a/b.git"), root.join("tree"));
    std::fs::create_dir_all(&origin).unwrap();
    std::fs::create_dir_all(folder.join(".github/workflows")).unwrap();
    git(&origin, &["init", "-q", "--bare"]);
    git(&folder, &["init", "-q", "-b", "fix"]);
    git(&folder, &["remote", "add", "origin", "https://github.com/a/b.git"]);
    git(&folder, &["config", &format!("url.{}.insteadOf", origin.display()), "https://github.com/a/b.git"]);
    std::fs::write(folder.join(".github/workflows/tests.yml"), WORKFLOW).unwrap();
    git(&folder, &["add", "."]);
    git(&folder, &["commit", "-qm", "a"]);
    git(&folder, &["push", "-q", "origin", "fix"]);
    folder
}

/// Runs the command from `folder` as item 1, with a database file kept beside the folder and GitHub answering `start`.
fn run_as_item(folder: &Path, commands: &[&str], start: StartRun) -> Result<String, String> {
    let commands: Vec<String> = commands.iter().map(|c| c.to_string()).collect();
    run_from(folder, &commands, None, &|| Ok((database(folder), 1)), start)
}

fn database(folder: &Path) -> Connection {
    db::open(folder.with_file_name("harness.db").to_str().unwrap()).unwrap()
}

fn starts(_: &Path, workflow: &str, branch: &str, WorkflowInputs { command, .. }: WorkflowInputs) -> Result<StartedGithubRun, StartFailure> {
    assert_eq!((workflow, branch), ("tests.yml", "fix"));
    Ok(StartedGithubRun { run_id: command.len() as i64, command: command.into(), url: format!("https://run/{}", command.len()) })
}

fn never_starts(_: &Path, _: &str, _: &str, _: WorkflowInputs) -> Result<StartedGithubRun, StartFailure> {
    panic!("nothing should start")
}

#[test]
fn accepted_commands_start_and_are_saved_and_the_others_are_to_be_run_on_this_mac() {
    let folder = pushed_repository("starts");
    let answer = run_as_item(&folder, &["cargo test", "npm test", "go test"], &starts).unwrap();
    assert!(answer.starts_with("Running on GitHub."), "{answer}");
    assert!(answer.contains("\n  cargo test  https://run/10\n  go test  https://run/7\n"), "{answer}");
    assert!(answer.ends_with("Run them on this Mac:\n  npm test"), "{answer}");
    let runs = db::unfinished_github_runs(&database(&folder)).unwrap();
    assert_eq!(runs.len(), 2);
    assert!(runs.iter().all(|r| r.request_id == 10 && r.item_id == 1 && r.repository == "a/b" && r.branch == "fix" && r.commit.len() == 40));
    let again = run_as_item(&folder, &["cargo test"], &never_starts).unwrap();
    assert!(again.contains("cargo test  (started before, on the same commit)"), "{again}");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_commit_github_does_not_have_is_not_started_and_not_sent_to_this_mac() {
    let folder = pushed_repository("unpushed");
    let refusal = || run_as_item(&folder, &["cargo test"], &never_starts).unwrap_err();
    std::fs::write(folder.join("new"), "").unwrap();
    assert!(refusal().contains("Do not run these on this Mac") && refusal().contains("uncommitted files"), "{}", refusal());
    git(&folder, &["add", "."]);
    git(&folder, &["commit", "-qm", "b"]);
    assert!(refusal().contains("push it"), "{}", refusal());
    git(&folder, &["checkout", "-q", "--detach"]);
    assert!(refusal().contains("no branch is checked out"), "{}", refusal());
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_command_github_fails_to_start_is_an_error_and_one_it_cannot_run_goes_to_this_mac() {
    let folder = pushed_repository("fails");
    let failed = run_as_item(&folder, &["cargo test"], &|_, _, _, _| Err(StartFailure::Failed("GitHub is down".into()))).unwrap_err();
    assert!(failed.starts_with("Not started.") && failed.contains("cargo test: GitHub is down"), "{failed}");
    let not_available = run_as_item(&folder, &["cargo test"], &|_, _, _, _| Err(StartFailure::NotAvailable));
    assert_eq!(not_available.as_deref(), Ok("No GitHub workflow accepts these commands. Run them on this Mac:\n  cargo test"));
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_caller_that_is_no_agent_starts_nothing() {
    let folder = pushed_repository("no-agent");
    let refusal = run_from(&folder, &["cargo test".into()], None, &|| Err("nobody would get the results".into()), &never_starts).unwrap_err();
    assert!(refusal.contains("cargo test: nobody would get the results"), "{refusal}");
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn commands_no_workflow_accepts_need_no_agent_and_no_repository() {
    let answer = run_from(&std::env::temp_dir(), &["cargo test".into(), "npm test".into()], None, &|| panic!("not asked"), &never_starts);
    assert_eq!(answer.as_deref(), Ok("No GitHub workflow accepts these commands. Run them on this Mac:\n  cargo test\n  npm test"));
}

#[test]
fn no_command_gives_the_usage() {
    assert_eq!(run_on_github(&[]), Err(crate::usage("run-on-github")));
}

#[test]
fn the_pull_request_comes_before_the_commands_and_reaches_the_workflow() {
    let args = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    let given = args(&["--pull-request", "12", "cargo test"]);
    let (pull_request, commands) = take_pull_request(&given).unwrap();
    let folder = pushed_repository("pull-request");
    let start = |_: &Path, _: &str, _: &str, inputs: WorkflowInputs| {
        assert_eq!(inputs, WorkflowInputs { command: "cargo test", pull_request: Some(12) });
        Ok(StartedGithubRun { run_id: 1, command: inputs.command.into(), url: "https://run/1".into() })
    };
    assert!(run_from(&folder, commands, pull_request, &|| Ok((database(&folder), 1)), &start).is_ok());
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
    for wrong in [args(&["--pull-request"]), args(&["--pull-request", "cargo test"])] {
        assert_eq!(run_on_github(&wrong), Err(crate::usage("run-on-github")));
    }
}

#[test]
fn commands_chained_in_one_argument_are_refused() {
    for chained in ["cd app && npm test", "npm ci; npm test", "npm test | tail", "npm test &", "npm ci\nnpm test", " "] {
        let refusal = run_on_github(&[chained.to_string()]).unwrap_err();
        assert!(refusal.contains("is not one command"), "{chained}: {refusal}");
    }
}

#[test]
fn a_command_with_quoted_separators_is_one_command() {
    for single in ["npx vitest -t 'a | b; c'", "cargo test \"x \\\" && y\"", "cargo test 2>&1", "cargo test &> log", "grep a\\;b f"] {
        assert!(is_one_command(single), "{single}");
    }
}
