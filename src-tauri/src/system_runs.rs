//! Records each one-shot helper run (triager, judge, context mapper, Slack triager, voice writer) in the System
//! project, under the Claude Code session it runs as, so the user can open its transcript after it ends.

use tauri::{AppHandle, Manager};

use crate::{db, with_db, Db};

/// A new Claude Code session id for a run, given with `--session-id` so its transcript is kept under that name.
pub fn new_session() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Records that `role` started a run titled `title` as `session`; None when it could not be recorded, which leaves
/// the run itself alone.
pub fn begin(app: &AppHandle, role: &str, title: &str, session: &str) -> Option<i64> {
    with_db(&app.state::<Db>(), |c| {
        db::start_system_run(c, role, title, session)
    })
    .map_err(|e| eprintln!("system run: {e}"))
    .ok()
}

/// Records that run `run` ended, failed with `error` if it did.
pub fn end(app: &AppHandle, run: Option<i64>, error: Option<&str>) {
    let Some(run) = run else { return };
    if let Err(e) = with_db(&app.state::<Db>(), |c| db::end_system_run(c, run, error)) {
        eprintln!("system run: {e}");
    }
}

/// Runs `run` as a recorded run of `role` titled `title`, giving it a new session id.
pub fn recorded<T>(
    app: &AppHandle,
    role: &str,
    title: &str,
    run: impl FnOnce(&str) -> Result<T, String>,
) -> Result<T, String> {
    let session = new_session();
    let id = begin(app, role, title, &session);
    let result = run(&session);
    end(app, id, result.as_ref().err().map(String::as_str));
    result
}
