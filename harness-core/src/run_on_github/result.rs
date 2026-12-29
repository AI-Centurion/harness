//! Reading how a run on GitHub ended, and the message that tells the agent.

use std::path::Path;

use serde_json::Value;

use super::agent_message::agent_message;
use crate::check::error_lines;
use crate::db::{GithubRun, GithubRunResult};
use crate::pr::report::failing_lines;
use crate::{cli, git, prompts};

/// The conclusion saved for a run whose end Harness never learned.
const UNKNOWN: &str = "unknown";

/// What the agent is told of a run whose jobs a condition in the workflow skipped, as in a fork.
const SKIPPED: &str = "Its workflow does not run in this repository, so nothing ran. Run this command on this Mac.";

const RESULTS: &str = prompts::text(include_str!("../../../prompts/messages/github-results.md"));

/// How `run` ended, read from GitHub in `folder`; None while it goes on or GitHub does not answer. A run that was
/// deleted, or that started too long ago (`overdue`), ends as `UNKNOWN`.
pub fn read_result(folder: &Path, run: &GithubRun) -> Option<GithubRunResult> {
    read_result_with(run, &|args| git::run("gh", folder, args))
}

/// `read_result`, running `gh` with the arguments `gh` is given.
fn read_result_with(run: &GithubRun, gh: &dyn Fn(&[&str]) -> Result<String, String>) -> Option<GithubRunResult> {
    let id = run.started.run_id.to_string();
    let view = ["run", "view", &id, "--repo", &run.repository];
    let answer = gh(&[&view[..], &["--json", "status,conclusion,updatedAt"]].concat());
    let deleted = answer.as_ref().is_err_and(|e| git::http_status(e) == Some(404));
    let finished = answer.ok().and_then(|a| serde_json::from_str::<Value>(&a).ok()).filter(|a| a["status"] == "completed");
    let Some(finished) = finished else {
        return (deleted || run.overdue).then(|| GithubRunResult { conclusion: UNKNOWN.into(), finished_at: None, errors: None, message: None });
    };
    let conclusion = finished["conclusion"].as_str().unwrap_or(UNKNOWN).to_string();
    let (errors, message) = match conclusion.as_str() {
        "success" => (None, agent_message(run.started.run_id, &run.repository, gh)),
        "skipped" => (None, Some(SKIPPED.to_string())),
        _ => (Some(failed_log(&view, gh)), agent_message(run.started.run_id, &run.repository, gh)),
    };
    Some(GithubRunResult { conclusion, finished_at: finished["updatedAt"].as_str().map(String::from), errors, message })
}

/// The error lines in the log of the run `view` shows, or why there are none.
fn failed_log(view: &[&str], gh: &dyn Fn(&[&str]) -> Result<String, String>) -> String {
    match gh(&[view, &["--log-failed"]].concat()) {
        Ok(log) => error_lines(&failing_lines(&log, usize::MAX)),
        Err(e) => format!("The log could not be read: {e}"),
    }
}

/// The message with the results of `runs`, all of one request, cut to the longest text an agent is sent.
pub fn results_message(runs: &[GithubRun]) -> String {
    let Some(first) = runs.first() else { return String::new() };
    let summary: Vec<String> = runs.iter().map(summary_line).collect();
    let with_details = runs.iter().filter_map(|r| Some((r, details(r.result.as_ref()?)?)));
    let sections: String = with_details.map(|(r, text)| format!("\n\n--- {} ---\n{text}", r.started.command)).collect();
    let commit = first.commit.get(..8).unwrap_or(&first.commit);
    let results = format!("{}{sections}", summary.join("\n"));
    let message = prompts::fill(RESULTS, &[("branch", &first.branch), ("commit", commit), ("results", &results)]);
    message.chars().take(cli::MAX_TEXT).collect()
}

/// The error lines of a run that failed, then the message for its agent; None when it has neither.
fn details(result: &GithubRunResult) -> Option<String> {
    let texts = [&result.errors, &result.message].into_iter().flatten().map(|text| text.trim());
    let texts: Vec<&str> = texts.filter(|text| !text.is_empty()).collect();
    (!texts.is_empty()).then(|| texts.join("\n\n"))
}

