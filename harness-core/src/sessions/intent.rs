//! A one-line phrase for what a session is doing now.

use super::*;

/// The newest tool call in a transcript, as its name and argument cut to `max` characters; the queue's triager step.
pub fn last_tool(path: &Path, max: usize) -> Option<String> {
    let lines = read_tail(path)?;
    let call = lines.iter().rev().find_map(|v| {
        log_lines(v, &HashMap::new())
            .into_iter()
            .rev()
            .find_map(|e| match e.kind {
                Kind::Tool { name, arg, .. } => Some(format!("{name} {arg}").trim().to_string()),
                _ => None,
            })
    })?;
    Some(match call.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &call[..i]),
        None => call,
    })
}

/// What a queue worker or conversation is doing now, for the grey line under its name: its newest tool call, by the
/// call's `description` (Bash and Agent calls may carry a short "Rebase the branch"), else a phrase from the tool and its
/// argument (`call_phrase`), cut to `max` characters. None before its first tool call, or with no transcript yet.
/// Claude Code writes request records and attachments between calls, so the call may lie before the usual tail.
pub fn last_intent(path: &Path, max: usize) -> Option<String> {
    intent_of(
        &read_back(path, |lines| intent_of(lines, max).is_some())?,
        max,
    )
}

pub(super) fn intent_of(lines: &[Value], max: usize) -> Option<String> {
    let call = lines
        .iter()
        .rev()
        .filter(|v| v["type"] == "assistant" && v["isSidechain"] != true)
        .flat_map(|v| {
            v["message"]["content"]
                .as_array()
                .into_iter()
                .flatten()
                .rev()
        })
        .find(|b| b["type"] == "tool_use")?;
    let input = &call["input"];
    let text = match input["description"]
        .as_str()
        .map(str::trim)
        .filter(|t| !t.is_empty())
    {
        Some(d) => d.to_string(),
        None => call_phrase(call["name"].as_str().unwrap_or_default(), input),
    };
    Some(match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text,
    })
}

/// What a tool call with no `description` does, in a few words: "Reading diff.tsx", "Running /deklonk".
pub(super) fn call_phrase(name: &str, input: &Value) -> String {
    if let Some((_, phrase)) = FIXED_PHRASES.iter().find(|(tool, _)| *tool == name) {
        return phrase.to_string();
    }
    let Some(phrase) = ARGUMENT_PHRASES.iter().find(|p| p.tools.contains(&name)) else {
        return format!(
            "Using {}",
            name.rsplit("__").next().unwrap_or(name).replace('_', " ")
        );
    };
    let what = (phrase.show)(
        input[phrase.key]
            .as_str()
            .map(str::trim)
            .unwrap_or_default(),
    );
    if what.is_empty() {
        phrase.otherwise.to_string()
    } else {
        format!("{} {what}", phrase.verb)
    }
}

/// The phrases of tools whose argument `call_phrase` does not show.
pub(super) const FIXED_PHRASES: [(&str, &str); 4] = [
    ("Agent", "Starting an agent"),
    ("Task", "Starting an agent"),
    ("AskUserQuestion", "Asking a question"),
    ("TodoWrite", "Updating its to-do list"),
];

/// How `call_phrase` words a call to one of `tools`: `verb` and what `show` makes of its `key` argument, or
/// `otherwise` when that is empty.
pub(super) struct ArgumentPhrase {
    tools: &'static [&'static str],
    key: &'static str,
    show: fn(&str) -> String,
    verb: &'static str,
    otherwise: &'static str,
}

pub(super) const ARGUMENT_PHRASES: [ArgumentPhrase; 10] = [
    ArgumentPhrase {
        tools: &["Bash"],
        key: "command",
        show: program,
        verb: "Running",
        otherwise: "Running a command",
    },
    ArgumentPhrase {
        tools: &["Read"],
        key: "file_path",
        show: name_file,
        verb: "Reading",
        otherwise: "Reading a file",
    },
    ArgumentPhrase {
        tools: &["Edit", "MultiEdit"],
        key: "file_path",
        show: name_file,
        verb: "Editing",
        otherwise: "Editing a file",
    },
    ArgumentPhrase {
        tools: &["NotebookEdit"],
        key: "notebook_path",
        show: name_file,
        verb: "Editing",
        otherwise: "Editing a notebook",
    },
    ArgumentPhrase {
        tools: &["Write"],
        key: "file_path",
        show: name_file,
        verb: "Writing",
        otherwise: "Writing a file",
    },
    ArgumentPhrase {
        tools: &["Grep"],
        key: "pattern",
        show: str::to_string,
        verb: "Searching for",
        otherwise: "Searching the code",
    },
    ArgumentPhrase {
        tools: &["Glob"],
        key: "pattern",
        show: str::to_string,
        verb: "Finding",
        otherwise: "Finding files",
    },
    ArgumentPhrase {
        tools: &["Skill"],
        key: "skill",
        show: name_skill,
        verb: "Running",
        otherwise: "Running a skill",
    },
    ArgumentPhrase {
        tools: &["WebSearch"],
        key: "query",
        show: str::to_string,
        verb: "Searching the web for",
        otherwise: "Searching the web",
    },
    ArgumentPhrase {
        tools: &["WebFetch"],
        key: "url",
        show: name_host,
        verb: "Reading",
        otherwise: "Reading a web page",
    },
];

/// The file name at the end of `path`; empty when it has none.
pub(super) fn name_file(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or_default()
        .to_string()
}

/// A skill as its slash command, `/deklonk`; empty for an empty name.
pub(super) fn name_skill(skill: &str) -> String {
    Some(skill.trim_start_matches('/'))
        .filter(|s| !s.is_empty())
        .map(|s| format!("/{s}"))
        .unwrap_or_default()
}

/// The host of `url`; empty when it has none.
pub(super) fn name_host(url: &str) -> String {
    url.split('/').nth(2).unwrap_or_default().to_string()
}

/// A shell command's program and subcommand ("cargo test", "git rebase"), from the first part of its first line that
/// is not a `cd`, past any `NAME=value` settings; empty for an empty command.
pub(super) fn program(command: &str) -> String {
    let line = command
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    let part = line
        .split(['&', ';', '|'])
        .map(str::trim)
        .find(|p| !p.is_empty() && p.split_whitespace().next() != Some("cd"))
        .unwrap_or_default();
    let setting = |w: &&str| {
        w.split_once('=').is_some_and(|(k, _)| {
            !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
    };
    let mut words = part
        .split_whitespace()
        .skip_while(setting)
        .map(|w| w.trim_matches(['\'', '"']));
    let Some(first) = words.next() else {
        return String::new();
    };
    let first = first.rsplit('/').next().unwrap_or(first);
    match words.next().filter(|w| {
        w.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && w.chars().all(|c| c.is_ascii_lowercase() || c == '-')
    }) {
        Some(sub) => format!("{first} {sub}"),
        None => first.to_string(),
    }
}
