//! A transcript entry as the log shows it, and a page of them.

use super::*;

/// One piece of an agent's log, keyed by its transcript record so a refresh keeps it stable.
#[derive(Serialize)]
pub struct Entry {
    pub(super) key: String,
    /// The record's ISO 8601 time.
    pub(super) time: Option<String>,
    #[serde(flatten)]
    pub(super) kind: Kind,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Kind {
    /// The agent's task: the first message of its transcript.
    Task {
        text: String,
        /// Harness wrote it (it started with `tmux::HORSE`, left out of `text`), not the user.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        auto: bool,
    },
    /// A prompt.
    Message {
        text: String,
        /// As on `Task`.
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        auto: bool,
    },
    /// The agent's own text, in markdown.
    Text { text: String },
    /// `diff`: an Edit's or Write's change, as hunks of lines starting `+`, `-` or a space.
    Tool {
        name: String,
        arg: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        diff: Option<Value>,
        /// What the call returned, cut short, on the log's last call only; shown only for a research agent.
        #[serde(skip_serializing_if = "Option::is_none")]
        result: Option<String>,
    },
    /// An AskUserQuestion that has been answered; an unanswered one is shown by the page's question card instead.
    Answered { questions: Vec<Answered> },
    /// Claude Code's "[Request interrupted by user…]" line: the user stopped the agent's turn.
    Interrupted,
    /// Claude Code compacted the conversation here: the agent goes on from a summary of the turns above.
    Compacted,
}

impl Entry {
    /// The entry as plain text, for what the chat's Claude reads (chat.rs): who said what, and each tool call's name
    /// and argument. None for the markers (interrupted, compacted).
    fn plain(&self) -> Option<String> {
        match &self.kind {
            Kind::Task { text, auto } | Kind::Message { text, auto } => Some(format!(
                "{}: {text}",
                if *auto { "Harness" } else { "User" }
            )),
            Kind::Text { text } => Some(format!("Claude: {text}")),
            Kind::Tool { name, arg, .. } => Some(format!("Tool: {name} {arg}")),
            Kind::Answered { questions } => Some(
                questions
                    .iter()
                    .map(|q| format!("Asked: {}\nAnswer: {}", q.question, q.answer))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            Kind::Interrupted | Kind::Compacted => None,
        }
    }
}

/// A log as (time, plain text) pairs, leaving out the markers and the entries with no time.
pub fn plain_log(log: &[Entry]) -> Vec<(String, String)> {
    log.iter()
        .filter_map(|e| Some((e.time.clone()?, e.plain()?)))
        .collect()
}

/// One question of an answered AskUserQuestion and the answer chosen.
#[derive(Serialize)]
pub(super) struct Answered {
    pub(super) header: String,
    pub(super) question: String,
    pub(super) answer: String,
}

/// Log entries for messages Claude Code sent that Harness has no reading for, each shown as its raw JSON.
pub fn raw_entries(values: &[Value]) -> Vec<Entry> {
    values
        .iter()
        .enumerate()
        .map(|(i, v)| Entry {
            key: format!("raw-{i}"),
            time: None,
            kind: Kind::Text {
                text: format!(
                    "```json\n{}\n```",
                    serde_json::to_string_pretty(v).unwrap_or_default()
                ),
            },
        })
        .collect()
}

/// Which part of a transcript `transcript_log` reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cursor {
    /// The last `PAGE_MESSAGES` messages, for a log being opened.
    Open,
    /// The `PAGE_MESSAGES` messages before this byte offset, a page's `start`: scrolling up.
    Before(u64),
    /// The whole lines written from this byte offset, a page's `end`, on: the once-a-second refresh.
    After(u64),
}

/// One read of an agent's log: its entries and the byte offsets of the slice of the transcript they come from.
/// `start` 0 is the start of the transcript; `end` is where the next refresh reads on from.
#[derive(Default, Serialize)]
pub struct LogPage {
    pub entries: Vec<Entry>,
    pub start: u64,
    pub end: u64,
}

/// The messages a page of the log holds: what the user, the agent or Harness wrote. Tool calls do not count; those
/// made between the messages come with them.
pub(super) const PAGE_MESSAGES: usize = 30;
