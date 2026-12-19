//! The app's own assistant session.

use super::*;

/// The assistant's Claude Code session (see `tmux::assistant`), for its conversation page.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assistant {
    /// Its `%<pane>`, where messages are typed; the caller clears it while a prompt shows there.
    pub pane: Option<String>,
    /// For `transcript_log`; None until the first message has been written.
    transcript: Option<String>,
    working: bool,
}

impl Assistant {
    /// An assistant in `pane` that has no session yet.
    pub fn starting(pane: &str) -> Self {
        Assistant {
            pane: Some(pane.into()),
            transcript: None,
            working: false,
        }
    }
}

/// The running assistant session, read from `claude` as `list` reads others; None while Claude Code is starting.
pub fn assistant(claude: &Path) -> Option<Assistant> {
    let entries = std::fs::read_dir(claude.join("sessions")).ok()?;
    let s = entries
        .flatten()
        .filter_map(|e| serde_json::from_slice::<Session>(&std::fs::read(e.path()).ok()?).ok())
        .find(|s| {
            s.tmux
                .as_deref()
                .is_some_and(|t| t.split(':').next() == Some(crate::tmux::ASSISTANT))
                && is_running(s.pid)
        })?;
    let pane = s
        .tmux
        .as_deref()
        .and_then(|t| t.rsplit('.').next())
        .filter(|p| p.starts_with('%'))
        .map(String::from);
    Some(assistant_in(claude, pane, s.session_id?))
}

/// The assistant running in `pane` (a tmux pane or an agent.rs handle) as session `id`.
pub fn assistant_in(claude: &Path, pane: Option<String>, id: String) -> Assistant {
    let dir = project_dir(claude, &id);
    let working = dir
        .as_deref()
        .and_then(|d| read_transcript(d, &id))
        .is_some_and(|(_, working, ..)| working);
    Assistant {
        pane,
        transcript: dir.map(|_| id),
        working,
    }
}

/// Whether `pane` is an agent's own tmux pane in a team under `claude` (never a team lead's).
pub fn is_agent_pane(claude: &Path, pane: &str) -> bool {
    let Ok(teams) = std::fs::read_dir(claude.join("teams")) else {
        return false;
    };
    teams
        .flatten()
        .filter_map(|e| read_json(&e.path().join("config.json")))
        .any(|c| {
            c["members"].as_array().is_some_and(|ms| {
                ms.iter()
                    .any(|m| m["agentType"] != "team-lead" && m["tmuxPaneId"] == pane)
            })
        })
}
