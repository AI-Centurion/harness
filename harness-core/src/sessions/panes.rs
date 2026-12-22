//! The tmux panes that are running and what they show.

use super::*;

/// A dialog Claude Code draws in `pane` and never writes to the transcript, such as a choice of model, as an `Asked`
/// with one question for the page to show and answer.
// shortcut: reads the pane's screen on every poll for each session with no AskUserQuestion; read
// only idle ones if the tmux calls ever show up in the poll's time.
pub fn on_screen(pane: Option<&str>) -> Option<Asked> {
    let (text, choices, _) = crate::tmux::screen_dialog(pane?).ok()??;
    let options = choices
        .into_iter()
        .map(|label| Choice {
            label,
            description: String::new(),
        })
        .collect();
    let ask = Ask {
        question: text,
        header: "Claude Code".into(),
        options,
        multi_select: false,
    };
    Some(Asked {
        time: String::new(),
        questions: vec![ask],
        screen: true,
    })
}

/// The AskUserQuestion in assistant record `v`, with the record's time; None when it holds none or its input is not the expected form.
pub(super) fn asked_in(v: &Value) -> Option<Asked> {
    let blocks = v["message"]["content"].as_array()?;
    let call = blocks
        .iter()
        .find(|b| b["type"] == "tool_use" && b["name"] == "AskUserQuestion")?;
    let questions: Vec<Ask> = serde_json::from_value(call["input"]["questions"].clone()).ok()?;
    Some(Asked {
        time: v["timestamp"].as_str()?.to_string(),
        questions,
        screen: false,
    })
    .filter(|a| !a.questions.is_empty())
}

/// Pane ids of every tmux pane (none when no tmux server runs, as when every agent runs without a terminal),
/// or None if tmux could not be asked.
pub fn live_panes() -> Option<HashSet<String>> {
    let out = Command::new("tmux")
        .args(["list-panes", "-a", "-F", "#{pane_id}"])
        .output()
        .ok()?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success()
        && (err.contains("no server running") || err.contains("error connecting to"))
    {
        return Some(HashSet::new());
    }
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(String::from)
            .collect()
    })
}

// A crashed session leaves its record behind, so check the process still exists.
// Shells out to `kill -0`, which is Unix only.
pub(super) fn is_running(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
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
