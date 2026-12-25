//! The Raw prompt tab's two columns: the text of a session's first request as the proxy got it, beside the text of
//! the body it sent on after trimming, lined up row by row.

use std::path::Path;

use harness_core::proxy::{capture_paths, is_first_prompt_body, PROMPT_CAPTURES};
use serde_json::Value;
use similar::{DiffOp, TextDiff};

use super::{source_labels, SourceText};

/// What one row of the two columns shows.
#[derive(serde::Serialize, Debug, PartialEq, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    /// The same line on both sides.
    Same,
    /// A line trimming cut: on the left only.
    Cut,
    /// A line trimming added: on the right only.
    Added,
    /// A cut line on the left beside an added line on the right, where trimming changed a run of lines.
    Changed,
}

/// One row: the line before trimming, the line after it, and where the line after came from (`source_labels`).
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct DiffRow {
    pub kind: RowKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

/// A session's first request before and after trimming: the size of each text in characters, and every line of both.
#[derive(serde::Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PromptDiff {
    pub before_characters: usize,
    pub after_characters: usize,
    pub rows: Vec<DiffRow>,
}

/// Session `session`'s first request before and after trimming, from the proxy's copies in `data`, each line after
/// it labelled with which of `sources` it came from. None when either copy is missing, or when they are of a web
/// search or page read, which older versions saved in its place.
pub fn prompt_diff(data: &Path, session: &str, sources: &[SourceText]) -> Option<PromptDiff> {
    let (path_in, path_out) = capture_paths(&data.join(PROMPT_CAPTURES), session);
    let (body_in, body_out) = (std::fs::read(path_in).ok()?, std::fs::read(path_out).ok()?);
    if !is_first_prompt_body(&body_in) {
        return None;
    }
    let (before, after) = (readable_text(&body_in), readable_text(&body_out));
    Some(PromptDiff { before_characters: before.chars().count(), after_characters: after.chars().count(), rows: diff_rows(&before, &after, sources) })
}

/// The text a person reads in a Messages request body: each `system` block, each message's text, then the tool
/// names, each under a line that names it. The body as it is when it does not read as JSON.
pub(super) fn readable_text(body: &[u8]) -> String {
    let Ok(body) = serde_json::from_slice::<Value>(body) else { return String::from_utf8_lossy(body).into_owned() };
    let mut out = String::new();
    for (n, text) in texts(&body["system"]).iter().enumerate() {
        out += &format!("=== system {} ===\n{text}\n", n + 1);
    }
    for (n, message) in body["messages"].as_array().into_iter().flatten().enumerate() {
        let role = message["role"].as_str().unwrap_or("message");
        out += &format!("=== {role} message {} ===\n", n + 1);
        texts(&message["content"]).iter().for_each(|t| out += &format!("{t}\n"));
    }
    let tools: Vec<&str> = body["tools"].as_array().into_iter().flatten().filter_map(|t| t["name"].as_str()).collect();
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

/// Every line of `old` and `new` in rows, lined up: the lines they share side by side, and in a run trimming changed,
/// its cut and added lines side by side until one side runs out. Each line of `new` is labelled from `sources`.
pub(super) fn diff_rows(old: &str, new: &str, sources: &[SourceText]) -> Vec<DiffRow> {
    let (old_lines, new_lines): (Vec<&str>, Vec<&str>) = (old.split_inclusive('\n').collect(), new.split_inclusive('\n').collect());
    let diff = TextDiff::configure().diff_slices(&old_lines, &new_lines);
    let labels = source_labels(&new_lines, sources);
    let line = |l: &str| l.trim_end_matches(['\n', '\r']).to_string();
    let row = |kind, o: Option<usize>, n: Option<usize>| DiffRow {
        kind,
        before: o.map(|o| line(old_lines[o])),
        after: n.map(|n| line(new_lines[n])),
        source: n.map(|n| labels[n].clone()),
    };
    let mut rows = Vec::with_capacity(old_lines.len().max(new_lines.len()));
    for op in diff.ops() {
        match *op {
            DiffOp::Equal { old_index, new_index, len } => rows.extend((0..len).map(|i| row(RowKind::Same, Some(old_index + i), Some(new_index + i)))),
            DiffOp::Delete { old_index, old_len, .. } => rows.extend((0..old_len).map(|i| row(RowKind::Cut, Some(old_index + i), None))),
            DiffOp::Insert { new_index, new_len, .. } => rows.extend((0..new_len).map(|i| row(RowKind::Added, None, Some(new_index + i)))),
            DiffOp::Replace { old_index, old_len, new_index, new_len } => rows.extend((0..old_len.max(new_len)).map(|i| {
                let (o, n) = ((i < old_len).then_some(old_index + i), (i < new_len).then_some(new_index + i));
                let kind = match (o, n) {
                    (Some(_), Some(_)) => RowKind::Changed,
                    (Some(_), None) => RowKind::Cut,
                    _ => RowKind::Added,
                };
                row(kind, o, n)
            })),
        }
    }
    rows
}
