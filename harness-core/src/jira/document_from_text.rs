//! Turning a typed comment into Jira's rich-text document format.

use serde_json::{json, Value};

/// `text` as a document: a paragraph for each block between blank lines, with its line breaks kept and its web
/// addresses made links.
pub(super) fn document(text: &str) -> Value {
    let text = text.replace("\r\n", "\n");
    let mut paragraphs: Vec<Vec<&str>> = vec![vec![]];
    for line in text.trim().lines() {
        match line.trim().is_empty() {
            true => paragraphs.push(vec![]),
            false => paragraphs.last_mut().expect("starts with one").push(line),
        }
    }
    let content: Vec<Value> = paragraphs
        .iter()
        .filter(|lines| !lines.is_empty())
        .map(|lines| paragraph(lines))
        .collect();
    json!({ "type": "doc", "version": 1, "content": content })
}

fn paragraph(lines: &[&str]) -> Value {
    let mut content = vec![];
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            content.push(json!({ "type": "hardBreak" }));
        }
        content.extend(with_links(line));
    }
    json!({ "type": "paragraph", "content": content })
}

/// `line` as text nodes, each web address in it one of its own with a link.
fn with_links(line: &str) -> Vec<Value> {
    let mut nodes = vec![];
    let mut rest = line;
    while let Some(start) = [rest.find("https://"), rest.find("http://")]
        .into_iter()
        .flatten()
        .min()
    {
        let end = rest[start..]
            .find(char::is_whitespace)
            .map_or(rest.len(), |n| start + n);
        // The punctuation after an address in a sentence is not part of it.
        let url =
            rest[start..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', '"', '\'', '>']);
        if start > 0 {
            nodes.push(json!({ "type": "text", "text": rest[..start] }));
        }
        nodes.push(json!({ "type": "text", "text": url, "marks": [{ "type": "link", "attrs": { "href": url } }] }));
        rest = &rest[start + url.len()..];
    }
    if !rest.is_empty() {
        nodes.push(json!({ "type": "text", "text": rest }));
    }
    nodes
}
