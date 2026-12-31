//! What Harness asks of GitHub for its timers, answered by a fake `gh`.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::repository::*;
use super::results::{recent_runs, timer_results};
use super::workflow_file::TimerFiles;
use crate::db::Timer;

/// Puts a `gh` first on PATH, once for the test process. In a folder with `gh-answers` it runs that script and notes the
/// call in `gh-calls`, with what it was sent; elsewhere it is the real `gh`.
fn fake_gh_on_path() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let bin = std::env::temp_dir().join(format!("harness-fake-gh-{}", std::process::id()));
        std::fs::create_dir_all(&bin).unwrap();
        let path = std::env::var("PATH").unwrap_or_default();
        let script = format!(
            "#!/bin/sh\n[ -f gh-answers ] || {{ PATH='{path}' exec gh \"$@\"; }}\n\
             case \"$*\" in *'--input -') sent=$(cat) ;; esac\necho \"$* $sent\" | tr '\\n' ' ' >> gh-calls; echo >> gh-calls\n. ./gh-answers\n"
        );
        std::fs::write(bin.join("gh"), script).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(bin.join("gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        std::env::set_var("PATH", format!("{}:{path}", bin.display()));
    });
}

/// A home folder where `gh` answers a call that holds a key of `answers` with its value: the first that fits, so a more
/// exact one goes first. A value that starts with "gh: " is GitHub's refusal, and any other call is refused as offline.
fn home(name: &str, answers: &[(&str, &str)]) -> PathBuf {
    fake_gh_on_path();
    let dir = std::env::temp_dir().join(format!("harness-timer-gh-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let case = |(call, answer): &(&str, &str)| match answer.strip_prefix("gh: ") {
        Some(refusal) => format!("*'{call}'*) echo 'gh: {refusal}' >&2; exit 1 ;;\n"),
        None => format!("*'{call}'*) echo '{answer}' ;;\n"),
    };
    let cases: String = answers.iter().map(case).collect();
    std::fs::write(dir.join("gh-answers"), format!("case \"$*\" in\n{cases}*) echo 'error connecting to api.github.com' >&2; exit 1 ;;\nesac\n")).unwrap();
    dir
}

/// The calls that changed something, as the method with the path, and what was sent.
fn changes(home: &Path) -> Vec<(String, Value)> {
    let calls = std::fs::read_to_string(home.join("gh-calls")).unwrap_or_default();
    let change = |line: &str| {
        let (call, sent) = line.strip_prefix("api -X ")?.split_once(" --input - ")?;
        Some((call.to_string(), serde_json::from_str(sent).unwrap()))
    };
    calls.lines().filter_map(change).collect()
}

const BRANCH_ANSWER: &str = r#"{"data":{"repository":{"defaultBranchRef":{"name":"main","target":{"oid":"c1"}},"workflow":null,"prompts":null}}}"#;
const TREE: (&str, &str) = ("git/trees", r#"{"sha":"t1"}"#);
const COMMIT: (&str, &str) = ("git/commits", r#"{"sha":"c2"}"#);
const MOVED: (&str, &str) = ("-X PATCH repos/o/r/git/refs/heads/harness-claude-timers", "{}");
const ONE_OPEN: (&str, &str) = ("pulls?state=open&head=o:harness-claude-timers", r#"[{"number":7,"html_url":"u7"}]"#);
const NONE_OPEN: (&str, &str) = ("pulls?state=open", "[]");

fn propose(name: &str, answers: &[(&str, &str)]) -> (PathBuf, Result<String, String>) {
    let home = home(name, &[&[("api graphql", BRANCH_ANSWER)], answers].concat());
    let base = default_branch(&home, "o/r").unwrap();
    let files = TimerFiles { workflow: Some("w".into()), prompts: Default::default() };
    let proposed = propose_timer_files(&home, "o/r", &base, &files);
    (home, proposed)
}

#[test]
fn a_first_change_makes_the_branch_and_opens_a_pull_request() {
    let missing = ("-X PATCH", "gh: Reference does not exist (HTTP 422)");
    let (home, proposed) = propose("first", &[TREE, COMMIT, missing, ("-X POST repos/o/r/git/refs", "{}"), NONE_OPEN, ("-X POST repos/o/r/pulls", r#"{"html_url":"u8"}"#)]);
    assert_eq!(proposed.unwrap(), "u8");
    let changes = changes(&home);
    assert_eq!(changes[0], ("POST repos/o/r/git/trees".into(), json!({ "base_tree": "c1", "tree": [{ "path": ".github/workflows/claude-timers.yml", "mode": "100644", "type": "blob", "content": "w" }] })));
    assert_eq!((&changes[1].1["tree"], &changes[1].1["parents"]), (&json!("t1"), &json!(["c1"])));
    assert_eq!(changes[3], ("POST repos/o/r/git/refs".into(), json!({ "ref": "refs/heads/harness-claude-timers", "sha": "c2" })));
    assert_eq!((&changes[4].1["head"], &changes[4].1["base"]), (&json!("harness-claude-timers"), &json!("main")));
}

#[test]
fn a_later_change_replaces_what_the_open_pull_request_holds() {
    let (home, proposed) = propose("later", &[TREE, COMMIT, MOVED, ONE_OPEN]);
    assert_eq!(proposed.unwrap(), "u7");
    let changes = changes(&home);
    assert_eq!(changes.len(), 3);
    assert_eq!(changes[2].1, json!({ "sha": "c2", "force": true }));
}

#[test]
fn a_change_github_refuses_says_why() {
    let refused = |name: &str, answers: &[(&str, &str)]| propose(name, answers).1.unwrap_err();
    assert_eq!(refused("offline", &[]), "error connecting to api.github.com");
    assert!(refused("no-branch", &[TREE, COMMIT, ("-X PATCH", "gh: Not Found (HTTP 404)"), ("-X POST repos/o/r/git/refs", "gh: Not Found (HTTP 404)")]).contains("gh auth refresh --scopes workflow"));
    let forbidden = refused("forbidden", &[TREE, COMMIT, ("-X PATCH", "gh: Forbidden (HTTP 403)"), ("-X POST repos/o/r/git/refs", "{}")]);
    assert!(forbidden.starts_with("gh: Forbidden (HTTP 403). If this Mac"), "{forbidden}");
    assert_eq!(refused("no-address", &[TREE, COMMIT, MOVED, NONE_OPEN, ("-X POST repos/o/r/pulls", "{}")]), "GitHub gave the pull request no address.");
    assert!(refused("unreadable", &[("git/trees", "<html>")]).starts_with("GitHub's answer could not be read"));
}

#[test]
fn a_repository_without_an_owner_or_a_commit_has_no_default_branch() {
    let home = home("empty", &[("api graphql", r#"{"data":{"repository":{"defaultBranchRef":null}}}"#)]);
    assert_eq!(default_branch(&home, "r").unwrap_err(), "The timer's repository has no owner.");
    assert_eq!(default_branch(&home, "o/r").unwrap_err(), "o/r has no commit to add a workflow to.");
}

#[test]
fn an_open_pull_request_no_timer_needs_is_closed() {
    let open = home("withdraw", &[ONE_OPEN, ("-X PATCH repos/o/r/pulls/7", "{}")]);
    withdraw_timer_files(&open, "o/r").unwrap();
    assert_eq!(changes(&open), [("PATCH repos/o/r/pulls/7".into(), json!({ "state": "closed" }))]);
    let none = home("withdraw-none", &[NONE_OPEN]);
    withdraw_timer_files(&none, "o/r").unwrap();
    assert!(changes(&none).is_empty());
}

#[test]
fn secret_names_are_the_repositorys_and_its_organisations_without_harnesss_own() {
    let own = ("actions/secrets", "LOGS_TOKEN\nCLAUDE_CODE_OAUTH_TOKEN\nBOTH");
    let shared = home("secrets", &[own, ("actions/organization-secrets", "BOTH\nAPI_KEY")]);
    assert_eq!(secret_names(&shared, "o/r").unwrap(), ["API_KEY", "BOTH", "LOGS_TOKEN"]);
    let personal = home("secrets-personal", &[own, ("actions/organization-secrets", "gh: Not Found (HTTP 404)")]);
    assert_eq!(secret_names(&personal, "o/r").unwrap(), ["BOTH", "LOGS_TOKEN"]);
    assert!(secret_names(&home("secrets-offline", &[]), "o/r").is_err());
}

fn timers() -> [Timer; 2] {
    [1, 2].map(|id| Timer { id, repository: Some("o/r".into()), ..Default::default() })
}

const RUNS: &str = "actions/workflows/claude-timers.yml/runs";
const STATE: (&str, &str) = ("actions/workflows/claude-timers.yml", r#"{"state":"active"}"#);
const ISSUE: &str = r#"[{"number":5,"title":"Slow","url":"i5","updated":"2999-01-01T00:00:00Z"}]"#;

fn run_answer(title: &str, conclusion: &str) -> String {
    format!(r#"{{"id":9,"title":"{title}","url":"r9","started":"2999-01-01T00:00:00Z","conclusion":"{conclusion}"}}"#)
}

#[test]
fn each_timer_gets_its_runs_and_issues_and_its_own_part_of_a_shared_failure() {
    let runs = format!("[{}]", run_answer("Timers 1, 2", "failure"));
    let jobs = r#"[{"name":"Timer 1 / Claude","conclusion":"success"},{"name":"Timer 2 / Claude","conclusion":"failure"}]"#;
    let home = home("results", &[(RUNS, &runs), STATE, ("actions/runs/9/jobs", jobs), ("labels=harness-timer-1&", ISSUE), ("labels=harness-timer-2&", "[]")]);
    let results = timer_results(&home, "o/r", &timers());
    let seen = |i: usize| (results[i].timer, results[i].runs_this_week, results[i].runs[0].conclusion.as_deref(), results[i].findings.len(), results[i].workflow_state.as_deref(), results[i].error.as_deref());
    assert_eq!(seen(0), (1, 1, Some("success"), 1, Some("active"), None));
    assert_eq!(seen(1), (2, 1, Some("failure"), 0, Some("active"), None));
}

#[test]
fn runs_are_read_page_by_page_while_a_full_page_is_of_the_last_week() {
    let full = format!("[{}]", vec![run_answer("Timer 1", "success"); 100].join(","));
    let old = full.replace("2999", "2001");
    let count = |name: &str, answers: &[(&str, &str)]| {
        let home = home(name, &[answers, &[STATE, ("issues?", "[]")]].concat());
        let runs = timer_results(&home, "o/r", &timers()[..1])[0].runs_this_week;
        (runs, std::fs::read_to_string(home.join("gh-calls")).unwrap().matches("/runs?event=schedule").count())
    };
    assert_eq!(count("two-pages", &[("&page=1 ", &full), ("&page=2 ", "[]")]), (100, 2));
    assert_eq!(count("old-page", &[("&page=1 ", &full), ("&page=2 ", &old)]), (100, 2));
    assert_eq!(count("many-pages", &[(RUNS, &full)]), (1000, 10));
    let from_then = home("just-a-week", &[("&page=1 ", &old), ("&page=2 ", "[]")]);
    recent_runs(&from_then, "o/r", "2001-01-01T00:00:00Z").unwrap();
    assert!(std::fs::read_to_string(from_then.join("gh-calls")).unwrap().contains("&page=2 "), "more runs may have started in that second");
}

#[test]
fn results_that_cannot_be_read_say_why_and_without_a_workflow_there_are_none() {
    let errors = |home: &Path| timer_results(home, "o/r", &timers()).into_iter().map(|r| (r.timer, r.error)).collect::<Vec<_>>();
    let offline = Some("error connecting to api.github.com".to_string());
    assert_eq!(errors(&home("results-offline", &[])), [(1, offline.clone()), (2, offline.clone())]);
    assert_eq!(errors(&home("results-no-runs", &[(RUNS, "gh: Oops (HTTP 500)"), STATE]))[0].1.as_deref(), Some("gh: Oops (HTTP 500)"));
    assert_eq!(errors(&home("results-no-issues", &[(RUNS, "[]"), STATE, ("labels=harness-timer-2&", "[]")])), [(1, offline), (2, None)]);
    let missing = home("results-missing", &[(STATE.0, "gh: Not Found (HTTP 404)"), ("issues?", "[]")]);
    let results = timer_results(&missing, "o/r", &timers());
    assert_eq!((&results[0].workflow_state, results[0].runs_this_week, &results[0].error), (&None, 0, &None));
}
