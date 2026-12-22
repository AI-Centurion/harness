//! The Raw prompt tab's diff of a session's first request: the text of the body the proxy got against the text of the
//! body it sent on after trimming, in markdown.

use std::path::Path;

use harness_core::proxy::{capture_paths, PROMPT_CAPTURES};
use serde_json::Value;
use similar::{ChangeTag, TextDiff};

/// Lines of unchanged text shown around each change.
const CONTEXT_LINES: usize = 3;

/// Markdown of session `session`'s first request before and after trimming, from the proxy's copies in `data`: a
/// heading with both sizes, then a `diff` block. None when either copy is missing.
pub fn prompt_diff(data: &Path, session: &str) -> Option<String> {
    let (path_in, path_out) = capture_paths(&data.join(PROMPT_CAPTURES), session);
    let (body_in, body_out) = (std::fs::read(path_in).ok()?, std::fs::read(path_out).ok()?);
    let (text_in, text_out) = (readable_text(&body_in), readable_text(&body_out));
    let mut out = format!(
        "## First request, before and after trimming\n\nBefore: {} bytes · After: {} bytes · Cut: {} bytes\n\n",
        body_in.len(),
        body_out.len(),
        body_in.len() as i64 - body_out.len() as i64
    );
    let lines = diff_lines(&text_in, &text_out);
    if lines.is_empty() {
        out += "Trimming changed nothing in this request.\n";
    } else {
        out += &fenced("diff", &lines);
    }
    Some(out)
}

/// The text a person reads in a Messages request body: each `system` block, each message's text, then the tool
/// names, each under a line that names it. The body as it is when it does not read as JSON.
pub(super) fn readable_text(body: &[u8]) -> String {
    let Ok(body) = serde_json::from_slice::<Value>(body) else {
        return String::from_utf8_lossy(body).into_owned();
    };
    let mut out = String::new();
    for (n, text) in texts(&body["system"]).iter().enumerate() {
        out += &format!("=== system {} ===\n{text}\n", n + 1);
    }
    for (n, message) in body["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let role = message["role"].as_str().unwrap_or("message");
        out += &format!("=== {role} message {} ===\n", n + 1);
        texts(&message["content"])
            .iter()
            .for_each(|t| out += &format!("{t}\n"));
    }
    let tools: Vec<&str> = body["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t["name"].as_str())
        .collect();
    if !tools.is_empty() {
        out += &format!("=== tools ===\n{}\n", tools.join("\n"));
    }
    out
}

/// The texts of `content`: itself when a string, else the `text` of each of its blocks.
fn texts(content: &Value) -> Vec<&str> {
    match content {
        Value::String(text) => vec![text.as_str()],
        Value::Array(blocks) => blocks.iter().filter_map(|b| b["text"].as_str()).collect(),
        _ => vec![],
    }
}

/// The lines of a diff from `old` to `new`: `-` for a cut line, `+` for an added one, a space for context, and `…`
/// between hunks. Empty when the two are the same.
pub(super) fn diff_lines(old: &str, new: &str) -> Vec<String> {
    let diff = TextDiff::from_lines(old, new);
    let mut lines = Vec::new();
    for (n, hunk) in diff.grouped_ops(CONTEXT_LINES).iter().enumerate() {
        if n > 0 {
            lines.push("…".to_string());
        }
        for change in hunk.iter().flat_map(|op| diff.iter_changes(op)) {
            let sign = match change.tag() {
                ChangeTag::Delete => '-',
                ChangeTag::Insert => '+',
                ChangeTag::Equal => ' ',
            };
            lines.push(format!(
                "{sign}{}",
                change.value().trim_end_matches(['\n', '\r'])
            ));
        }
    }
    lines
}

/// `lines` in a fenced code block of `language`, its fence longer than any run of backticks in them.
pub(super) fn fenced(language: &str, lines: &[String]) -> String {
    let longest = lines
        .iter()
        .map(|l| l.split(|c| c != '`').map(str::len).max().unwrap_or(0))
        .max()
        .unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{}\n{fence}\n", lines.join("\n"))
}
