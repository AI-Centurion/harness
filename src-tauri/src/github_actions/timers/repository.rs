//! The timer files on GitHub: what the default branch holds, and one pull request, from a branch of Harness's own, that
//! brings them up to date.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use harness_core::git::{http_status, run};
use serde_json::{json, Value};

use super::workflow_file::{TimerFiles, PROMPTS, TIMER_WORKFLOW};

/// Only Harness writes to it: each change replaces its one commit.
const BRANCH: &str = "harness-claude-timers";
const TITLE: &str = "chore: update the Claude timers";
const BODY: &str = "Harness opened this pull request because a timer that runs on GitHub in this repository was added, changed, paused, moved or deleted. The change takes effect once this is merged. Until then, another change to a timer replaces what is here.\n\nHow these timers run: [Timers on GitHub](https://github.com/AI-Centurion/harness/blob/main/docs/tasks-on-github.md#timers-on-github).";

const FILES_QUERY: &str = "query($owner: String!, $name: String!, $workflow: String!, $prompts: String!) {
  repository(owner: $owner, name: $name) {
    defaultBranchRef { name target { oid } }
    workflow: object(expression: $workflow) { ... on Blob { text } }
    prompts: object(expression: $prompts) { ... on Tree { entries { name object { ... on Blob { text } } } } }
  }
}";

/// A repository's default branch, and the timer files on it.
#[derive(Debug, PartialEq)]
pub(crate) struct DefaultBranch {
    name: String,
    commit: String,
    pub(crate) files: TimerFiles,
}

/// Runs `gh api` for `path` with `body` on stdin, and reads its answer.
fn send(home: &Path, method: &str, path: &str, body: &Value) -> Result<Value, String> {
    let failed = |e: std::io::Error| format!("Could not run gh: {e}");
    let mut child = Command::new("gh")
        .args(["api", "-X", method, path, "--input", "-"])
        .current_dir(home)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    child.stdin.take().map(|mut s| s.write_all(body.to_string().as_bytes())).transpose().map_err(failed)?;
    let out = child.wait_with_output().map_err(failed)?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).lines().next().unwrap_or("gh failed.").trim().to_string());
    }
    read_json(&String::from_utf8_lossy(&out.stdout))
}

fn read_json(answer: &str) -> Result<Value, String> {
    serde_json::from_str(answer).map_err(|e| format!("GitHub's answer could not be read: {e}"))
}

/// The timer files on the default branch of `repository`, `owner/name`.
pub(crate) fn default_branch(home: &Path, repository: &str) -> Result<DefaultBranch, String> {
    let (owner, name) = repository.split_once('/').ok_or("The timer's repository has no owner.")?;
    let fields = [
        format!("query={FILES_QUERY}"),
        format!("owner={owner}"),
        format!("name={name}"),
        format!("workflow=HEAD:.github/workflows/{TIMER_WORKFLOW}"),
        format!("prompts=HEAD:{PROMPTS}"),
    ];
    let mut args = vec!["api", "graphql"];
    fields.iter().for_each(|field| args.extend(["-f", field]));
    read_default_branch(&read_json(&run("gh", home, &args)?)?).ok_or_else(|| format!("{repository} has no commit to add a workflow to."))
}

fn read_default_branch(answer: &Value) -> Option<DefaultBranch> {
    let repository = &answer["data"]["repository"];
    let text = |v: &Value| v["text"].as_str().map(String::from);
    let entries = repository["prompts"]["entries"].as_array().into_iter().flatten();
    Some(DefaultBranch {
        name: repository["defaultBranchRef"]["name"].as_str()?.into(),
        commit: repository["defaultBranchRef"]["target"]["oid"].as_str()?.into(),
        files: TimerFiles {
            workflow: text(&repository["workflow"]),
            prompts: entries.filter_map(|e| Some((e["name"].as_str()?.to_string(), text(&e["object"])?))).collect(),
        },
    })
}

/// The changes that turn the files `from` into `to`, as GitHub's tree API takes them: a file without a sha goes.
fn tree_changes(from: &TimerFiles, to: &TimerFiles) -> Vec<Value> {
    let write = |path: String, text: &str| json!({ "path": path, "mode": "100644", "type": "blob", "content": text });
    let delete = |path: String| json!({ "path": path, "mode": "100644", "type": "blob", "sha": null });
    let workflow = format!(".github/workflows/{TIMER_WORKFLOW}");
    let mut changes = vec![];
    match &to.workflow {
        Some(text) if from.workflow != to.workflow => changes.push(write(workflow, text)),
        None if from.workflow.is_some() => changes.push(delete(workflow)),
        _ => {}
    }
    let changed = to.prompts.iter().filter(|(name, text)| from.prompts.get(*name) != Some(text));
    changes.extend(changed.map(|(name, text)| write(format!("{PROMPTS}/{name}"), text)));
    changes.extend(from.prompts.keys().filter(|name| !to.prompts.contains_key(*name)).map(|name| delete(format!("{PROMPTS}/{name}"))));
    changes
}

/// Puts `files` in `repository`'s one open timer pull request, opening it when there is none; returns its address.
pub(crate) fn propose_timer_files(home: &Path, repository: &str, base: &DefaultBranch, files: &TimerFiles) -> Result<String, String> {
    let api = |path: &str| format!("repos/{repository}/{path}");
    let tree = send(home, "POST", &api("git/trees"), &json!({ "base_tree": base.commit, "tree": tree_changes(&base.files, files) }))?;
    let commit = send(home, "POST", &api("git/commits"), &json!({ "message": TITLE, "tree": tree["sha"], "parents": [base.commit] }))?;
    point_branch_at(home, repository, &commit["sha"])?;
    if let Some(open) = open_pull_request(home, repository)? {
        return Ok(open.url);
    }
    let opened = send(home, "POST", &api("pulls"), &json!({ "title": TITLE, "body": BODY, "head": BRANCH, "base": base.name }))?;
    opened["html_url"].as_str().map(String::from).ok_or_else(|| "GitHub gave the pull request no address.".into())
}

