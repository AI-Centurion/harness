//! The tools a feature requester offers once the request is filed: building it in the user's fork of FEATURE_REPO,
//! with the app run from the fork's clone in development mode (dev_mode.rs), and opening the pull request back.
//! community.yml labels the issue in progress when it sees `START_MARKER` in a comment.

use super::*;

mod issue;
use issue::*;

/// What a comment holds when someone starts building the issue; community.yml looks for it.
const START_MARKER: &str = "<!-- harness:started -->";
/// The server running the development app, in the System project.
const DEV_SERVER: &str = "harness-dev";
/// Where `cargo tauri dev` serves the window's pages (tauri.conf.json `devUrl`).
const DEV_URL: &str = "http://localhost:1420";

/// The fork's clone, under the app's data folder.
fn fork_clone(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::commands::settings::data_dir(app)?.join("harness-fork"))
}

/// Forks FEATURE_REPO (or reuses the fork), brings its main up to date, clones or fetches it, checks out the issue's
/// branch, says on the issue that the user started, and starts the development app from the clone.
pub(super) async fn build_feature(app: &AppHandle, args: &Value) -> Result<String, String> {
    let issue = issue_number(args)?;
    let (home, clone) = (app.path().home_dir().map_err(|e| e.to_string())?, fork_clone(app)?);
    let dir = clone.clone();
    let branch = blocking(move || {
        let found = Issue::read(&home, issue)?;
        let login = login(&home)?;
        let fork = format!("{login}/{}", git::repo_name(FEATURE_REPO)?);
        update_fork(&home, &fork, &dir)?;
        let branch = branch_name(&found, issue);
        check_out(&dir, &branch)?;
        if !found.started_by(&login) {
            gh(&home, &["issue", "comment", &issue.to_string(), "--repo", FEATURE_REPO, &format!("--body={}", started_comment(&login))])?;
        }
        Ok(branch)
    })
    .await?;
    let log = start_dev_app(app, issue, &clone)?;
    Ok(format!(
        "Building #{issue} on branch {branch} in {}. The development app is building and opens its own window in a few minutes; \
         its output is in {log}. Its project Harness #{issue} has the issue proposed in its queue.",
        clone.display()
    ))
}

/// Forks FEATURE_REPO as `fork`, or reuses the fork, syncs its main, and clones it into `dir` or fetches it there.
fn update_fork(home: &Path, fork: &str, dir: &Path) -> Result<(), String> {
    gh(home, &["repo", "fork", FEATURE_REPO, "--clone=false"])?;
    gh(home, &["repo", "sync", fork, "--branch", "main"])?;
    if dir.join(".git").exists() {
        git::run("git", dir, &["fetch", "origin"])?;
    } else {
        gh(home, &["repo", "clone", fork, &dir.to_string_lossy()])?;
    }
    // So a pull request the development app's workers open goes to the fork, not to FEATURE_REPO.
    gh(dir, &["repo", "set-default", fork]).map(|_| ())
}

/// Checks out `branch` in the clone `dir`, made from the fork's main the first time.
fn check_out(dir: &Path, branch: &str) -> Result<(), String> {
    let exists = git::run("git", dir, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok();
    let args: &[&str] = if exists { &["checkout", branch] } else { &["checkout", "-b", branch, "origin/main"] };
    git::run("git", dir, args).map(|_| ())
}

/// Starts `cargo tauri dev` on a copy of the clone, in development mode for `issue`, as a server of the newest feature
/// request conversation, so it stops when that conversation is archived. Gives back the server's log file.
fn start_dev_app(app: &AppHandle, issue: u64, clone: &Path) -> Result<String, String> {
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    let command = dev_command(issue, clone);
    let launch = harness_core::servers::Launch { name: DEV_SERVER, url: DEV_URL, command: &command, user_facing: true };
    let started = with_db(&app.state::<Db>(), |c| {
        let system = db::system_project(c)?;
        let item = db::newest_with_role(c, db::ROLE_FEATURE_REQUEST)?.ok_or("No feature request conversation is open.")?;
        harness_core::servers::start(c, &home, &system.id, item, &launch, clone)
    })?;
    Ok(Path::new(&started.server.folder).join("server.log").to_string_lossy().into_owned())
}

/// Pushes the issue's branch to the fork and opens a pull request from it into FEATURE_REPO's main that closes the
/// issue. It is never set to merge itself: a maintainer reviews it.
pub(super) async fn open_feature_pr(app: &AppHandle, args: &Value) -> Result<String, String> {
    let issue = issue_number(args)?;
    let (home, dir) = (app.path().home_dir().map_err(|e| e.to_string())?, fork_clone(app)?);
    let url = blocking(move || {
        let found = Issue::read(&home, issue)?;
        let branch = git::run("git", &dir, &["rev-parse", "--abbrev-ref", "HEAD"])?.trim().to_string();
        if branch != branch_name(&found, issue) {
            return Err(format!("{} is on {branch}, not on the branch of #{issue}; run build_feature first.", dir.display()));
        }
        git::run("git", &dir, &["push", "--set-upstream", "origin", &branch])?;
        let head = format!("{}:{branch}", login(&home)?);
        let (title, body) = (format!("--title={}", found.title), format!("--body={}", pr_body(issue)));
        gh(&dir, &["pr", "create", "--repo", FEATURE_REPO, "--base", "main", "--head", &head, &title, &body])
    })
    .await?;
    Ok(format!("Opened {}", url.trim()))
}

/// The GitHub login `gh` is signed in as.
fn login(home: &Path) -> Result<String, String> {
    Ok(gh(home, &["api", "user", "--jq", ".login"])?.trim().to_string())
}

/// The `issue` argument as a number.
fn issue_number(args: &Value) -> Result<u64, String> {
    args["issue"].as_u64().filter(|n| *n > 0).ok_or("issue must be the issue's number, from the link request_feature gave.".into())
}
