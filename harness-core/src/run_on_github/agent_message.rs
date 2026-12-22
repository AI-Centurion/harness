//! What a run on GitHub leaves for the agent that started it, such as a coverage table: the file `message.md` in an
//! artifact of the run named `message-for-agent` (.github/actions/coverage-report).

use crate::db::GithubRun;

const ARTIFACT: &str = "message-for-agent";
const FILE: &str = "message.md";

/// How `gh` says that a run has no artifact of that name, or none at all.
const NO_ARTIFACT: [&str; 2] = ["no artifact matches", "no valid artifacts found"];

/// The message `run` left, or why it could not be read; None when it left none. `gh` runs `gh` with arguments.
pub fn agent_message(
    run: &GithubRun,
    gh: &dyn Fn(&[&str]) -> Result<String, String>,
) -> Option<String> {
    let id = run.started.run_id.to_string();
    let folder = std::env::temp_dir().join(format!("harness-github-run-{id}"));
    // What an earlier read left, as gh does not write over a file.
    let _ = std::fs::remove_dir_all(&folder);
    let downloaded = gh(&[
        "run",
        "download",
        &id,
        "--repo",
        &run.repository,
        "--name",
        ARTIFACT,
        "--dir",
        &folder.to_string_lossy(),
    ]);
    let message = downloaded
        .and_then(|_| std::fs::read_to_string(folder.join(FILE)).map_err(|e| e.to_string()));
    let _ = std::fs::remove_dir_all(&folder);
    match message {
        Ok(message) => Some(message),
        Err(e) if NO_ARTIFACT.iter().any(|sign| e.contains(sign)) => None,
        Err(e) => Some(format!("The run's message could not be read: {e}")),
    }
}
