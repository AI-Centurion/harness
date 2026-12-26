//! Reading a pull request's description line by line.

/// The lines of the Markdown text `description` outside its code fences. The line that opens a fence is among
/// them; what the fence holds and the line that closes it are not.
pub(super) fn lines_outside_fences(description: &str) -> Vec<&str> {
    let mut fence: Option<&str> = None;
    let mut lines = Vec::new();
    for line in description.lines() {
        let trimmed = line.trim();
        if let Some(marker) = fence {
            if trimmed.starts_with(marker) {
                fence = None;
            }
            continue;
        }
        fence = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        lines.push(line);
    }
    lines
}
