//! Whether a session is mid-turn, asking, or has a cold cache.

use super::*;

/// Whether the session `id` in `dir` is mid-turn, whether its last turn asks the user something, its unanswered
/// AskUserQuestion and the tokens its context holds; false, false, None and None with no transcript.
pub fn turn(dir: &Path, id: &str) -> (bool, bool, Option<Asked>, Option<u64>) {
    read_transcript(dir, id).map_or(
        (false, false, None, None),
        |(_, working, asking, _, asked, _, tokens)| (working, asking, asked, tokens),
    )
}

/// Whether the session `id` in `dir` is mid-turn, as `turn` says; true when its transcript cannot be read.
pub fn in_turn(dir: &Path, id: &str) -> bool {
    read_transcript(dir, id).is_none_or(|(_, working, ..)| working)
}

/// Whether the transcript at `path` ends mid-turn, however long it has been quiet: a long command writes nothing.
pub fn ends_mid_turn(path: &Path) -> bool {
    read_tail(path).is_some_and(|lines| {
        lines
            .iter()
            .rev()
            .find(|v| is_turn(v))
            .is_some_and(is_mid_turn)
    })
}

/// The model of the newest assistant record, newest first in `lines`.
pub(super) fn find_newest_model(lines: &[Value]) -> Option<String> {
    lines
        .iter()
        .filter(|v| v["type"] == "assistant")
        // Claude Code writes notices such as a usage-limit message as model "<synthetic>".
        .find_map(|v| {
            v["message"]["model"]
                .as_str()
                .filter(|m| !m.starts_with('<'))
                .map(String::from)
        })
}

/// Whether record `v` is a turn of the main conversation: an answer or a prompt.
pub(super) fn is_turn(v: &Value) -> bool {
    let content = &v["message"]["content"];
    v["isSidechain"] != true
        && (v["type"] == "assistant" || v["type"] == "user")
        // Local slash-command records such as <command-name>, not prompts.
        && !(v["type"] == "user" && content.as_str().is_some_and(|c| c.starts_with('<')))
}

/// Whether the session is mid-task with turn `v` its last: an answer that calls a tool or is still being written,
/// or a prompt that is not an interruption.
pub(super) fn is_mid_turn(v: &Value) -> bool {
    let message = &v["message"];
    if v["type"] == "assistant" {
        return matches!(message["stop_reason"].as_str(), None | Some("tool_use"));
    }
    !read_texts(&message["content"]).any(|t| t.starts_with("[Request interrupted"))
}

/// A message's text: the content when it is a string, else its text blocks.
pub(super) fn read_texts(content: &Value) -> impl Iterator<Item = &str> {
    let blocks = content.as_array().into_iter().flatten();
    content.as_str().into_iter().chain(
        blocks
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str()),
    )
}

/// Whether the session waits on the user with turn `v` its last: an answer holding a question call or a secret
/// request, or, when not `working`, ending in a question.
pub(super) fn is_asking(v: &Value, working: bool) -> bool {
    // Each content block is its own record, and an answered or declined question writes a user
    // tool_result record, so a last turn holding the AskUserQuestion (or a secret request) means it is unanswered.
    let mut blocks = v["message"]["content"].as_array().into_iter().flatten();
    let last_text = find_last_text(&v["message"]["content"]);
    v["type"] == "assistant"
        && (blocks.any(waits_for_answer) || !working && last_text.is_some_and(ends_in_question))
}

/// Whether content block `b` is a call that waits for the user: an AskUserQuestion or a secret request.
pub(super) fn waits_for_answer(b: &Value) -> bool {
    b["type"] == "tool_use" && (b["name"] == "AskUserQuestion" || asks_for_secret(b))
}

/// Whether content block `b` is a Bash call running `harness secret request`, which waits for the user to paste the secret.
pub(super) fn asks_for_secret(b: &Value) -> bool {
    b["name"] == "Bash"
        && b["input"]["command"]
            .as_str()
            .is_some_and(|c| c.contains("harness") && c.contains(" secret request "))
}

/// Whether `text` ends in a question mark, past any spaces, closing quotes, brackets and markdown emphasis.
pub(super) fn ends_in_question(text: &str) -> bool {
    text.trim_end_matches(|c: char| c.is_whitespace() || "*_)\"'”’".contains(c))
        .ends_with('?')
}

/// The text of the last text block in `content`.
pub(super) fn find_last_text(content: &Value) -> Option<&str> {
    content
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .next_back()
}

/// What answer `v` asks: its AskUserQuestion's first question, else the last non-blank line of its last text.
pub(super) fn find_question(v: &Value) -> Option<String> {
    let mut blocks = v["message"]["content"].as_array().into_iter().flatten();
    let asked = blocks.find(|b| b["type"] == "tool_use" && b["name"] == "AskUserQuestion");
    asked
        .and_then(|b| b["input"]["questions"][0]["question"].as_str())
        .or_else(|| {
            find_last_text(&v["message"]["content"])?
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
        })
        .map(String::from)
}

/// What the next message re-sends, from `lines` newest first: the newest request's whole context, or the summary
/// of a newer compaction.
pub(super) fn count_context_tokens(lines: &[Value]) -> Option<u64> {
    lines
        .iter()
        .filter(|v| v["isSidechain"] != true)
        .find_map(count_record_context)
}

/// The context tokens record `v` gives: a compaction's summary, or a real answer's input, cache-read and cache-write tokens.
pub(super) fn count_record_context(v: &Value) -> Option<u64> {
    if v["subtype"] == "compact_boundary" {
        return Some(v["compactMetadata"]["postTokens"].as_u64().unwrap_or(0));
    }
    let usage = &v["message"]["usage"];
    let synthetic = v["message"]["model"]
        .as_str()
        .is_some_and(|m| m.starts_with('<'));
    (v["type"] == "assistant" && !synthetic && usage.is_object()).then(|| {
        [
            "input_tokens",
            "cache_read_input_tokens",
            "cache_creation_input_tokens",
        ]
        .iter()
        .filter_map(|k| usage[k].as_u64())
        .sum::<u64>()
    })
}

/// The session's `Cold` cache: idle for the cache's life, with more than `COLD_TOKENS` to re-send.
pub(super) fn find_cold_cache(idle: Option<Duration>, context: Option<u64>) -> Option<Cold> {
    idle.filter(|age| *age >= CACHE_LIFE)
        .zip(context.filter(|t| *t > COLD_TOKENS))
        .map(|(age, tokens)| Cold {
            minutes: age.as_secs() / 60,
            tokens,
        })
}
