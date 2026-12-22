//! The words the found commands are shown in: the report on the command line and the proposed queue item.

use super::{CommandToMove, GithubTime};

/// How much of a command's text is shown, in characters.
const LONGEST_SHOWN: usize = 200;

/// The report on `commands`, found among `recorded` commands of the last `days` days.
pub fn report(commands: &[CommandToMove], recorded: usize, days: u32) -> String {
    let period = if days == 1 {
        "last day".to_string()
    } else {
        format!("last {days} days")
    };
    if commands.is_empty() {
        return format!("No command of the {period} should move to GitHub ({recorded} recorded).");
    }
    let entries: String = commands
        .iter()
        .map(|c| format!("\n\n{}: {}\n{}", c.repository, c.name, figures(c)))
        .collect();
    format!("Commands of the {period} to move to GitHub ({recorded} recorded):{entries}")
}

/// The queue item that proposes moving `command`.
pub fn proposal(command: &CommandToMove) -> String {
    format!(
        "Run {}'s {} on GitHub instead of this Mac\n\n\
         Harness recorded what agents' commands cost and found this one:\n{}\n\n\
         Let `harness-command run-on-github` accept it. First check that it needs no Mac, no secret, no local server and \
         no file outside the repository, and that it changes no file an agent needs back. Then run it on GitHub on a commit \
         already tested here: the results must match. Report the measured time beside the figures above.",
        command.repository,
        command.name,
        figures(command)
    )
}

fn figures(command: &CommandToMove) -> String {
    let runs = if command.runs == 1 {
        "1 run".to_string()
    } else {
        format!("{} runs", command.runs)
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
