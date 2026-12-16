//! A session as listed, and the question it is asking.

use super::*;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub pid: u32,
    /// Present only while Remote Control is on for the session; a cloud session has none.
    pub bridge_session_id: Option<String>,
    pub name: Option<String>,
    pub cwd: String,
    pub session_id: Option<String>,
    /// `<tmux session name>:@<window>.%<pane>`, present when Claude Code runs inside tmux.
    #[serde(skip_serializing)]
    pub(super) tmux: Option<String>,
    /// The tmux session name from `tmux`, which the terminal pane attaches to.
    #[serde(skip_deserializing)]
    pub tmux_session: Option<String>,
    /// The `%<pane>` id from `tmux`: Claude Code's own pane, where text for it is typed.
    #[serde(skip_deserializing)]
    pub tmux_pane: Option<String>,
    #[serde(skip_deserializing)]
    pub working: bool,
    /// Waiting on the user: an unanswered AskUserQuestion, or an idle reply ending in a question.
    #[serde(skip_deserializing)]
    pub asking: bool,
    /// While `asking`: the AskUserQuestion's first question, else the last line of the reply. Not sent to the page.
    #[serde(skip)]
    pub question: Option<String>,
    #[serde(skip_deserializing)]
    pub asked: Option<Asked>,
    /// Why it has stopped until the user acts: a question or prompt waiting (`asking`), or a turn that failed
    /// (`blocked_reason`). None while it works or has simply finished.
    #[serde(skip_deserializing)]
    pub blocked: Option<String>,
    #[serde(skip_deserializing)]
    pub(super) fable: bool,
    #[serde(skip_deserializing)]
    pub(super) cold: Option<Cold>,
    /// The addresses of what it left running in the background for the user to look at (`harness preview`).
    #[serde(skip_deserializing)]
    pub previews: Vec<String>,
}

/// An unanswered AskUserQuestion: its record's `timestamp` and its questions, for the page to show and answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub time: String,
    pub questions: Vec<Ask>,
    /// A dialog Claude Code draws in its terminal (see `on_screen`), not an AskUserQuestion; its `time` is empty.
    #[serde(default)]
    pub screen: bool,
}

/// One question of an AskUserQuestion call, as Claude Code's tool input holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub question: String,
    #[serde(default)]
    pub header: String,
    #[serde(default)]
    pub options: Vec<Choice>,
    #[serde(default)]
    pub multi_select: bool,
}

impl Ask {
    /// The questions in a JSON array, skipping blank ones. A plain string, as the triager wrote questions before they
    /// had options, is a question with none: the page offers only a field for the answer.
    pub fn list(v: &Value) -> Vec<Ask> {
        let ask = |q: &Value| match q {
            Value::String(s) => Some(Ask { question: s.clone(), header: String::new(), options: Vec::new(), multi_select: false }),
            q => serde_json::from_value::<Ask>(q.clone()).ok(),
        };
        v.as_array().into_iter().flatten().filter_map(ask).filter(|a| !a.question.trim().is_empty()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    #[serde(default)]
    pub description: String,
}

/// Set when a conversation has been idle past its prompt cache's life with a context above `COLD_TOKENS`: the next
/// message re-sends the whole context at the price of writing the cache again.
#[derive(Debug, Serialize)]
pub struct Cold {
    pub(super) minutes: u64,
    pub(super) tokens: u64,
}

/// How long Claude Code's prompt cache lasts.
pub(super) const CACHE_LIFE: Duration = Duration::from_secs(60 * 60);
/// A context above this many tokens is costly enough to re-send that the page warns before sending.
pub(super) const COLD_TOKENS: u64 = 100_000;

/// How long a transcript can go unwritten before its session shows as idle.
// shortcut: a tool running longer than this with no transcript writes shows as idle
// until the transcript is written again; upgrade if Claude Code ever records a stop or heartbeat.
pub(super) const STALE: Duration = Duration::from_secs(15 * 60);
