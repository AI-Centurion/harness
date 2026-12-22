//! The last thing a session's agent answered, as a timer run's result (src-tauri timers.rs).

use super::*;

/// The last text the main conversation's agent wrote in the transcript at `path`: the last text block of its newest
/// answer that has one. None with no transcript, or before the agent wrote any text.
pub fn last_answer(path: &Path) -> Option<String> {
    answer_in(&read_back(path, |lines| answer_in(lines).is_some())?).map(String::from)
}

fn answer_in(lines: &[Value]) -> Option<&str> {
    lines
        .iter()
        .rev()
        .filter(|v| v["type"] == "assistant" && v["isSidechain"] != true)
        .find_map(|v| find_last_text(&v["message"]["content"]))
}
