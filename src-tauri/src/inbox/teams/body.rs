//! A Teams message's HTML body as plain text, and the pictures pasted into it. Only text comes out: tags, scripts and
//! styles are dropped by Gmail's converter, and an emoji becomes the character it shows.

use super::super::gmail::html;

/// The text of a body whose content type is `content_type`.
pub fn text(content: &str, content_type: &str) -> String {
    if content_type != "html" {
        return content.trim().to_string();
    }
    html::to_text(&emoji_as_characters(content)).trim().to_string()
}

/// `<emoji id="smile" alt="😄" title="Smile"></emoji>` as `😄`.
fn emoji_as_characters(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<emoji") {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>').map(|e| start + e + 1) else { break };
        out.push_str(&attribute(&rest[start..end], "alt").unwrap_or_default());
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The ids of the pictures pasted into the body, whose `src` is a Graph address ending in `hostedContents/<id>/$value`.
pub fn hosted_contents(html: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<img") {
        let end = rest[start..].find('>').map_or(rest.len(), |e| start + e + 1);
        let src = attribute(&rest[start..end], "src").unwrap_or_default();
        if let Some(id) = src.split("/hostedContents/").nth(1).and_then(|after| after.split('/').next()) {
            if is_plain_id(id) {
                ids.push(id.to_string());
            }
        }
        rest = &rest[end..];
    }
    ids
}

/// Whether `id` can go into a Graph path as it is.
pub fn is_plain_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_=.:@".contains(c))
}

/// The value of the attribute `name` in the tag `tag`, with its entities decoded.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let start = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let value = &tag[start..start + tag[start..].find('"')?];
    Some(html::to_text(value))
}
