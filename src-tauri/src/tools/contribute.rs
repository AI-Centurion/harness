//! The tools a issue reporter offers once the request is filed: building it in a cloud environment on the user's fork
//! of HARNESS_REPO (cloud_env.rs), where a headless development copy (dev_mode.rs) runs and is reached through a
//! build link, and opening the pull request back. The GitHub steps (fork, sync, the start comment, the pull request)
//! run here, as the Mac's `gh` account or the account whose token was pasted (account.rs).
//! community.yml labels the issue in progress when it sees `START_MARKER` in a comment.

use super::*;

mod account;
mod builds;
mod cloud_env;
mod issue;
pub(crate) use account::ACCOUNTS;
use account::{gh_as, login};
use builds::Record;
pub(crate) use builds::stop_closed_builds;
use cloud_env::*;
pub(crate) use cloud_env::ENVIRONMENTS;
use issue::*;

/// What a comment holds when someone starts building the issue; community.yml looks for it.
const START_MARKER: &str = "<!-- harness:started -->";

/// Forks HARNESS_REPO (or reuses the fork), brings its main up to date, says on the issue that the user started, and
/// starts the `environment` argument's cloud environment, which checks out the issue's branch and runs the
/// development copy. Gives back the build link, which works as soon as the copy is up.
pub(super) async fn build_issue(app: &AppHandle, args: &Value) -> Result<String, String> {
    let issue = issue_number(args)?;
    let environment = args["environment"].as_str().unwrap_or_default().to_string();
    let label = backend(&environment)?.label();
    let account = args["account"].as_str().unwrap_or_default().to_string();
    let (home, app, secret) = (crate::home(app)?, app.clone(), crate::remote::build_secret()?);
    let link = crate::remote::build_link(&secret)?;
    let (branch, name) = blocking(move || {
        // First, as stopping deletes the old build's token file, where a newly pasted token goes.
        stop_build(&app, issue)?;
        let token = account::token_for(&app, issue, &account)?;
        let (fork, branch) = prepare_fork(&home, token.as_deref(), issue)?;
        let build = Build { issue, fork: &fork, branch: &branch, secret: &secret, token: token.as_deref() };
        let name = backend(&environment)?.start(&app, &build)?;
        let record = Record { issue, backend: environment, env: name.clone(), fork, branch: branch.clone(), token, pr: None };
        with_db(&app.state::<Db>(), |c| builds::put(c, record))?;
        Ok((branch, name))
    })
    .await?;
    Ok(started_text(issue, label, &branch, &name, &link))
}

/// Forks HARNESS_REPO on the account in `token` (or `gh`'s own sign-in), or reuses its fork. Gives back the account's
/// login and the fork, as owner/name.
pub(super) fn fork_harness(token: Option<&Path>) -> Result<(String, String), String> {
    let login = login(token)?;
    gh_as(token, &["repo", "fork", HARNESS_REPO, "--clone=false"])?;
    let fork = fork_of(token, &login)?;
    Ok((login, fork))
}

/// `login`'s fork of HARNESS_REPO, as owner/name. Asked of GitHub, not built from HARNESS_REPO's name: a fork made
/// before the repository was renamed, or renamed by its owner, keeps its own name.
fn fork_of(token: Option<&Path>, login: &str) -> Result<String, String> {
    let jq = format!(".[] | select(.owner.login == \"{login}\") | .full_name");
    let forks = gh_as(token, &["api", "--paginate", &format!("repos/{HARNESS_REPO}/forks"), "--jq", &jq])?;
    forks.lines().next().map(str::to_string).ok_or_else(|| format!("GitHub lists no fork of {HARNESS_REPO} owned by {login}."))
}

/// Stops the build of `issue` under way, if there is one.
fn stop_build(app: &AppHandle, issue: u64) -> Result<(), String> {
    let db = app.state::<Db>();
    match with_db(&db, |c| builds::find(c, issue))? {
        Some(old) => with_db(&db, |c| builds::stop(c, &old)),
        None => Ok(()),
    }
}

/// As the account in `token`: forks HARNESS_REPO or reuses the fork, syncs its main, and says on `issue` that the
/// account started it. Gives back the fork and the issue's branch.
fn prepare_fork(home: &Path, token: Option<&Path>, issue: u64) -> Result<(String, String), String> {
    let found = Issue::read(home, issue)?;
    let (login, fork) = fork_harness(token)?;
    gh_as(token, &["repo", "sync", &fork, "--branch", "main"])?;
    if !found.started_by(&login) {
        gh_as(token, &["issue", "comment", &issue.to_string(), "--repo", HARNESS_REPO, &format!("--body={}", started_comment(&login))])?;
    }
    Ok((fork, branch_name(&found, issue)))
}

/// What `build_issue` answers.
fn started_text(issue: u64, label: &str, branch: &str, name: &str, link: &str) -> String {
    format!(
        "Building #{issue} on branch {branch} in {label} ({name}). It installs, builds and starts the development copy, \
         which takes 10 to 20 minutes. Then this link opens it in any browser, with no approval from this Mac: {link}\n\
         Anyone with the link can use the copy, so share it with no one. It stops working when the pull request closes. \
         The copy's project Harness #{issue} has the issue proposed in its queue; before its first worker starts, sign in \
         to Claude Code from a terminal in the copy (`claude auth login`)."
    )
}

/// Pushes the issue's branch from its cloud environment to the fork and opens a pull request from it into
/// HARNESS_REPO's main that closes the issue, as the account the build runs as. It is never set to merge itself: a
/// maintainer reviews it.
pub(super) async fn open_issue_pr(app: &AppHandle, args: &Value) -> Result<String, String> {
    let issue = issue_number(args)?;
    let (home, app) = (crate::home(app)?, app.clone());
    let url = blocking(move || {
        let db = app.state::<Db>();
        let mut record = with_db(&db, |c| builds::find(c, issue))?.ok_or(format!("#{issue} has no cloud build; run build_issue first."))?;
        let found = Issue::read(&home, issue)?;
        backend(&record.backend)?.push(&record)?;
        let token = record.token.clone();
        let head = format!("{}:{}", login(token.as_deref())?, record.branch);
        let (title, body) = (format!("--title={}", found.title), format!("--body={}", pr_body(issue)));
        let url = gh_as(token.as_deref(), &["pr", "create", "--repo", HARNESS_REPO, "--base", "main", "--head", &head, &title, &body])?;
        record.pr = pr_number(&url);
        with_db(&db, |c| builds::put(c, record))?;
        Ok(url)
    })
    .await?;
    Ok(format!("Opened {}", url.trim()))
}

/// The number at the end of a pull request's URL.
fn pr_number(url: &str) -> Option<u64> {
    url.trim().rsplit('/').next()?.parse().ok()
}

/// The `issue` argument as a number.
fn issue_number(args: &Value) -> Result<u64, String> {
    args["issue"].as_u64().filter(|n| *n > 0).ok_or("issue must be the issue's number, from the link file_issue gave.".into())
}

#[cfg(test)]
mod tests;
