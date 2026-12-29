//! A worker on a GitHub runner stopping its item's automerge (`harness-command automerge stop`,
//! github-runner/automerge.js): the runner sends the reason, and this Mac runs the same function as the command does
//! here (harness-core cli/automerge.rs) for the item of the run's own agent, never one the runner names.

use std::sync::Arc;

use serde_json::{json, Value};

use super::*;
use harness_core::cli::{stop_item_automerge, turn_off_github_auto_merge, MAX_TEXT};

/// What the runner sends, and what this Mac answers.
const STOP: &str = "automerge stop";
const STOPPED: &str = "automerge stopped";
const MOST_ID_CHARS: usize = 64;

/// Stops the automerge of the run's item with a reason, and says what it did.
pub(super) type StopAutomerge = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

/// `StopAutomerge` for the agent with handle `handle`, the run's.
pub(super) fn for_run(app: AppHandle, handle: String) -> StopAutomerge {
    Arc::new(move |reason| stop_for_agent(&app, &handle, reason))
}

fn stop_for_agent(app: &AppHandle, handle: &str, reason: &str) -> Result<String, String> {
    let item = with_db(&app.state::<Db>(), |c| db::pane_item(c, handle))?.ok_or("This run's worker has no queue item on the Mac.")?;
    // A connection of its own, so the app's is not held while GitHub answers.
    let conn = db::open_existing(crate::commands::settings::data_dir(app)?.join("harness.db"))?;
    stop_item_automerge(&conn, item, reason, &turn_off_github_auto_merge)
}

/// The request's id and reason, when `header` is a request to stop automerge that this Mac takes.
pub(super) fn read_request(header: &Value) -> Option<(String, String)> {
    let (id, reason) = (header["id"].as_str()?, header["reason"].as_str()?);
    (header["op"] == STOP && !id.is_empty() && id.len() <= MOST_ID_CHARS && reason.len() <= MAX_TEXT).then(|| (id.into(), reason.into()))
}

/// The answer to request `id`: what `stop` said, or why it failed.
pub(super) fn answer(id: &str, stopped: Result<String, String>) -> Msg {
    let header = match stopped {
        Ok(said) => json!({ "op": STOPPED, "id": id, "said": said }),
        Err(failed) => json!({ "op": STOPPED, "id": id, "failed": failed }),
    };
    Msg::new(header, [])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_read_only_with_a_short_id_and_a_reason_of_at_most_max_text() {
        let request = |id: &str, reason: &str| read_request(&json!({ "op": STOP, "id": id, "reason": reason }));
        assert_eq!(request("a1", "Which colour?"), Some(("a1".into(), "Which colour?".into())));
        assert_eq!(request("", "Why"), None);
        assert_eq!(request(&"i".repeat(MOST_ID_CHARS + 1), "Why"), None);
        assert_eq!(request("a1", &"r".repeat(MAX_TEXT + 1)), None);
        assert_eq!(read_request(&json!({ "op": STOP, "id": "a1", "item": 7 })), None);
    }

    #[test]
    fn the_answer_gives_what_was_said_or_why_it_failed() {
        assert_eq!(answer("a1", Ok("Stopped.".into())).header, json!({ "op": STOPPED, "id": "a1", "said": "Stopped." }));
        assert_eq!(answer("a1", Err("No.".into())).header, json!({ "op": STOPPED, "id": "a1", "failed": "No." }));
    }
}
