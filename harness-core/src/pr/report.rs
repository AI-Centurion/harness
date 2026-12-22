//! The text `harness-command pr` prints, made from what `gh` and `git` gave, with no process calls of its own.

use std::time::Duration;

use serde_json::Value;

use crate::git;

/// How long `--wait` takes a pull request with no checks yet as checks still to come, as GitHub may not list them yet.
pub const CHECKS_APPEAR: Duration = Duration::from_secs(90);

/// The most lines of a failed job's log the report shows (`failing_lines`).
pub const LOG_LINES: usize = 40;

/// Everything the report shows, gathered by pr.rs.
pub struct Facts<'a> {
    pub branch: &'a str,
    /// The pull request as `gh pr view --json` gave it; None when the branch has none.
    pub pr: Option<&'a Value>,
    pub base: &'a str,
    /// `git rev-list --left-right --count origin/<base>...HEAD`'s output, or why it could not run.
    pub counts: Result<String, String>,
    /// The commit checked out here.
    pub head: &'a str,
    /// Each failed job's name with its log, or why it could not be read.
    pub logs: &'a [(String, Result<String, String>)],
    /// Whether `--wait` gave up with checks still running.
    pub timed_out: bool,
}

/// The report: one fact per line, then each failed job's log.
pub fn report(f: &Facts) -> String {
    let mut lines = vec![format!("branch {}", f.branch)];
    match f.pr {
        Some(pr) => {
            lines.push(state_line(pr));
            lines.push(merge_line(pr));
            if pr["headRefOid"].as_str().is_some_and(|h| h != f.head) {
                lines.push(
                    "HEAD is not the pull request's head: push it, or pull what was pushed".into(),
                );
            }
        }
        None => lines.push("no pull request".into()),
    }
    lines.push(match &f.counts {
        Ok(counts) => sync_line(counts, f.base),
        Err(e) => format!("ahead/behind of origin/{} unknown: {e}", f.base),
    });
    if let Some(pr) = f.pr {
        lines.extend(check_lines(rollup(pr)));
    }
    if f.timed_out {
        lines.push("checks still running when the wait ended".into());
    }
    for (name, log) in f.logs {
        lines.push(format!("--- {name} failing log ---"));
        lines.push(match log {
            Ok(log) => failing_lines(log, LOG_LINES),
            Err(e) => format!("log unavailable: {e}"),
        });
    }
    lines.join("\n")
}

/// `#12 draft`, `#12 open`, `#12 merged` or `#12 closed`.
pub fn state_line(pr: &Value) -> String {
    let state = match pr["state"].as_str().unwrap_or_default() {
        "OPEN" if pr["isDraft"] == true => "draft".to_string(),
        s => s.to_lowercase(),
    };
    format!("#{} {state}", pr["number"])
}

/// Whether GitHub can merge the pull request, and its merge state, as `gh` names them in lower case.
pub fn merge_line(pr: &Value) -> String {
    let mergeable = match pr["mergeable"].as_str().unwrap_or_default() {
        "MERGEABLE" => "mergeable".to_string(),
        "CONFLICTING" => "conflicts with its base".to_string(),
        s => format!("mergeable {}", s.to_lowercase()),
    };
    format!(
        "{mergeable}, merge state {}",
        pr["mergeStateStatus"]
            .as_str()
            .unwrap_or("unknown")
            .to_lowercase()
    )
}

/// `ahead X, behind Y of origin/<base>` from `git rev-list --left-right --count origin/<base>...HEAD`, whose left
/// count is the base's commits HEAD lacks.
pub fn sync_line(counts: &str, base: &str) -> String {
    match counts.split_whitespace().collect::<Vec<_>>()[..] {
        [behind, ahead] => format!("ahead {ahead}, behind {behind} of origin/{base}"),
        _ => format!("ahead/behind of origin/{base} unknown: {}", counts.trim()),
    }
}

/// The pull request's check runs and commit statuses.
pub fn rollup(pr: &Value) -> &[Value] {
    pr["statusCheckRollup"].as_array().map_or(&[], |v| v)
}

