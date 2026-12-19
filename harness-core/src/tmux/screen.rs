//! Reading what a pane shows: prompts, dialogs, choices and running commands. Terminal path.

use super::*;

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// Whether the tmux pane `pane` (`%<number>`) shows one of Claude Code's choice prompts, a question or a
/// permission prompt, where typed text and Enter would answer it. An error when the pane is gone.
/// shortcut: read from the screen: a selected choice (`❯ `, numbered or not, with no rule line below it, as the input box has) with "Esc to cancel" or "Esc to exit" in
/// the last 4 lines, or a selected numbered choice and a "Do you want to" line; a prompt Claude Code rewords is missed and the message is sent at once.
pub fn prompting(pane: &str) -> Result<bool, String> {
    screen_lines(pane).map(|l| prompting_lines(&l))
}

/// `prompting` for the screen's non-empty lines, trimmed.
pub(super) fn prompting_lines(lines: &[String]) -> bool {
    footer(lines).is_some_and(|end| {
        // The input box's `❯` line sits above a rule line; a dialog's selected choice has none below it.
        lines[..end]
            .iter()
            .rposition(|l| l.starts_with('❯'))
            .is_some_and(|at| {
                lines[at].starts_with("❯ ")
                    && !lines[at..end]
                        .iter()
                        .any(|l| l.chars().all(|c| c == '─' || c == '━'))
            })
    }) || choice(lines) && lines.iter().any(|l| l.starts_with("Do you want to"))
}

/// The index of a dialog's footer in the last 4 lines: Claude Code ends a dialog with "Esc to cancel" or "Esc to exit",
/// depending on the dialog and its version.
pub(super) fn footer(lines: &[String]) -> Option<usize> {
    let from = lines.len().saturating_sub(4);
    lines[from..]
        .iter()
        .position(|l| l.contains("Esc to cancel") || l.contains("Esc to exit"))
        .map(|i| from + i)
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// The dialog showing in `pane` (see `prompting`), as `dialog` reads it; None when there is none.
pub fn screen_dialog(pane: &str) -> Result<Option<(String, Vec<String>, usize)>, String> {
    screen_lines(pane).map(|l| dialog(&l))
}

/// The dialog `prompting_lines` finds in `lines`: its text (the lines above its choices, below the last rule line),
/// its choices' labels, without their numbers, and the selected choice's index.
/// shortcut: unnumbered choices are taken to start at the selected one, as they do until someone presses Down or Up in
/// the terminal; a choice above it is read as text then.
pub(super) fn dialog(lines: &[String]) -> Option<(String, Vec<String>, usize)> {
    if !prompting_lines(lines) {
        return None;
    }
    let end = footer(lines).unwrap_or(lines.len());
    let at = lines[..end].iter().rposition(|l| l.starts_with('❯'))?;
    let label = |l: &str| l.trim_start_matches('❯').trim_start().to_string();
    let number = |l: &str| {
        let (n, rest) = label(l)
            .split_once(". ")
            .map(|(n, r)| (n.to_string(), r.to_string()))?;
        n.parse::<u8>().ok().map(|n| (n, rest))
    };
    let (first, choices, selected) = match number(&lines[at]) {
        Some((n, _)) => {
            let first = lines[..=at]
                .iter()
                .rposition(|l| number(l).is_some_and(|(n, _)| n == 1))?;
            let choices: Vec<String> = lines[first..end]
                .iter()
                .filter_map(|l| number(l))
                .map(|(_, r)| r)
                .collect();
            (first, choices, usize::from(n).checked_sub(1)?)
        }
        None => (at, lines[at..end].iter().map(|l| label(l)).collect(), 0),
    };
    let start = lines[..first]
        .iter()
        .rposition(|l| l.chars().all(|c| "─━╭╮╰╯│ ".contains(c)))
        .map_or(0, |i| i + 1);
    Some((lines[start..first].join("\n"), choices, selected))
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// Whether the pane shows any selected numbered choice (`❯ 1.`): stricter than `prompting`, for the assistant, whose
/// terminal is hidden, so Claude Code's first-start prompts (trusting the folder, signing in) count too.
pub fn choosing(pane: &str) -> Result<bool, String> {
    screen_lines(pane).map(|l| choice(&l))
}

/// Whether the screen's lines have a selected numbered choice.
pub(super) fn choice(lines: &[String]) -> bool {
    lines.iter().any(|l| {
        l.strip_prefix('❯')
            .and_then(|r| r.trim_start().split_once('.'))
            .is_some_and(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// The shell command a Claude Code pane shows running, cut to what fits on its screen line.
pub fn running_command(pane: &str) -> Option<String> {
    running(&screen_lines(pane).ok()?)
}

/// The `⎿  $ <command>` line of the call just above the line Claude Code shows while busy (`✶ Burrowing… (6m 51s · …)`).
/// A finished call collapses to "Ran 1 shell command", so a `$` line there is running.
/// shortcut: relies on Claude Code's screen layout; finds nothing if it changes, and the log waits for the transcript.
pub(super) fn running(lines: &[String]) -> Option<String> {
    let busy = lines.iter().rposition(|l| {
        l.split_once(' ').is_some_and(|(g, rest)| {
            g.chars().count() == 1 && !g.starts_with(char::is_alphanumeric) && rest.contains("… (")
        })
    })?;
    // A long command wraps onto lines below its `⎿` line; stop at the call's own `⏺` line.
    let command = lines[..busy]
        .iter()
        .rev()
        .take(6)
        .take_while(|l| !l.starts_with('⏺'))
        .find_map(|l| l.strip_prefix('⎿'))?;
    Some(command.trim_start().strip_prefix("$ ")?.trim().to_string())
}

/// Terminal path: reads the pane's screen; a `json:` agent answers this from its outbox (agent.rs).
/// The non-empty lines of the pane's screen, trimmed.
pub fn screen_lines(pane: &str) -> Result<Vec<String>, String> {
    check_pane(pane)?;
    let out = tmux(&["capture-pane", "-p", "-t", pane])?;
    if !out.status.success() {
        return Err("The terminal has closed.".into());
    }
    let screen = String::from_utf8_lossy(&out.stdout);
    Ok(screen
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect())
}
