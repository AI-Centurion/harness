//! Release notes: the "What's new" items of each release.

use super::*;

/// The "What's new" items of each release after the running version up to `new`, newest first. Empty when GitHub
/// cannot be reached or no release has the section: the notes are never a reason for an update to fail.
pub(super) fn notes(app: &AppHandle, new: &str) -> Vec<Notes> {
    let (running, Some(new)) = (running(app), parse(new)) else {
        return Vec::new();
    };
    let Ok(answer) = curl(&[
        "--max-time",
        "30",
        "--header",
        "Accept: application/vnd.github+json",
        RELEASES,
    ]) else {
        return Vec::new();
    };
    let releases: Vec<serde_json::Value> = serde_json::from_slice(&answer).unwrap_or_default();
    let mut found: Vec<([u64; 3], Notes)> = releases
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let version = tag.strip_prefix('v').unwrap_or(tag);
            let v = parse(version).filter(|v| *v > running && *v <= new)?;
            let items = whats_new(r["body"].as_str()?);
            (!items.is_empty()).then(|| {
                (
                    v,
                    Notes {
                        version: version.into(),
                        items,
                        published: None,
                    },
                )
            })
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    let mut left = MAX_ITEMS;
    found
        .into_iter()
        .filter_map(|(_, mut n)| {
            n.items.truncate(left);
            left -= n.items.len();
            (!n.items.is_empty()).then_some(n)
        })
        .collect()
}

/// Every release, newest first, with its date and "What's new" items, for the About dialog. Releases before v0.4.0
/// have no such section, so their list is empty.
pub fn history() -> Result<Vec<Notes>, String> {
    let answer = curl(&[
        "--max-time",
        "30",
        "--header",
        "Accept: application/vnd.github+json",
        ALL_RELEASES,
    ])?;
    let releases: Vec<serde_json::Value> = serde_json::from_slice(&answer)
        .map_err(|e| format!("Could not read GitHub's answer: {e}"))?;
    let mut found: Vec<([u64; 3], Notes)> = releases
        .iter()
        .filter(|r| r["draft"] != true && r["prerelease"] != true)
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            let version = tag.strip_prefix('v').unwrap_or(tag);
            let items = r["body"].as_str().map(whats_new).unwrap_or_default();
            let published = r["published_at"].as_str().map(String::from);
            Some((
                parse(version)?,
                Notes {
                    version: version.into(),
                    items,
                    published,
                },
            ))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(found.into_iter().map(|(_, n)| n).collect())
}

/// The "- " items under `NOTES_HEADING` in a release's text, as plain text: a Markdown link keeps only its text and
/// release.yml's trailing " (#123)" goes. The text is anyone's who can publish a release, so it is capped and the app
/// shows it only as text.
pub(super) fn whats_new(body: &str) -> Vec<String> {
    body.lines()
        .map(str::trim_end)
        .skip_while(|l| *l != NOTES_HEADING)
        .skip(1)
        .take_while(|l| !l.starts_with('#'))
        .filter_map(|l| l.strip_prefix("- "))
        .map(|l| {
            let text = unlink(l);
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
            match text.char_indices().nth(MAX_ITEM_CHARS) {
                Some((i, _)) => format!("{}…", &text[..i]),
                None => text.to_string(),
            }
        })
        .filter(|t| !t.is_empty())
        .take(MAX_ITEMS)
        .collect()
}

/// `[text](url)` becomes `text`; anything else is left as it is.
pub(super) fn unlink(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let Some((text, tail)) = after.split_once("](") else {
            break;
        };
        let Some(close) = tail.find(')') else { break };
        if text.contains('[') {
            out.push_str(&rest[..=open]);
            rest = after;
            continue;
        }
        out.push_str(&rest[..open]);
        out.push_str(text);
        rest = &tail[close + 1..];
    }
    out.push_str(rest);
    out
}
