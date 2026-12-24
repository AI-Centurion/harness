//! What was said in the sessions of a queue item or conversation, for `item show --transcript`.

use super::*;
use crate::sessions;

/// What was said in each of the item's sessions, each under a heading with its role and id.
pub(super) fn transcripts(conn: &Connection, home: &str, item: &db::QueueItem) -> Result<Vec<String>, String> {
    let sessions = item_sessions(conn, item)?;
    if sessions.is_empty() {
        return Ok(vec![section("Transcript", "No session has run for it.")]);
    }
    Ok(sessions.iter().map(|(role, id)| section(&format!("Transcript of {role} session {id}"), &transcript(&Path::new(home).join(".claude"), id))).collect())
}

/// Each session of the item with its role: the recorded ones, then those it holds now, which may not be recorded yet.
fn item_sessions(conn: &Connection, item: &db::QueueItem) -> Result<Vec<(String, String)>, String> {
    let mut sessions = db::recorded_sessions(conn, item.id)?;
    let worker = if item.state == "talking" { "conversation" } else { "worker" };
    for (role, id) in [("triager", &item.triager_session_id), (worker, &item.worker_session_id)] {
        let Some(id) = id.as_ref().filter(|id| !id.is_empty()) else { continue };
        if !sessions.iter().any(|(_, s)| s == id) {
            sessions.push((role.into(), id.clone()));
        }
    }
    Ok(sessions)
}

/// What was said in session `id`, whose file is in Claude's folder `claude`, or why it cannot be shown.
fn transcript(claude: &Path, id: &str) -> String {
    let path = sessions::session_dir(claude, "", id).join(format!("{id}.jsonl"));
    match std::fs::read(&path) {
        Ok(jsonl) => {
            let said = sessions::conversation_text(&String::from_utf8_lossy(&jsonl));
            let said = if said.is_empty() { "Nothing was said in it.".into() } else { said };
            format!("Messages only; the tool calls are in {}.\n\n{said}", path.display())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("Its session file is gone: no folder in {} has {id}.jsonl. Claude Code deletes old ones.", claude.join("projects").display()),
        Err(e) => format!("Could not read {}: {e}", path.display()),
    }
}