/// `` - `cargo test` passed in 2m 35s: <url> ``
fn summary_line(run: &GithubRun) -> String {
    let conclusion = run.result.as_ref().map_or(UNKNOWN, |r| r.conclusion.as_str());
    let outcome = match conclusion {
        "success" => "passed",
        "failure" => "failed",
        "cancelled" => "was cancelled",
        "skipped" => "was skipped",
        "timed_out" => "ran out of time",
        UNKNOWN => "has no result: GitHub no longer says how it ended",
        other => other,
    };
    let time = run.seconds.map(|s| s.round() as i64).map(|s| format!(" in {}m {}s", s / 60, s % 60)).unwrap_or_default();
    format!("- `{}` {outcome}{time}: {}", run.started.command, run.started.url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::StartedGithubRun;

    fn run(overdue: bool) -> GithubRun {
        GithubRun {
            started: StartedGithubRun { run_id: 7, command: "cargo test".into(), url: "https://github.com/a/b/actions/runs/7".into() },
            request_id: 7,
            item_id: 1,
            repository: "a/b".into(),
            branch: "fix".into(),
            commit: "0123456789abcdef".into(),
            started_at: "2026-12-22T04:57:25.000Z".into(),
            overdue,
            result: None,
            seconds: None,
        }
    }

    fn result(conclusion: &str, errors: Option<&str>) -> GithubRunResult {
        GithubRunResult { conclusion: conclusion.into(), finished_at: None, errors: errors.map(String::from), message: None }
    }

    /// `gh` for a run that passed, whose artifact `download` puts in the folder it is given.
    fn passed_run(download: impl Fn(&Path) -> Result<String, String>) -> Option<GithubRunResult> {
        let gh = |args: &[&str]| {
            assert!(args[0] == "run" && args[2..5] == ["7", "--repo", "a/b"], "{args:?}");
            match args[1] {
                "download" => download(Path::new(args.last().unwrap())),
                _ if args.contains(&"--log-failed") => panic!("the log of a passed run is not read"),
                _ => Ok(r#"{"status":"completed","conclusion":"success","updatedAt":"2026-12-22T05:00:00Z"}"#.to_string()),
            }
        };
        read_result_with(&run(false), &gh)
    }

    #[test]
    fn a_passed_run_ends_with_the_message_it_left_for_its_agent() {
        let passed = |message: Option<&str>| {
            Some(GithubRunResult { finished_at: Some("2026-12-22T05:00:00Z".into()), message: message.map(String::from), ..result("success", None) })
        };
        for none in ["no artifact matches any of the names or patterns provided", "no valid artifacts found to download"] {
            assert_eq!(passed_run(|_| Err(none.into())), passed(None));
        }
        assert_eq!(passed_run(|_| Err("HTTP 502".into())), passed(Some("The run's message could not be read: HTTP 502")));
        let leaves_table = |folder: &Path| {
            assert!(!folder.exists(), "an earlier download is gone");
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("message.md"), "| File |").unwrap();
            Ok(String::new())
        };
        assert_eq!(passed_run(leaves_table), passed(Some("| File |")));
        assert_eq!(passed_run(leaves_table), passed(Some("| File |")));
    }

    #[test]
    fn a_failed_run_ends_with_its_error_lines_or_why_there_are_none() {
        let with_log = |log: Result<String, String>| {
            let gh = |args: &[&str]| match args[1] {
                "download" => Err("no valid artifacts found to download".into()),
                _ if args.contains(&"--log-failed") => log.clone(),
                _ => Ok(r#"{"status":"completed","conclusion":"failure"}"#.into()),
            };
            read_result_with(&run(false), &gh)
        };
        let log = "run\tcargo\t2026-12-22T05:00:00.0000000Z test a ... ok\nrun\tcargo\t2026-12-22T05:00:00.0000000Z test b ... FAILED\n";
        assert_eq!(with_log(Ok(log.into())), Some(result("failure", Some("test b ... FAILED"))));
        assert_eq!(with_log(Err("gone".into())), Some(result("failure", Some("The log could not be read: gone"))));
    }

    #[test]
    fn a_skipped_run_sends_its_command_back_to_this_mac() {
        let gh = |args: &[&str]| {
            assert!(!args.contains(&"--log-failed"), "a skipped run has no log");
            Ok(r#"{"status":"completed","conclusion":"skipped"}"#.to_string())
        };
        let skipped = read_result_with(&run(false), &gh);
        assert_eq!(skipped, Some(GithubRunResult { message: Some(SKIPPED.into()), ..result("skipped", None) }));
        let message = results_message(&[GithubRun { result: skipped, ..run(false) }]);
        assert!(message.contains("- `cargo test` was skipped: ") && message.contains("Run this command on this Mac"), "{message}");
    }

    #[test]
    fn a_run_that_goes_on_or_cannot_be_read_has_no_result_until_it_is_overdue_or_deleted() {
        let running = |_: &[&str]| Ok(r#"{"status":"in_progress","conclusion":""}"#.to_string());
        let offline = |_: &[&str]| Err("error connecting to api.github.com".to_string());
        let deleted = |_: &[&str]| Err("failed to get run: HTTP 404: Not Found".to_string());
        assert_eq!(read_result_with(&run(false), &running), None);
        assert_eq!(read_result_with(&run(false), &offline), None);
        assert_eq!(read_result_with(&run(true), &offline), Some(result(UNKNOWN, None)));
        assert_eq!(read_result_with(&run(false), &deleted), Some(result(UNKNOWN, None)));
    }

    #[test]
    fn one_message_gives_every_result_with_the_commit_the_error_lines_and_what_a_run_left() {
        let passed = GithubRun { result: Some(result("success", None)), seconds: Some(155.2), ..run(false) };
        let failed = GithubRun { result: Some(result("failure", Some("test b ... FAILED"))), ..run(false) };
        let coverage = GithubRun { result: Some(GithubRunResult { message: Some("| File |\n".into()), ..result("success", None) }), ..run(false) };
        let message = results_message(&[passed, failed, coverage]);
        assert!(message.contains("commit 01234567 of branch fix"), "{message}");
        assert!(message.contains("- `cargo test` passed in 2m 35s: https://github.com/a/b/actions/runs/7\n- `cargo test` failed: "), "{message}");
        assert!(message.contains("--- cargo test ---\ntest b ... FAILED\n\n--- cargo test ---\n| File |"), "{message}");
        assert_eq!(message.matches("---\n").count(), 2, "{message}");
        let long = GithubRun { result: Some(result("failure", Some(&"x".repeat(cli::MAX_TEXT)))), ..run(false) };
        assert_eq!(results_message(&[long]).chars().count(), cli::MAX_TEXT);
    }
}
