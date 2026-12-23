//! An agent whose `claude` runs on a GitHub Actions runner instead of this Mac. Its folder is a local agent's, with
//! `remote-run.json` in place of `pid`: the run it is on now, gone once that run has ended. What Harness writes to the
//! inbox and reads from the outbox is the same; src-tauri/src/remote/runner.rs carries both to and from the runner.

use super::*;

const FILE: &str = "remote-run.json";

/// One GitHub Actions run of a remote agent.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RemoteRun {
    /// Public: it names the run on GitHub, and the run's key is made from it (remote/runner/keys.rs).
    pub id: String,
    /// How long the outbox, stderr.log and the session file were as the run began: the runner's own output and errors
    /// follow the first two, and it resumes the third.
    pub outbox_start: u64,
    pub errors_start: u64,
    pub transcript_start: u64,
    pub transcript: PathBuf,
    pub report: PathBuf,
    /// What the runner starts `claude` with.
    pub launch: Value,
}

pub fn remote_run(handle: &str) -> Option<RemoteRun> {
    read(&dir(handle).ok()?)
}

fn read(folder: &Path) -> Option<RemoteRun> {
    serde_json::from_slice(&std::fs::read(folder.join(FILE)).ok()?).ok()
}

pub fn save_remote_run(handle: &str, run: &RemoteRun) -> Result<(), String> {
    let folder = dir(handle)?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let json = serde_json::to_vec(run).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(FILE), json).map_err(|e| e.to_string())
}

pub fn end_remote_run(handle: &str) {
    if let Ok(folder) = dir(handle) {
        let _ = std::fs::remove_file(folder.join(FILE));
    }
}

/// The handle and folder of the agent on run `id`.
pub fn agent_of_run(id: &str) -> Option<(String, PathBuf)> {
    std::fs::read_dir(ROOT.get()?).ok()?.flatten().find_map(|entry| {
        let folder = entry.path();
        read(&folder).filter(|run| run.id == id)?;
        Some((format!("{PREFIX}{}", entry.file_name().to_str()?), folder))
    })
}

/// The handles of the agents on a run now.
pub fn remote_agents() -> Vec<String> {
    let Some(Ok(entries)) = ROOT.get().map(std::fs::read_dir) else { return Vec::new() };
    entries.flatten().filter(|e| read(&e.path()).is_some()).filter_map(|e| Some(format!("{PREFIX}{}", e.file_name().to_str()?))).collect()
}
