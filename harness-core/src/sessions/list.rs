//! Listing the sessions and filling in what each is doing.

use super::*;

/// Running sessions with Remote Control on, and the app's cloud sessions (`claude --teleport` runs
/// without Remote Control), read from `claude` (the `~/.claude` directory); `usage` is the folder of usage.rs, where
/// failed turns are recorded. A missing or unreadable directory gives none.
pub fn list(claude: &Path, usage: &Path) -> Vec<Session> {
    let Ok(entries) = std::fs::read_dir(claude.join("sessions")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| serde_json::from_slice::<Session>(&std::fs::read(e.path()).ok()?).ok())
        .filter(is_project_session)
        .map(|mut s| {
            fill_session(&mut s, claude, usage);
            s
        })
        .collect()
}

/// Whether `s` is a running project session: Remote Control on or a Harness cloud session, and not the assistant.
pub(super) fn is_project_session(s: &Session) -> bool {
    // `<tmux::PREFIX>cloud-` is the prefix `tmux::start_cloud` gives a cloud session's tmux session.
    let harness = |prefix: &str| s.tmux.as_deref().is_some_and(|t| t.starts_with(prefix));
    // The assistant is never a project's session, even with Remote Control on.
    let assistant = s
        .tmux
        .as_deref()
        .is_some_and(|t| t.split(':').next() == Some(crate::tmux::ASSISTANT));
    (s.bridge_session_id.is_some() || harness(&format!("{}cloud-", crate::tmux::PREFIX)))
        && !assistant
        && is_running(s.pid)
}

/// Fills in `s`'s tmux names, its state from its transcript and any question on screen.
pub(super) fn fill_session(s: &mut Session, claude: &Path, usage: &Path) {
    s.tmux_session = s
        .tmux
        .as_deref()
        .and_then(|t| t.split(':').next())
        .map(String::from);
    s.tmux_pane = s
        .tmux
        .as_deref()
        .and_then(|t| t.rsplit('.').next())
        .filter(|p| p.starts_with('%'))
        .map(String::from);
    if let Some(id) = &s.session_id {
        let dir = project_dir(claude, id);
        let (model, working, asking, question, asked, cold, _) = dir
            .as_deref()
            .and_then(|d| read_transcript(d, id))
            .unwrap_or_default();
        s.cold = cold;
        s.working = working;
        s.asking = asking;
        s.question = question;
        s.asked = asked;
        s.fable = is_fable(model.as_deref());
    }
    add_questions_on_screen(s);
    // Harness never moves these sessions to another account, so a usage limit stops them as any other failure does.
    let stop = s.session_id.as_deref().zip(
        s.session_id
            .as_deref()
            .and_then(|id| project_dir(claude, id)),
    );
    let stop = stop.and_then(|(id, dir)| crate::usage::stop_failure(usage, &dir, id));
    s.blocked = blocked_reason(s.asking, stop.as_deref(), false, false);
}

/// Why an agent has stopped until the user acts, for the page's pulsing red mark: it is `asking` (a question, a dialog,
/// a permission prompt or a secret request waits for the user), its last turn failed with error type `stop`
/// (`usage::stop_failure`), or it is a queue worker whose turn ended with no report written (`stopped`, see
/// `usage::turn_ended`). A usage-limit stop is not, while `moves` (Harness can move it to an account with usage left,
/// see queue.rs `moves_off_limit`).
pub fn blocked_reason(
    asking: bool,
    stop: Option<&str>,
    moves: bool,
    stopped: bool,
) -> Option<String> {
    if asking {
        return Some("Waiting for your answer".into());
    }
    match stop {
        Some("rate_limit") if moves => None,
        Some("rate_limit") => Some("Stopped at its usage limit".into()),
        Some(error) => Some(format!("Stopped by an error ({})", error.replace('_', " "))),
        None if stopped => Some("Stopped without a report".into()),
        None => None,
    }
}

/// Whether the transcript at `path` holds a prompt or a reply written after `at` (Unix seconds): the session went on.
/// Claude Code's own notices, such as the usage-limit message, do not count.
pub fn active_since(path: &Path, at: f64) -> bool {
    read_tail(path).into_iter().flatten().any(|v| {
        let synthetic = v["message"]["model"]
            .as_str()
            .is_some_and(|m| m.starts_with('<'))
            || v["isApiErrorMessage"] == true;
        (v["type"] == "assistant" || v["type"] == "user")
            && !synthetic
            && v["timestamp"]
                .as_str()
                .and_then(unix_secs)
                .is_some_and(|t| t > at)
    })
}

/// Whether a compaction that started at `at` (Unix seconds) is over in the transcript at `path`: it holds a
/// `compact_boundary` written after `at`, or, for one cancelled, a prompt or reply written after it.
pub fn compaction_over(path: &Path, at: f64) -> bool {
    read_tail(path).into_iter().flatten().any(|v| {
        let after = v["timestamp"]
            .as_str()
            .and_then(unix_secs)
            .is_some_and(|t| t > at);
        after
            && (v["subtype"] == "compact_boundary" || is_turn(&v) && v["isCompactSummary"] != true)
    })
}

/// Whether the newest prompt in the transcript at `path` is one the user typed, not one Harness wrote (the brief, a
/// nudge or a checks-failed message, which start with `tmux::HORSE`). Tool results and system reminders are not prompts.
pub fn user_prompted_last(path: &Path) -> bool {
    let lines = read_back(path, |lines| {
        lines.iter().any(|v| prompt_by_harness(v).is_some())
    })
    .unwrap_or_default();
    lines.iter().rev().find_map(prompt_by_harness) == Some(false)
}

/// Whether the newest prompt in record `v` was written by Harness; None when it holds no prompt.
pub(super) fn prompt_by_harness(v: &Value) -> Option<bool> {
    log_lines(v, &HashMap::new())
        .into_iter()
        .rev()
        .find_map(|e| match e.kind {
            Kind::Message { auto, .. } => Some(auto),
            _ => None,
        })
}

/// The question the session's pane shows, where the transcript has none.
pub(super) fn add_questions_on_screen(s: &mut Session) {
    if s.asked.is_none() {
        if let Some(q) = on_screen(s.tmux_pane.as_deref()) {
            (s.asking, s.question, s.asked) =
                (true, Some(q.questions[0].question.clone()), Some(q));
        }
    }
}
