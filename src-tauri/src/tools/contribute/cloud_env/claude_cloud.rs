//! A Claude Code cloud session on the fork (tmux/cloud.rs `start_cloud`), started on `cloud_task`. `claude --cloud`
//! takes its repository from the folder it runs in, so it runs in the build's folder, a git folder with nothing in it
//! but the fork as its `origin`. Nothing on this Mac can run a command in the session afterwards.

use super::*;

pub(super) struct ClaudeCloud;

impl CloudEnv for ClaudeCloud {
    fn label(&self) -> &'static str {
        "the Claude Code cloud session"
    }

    fn start(&self, app: &AppHandle, build: &Build) -> Result<String, String> {
        let folder = build_folder(app, build.issue)?;
        point_at(&folder, build.fork)?;
        let db = app.state::<Db>();
        let system = with_db(&db, db::system_project)?;
        let account = with_db(&db, |c| crate::accounts::pick_claude(c, system.choice()))?;
        let login = crate::accounts::direct_login(&db, &account)?;
        let task = cloud_task(build.issue, build.branch, build.secret);
        crate::tmux::start_cloud(&folder.to_string_lossy(), &task, &login)
    }

    /// The setup script pushed the branch when it started, and the copy's workers merge their pull requests into it
    /// on the fork, so the fork already has the work.
    fn push(&self, _record: &Record) -> Result<(), String> {
        Ok(())
    }

    /// Ends the session's terminal here. The cloud session itself ends when it has been idle long enough, or from
    /// claude.ai/code; nothing here can end it.
    fn stop(&self, record: &Record) -> Result<(), String> {
        crate::tmux::kill(&record.env);
        Ok(())
    }
}

/// Makes `folder` a git folder whose `origin` is `fork` on GitHub, with no files.
fn point_at(folder: &Path, fork: &str) -> Result<(), String> {
    let url = format!("https://github.com/{fork}.git");
    if !folder.join(".git").exists() {
        git::run("git", folder, &["init", "--quiet"])?;
    }
    if git::run("git", folder, &["remote", "set-url", "origin", &url]).is_err() {
        git::run("git", folder, &["remote", "add", "origin", &url])?;
    }
    Ok(())
}
