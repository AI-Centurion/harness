//! Turning a transcript record into the log's entries.

use super::*;

/// A transcript record as log entries: messages to the agent (sent or queued), its own text and its tool calls.
/// A compaction gives one marker at its boundary; its summary, tool results, system reminders,
/// `is_resume_filler` answers and other records give none.
/// shortcut: relies on Claude Code's private transcript records and tool argument names.
pub(super) fn log_lines(v: &Value, results: &HashMap<&str, &Value>) -> Vec<Entry> {
    if v["subtype"] == "compact_boundary" {
        return vec![make_entry(v, v["uuid"].as_str().unwrap_or_default().to_string(), Kind::Compacted)];
    }
    if v["isCompactSummary"] == true {
        return Vec::new();
    }
    // A message typed while the agent is working is saved only as a queued_command attachment, never as a user record.
    if v["type"] == "attachment" && v["attachment"]["type"] == "queued_command" {
        return list_prompts(v, &v["attachment"]["prompt"]);
    }
    if v["type"] == "user" {
        return list_prompts(v, &v["message"]["content"]);
    }
    if v["type"] != "assistant" || is_resume_filler(v) {
        return Vec::new();
    }
    let blocks = v["message"]["content"].as_array().into_iter().flatten();
    blocks.enumerate().filter_map(|(i, b)| show_block(v, i, b, results)).collect()
}

/// The messages in `content` of user or queued_command record `v`, one entry each. Of the text Claude Code writes
/// itself (`isMeta`: skill bodies, image notes) only a pasted picture's path is kept, for the log to show the picture.
pub(super) fn list_prompts(v: &Value, content: &Value) -> Vec<Entry> {
    let typed = |text: &&str| v["isMeta"] != true || text.starts_with(PASTED_IMAGE);
    let kinds = read_texts(content).filter(typed).filter_map(message);
    kinds.enumerate().map(|(i, kind)| make_entry(v, make_key(v, i), kind)).collect()
}

/// Content block `b`, the `i`th of assistant record `v`, as an entry: its text, or its tool call with the call's
/// result from `results`. None for other blocks.
pub(super) fn show_block(v: &Value, i: usize, b: &Value, results: &HashMap<&str, &Value>) -> Option<Entry> {
    let key = make_key(v, i);
    let record = results.get(b["id"].as_str().unwrap_or_default()).copied();
    let (key, kind) = match b["type"].as_str()? {
        "text" => (key, Kind::Text { text: b["text"].as_str()?.trim().to_string() }),
        "tool_use" => show_call(v, b, record, key)?,
        _ => return None,
    };
    Some(make_entry(v, key, kind))
}

/// The key of the `i`th block of record `v`.
pub(super) fn make_key(v: &Value, i: usize) -> String {
    format!("{}:{i}", v["uuid"].as_str().unwrap_or_default())
}

/// An entry of record `v` under `key`, at the record's time.
pub(super) fn make_entry(v: &Value, key: String, kind: Kind) -> Entry {
    Entry { key, time: v["timestamp"].as_str().map(String::from), kind }
}

/// Tool call `b` of record `v`, with the user `record` holding its result, as its entry's key and kind: an
/// AskUserQuestion with its answers once answered, else the call with its argument, change and result.
pub(super) fn show_call(v: &Value, b: &Value, record: Option<&Value>, key: String) -> Option<(String, Kind)> {
    if b["name"] == "AskUserQuestion" {
        return Some((key, show_answers(b, record?)));
    }
    // Claude Code's record of what the call did, beside the result the model was given.
    let result = record.map(|r| &r["toolUseResult"]);
    let diff = diff(b, result);
    let name = b["name"].as_str()?;
    let arg = show_argument(v, name, &b["input"]);
    let result = record.map(|r| tool_output(&r["message"]["content"][0]["content"]));
    Some((key, Kind::Tool { name: name.to_string(), arg, diff, result }))
}

