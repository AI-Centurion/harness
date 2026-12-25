//! The list of a session's background commands and their output, for the menu above its transcript. Both come from
//! the scan that tells the sidebar the session waits on one (background.rs), so the two cannot disagree.

use super::*;

/// How much of the end of a command's output is read.
const OUTPUT_LIMIT: u64 = 64 * 1024;

/// The transcript `transcript` of session `session_id` under `claude`, None when the session has no file yet.
fn transcript_path(claude: &Path, session_id: &str, transcript: &str) -> Result<Option<PathBuf>, String> {
    // Both come from the front end; keep them to plain names so the path stays inside projects/.
    if !safe_name(session_id) || !safe_name(transcript) {
        return Err("Not a transcript name.".into());
    }
    Ok(project_dir(claude, session_id).map(|dir| dir.join(format!("{transcript}.jsonl"))))
}

/// The commands that transcript left running in the background, oldest first: those `read_background_tasks` counts.
pub fn read_background_commands(claude: &Path, session_id: &str, transcript: &str) -> Result<Vec<BackgroundCommand>, String> {
    let Some(path) = transcript_path(claude, session_id, transcript)? else { return Ok(Vec::new()) };
    Ok(with_background_scan(&path, |tasks, now| tasks.open_tasks(now).into_iter().map(|t| t.command.clone()).collect()))
}

/// The end of what background command `task_id` of that transcript has printed, up to `OUTPUT_LIMIT`; empty when it
/// has printed nothing. The output file is the one its transcript names, never a path from the caller.
pub fn read_background_output(claude: &Path, session_id: &str, transcript: &str, task_id: &str) -> Result<String, String> {
    let path = transcript_path(claude, session_id, transcript)?.ok_or("The session's transcript was not found.")?;
    let output = with_background_scan(&path, |tasks, now| {
        tasks.open_tasks(now).into_iter().find(|t| t.command.task_id == task_id).map(|t| t.output_path.clone())
    });
    let output = output.ok_or("This command no longer runs.")?;
    Ok(output.map_or_else(String::new, |p| read_output_end(&p)))
}

/// The last `OUTPUT_LIMIT` bytes of the file at `path` from a line's start; empty when there is no such file.
pub(super) fn read_output_end(path: &Path) -> String {
    let Ok(mut file) = std::fs::File::open(path) else { return String::new() };
    let len = file.metadata().map_or(0, |m| m.len());
    let start = len.saturating_sub(OUTPUT_LIMIT);
    let mut bytes = Vec::new();
    if file.seek(SeekFrom::Start(start)).is_err() || file.read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    // A cut-off first line is dropped.
    match text.split_once('\n') {
        Some((_, rest)) if start > 0 => rest.to_string(),
        _ => text.into_owned(),
    }
}
