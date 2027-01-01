//! The help of `harness-command` in the prompt of each agent that can run it.

use super::*;

const COMMANDS: &str = prompts::text(include_str!("../../../prompts/commands.md"));

/// The section for an agent on this Mac: what `harness-command --help` prints.
pub(super) fn command_help() -> String {
    section(&harness_core::help(false))
}

/// The section for a worker on a GitHub runner: what the runner's own `harness-command --help` prints
/// (github-runner/bin/harness-command).
pub(super) fn command_help_on_github() -> String {
    section(include_str!("../../../github-runner/help.txt"))
}

/// The section for a conversation that runs as `persona`: empty when the persona's tools leave out Bash, as the issue
/// reporter's do.
pub(super) fn conversation_command_help(conn: &rusqlite::Connection, persona: Option<&str>) -> Result<String, String> {
    let personas = personas::load(conn)?.personas;
    let tools = personas.iter().find(|p| Some(p.name.as_str()) == persona).map(personas::Persona::tool_flag).unwrap_or_default();
    let has_bash = tools.is_empty() || tools.split(',').any(|t| t == "Bash");
    Ok(if has_bash { command_help() } else { String::new() })
}

fn section(help: &str) -> String {
    prompts::fill(COMMANDS, &[("help", help.trim_end())])
}