/// The questions of AskUserQuestion call `b`, each with its answer from the user `record` holding the call's result.
pub(super) fn show_answers(b: &Value, record: &Value) -> Kind {
    // Claude Code keeps the answers by question text; a declined or failed call has none, so show what the model was told.
    let answers = &record["toolUseResult"]["answers"];
    let told = tool_output(&record["message"]["content"][0]["content"]);
    let str = |q: &Value, k: &str| q[k].as_str().unwrap_or_default().to_string();
    let questions = b["input"]["questions"].as_array().into_iter().flatten().map(|q| Answered {
        header: str(q, "header"),
        question: str(q, "question"),
        answer: answers[q["question"].as_str().unwrap_or_default()].as_str().map_or_else(|| told.clone(), String::from),
    });
    Kind::Answered { questions: questions.collect() }
}

/// The longest argument a log line shows, but a Bash call's whole command.
const ARGUMENT_CHARS: usize = 200;

/// The argument for the log line of tool `name`'s call, from the call's `input` in record `v`: a Bash call's whole
/// command without blank lines at its ends; else the first non-blank line of its first known argument, a file inside
/// the agent's folder by its path from there, cut to `ARGUMENT_CHARS`.
pub(super) fn show_argument(v: &Value, name: &str, input: &Value) -> String {
    if let Some(command) = input["command"].as_str().filter(|_| name == "Bash") {
        return trim_blank_lines(command).to_string();
    }
    let arg = ["file_path", "command", "pattern", "to", "description", "prompt", "query", "url", "path", "skill"]
        .iter()
        .find_map(|k| input[k].as_str())
        .and_then(|a| a.lines().find(|l| !l.trim().is_empty()))
        .unwrap_or_default()
        .trim();
    let cwd = v["cwd"].as_str().unwrap_or_default();
    let arg = arg.strip_prefix(cwd).and_then(|a| a.strip_prefix('/')).filter(|_| !cwd.is_empty()).unwrap_or(arg);
    cut(arg, ARGUMENT_CHARS)
}

/// One line of tool `name`'s log argument `arg` (`show_argument`), for where a call must take one line: a Bash
/// command's `command_line` cut to `ARGUMENT_CHARS`, any other argument as it is.
pub(super) fn short_argument(name: &str, arg: &str) -> String {
    if name == "Bash" { cut(command_line(arg), ARGUMENT_CHARS) } else { arg.to_string() }
}

/// `text` without its leading blank lines and trailing white space.
fn trim_blank_lines(text: &str) -> &str {
    let text = text.trim_end();
    let blank = text.len() - text.trim_start().len();
    &text[text[..blank].rfind('\n').map_or(0, |i| i + 1)..]
}

/// `text` cut to `max` characters, with `…` where it was cut.
pub(super) fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_string(),
    }
}

/// A tool result's text (a string, or text blocks), cut to its first 12 lines and 2,000 characters.
pub(super) fn tool_output(content: &Value) -> String {
    let text = match content.as_str() {
        Some(s) => s.to_string(),
        None => content.as_array().into_iter().flatten().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n"),
    };
    let lines: Vec<&str> = text.trim_end().lines().collect();
    let mut out = lines[..lines.len().min(12)].join("\n");
    let mut cut = lines.len() > 12;
    if let Some((i, _)) = out.char_indices().nth(2000) {
        out.truncate(i);
        cut = true;
    }
    if cut {
        out.push('…');
    }
    out
}

/// The change an Edit or Write call makes: Claude Code's patch from the call's result, which has
/// line numbers and context, else (before the result lands, or on an error) the call's own
/// arguments, the old text as removed lines and the new as added.
pub(super) fn diff(call: &Value, result: Option<&Value>) -> Option<Value> {
    let input = &call["input"];
    let lines = |k: &str, sign: char| -> Vec<String> {
        input[k].as_str().unwrap_or_default().lines().map(|l| format!("{sign}{l}")).collect()
    };
    let name = call["name"].as_str()?;
    if !matches!(name, "Edit" | "Write") {
        return None;
    }
    // A Write that creates a file has an empty patch.
    if let Some(patch) = result.map(|r| &r["structuredPatch"]).filter(|p| p.as_array().is_some_and(|a| !a.is_empty())) {
        return Some(patch.clone());
    }
    Some(if name == "Edit" {
        serde_json::json!([{ "lines": ([lines("old_string", '-'), lines("new_string", '+')].concat()) }])
    } else {
        let added = lines("content", '+');
        serde_json::json!([{ "oldStart": 0, "oldLines": 0, "newStart": 1, "newLines": added.len(), "lines": added }])
    })
}
