//! The files that hand a command from whoever starts it to the app: `<id>.start.json` and `<id>.end.json`.

use super::*;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

const START: &str = ".start.json";
const END: &str = ".end.json";
/// How much of a command's text is kept, in characters.
const LONGEST_COMMAND: usize = 2000;

/// How to find the first process of a started command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RootProcess {
    /// Its process id.
    Id(i32),
    /// The child of process `parent`, the agent, whose arguments hold the command.
    ChildOf { parent: i32 },
}

/// A command that started. `waited_seconds` is how long a step of `harness-command check` waited for its turn before
/// it started; None for a command an agent ran.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StartedCommand {
    pub command: String,
    pub folder: String,
    pub session: Option<String>,
    pub started_ms: i64,
    pub root: RootProcess,
    pub waited_seconds: Option<f64>,
}

/// A command's end. `seconds` is None when whoever ran it did not say; `passed` is None when it was interrupted. For
/// a command moved to the background this is written at the move, while its processes still run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndedCommand {
    pub ended_ms: i64,
    pub seconds: Option<f64>,
    pub passed: Option<bool>,
}

/// The files' folder under `home`: in the build caches' folder, where sandboxed commands may write, and one per
/// app identifier, so a debug build does not take the installed app's files.
pub fn run_files_folder(home: &Path) -> PathBuf {
    crate::git::caches_root(home).join(format!(".command-runs-{}", crate::identifier()))
}

pub fn write_start(folder: &Path, id: &str, start: &StartedCommand) {
    let command = start.command.chars().take(LONGEST_COMMAND).collect();
    write(
        folder,
        id,
        START,
        &StartedCommand {
            command,
            ..start.clone()
        },
    );
}

pub fn write_end(folder: &Path, id: &str, end: &EndedCommand) {
    write(folder, id, END, end);
}

/// Writes `value` whole, so the app never reads half a file. Failing loses one record, never the agent's command.
fn write(folder: &Path, id: &str, suffix: &str, value: &impl Serialize) {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return;
    }
    let partial = folder.join(format!("{id}{suffix}.partial"));
    let _ = std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&partial, serde_json::to_vec(value)?))
        .and_then(|()| std::fs::rename(&partial, folder.join(format!("{id}{suffix}"))));
}

/// Every started command in `folder` with its id and its end, if it has one.
pub(super) fn read_all(folder: &Path) -> Vec<(String, StartedCommand, Option<EndedCommand>)> {
    let names = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| f.file_name().into_string().ok());
    names
        .filter_map(|name| {
            let id = name.strip_suffix(START)?;
            Some((
                id.to_string(),
                read(&folder.join(&name))?,
                read(&folder.join(format!("{id}{END}"))),
            ))
        })
        .collect()
}

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

pub(super) fn remove(folder: &Path, id: &str) {
    for suffix in [START, END] {
        let _ = std::fs::remove_file(folder.join(format!("{id}{suffix}")));
    }
}
