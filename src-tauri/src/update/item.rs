//! One "What's new" line of a release: its text, and the contributor release.yml credits for a fork's pull request.

use super::*;

/// One change in a release's "What's new".
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Item {
    text: String,
    /// The GitHub login of whoever made the change in a fork, from release.yml's " Thanks @login (…)" ending.
    #[serde(skip_serializing_if = "Option::is_none")]
    contributor: Option<String>,
}

/// What release.yml puts after a change made in a fork, before the contributor's login.
const THANKS: &str = " Thanks @";
/// GitHub's longest login.
const MAX_LOGIN: usize = 39;

/// A "What's new" line as plain text: a Markdown link keeps only its text, and release.yml's trailing " (#123)" and
/// " Thanks @login (url)" go, the login kept as the contributor. None when nothing is left.
pub(super) fn item(line: &str) -> Option<Item> {
    let (line, contributor) = credited(line);
    let text = unlink(line);
    let number = |n: &str| {
        n.strip_suffix(')')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let text = match text.rsplit_once(" (#") {
        Some((title, n)) if number(n) => title,
        _ => text.as_str(),
    };
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let text = text.trim();
    let text = match text.char_indices().nth(MAX_ITEM_CHARS) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_string(),
    };
    (!text.is_empty()).then_some(Item { text, contributor })
}

/// `line` without release.yml's credit, and the login it names when that is a GitHub login. The app makes the
/// profile link from the login itself, never from the release's text.
fn credited(line: &str) -> (&str, Option<String>) {
    let Some((rest, thanks)) = line.rsplit_once(THANKS) else {
        return (line, None);
    };
    let login = thanks.split(' ').next().unwrap_or_default();
    let valid = (1..=MAX_LOGIN).contains(&login.len())
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !login.starts_with('-');
    if valid {
        (rest, Some(login.to_string()))
    } else {
        (line, None)
    }
}

#[cfg(test)]
mod tests;
