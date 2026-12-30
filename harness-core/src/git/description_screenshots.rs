//! Whether a pull request's description shows the change on screen: it needs a picture, or a reason in a fixed form
//! (prompts/messages/screenshots-missing.md tells workers each).

use super::*;

/// The line that says there is nothing to picture.
const NOTHING_CHANGED: &str = "no screenshots: nothing on screen changed";
/// The line that says taking the pictures failed; `COMMAND` and `ERROR` lines must come with it.
const ATTEMPT_FAILED: &str = "no screenshots: the attempt failed";
const COMMAND: &str = "command:";
const ERROR: &str = "error:";

/// Whether `description` holds a picture, or says why it has none: nothing on screen changed, or an attempt failed, with
/// its command and its error. Code blocks and comments do not count.
pub(super) fn shows_or_explains(description: &str) -> bool {
    let text = visible_text(description);
    has_picture(&text) || has_reason(&text)
}

/// `description` without its code blocks, fenced or indented, and its HTML comments.
fn visible_text(description: &str) -> String {
    let mut text = without_indented_code(&lines_outside_fences(description));
    while let Some(start) = text.find("<!--") {
        // GitHub hides everything after a comment that is not closed.
        let end = text[start..].find("-->").map_or(text.len(), |e| start + e + 3);
        text.replace_range(start..end, "");
    }
    text
}

/// `lines` without the code blocks made by indenting: four spaces or a tab after an empty line. Under a list item that is
/// the item's own text.
fn without_indented_code(lines: &[&str]) -> String {
    let (mut in_list, mut may_start) = (false, true);
    let mut kept = String::new();
    for line in lines {
        let indented = is_indented(line);
        let empty = line.trim().is_empty();
        if indented && !empty && !in_list && may_start {
            continue;
        }
        if !empty && !indented {
            in_list = starts_list_item(line);
        }
        may_start = empty;
        kept.push_str(line);
        kept.push('\n');
    }
    kept
}

/// Whether `line` starts with four spaces or a tab.
fn is_indented(line: &str) -> bool {
    line.starts_with("    ") || line.starts_with('\t')
}

/// Whether `line` starts an item of a list: a bullet (`-`, `*`, `+`) or a number and a dot, then a space.
fn starts_list_item(line: &str) -> bool {
    let start = line.trim_start();
    ["- ", "* ", "+ "].iter().any(|m| start.starts_with(m)) || start.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with(". ")
}

/// Whether `text` has a line with a reason for having no picture, in the form prompts/messages/screenshots-missing.md gives.
fn has_reason(text: &str) -> bool {
    let lines: Vec<String> = text.lines().map(|l| l.trim().trim_start_matches(['-', '*', ' ']).replace("**", "").to_lowercase()).collect();
    let says = |start: &str| lines.iter().any(|l| l.starts_with(start));
    let gives = |label: &str| lines.iter().any(|l| l.strip_prefix(label).is_some_and(|rest| rest.chars().any(char::is_alphanumeric)));
    says(NOTHING_CHANGED) || says(ATTEMPT_FAILED) && gives(COMMAND) && gives(ERROR)
}

/// Whether `text` shows a picture that is no badge: Markdown's `![…](address)` or an `<img>` tag. Code in backticks
/// shows none.
fn has_picture(text: &str) -> bool {
    text.lines().map(without_inline_code).any(|line| markdown_images(&line).chain(img_tags(&line)).any(|address| is_picture(&address)))
}

/// `line` without what is between backticks.
fn without_inline_code(line: &str) -> String {
    line.split('`').step_by(2).collect()
}

/// The address of each `![…](address)` in `line`.
fn markdown_images(line: &str) -> impl Iterator<Item = String> + '_ {
    line.split("![").skip(1).filter_map(|rest| {
        let (_, after) = rest.split_once("](")?;
        let address = after.split([')', ' ']).next()?;
        Some(address.trim_matches(['<', '>']).to_string())
    })
}

/// The `src` of each `<img>` tag in `line`.
fn img_tags(line: &str) -> impl Iterator<Item = String> + '_ {
    let lower = line.to_ascii_lowercase();
    let starts: Vec<usize> = lower.match_indices("<img ").map(|(at, _)| at).collect();
    starts.into_iter().filter_map(move |at| {
        let tag = line[at..].split('>').next()?;
        let source = lower[at..at + tag.len()].find(" src=")? + 5;
        let value = &tag[source..];
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''));
        let address = quote.map_or_else(|| value.split_whitespace().next(), |q| value[1..].split(q).next())?;
        Some(address.to_string())
    })
}

/// Whether `address` can be a screenshot: on the web, and not a badge, which is an SVG or comes from a badge service.
fn is_picture(address: &str) -> bool {
    let address = address.to_ascii_lowercase();
    let Some(rest) = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://")) else { return false };
    let mut parts = rest.split(['?', '#']).next().unwrap_or_default().split('/');
    let host = parts.next().unwrap_or_default();
    let is_badge_host = ["shields.io", "badgen.net", "badge.fury.io"].iter().any(|b| host == *b || host.ends_with(&format!(".{b}")));
    let path: Vec<&str> = parts.filter(|p| !p.is_empty()).collect();
    let is_badge = path.last().is_none_or(|name| name.ends_with(".svg")) || path.iter().any(|p| matches!(*p, "badge" | "badges"));
    !is_badge_host && !is_badge
}
