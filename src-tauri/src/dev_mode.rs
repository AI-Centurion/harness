//! Development mode: the app a contributor runs from a clone of Harness, either to build an issue they filed
//! (tools/contribute.rs starts it) or in a codespace opened from the README (scripts/codespace.sh). Built with
//! `HARNESS_DEV` set, it has a data folder, and so a database, of its own (harness_core::identifier). At each start it
//! makes sure the clone at `HARNESS_DEV_REPO` is a production project; started with `HARNESS_DEV` set to an issue's
//! number, the project is named for the issue and has it proposed in its queue, for the contributor to accept.
//!
//! A copy built in a cloud environment also starts headless (`HARNESS_HEADLESS=1`): its window stays hidden, as the
//! environment has no screen (it runs under Xvfb), and the contributor uses it through the build link the secret in
//! the file at `HARNESS_DEV_LINK` gives (remote/build_link.rs). The copy writes that link to the file `url` beside
//! the secret, for a codespace to show.

use std::path::Path;

use rusqlite::Connection;
use serde_json::Value;

use crate::{db, git};

/// The variable holding the issue's number; read when the app is built (the identifier) and when it starts.
pub(crate) const ISSUE_VAR: &str = "HARNESS_DEV";
/// The variable holding the clone's folder. Not the folder the app runs from: a server runs on a copy of the clone.
pub(crate) const REPO_VAR: &str = "HARNESS_DEV_REPO";

/// The variable that, set to 1, keeps the window hidden.
pub(crate) const HEADLESS_VAR: &str = "HARNESS_HEADLESS";
/// The variable holding the path of the file with the build link's secret.
pub(crate) const LINK_VAR: &str = "HARNESS_DEV_LINK";

/// Whether this debug build was started headless.
pub(crate) fn headless() -> bool {
    cfg!(debug_assertions) && std::env::var(HEADLESS_VAR).is_ok_and(|v| v == "1")
}

/// In a debug build started in development mode, sets up the build link when started with one, and adds the
/// clone's project, with the issue proposed when started for one, when it is missing.
pub(crate) fn seed(conn: &Connection) -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return Ok(());
    }
    if let Ok(file) = std::env::var(LINK_VAR) {
        seed_link(conn, Path::new(&file))?;
    }
    let Ok(repo) = std::env::var(REPO_VAR) else { return Ok(()) };
    let Ok(issue) = std::env::var(ISSUE_VAR) else { return ensure_project(conn, &repo, "Harness", || Ok(None)) };
    let issue: u64 = issue.trim().parse().map_err(|_| format!("{ISSUE_VAR} must be an issue number, not {issue}."))?;
    ensure_project(conn, &repo, &format!("Harness #{issue}"), || issue_text(issue, Path::new(&repo)).map(Some))
}

/// Makes this copy's keys the ones the secret in `file` gives, and writes the link they open to `url` beside it.
fn seed_link(conn: &Connection, file: &Path) -> Result<(), String> {
    let read = std::fs::read_to_string(file).map_err(|e| format!("Could not read the build link's secret: {}", e.kind()))?;
    let secret = read.trim();
    crate::remote::seed_build_link(conn, secret)?;
    let link = crate::remote::build_link(secret)?;
    std::fs::write(file.with_file_name("url"), link).map_err(|e| format!("Could not write the build link: {}", e.kind()))
}

/// Makes a production project called `name` for the clone `repo`, with the text `proposal` gives, if any, proposed in
/// its queue; nothing when a project already has the clone, so an item the contributor changed or removed stays so.
pub(crate) fn ensure_project(
    conn: &Connection,
    repo: &str,
    name: &str,
    proposal: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<(), String> {
    if !db::projects_with_context(conn, repo)?.is_empty() {
        return Ok(());
    }
    let text = proposal()?;
    let project = db::create_project(conn, name)?;
    db::add_project_context(conn, &project.id, repo)?;
    db::set_setting(conn, &db::production_key(&project.id), "1")?;
    if let Some(text) = text {
        db::add_proposed_queue_item(conn, &project.id, &text)?;
    }
    Ok(())
}

/// The proposed item's text: the issue's title and body, and the branch of the clone the work goes on.
fn issue_text(issue: u64, repo: &Path) -> Result<String, String> {
    let number = issue.to_string();
    let json = git::run("gh", repo, &["issue", "view", &number, "--repo", crate::tools::HARNESS_REPO, "--json", "title,body"])?;
    let found: Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let branch = git::run("git", repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    Ok(proposal(issue, found["title"].as_str().unwrap_or_default(), found["body"].as_str().unwrap_or_default(), branch.trim()))
}

pub(crate) fn proposal(issue: u64, title: &str, body: &str, branch: &str) -> String {
    format!(
        "{title}\n\n{body}\n\nBuild this on branch `{branch}`: open the pull request into `{branch}` in this fork, not into main. \
         It is issue #{issue} of {}.",
        crate::tools::HARNESS_REPO
    )
}

#[cfg(test)]
mod tests;
