//! The `claude` command line a conversation or agent runs.

use super::*;

/// What an agent started again after its process ended mid-turn is told first.
pub(super) const CUT_OFF: &str = "Your last turn was cut off: Harness stopped while you were working, and has started you again. Check what you had done before it stopped, then go on.";

/// What an agent whose turn `open_in_terminal` cut off is told first.
pub(super) const MOVED_TO_TERMINAL: &str = "Your last turn was cut off because you were moved to a terminal. Check what you had done, including any command that was running, then go on.";

/// What an agent whose turn `back_to_json` cut off is told first.
pub(super) const MOVED_FROM_TERMINAL: &str = "Your last turn was cut off because you were moved out of the terminal. Check what you had done, including any command that was running, then go on.";

/// `command`, a `claude` command line, with `message` as its first message. The `--` ends its options: `--add-dir`, often
/// the last, takes every word up to the next option.
pub(super) fn add_first_message(command: &str, message: &str) -> String {
    format!("{command} -- {}", tmux::shell_quote(message))
}

/// The `claude` command a worker or a conversation starts with, before its first message: its session, the agents
/// file, the usage settings, the Harness tools for a conversation (`tools`), its rules, its persona (if it still exists;
/// for a conversation, `conversation_persona`, so one saved as `researcher` or `actor` resumes as chat), its model
/// and auto mode.
pub(super) fn claude_command(
    app: &AppHandle,
    session_id: &str,
    rules: &Path,
    persona: Option<&str>,
    model: Option<&str>,
    tools: bool,
) -> Result<String, String> {
    let db = app.state::<Db>();
    let data = data_dir(app)?;
    let q = |p: &std::path::Path| tmux::shell_quote(&p.to_string_lossy());
    let home_dir = home(app)?;
    // Read access to attached images, and the issue reporter's copy of Harness's source, through a rule, not
    // `--add-dir`, which asks to trust the folder in every new session. An absolute path in a rule starts with `//`. The build caches a tree's `target` links to are a working directory,
    // so a command naming a path under `target` passes Claude Code's path check, which follows the link and which auto
    // mode cannot approve; tmux trust.rs `trust_worktrees` marks them trusted.
    let mut settings: serde_json::Value =
        serde_json::from_str(&crate::usage::settings(&data.join("usage"))?)
            .map_err(|e| e.to_string())?;
    let mut readable = vec![data.join("attachments")];
    let persona = if tools {
        Some(conversation_persona(persona))
    } else {
        persona
    };
    // The issue reporter reads Harness's own source, which start_issue_report keeps a copy of.
    if persona == Some(personas::ISSUE_REPORTER) {
        readable.push(super::harness_source(&data));
    }
    settings["permissions"] = serde_json::json!({
        "allow": readable.iter().map(|p| format!("Read(/{}/**)", p.to_string_lossy())).collect::<Vec<_>>(),
        "additionalDirectories": [crate::git::caches_root(&home_dir).to_string_lossy()],
    });
    // The user's plugins this persona may not load are off (plugins.rs); with no persona, all of them. So are the user's
    // skills named as the harness plugin's, which `--plugin-dir` loads.
    let runs_as = persona.unwrap_or_default();
    let mut plugins = with_db(&db, |c| crate::plugins::settings_for(c, &home_dir, runs_as))?;
    settings["enabledPlugins"] = plugins["enabledPlugins"].take();
    settings["skillOverrides"] = plugins["skillOverrides"].take();
    // The tools' flags come before another option: `--mcp-config` and `--allowedTools` take every word up to the next one.
    let mut command = format!(
        "exec claude --session-id {session_id} --permission-mode auto --agents \"$(cat {})\" --settings {} --plugin-dir {}{} --append-system-prompt-file {}",
        q(&data.join(crate::commands::settings::AGENTS_FILE)),
        tmux::shell_quote(&settings.to_string()),
        q(&crate::plugin_dir(app)),
        if tools { crate::tools::flags(app)? } else { String::new() },
        q(rules),
    );
    if let Some(p) = persona.filter(|p| {
        !p.is_empty()
            && with_db(&db, personas::load).is_ok_and(|s| s.personas.iter().any(|x| x.name == *p))
    }) {
        command += &format!(" --agent {}", tmux::shell_quote(p));
    }
    if let Some(m) = model {
        command += &format!(" --model {m}");
    }
    Ok(command)
}

/// The rules a conversation gets after the Settings rules, the project's and the secrets rules: how to talk, and how
/// to propose a queue item (`harness queue add`, main.rs `queue_add`), and on Fable how to add a cleanup item without
/// the user (`harness queue cleanup`, main.rs `queue_cleanup`), and how to have conversation `id` woken on a schedule
/// (`harness message`, main.rs `message_cli`). With `tools`, how to operate Harness for project `project` through the
/// Harness tools (tools.rs).
pub(super) fn conversation_rules(id: i64, fable: bool, tools: bool, project: &str) -> String {
    let mut rules = prompts::fill(
        prompts::text(include_str!("../../../prompts/conversation.md")),
        &[("exe", &prompts::exe()), ("id", &id.to_string())],
    );
    if tools {
        rules += "\n\n";
        rules += &prompts::fill(
            prompts::text(include_str!("../../../prompts/conversation-harness.md")),
            &[("project", project)],
        );
    }
    if fable {
        rules += "\n\n";
        rules += prompts::text(include_str!("../../../prompts/conversation-cleanup.md"));
    }
    rules
}
