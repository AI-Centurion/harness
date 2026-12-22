//! The parts of a line: text with its marks, mentions, links and the like.

use serde_json::Value;

pub(super) fn inline(nodes: &[Value]) -> String {
    nodes.iter().map(part).collect()
}

fn part(node: &Value) -> String {
    let attr = |name: &str| node["attrs"][name].as_str().unwrap_or_default().to_string();
    match node["type"].as_str().unwrap_or_default() {
        "text" => marked(node),
        "hardBreak" => "  \n".into(),
        "mention" | "status" => escaped(&attr("text")),
        "emoji" => Some(attr("text"))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| attr("shortName")),
        "inlineCard" | "blockCard" | "embedCard" => attr("url"),
        "date" => day(&node["attrs"]["timestamp"]),
        "media" | "mediaInline" => match attr("alt") {
            name if name.is_empty() => "[Attachment]".into(),
            name => format!("[Attachment: {}]", escaped(&name)),
        },
        _ => inline(super::children(node)),
    }
}

/// The day of a timestamp in milliseconds, which Jira sends as a string.
fn day(timestamp: &Value) -> String {
    let ms = timestamp
        .as_i64()
        .or_else(|| timestamp.as_str()?.parse().ok());
    ms.and_then(chrono::DateTime::from_timestamp_millis)
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// A text node with its marks. The spaces at its ends stay outside them, as Markdown reads `**bold **` as plain text.
fn marked(node: &Value) -> String {
    let text = node["text"].as_str().unwrap_or_default();
    let core = text.trim();
    if core.is_empty() {
        return text.into();
    }
    let marks = node["marks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mark = |name: &str| marks.iter().find(|m| m["type"] == name);
    let mut out = if mark("code").is_some() {
        code(core)
    } else {
        escaped(core)
    };
    for (name, sign) in [("strike", "~~"), ("em", "*"), ("strong", "**")] {
        if mark(name).is_some() {
            out = format!("{sign}{out}{sign}");
        }
    }
    let href = mark("link")
        .and_then(|m| m["attrs"]["href"].as_str())
        .filter(|h| is_web_or_mail(h));
    if let Some(href) = href {
        let href = href
            .replace(' ', "%20")
            .replace('(', "%28")
            .replace(')', "%29");
        out = format!("[{out}]({href})");
    }
    let start = text.len() - text.trim_start().len();
    format!("{}{out}{}", &text[..start], &text[start + core.len()..])
}

fn is_web_or_mail(href: &str) -> bool {
    ["https://", "http://", "mailto:"]
        .iter()
        .any(|scheme| href.starts_with(scheme))
}

fn code(text: &str) -> String {
    match text.contains('`') {
        true => format!("`` {text} ``"),
        false => format!("`{text}`"),
    }
}

/// `text` with a backslash before what Markdown would read as formatting or HTML. An underscore inside a word is left,
/// as Markdown leaves it.
fn escaped(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let in_word = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(|c| c.is_alphanumeric())
    };
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        let special = match c {
            '*' | '`' | '\\' => true,
            '_' => !(in_word(i.checked_sub(1)) && in_word(Some(i + 1))),
            '<' => chars
                .get(i + 1)
                .is_some_and(|n| n.is_alphabetic() || matches!(n, '/' | '!' | '?')),
            _ => false,
        };
        if special {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
