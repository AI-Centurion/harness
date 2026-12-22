//! The hooks Claude Code runs before and after each Bash command of an agent (usage/hook_settings.rs).

use super::*;
use serde_json::Value;

/// The programs between a hook and the agent that ran it.
const SHELLS: &[&str] = &["sh", "bash", "zsh", "dash"];

/// Before a command: leaves its start in `folder`, from the hook's input `data`.
pub fn record_command_start(folder: &Path, data: &Value, now_ms: i64) {
    let (Some(id), Some(command)) = (
        data["tool_use_id"].as_str(),
        data["tool_input"]["command"].as_str(),
    ) else {
        return;
    };
    let start = StartedCommand {
        command: command.to_string(),
        folder: data["cwd"].as_str().unwrap_or_default().to_string(),
        session: data["session_id"].as_str().map(str::to_string),
        started_ms: now_ms,
        root: RootProcess::ChildOf {
            parent: agent_process(),
        },
        waited_seconds: None,
    };
    write_start(folder, id, &start);
}

/// After a command passed, failed or moved to the background: leaves its end in `folder`.
pub fn record_command_end(folder: &Path, data: &Value, now_ms: i64) {
    let Some(id) = data["tool_use_id"].as_str() else {
        return;
    };
    let interrupted = data["is_interrupt"] == true;
    let end = EndedCommand {
        ended_ms: now_ms,
        seconds: data["duration_ms"].as_f64().map(|ms| ms / 1000.0),
        passed: (!interrupted).then(|| data["hook_event_name"] != "PostToolUseFailure"),
    };
    write_end(folder, id, &end);
}

/// The process id of the agent that ran this hook: its nearest ancestor that is no shell.
fn agent_process() -> i32 {
    let mut pid = std::os::unix::process::parent_id() as i32;
    while let Some(process) = process_entry(pid).filter(|p| SHELLS.contains(&p.name.as_str())) {
        pid = process.parent;
    }
    pid
}
