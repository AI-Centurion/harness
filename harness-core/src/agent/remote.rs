//! An agent whose `claude` runs on a GitHub Actions runner instead of this Mac. Its folder is a local agent's, with
//! `remote-run.json` in place of `pid`: the run it is on, or was last on. What Harness writes to the inbox and reads
//! from the outbox is the same; src-tauri/src/remote/runner.rs carries both to and from the runner.

use super::*;

const FILE: &str = "remote-run.json";

/// One GitHub Actions run of a remote agent.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RemoteRun {
    /// Public: it names the run on GitHub, and the run's key is made from it (remote/runner/keys.rs).
    pub id: String,
    /// The folder on this Mac of the repository whose workflow runs it.
    pub repository_folder: PathBuf,
    /// When the run was asked for, in seconds since 1970.
    pub asked_at: u64,
    /// Whether the run is over, so nothing more comes from it.
    pub ended: bool,
    /// How long the outbox, stderr.log and the session file were as the run began: the runner's own output and errors
    /// follow the first two, and it resumes the third.
    pub outbox_start: u64,
    pub errors_start: u64,
    pub transcript_start: u64,
    pub transcript: PathBuf,
    pub report: PathBuf,
    /// Whether it runs a code-quality item, which needs more tools installed. A run saved by an earlier version has none.
    #[serde(default)]
    pub code_quality: bool,
    /// How many runners were given up before this one, as their network allowed no direct link to this Mac.
    #[serde(default)]
    pub runners_replaced: u32,
    /// What the runner starts `claude` with.
    pub launch: Value,
    /// Where the copies of the session's first request, which the runner's proxy keeps, go on this Mac. A run saved
    /// by an earlier version has none, and takes none.
    #[serde(default)]
    pub prompt_captures: PathBuf,
}

/// Puts agent `name` on `run`: its inbox starts afresh as a local agent's does (`start`), and the run's offsets are
/// where its outbox, errors and session file end now. Returns the agent's handle.
pub fn start_remote(name: &str, login: &Login, mut run: RemoteRun, first: Option<&str>) -> Result<String, String> {
    let handle = format!("{PREFIX}{name}");
    let folder = dir(&handle)?;
    if alive(&handle) {
        return Err("This agent is running already.".into());
    }
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(folder.join("pid"));
    start::write_first_inbox(&folder, first)?;
    start::write_login(&folder, login)?;
    let length = |path: &Path| std::fs::metadata(path).map_or(0, |m| m.len());
    run.outbox_start = length(&folder.join("outbox.jsonl"));
    run.errors_start = length(&folder.join("stderr.log"));
    run.transcript_start = length(&run.transcript);
    run.launch["transcriptStart"] = run.transcript_start.into();
    // A session file that never reached this Mac leaves nothing to resume.
    run.launch["resume"] = (run.transcript_start > 0).into();
    save_remote_run(&handle, &run)?;
    Ok(handle)
}

/// The run agent `handle` is or was last on; None for an agent on this Mac.
pub fn remote_run(handle: &str) -> Option<RemoteRun> {
    read(&dir(handle).ok()?)
}

fn read(folder: &Path) -> Option<RemoteRun> {
    serde_json::from_slice(&std::fs::read(folder.join(FILE)).ok()?).ok()
}

fn save_remote_run(handle: &str, run: &RemoteRun) -> Result<(), String> {
    let folder = dir(handle)?;
    let json = serde_json::to_vec(run).map_err(|e| e.to_string())?;
    std::fs::write(folder.join(FILE), json).map_err(|e| e.to_string())
}

/// Puts agent `handle` on `run`, which takes over from run `replaced` before that did any work, so its inbox and the
/// run's offsets stay. False when the agent is no longer on that run.
pub fn replace_remote_run(handle: &str, replaced: &str, run: &RemoteRun) -> Result<bool, String> {
    if !remote_run(handle).is_some_and(|now| !now.ended && now.id == replaced) {
        return Ok(false);
    }
    save_remote_run(handle, run).map(|()| true)
}

pub fn end_remote_run(handle: &str) {
    if let Some(run) = remote_run(handle).filter(|run| !run.ended) {
        let _ = save_remote_run(handle, &RemoteRun { ended: true, ..run });
    }
}

/// Forgets that agent folder `folder` was ever on a run, as an agent starts in it on this Mac.
pub(super) fn forget_remote_run(folder: &Path) {
    let _ = std::fs::remove_file(folder.join(FILE));
}

/// Each agent that is or was on a run: its handle, folder and run.
pub fn remote_agents() -> Vec<(String, PathBuf, RemoteRun)> {
    let Some(Ok(entries)) = ROOT.get().map(std::fs::read_dir) else { return Vec::new() };
    let agent = |folder: PathBuf| Some((format!("{PREFIX}{}", folder.file_name()?.to_str()?), folder.clone(), read(&folder)?));
    entries.flatten().filter_map(|e| agent(e.path())).collect()
}