/// Moves `repository`'s `BRANCH` to `commit`, whatever it held, or makes it.
fn point_branch_at(home: &Path, repository: &str, commit: &Value) -> Result<(), String> {
    let refs = format!("repos/{repository}/git/refs");
    let moved = match send(home, "PATCH", &format!("{refs}/heads/{BRANCH}"), &json!({ "sha": commit, "force": true })) {
        // GitHub's answer for a branch that is not there.
        Err(e) if matches!(http_status(&e), Some(404 | 422)) => send(home, "POST", &refs, &json!({ "ref": format!("refs/heads/{BRANCH}"), "sha": commit })),
        moved => moved,
    };
    moved.map(drop).map_err(explain_refusal)
}

/// GitHub's refusal to change a branch, with what helps when the login may not change workflow files.
fn explain_refusal(e: String) -> String {
    match http_status(&e) {
        Some(403 | 404 | 422) => format!("{e}. If this Mac's GitHub login may not change workflows, run `gh auth refresh --scopes workflow` in Terminal."),
        _ => e,
    }
}

struct OpenPullRequest {
    number: i64,
    url: String,
}

/// The open pull request from Harness's own branch.
fn open_pull_request(home: &Path, repository: &str) -> Result<Option<OpenPullRequest>, String> {
    let owner = repository.split('/').next().unwrap_or_default();
    let listed = read_json(&run("gh", home, &["api", &format!("repos/{repository}/pulls?state=open&head={owner}:{BRANCH}")])?)?;
    let first = &listed[0];
    Ok(first["number"].as_i64().zip(first["html_url"].as_str()).map(|(number, url)| OpenPullRequest { number, url: url.into() }))
}

/// Closes `repository`'s open timer pull request, if any: the default branch already holds what the timers ask for.
pub(crate) fn withdraw_timer_files(home: &Path, repository: &str) -> Result<(), String> {
    let Some(open) = open_pull_request(home, repository)? else { return Ok(()) };
    send(home, "PATCH", &format!("repos/{repository}/pulls/{}", open.number), &json!({ "state": "closed" })).map(drop)
}

/// The names of the secrets a workflow of `repository` can use, its own and its organisation's, without Harness's own.
pub(crate) fn secret_names(home: &Path, repository: &str) -> Result<Vec<String>, String> {
    let list = |kind: &str| run("gh", home, &["api", "--paginate", &format!("repos/{repository}/actions/{kind}"), "--jq", ".secrets[].name"]);
    let own = list("secrets")?;
    // A person's repository has none, and not every login may see an organisation's.
    let shared = list("organization-secrets").unwrap_or_default();
    let mut names: Vec<String> = own.lines().chain(shared.lines()).map(|l| l.trim().to_string()).filter(|n| !n.is_empty()).collect();
    names.retain(|name| !harness_core::db::HARNESS_SECRETS.contains(&name.as_str()));
    names.sort();
    names.dedup();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(workflow: Option<&str>, prompts: &[(&str, &str)]) -> TimerFiles {
        TimerFiles { workflow: workflow.map(String::from), prompts: prompts.iter().map(|(n, t)| (n.to_string(), t.to_string())).collect() }
    }

    #[test]
    fn the_default_branch_is_read_with_or_without_timer_files() {
        let branch = json!({ "name": "main", "target": { "oid": "c1" } });
        let with = json!({ "data": { "repository": { "defaultBranchRef": branch, "workflow": { "text": "w" }, "prompts": { "entries": [{ "name": "1.md", "object": { "text": "p" } }, { "name": "folder", "object": {} }] } } } });
        assert_eq!(read_default_branch(&with).unwrap().files, files(Some("w"), &[("1.md", "p")]));
        let without = json!({ "data": { "repository": { "defaultBranchRef": branch, "workflow": null, "prompts": null } } });
        assert_eq!(read_default_branch(&without).unwrap(), DefaultBranch { name: "main".into(), commit: "c1".into(), files: TimerFiles::default() });
        assert_eq!(read_default_branch(&json!({ "data": { "repository": { "defaultBranchRef": null } } })), None);
    }

    #[test]
    fn only_files_that_differ_are_written_and_those_no_timer_has_go() {
        let paths = |changes: Vec<Value>| changes.iter().map(|c| (c["path"].as_str().unwrap().to_string(), c["content"].as_str().map(String::from))).collect::<Vec<_>>();
        let from = files(Some("old"), &[("1.md", "same"), ("2.md", "old"), ("3.md", "gone")]);
        let to = files(Some("new"), &[("1.md", "same"), ("2.md", "new")]);
        let on = |path: &str, text: Option<&str>| (format!(".github/{path}"), text.map(String::from));
        assert_eq!(paths(tree_changes(&from, &to)), [on("workflows/claude-timers.yml", Some("new")), on("claude-timers/2.md", Some("new")), on("claude-timers/3.md", None)]);
        assert_eq!(paths(tree_changes(&files(Some("old"), &[]), &TimerFiles::default())), [on("workflows/claude-timers.yml", None)]);
        assert!(tree_changes(&from, &from).is_empty());
    }

    #[test]
    fn a_refusal_names_the_permission_that_may_be_missing_and_an_offline_mac_does_not() {
        assert!(explain_refusal("gh: Not Found (HTTP 404)".into()).contains("gh auth refresh --scopes workflow"));
        assert_eq!(explain_refusal("error connecting to api.github.com".into()), "error connecting to api.github.com");
    }
}
