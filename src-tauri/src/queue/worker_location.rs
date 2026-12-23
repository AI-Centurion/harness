//! Where an item's worker runs, read from the `Worker location: …` line of its text.

/// The start of that line, and the header of the question that asks for it.
pub(super) const WORKER_LOCATION: &str = "Worker location";

/// Whether item text `text` sends its worker to GitHub: its last `Worker location: …` line says GitHub. Markdown
/// around it does not count.
pub(super) fn runs_on_github(text: &str) -> bool {
    location_line(text).is_some_and(|value| value.starts_with("github"))
}

fn location_line(text: &str) -> Option<String> {
    let bare = |s: &str| s.trim_matches(|c: char| c.is_whitespace() || "*_-.".contains(c)).to_ascii_lowercase();
    text.lines().rev().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (bare(key) == WORKER_LOCATION.to_ascii_lowercase()).then(|| bare(value))
    })
}
