//! Where each line of a request after trimming came from: one of the agent's sources (prompt_sources.rs), or Claude
//! Code's own text. Trimming cuts whole sections and may change a line where they meet, so a line is matched by its
//! words, and a short run of lines that match nothing between two parts of the same source counts as that source's.

use std::collections::HashMap;

use super::SourceText;

/// The label of text that comes from none of the agent's sources.
pub const CLAUDE_CODES_OWN: &str = "Claude Code's own";

/// The most lines in a row that match no source and still count as the source on both sides of them.
const MOST_UNMATCHED: usize = 3;

/// The label of each of `lines`: the name of the source it came from, else `CLAUDE_CODES_OWN`. A line found in
/// several sources takes the one the line before it came from, when that is among them, else the first.
pub(super) fn source_labels(lines: &[&str], sources: &[SourceText]) -> Vec<String> {
    let mut found: HashMap<String, Vec<usize>> = HashMap::new();
    for (n, source) in sources.iter().enumerate() {
        for key in source.text.lines().map(words).filter(|k| !k.is_empty()) {
            let at = found.entry(key).or_default();
            if at.last() != Some(&n) {
                at.push(n);
            }
        }
    }
    let mut matched: Vec<Option<usize>> = Vec::with_capacity(lines.len());
    let mut previous = None;
    for line in lines {
        let pick = found.get(&words(line)).map(|at| previous.filter(|p| at.contains(p)).unwrap_or(at[0]));
        previous = pick.or(previous);
        matched.push(pick);
    }
    fill_gaps(&mut matched, lines);
    // A blank line left over ends the part before it, so it starts no part of its own.
    for n in 1..matched.len() {
        if matched[n].is_none() && lines[n].trim().is_empty() {
            matched[n] = matched[n - 1];
        }
    }
    matched.iter().map(|m| m.map_or(CLAUDE_CODES_OWN.to_string(), |n| sources[n].name.clone())).collect()
}

/// Gives each run of unmatched lines between two lines of the same source that source, when the run is blank lines
/// and at most `MOST_UNMATCHED` others.
fn fill_gaps(matched: &mut [Option<usize>], lines: &[&str]) {
    let mut n = 0;
    while n < matched.len() {
        if matched[n].is_some() {
            n += 1;
            continue;
        }
        let end = (n..matched.len()).find(|&i| matched[i].is_some()).unwrap_or(matched.len());
        let before = n.checked_sub(1).and_then(|i| matched[i]);
        let after = matched.get(end).copied().flatten();
        let unmatched = lines[n..end].iter().filter(|l| !l.trim().is_empty()).count();
        if before.is_some() && before == after && unmatched <= MOST_UNMATCHED {
            matched[n..end].iter_mut().for_each(|m| *m = before);
        }
        n = end;
    }
}

/// `line`'s words, one space between each: the same however its spaces and line ending differ.
fn words(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}
