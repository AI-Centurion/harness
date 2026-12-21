//! A GitHub Codespace on the fork (harness_core::codespace). The setup script runs over `gh codespace ssh` as a
//! server of the issue-report conversation on this Mac, so its output is in the server's log, and the open
//! connection keeps the codespace from stopping as idle while the copy is used through the relay.

use harness_core::codespace;

use super::*;

/// The server on this Mac that keeps the connection to the codespace, in the System project.
const SERVER: &str = "harness-cloud-build";

pub(super) struct Codespaces;

impl CloudEnv for Codespaces {
    fn label(&self) -> &'static str {
        "the GitHub Codespace"
    }

    fn start(&self, app: &AppHandle, build: &Build) -> Result<String, String> {
        let name = codespace::create(build.token, build.fork, &format!("Harness #{}", build.issue))?;
        let started = codespace::put_file(build.token, &name, "link", build.secret).and_then(|_| {
            let remote = format!("cd {} && {}", codespace::workspace(build.fork), setup_command(build.issue, build.branch));
            start_server(app, build.issue, &codespace::ssh_line(build.token, &name, &remote))
        });
        // A codespace made for nothing would wait out its idle timeout.
        if let Err(e) = started {
            let _ = codespace::delete(build.token, &name);
            return Err(e);
        }
        Ok(name)
    }

    fn push(&self, record: &Record) -> Result<(), String> {
        let remote = format!("cd {} && git push origin HEAD", codespace::workspace(&record.fork));
        codespace::run(record.token.as_deref(), &record.env, &remote).map(|_| ())
    }

    fn stop(&self, record: &Record) -> Result<(), String> {
        codespace::delete(record.token.as_deref(), &record.env)
    }
}

/// Runs `command` as a server of the newest issue-report conversation, so it also stops when that conversation is
/// archived. It starts in the build's own folder, which holds nothing.
fn start_server(app: &AppHandle, issue: u64, command: &str) -> Result<(), String> {
    let (home, folder) = (crate::home(app)?, build_folder(app, issue)?);
    let url = crate::remote::shared_relay_origin();
    let launch = harness_core::servers::Launch { name: SERVER, url: &url, command, user_facing: false };
    with_db(&app.state::<Db>(), |c| {
        let system = db::system_project(c)?;
        let item = db::newest_with_role(c, db::ROLE_ISSUE_REPORT)?.ok_or("No issue-report conversation is open.")?;
        harness_core::servers::start(c, &home, &system.id, item, &launch, &folder).map(drop)
    })
}
