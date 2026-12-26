//! Whether a pull request's description holds a question for the user that is still open.

use super::*;

/// Whether `description`, a pull request's Markdown body, has a heading of any level that starts with "Question for" or
/// "Questions for" (any case) and has text under it before the next heading. Headings inside code fences do not count.
/// A worker writes its open question there and removes the section once it has dealt with the answer.
pub fn has_open_question(description: &str) -> bool {
    let mut in_question = false;
    for line in lines_outside_fences(description).into_iter().map(str::trim) {
        if let Some(title) = heading_title(line) {
            let title = title.to_lowercase();
            in_question = title.starts_with("question for") || title.starts_with("questions for");
        } else if in_question && !line.is_empty() {
            return true;
        }
    }
    false
}

/// The title of Markdown heading `line` (`#` to `######`, then a space), or None when it is no heading.
fn heading_title(line: &str) -> Option<&str> {
    let hashes = line.bytes().take_while(|&b| b == b'#').count();
    let rest = &line[hashes..];
    ((1..=6).contains(&hashes) && (rest.is_empty() || rest.starts_with(' '))).then(|| rest.trim())
}
