//! A message's text in Slack's markup: its `text`, or for one from an app that left that empty, what its blocks and
//! attachments say. Buttons and images are left out.

use serde_json::Value;

use super::{api, forwarded};

/// `m`'s own text; what it forwards and the previews of its links are not part of it.
pub fn of(m: &Value) -> String {
    let text = api::text(&m["text"]);
    if !text.trim().is_empty() {
        return text;
    }
    let attachments = list(&m["attachments"]).iter().filter(|a| !forwarded::is_forwarded(a) && !is_link_preview(a)).map(attachment);
    lines(std::iter::once(blocks(&m["blocks"])).chain(attachments))
}

/// Slack's preview of a link says which link it came from, or that an app made it.
fn is_link_preview(attachment: &Value) -> bool {
    attachment["is_app_unfurl"] == true || ["from_url", "original_url"].iter().any(|field| attachment[field].is_string())
}

/// What an attachment shows; `fallback`, its one-line summary, when it has nothing else.
fn attachment(a: &Value) -> String {
    let fields = list(&a["fields"]).iter().flat_map(|f| [api::text(&f["title"]), api::text(&f["value"])]);
    let shown = lines([&a["pretext"], &a["title"], &a["text"]].into_iter().map(api::text).chain(fields).chain([blocks(&a["blocks"])]));
    if shown.is_empty() { api::text(&a["fallback"]) } else { shown }
}

fn blocks(v: &Value) -> String {
    lines(list(v).iter().map(block))
}

fn block(b: &Value) -> String {
    match b["type"].as_str() {
        Some("rich_text") => lines(list(&b["elements"]).iter().map(rich_text)),
        Some("header" | "section" | "context") => {
            let parts = std::iter::once(&b["text"]).chain(list(&b["fields"])).chain(list(&b["elements"]));
            lines(parts.map(text_object))
        }
        _ => String::new(),
    }
}

/// A `mrkdwn` object is in Slack's markup already; a `plain_text` one is escaped into it.
fn text_object(t: &Value) -> String {
    let text = api::text(&t["text"]);
    if t["type"] == "plain_text" { escape(&text) } else { text }
}

/// A section, quote or code block of a rich text block as one run of text; a list with each item on its own line.
fn rich_text(part: &Value) -> String {
    let elements = list(&part["elements"]);
    if part["type"] == "rich_text_list" {
        return lines(elements.iter().map(|item| format!("• {}", rich_text(item))));
    }
    elements.iter().map(rich_text_element).collect()
}

fn rich_text_element(e: &Value) -> String {
    let field = |name: &str| api::text(&e[name]);
    match e["type"].as_str() {
        Some("link") if field("text").is_empty() => format!("<{}>", field("url")),
        Some("link") => format!("<{}|{}>", field("url"), escape(&field("text"))),
        Some("user") => format!("<@{}>", field("user_id")),
        Some("usergroup") => format!("<!subteam^{}>", field("usergroup_id")),
        Some("channel") => format!("<#{}>", field("channel_id")),
        Some("broadcast") => format!("<!{}>", field("range")),
        Some("emoji") => format!(":{}:", field("name")),
        _ => escape(&field("text")),
    }
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

/// The parts that say something, each on its own line.
fn lines(parts: impl IntoIterator<Item = String>) -> String {
    parts.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
