//! Whether a session has stopped: its turn ended with no question open and no report.

use super::*;

/// Whether an agent without a terminal waits for the user: it has an open request (`pending`), or its reply ends in a
/// question written as text. The transcript's `asking` is also true for an AskUserQuestion (`transcript_asked`), which
/// this agent answers through its requests, so that one counts only as a request.
pub(super) fn json_asking(transcript_asking: bool, transcript_asked: bool, pending: bool) -> bool {
    pending || (transcript_asking && !transcript_asked)
}

/// Whether the agent in `pane` waits for the user, given its transcript's `asking` and whether that holds an unanswered
/// AskUserQuestion (`asked`): a JSON agent by its open requests (`json_asking`), one in a terminal also by a prompt on screen.
pub(super) fn pane_asking(db: &Db, pane: &str, asking: bool, asked: bool) -> Result<bool, String> {
    if crate::agent::is_json(pane) {
        let waiting = with_db(db, |c| crate::agent::waiting(c, pane))?;
        return Ok(json_asking(asking, asked, waiting.is_some()));
    }
    Ok(asking || tmux::prompting(pane).unwrap_or(false))
}

/// Whether a worker has stopped with its item unfinished: its turn ended (`turn_ended`, read only when it is needed)
/// before it wrote its report, and it is neither `asking` nor `working` (or waiting on its own background task or on GitHub). A failed
/// command does not end a turn, so only the end of the whole turn counts.
pub(super) fn has_stopped(working: bool, asking: bool, reported: bool, turn_ended: impl FnOnce() -> bool) -> bool {
    !working && !asking && !reported && turn_ended()
}

/// Whether session `s`'s turn ended (`usage::turn_ended`, with its transcript in `records`) on a prompt Harness wrote.
/// A turn that answers a message the user typed is a reply, not a stop.
pub(super) fn turn_stopped(usage: &Path, records: &Path, s: &str) -> bool {
    crate::usage::turn_ended(usage, records, s) && !sessions::user_prompted_last(&records.join(format!("{s}.jsonl")))
}
