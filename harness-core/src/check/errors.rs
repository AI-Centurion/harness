//! The part of a failed check's output worth reading: its error lines with a little context.

/// Lines kept after each error line: the file and line under a cargo error, the values under a failed assertion.
const CONTEXT_AFTER: usize = 3;

/// Lines kept from the end of an output in which no line looks like an error.
const TAIL_LINES: usize = 40;

/// The most lines `error_lines` gives, so a build with hundreds of errors stays readable.
const MAX_LINES: usize = 150;

/// Whether `line` reports an error in the output of tsc, cargo, clippy, vitest or oxlint.
fn is_error(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("error")
        || line.contains("error TS")
        || line.contains("FAIL")
        || trimmed.starts_with('×')
        || line.contains("panicked")
        || (trimmed.starts_with("test ") && trimmed.ends_with("FAILED"))
}

/// The error lines of `output` (`is_error`), each with the few lines after it, a `…` line between groups that are
/// apart; the last `TAIL_LINES` lines when none matches. At most `MAX_LINES` lines.
pub fn error_lines(output: &str) -> String {
    let lines: Vec<&str> = output.lines().collect();
    let mut keep = vec![false; lines.len()];
    for (i, line) in lines.iter().enumerate() {
        if is_error(line) {
            keep[i..(i + 1 + CONTEXT_AFTER).min(lines.len())].fill(true);
        }
    }
    if !keep.contains(&true) {
        return lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    }
    let mut out: Vec<&str> = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if !keep[i] {
            continue;
        }
        if i > 0 && !keep[i - 1] && !out.is_empty() {
            out.push("…");
        }
        out.push(line);
    }
    if out.len() > MAX_LINES {
        let more = out.len() - MAX_LINES;
        out.truncate(MAX_LINES);
        return format!("{}\n… ({more} more lines)", out.join("\n"));
    }
    out.join("\n")
}