/// One `check <name>: <result>` line per check, or `no checks`.
pub fn check_lines(rollup: &[Value]) -> Vec<String> {
    let runs = git::runs(rollup, |_| None);
    let lines: Vec<String> = runs
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            format!(
                "check {}: {}",
                r["name"].as_str().unwrap_or("?"),
                r["result"].as_str().unwrap_or("?")
            )
        })
        .collect();
    if lines.is_empty() {
        vec!["no checks".into()]
    } else {
        lines
    }
}

/// Whether `--wait` should go on waiting: a check is running, or an open pull request has no checks yet and was first
/// read under `CHECKS_APPEAR` ago.
pub fn pending(pr: &Value, waited: Duration) -> bool {
    let runs = git::runs(rollup(pr), |_| None);
    let runs = runs.as_array().map_or(&[][..], |v| v);
    runs.iter().any(|r| r["state"] == "running")
        || (runs.is_empty() && pr["state"] == "OPEN" && waited < CHECKS_APPEAR)
}

/// Each failed GitHub Actions job: its name and the `gh run view` arguments that print its failing log lines. A
/// failed check that is not an Actions job (a commit status from another service) has no log to read and is left out.
pub fn failed_jobs(rollup: &[Value]) -> Vec<(String, Vec<String>)> {
    let runs = git::runs(rollup, |_| None);
    rollup
        .iter()
        .zip(runs.as_array().into_iter().flatten())
        .filter(|(_, r)| r["state"] == "failed")
        .filter_map(|(c, r)| {
            let job = number_after(c["detailsUrl"].as_str()?, "/job/")?;
            Some((
                r["name"].as_str().unwrap_or("?").to_string(),
                vec![
                    "run".into(),
                    "view".into(),
                    "--job".into(),
                    job,
                    "--log-failed".into(),
                ],
            ))
        })
        .collect()
}

/// The digits right after `marker` in `url`, if there are any.
fn number_after(url: &str, marker: &str) -> Option<String> {
    let digits: String = url
        .split(marker)
        .nth(1)?
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (!digits.is_empty()).then_some(digits)
}

/// The failing lines of `gh run view --log-failed`'s output, each without the job name, step name and timestamp that
/// start it and without colour codes: from the step that first reported an error (its `##[group]Run` line) to the last
/// `##[error]` line, as `gh` prints a job's whole log when it cannot tell its steps apart; at most the last `max` of
/// them, saying how many earlier lines were left out.
pub fn failing_lines(log: &str, max: usize) -> String {
    let lines: Vec<String> = log.lines().map(log_text).collect();
    let errors: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| l.starts_with("##[error]"))
        .map(|(i, _)| i)
        .collect();
    let (start, end) = match (errors.first(), errors.last()) {
        (Some(&first), Some(&last)) => (
            lines[..first]
                .iter()
                .rposition(|l| l.starts_with("##[group]Run "))
                .unwrap_or(0),
            last + 1,
        ),
        _ => (0, lines.len()),
    };
    let skipped = (end - start).saturating_sub(max);
    let tail = lines[start + skipped..end].join("\n");
    if skipped == 0 {
        tail
    } else {
        format!("({skipped} earlier lines left out)\n{tail}")
    }
}

/// A `--log-failed` line (`<job>\t<step>\t<timestamp> <text>`) as just its text, without colour codes.
fn log_text(line: &str) -> String {
    let text = line.splitn(3, '\t').nth(2).unwrap_or(line);
    let text = match text.split_once(' ') {
        Some((stamp, rest))
            if stamp.len() >= 20 && stamp.ends_with('Z') && stamp.as_bytes()[4] == b'-' =>
        {
            rest
        }
        _ => text,
    };
    strip_colour(text)
}

/// `text` without ANSI escape sequences (`ESC [ … letter`), ESC written as a byte or, as `gh` writes it in a log, `^[`.
fn strip_colour(text: &str) -> String {
    let text = text.replace("^[", "\u{1b}");
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.next() == Some('[') {
                chars.by_ref().find(char::is_ascii_alphabetic);
            }
        } else {
            out.push(c);
        }
    }
    out
}
