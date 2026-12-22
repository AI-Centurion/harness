//! Turning Jira's rich-text document format (a tree of nodes) into Markdown.

mod inline;

use serde_json::Value;

use inline::inline;

/// The document's content as Markdown; empty for a missing document. A kind of node not known here gives its content.
pub(super) fn markdown(document: &Value) -> String {
    blocks(children(document))
}

fn children(node: &Value) -> &[Value] {
    node["content"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn blocks(nodes: &[Value]) -> String {
    let parts: Vec<String> = nodes.iter().map(block).filter(|b| !b.is_empty()).collect();
    parts.join("\n\n")
}

fn block(node: &Value) -> String {
    match node["type"].as_str().unwrap_or_default() {
        "paragraph" => inline(children(node)),
        "heading" => {
            let level = node["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize;
            format!("{} {}", "#".repeat(level), inline(children(node)))
        }
        "bulletList" | "decisionList" => list(children(node), |_| "- ".into()),
        "orderedList" => {
            let first = node["attrs"]["order"].as_u64().unwrap_or(1);
            list(children(node), |i| format!("{}. ", first + i as u64))
        }
        "taskList" => {
            let done = |i: usize| children(node)[i]["attrs"]["state"] == "DONE";
            list(children(node), |i| {
                if done(i) {
                    "- [x] ".into()
                } else {
                    "- [ ] ".into()
                }
            })
        }
        "codeBlock" => code_block(node),
        "blockquote" | "panel" => prefixed(&blocks(children(node)), "> ", "> "),
        "rule" => "---".into(),
        "expand" | "nestedExpand" => {
            match node["attrs"]["title"].as_str().filter(|t| !t.is_empty()) {
                Some(title) => format!("**{title}**\n\n{}", blocks(children(node))),
                None => blocks(children(node)),
            }
        }
        "table" => table(node),
        // A node of text, or one only allowed inside a line, outside a paragraph.
        _ if children(node).is_empty() => inline(std::slice::from_ref(node)),
        _ => blocks(children(node)),
    }
}

/// `text` with `first` before its first line and `rest` before the others.
fn prefixed(text: &str, first: &str, rest: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .enumerate()
        .map(|(i, l)| {
            format!("{}{l}", if i == 0 { first } else { rest })
                .trim_end()
                .into()
        })
        .collect();
    lines.join("\n")
}

fn list(items: &[Value], marker: impl Fn(usize) -> String) -> String {
    let lines: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            // A list inside a task list is its sibling there, not in one of its items.
            if matches!(item["type"].as_str(), Some("taskList")) {
                return prefixed(&block(item), "  ", "  ");
            }
            let marker = marker(i);
            prefixed(&item_text(item), &marker, &" ".repeat(marker.len().min(3)))
        })
        .collect();
    lines.join("\n")
}

/// A list item's content: a list in it straight under its text, and other blocks after a blank line.
fn item_text(item: &Value) -> String {
    let mut text = String::new();
    // A task holds its text directly; a list item holds blocks.
    if matches!(item["type"].as_str(), Some("taskItem" | "decisionItem")) {
        return inline(children(item));
    }
    for child in children(item) {
        let is_list = child["type"].as_str().is_some_and(|t| t.ends_with("List"));
        if !text.is_empty() {
            text += if is_list { "\n" } else { "\n\n" };
        }
        text += &block(child);
    }
    text
}

fn code_block(node: &Value) -> String {
    let code: String = children(node)
        .iter()
        .filter_map(|t| t["text"].as_str())
        .collect();
    let mut fence = "```".to_string();
    while code.contains(&fence) {
        fence.push('`');
    }
    format!(
        "{fence}{}\n{code}\n{fence}",
        node["attrs"]["language"].as_str().unwrap_or_default()
    )
}

/// A Markdown table, whose first row is always its header.
fn table(node: &Value) -> String {
    let cell = |c: &Value| {
        blocks(children(c))
            .replace('|', "\\|")
            .replace("  \n", "<br>")
            .replace("\n\n", "<br>")
            .replace('\n', "<br>")
    };
    let rows: Vec<Vec<String>> = children(node)
        .iter()
        .map(|row| children(row).iter().map(cell).collect())
        .collect();
    let line = |cells: &[String]| format!("| {} |", cells.join(" | "));
    let mut lines: Vec<String> = rows.iter().map(|row| line(row)).collect();
    if let Some(header) = rows.first() {
        lines.insert(1, line(&vec!["---".to_string(); header.len()]));
    }
    lines.join("\n")
}
