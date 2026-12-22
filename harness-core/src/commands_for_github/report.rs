//! The words the found commands are shown in.

use super::{CommandToMove, Evaluation, GithubTime};

/// How much of a command's text is shown, in characters.
const LONGEST_SHOWN: usize = 200;

/// The report on `evaluation`, made among `recorded` commands of the last `days` days.
pub fn report(evaluation: &Evaluation, recorded: usize, days: u32) -> String {
    let period = if days == 1 {
        "last day".to_string()
    } else {
        format!("last {days} days")
    };
    let mut text = if evaluation.commands.is_empty() {
        format!("No command of the {period} should move to GitHub ({recorded} recorded).")
    } else {
        let entries: String = evaluation
            .commands
            .iter()
            .map(|c| format!("\n\n{}: {}\n{}", c.repository, c.name, figures(c)))
            .collect();
        format!("Commands of the {period} to move to GitHub ({recorded} recorded):{entries}")
    };
    if !evaluation.not_on_github.is_empty() {
        let repositories = evaluation.not_on_github.join(", ");
        text += &format!(
            "\n\nNot judged, as `gh` could not read the repository on GitHub: {repositories}"
        );
    }
    text
}

/// Why `command` should move and what its runs took.
pub(super) fn figures(command: &CommandToMove) -> String {
    let runs = if command.runs == 1 {
        "1 run".to_string()
    } else {
        format!(
            "{} runs (median {:.0} seconds)",
            command.runs, command.median_seconds
        )
    };
    format!(
        "- Why: {}\n- Longest of {runs}: {:.0} seconds here, {}\n- That run: `{}`",
        command.reasons.join("; "),
        command.longest_seconds,
        command
            .github
            .as_ref()
            .map_or("unknown on GitHub".to_string(), github),
        shown(&command.longest_command),
    )
}

fn github(time: &GithubTime) -> String {
    let runners = if time.runners == 1 {
        "1 runner".to_string()
    } else {
        format!("{} runners", time.runners)
    };
    let source = if time.measured {
        "from its workflow runs"
    } else {
        "estimated from processor time"
    };
    format!(
        "about {:.0} on GitHub with {runners}, {source}",
        time.seconds
    )
}

/// `command` on one line, cut to `LONGEST_SHOWN`.
fn shown(command: &str) -> String {
    let line = command.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LONGEST_SHOWN {
        line
    } else {
        format!("{}…", line.chars().take(LONGEST_SHOWN).collect::<String>())
    }
}
