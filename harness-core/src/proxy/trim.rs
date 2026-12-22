//! What the proxy cuts from a request Claude Code sends to the Messages API: the reminders of the user's email and of
//! the commit attribution, the auto-memory index and its instructions, SessionStart hook output, the lists of agent
//! types and skills, and the tools Harness's agents do not use. The same request always comes out the same, so the
//! prompt cache still matches from one turn to the next.

use serde_json::{Map, Value};

/// Tools Harness's agents do not use: sub-agents, workflows and wake-ups.
const UNUSED_TOOLS: [&str; 5] = [
    "Agent",
    "Workflow",
    "ScheduleWakeup",
    "ListAgents",
    "ReportFindings",
];

/// Lines that start a section Claude Code puts in a context block. A cut section ends at the next one.
const SECTION_STARTS: [&str; 4] = [
    "# Environment",
    "Available agent types for the Agent tool:",
    "The following skills are available",
    "SessionStart:",
];

/// Cuts `body`, a Messages API request, in place. Anything not shaped as expected is left as it is.
pub fn trim(body: &mut Value) {
    if let Some(messages) = body.get_mut("messages").and_then(Value::as_array_mut) {
        messages.iter_mut().for_each(trim_message);
    }
    if let Some(tools) = body.get_mut("tools").and_then(Value::as_array_mut) {
        tools.retain(|t| {
            !t.get("name")
                .and_then(Value::as_str)
                .is_some_and(|n| UNUSED_TOOLS.contains(&n))
        });
    }
    for block in body
        .get_mut("system")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(Value::String(text)) = block.get_mut("text") {
            *text = cut_sections(text, |l| l == "# Memory", |l| l.starts_with("# "));
        }
    }
}

/// Cuts each text in `message`. A text block left empty is dropped, its cache marker moved to the block before it; a
/// message left with no block gets one ".", which the API needs.
fn trim_message(message: &mut Value) {
    match message.get_mut("content") {
        Some(Value::String(text)) => *text = non_empty(trim_text(text)),
        Some(Value::Array(blocks)) => {
            let mut kept: Vec<Value> = Vec::with_capacity(blocks.len());
            for mut block in std::mem::take(blocks) {
                if let Some(Value::String(text)) = block.get_mut("text") {
                    *text = trim_text(text);
                    if text.trim().is_empty() {
                        move_cache_marker(&block, kept.last_mut());
                        continue;
                    }
                }
                kept.push(block);
            }
            if kept.is_empty() {
                kept.push(Value::Object(Map::from_iter([
                    ("type".into(), "text".into()),
                    ("text".into(), ".".into()),
                ])));
            }
            *blocks = kept;
        }
        _ => {}
    }
}

/// Gives `to` the cache marker of the dropped block `from`, so the request caches as far as it did.
fn move_cache_marker(from: &Value, to: Option<&mut Value>) {
    if let (Some(marker), Some(Value::Object(to))) = (from.get("cache_control"), to) {
        to.insert("cache_control".into(), marker.clone());
    }
}

fn non_empty(text: String) -> String {
    if text.trim().is_empty() {
        ".".into()
    } else {
        text
    }
}

/// `text` with the cut parts gone: all of it for a reminder of the email or attribution, else each cut section.
fn trim_text(text: &str) -> String {
    if is_dropped_reminder(text) {
        return String::new();
    }
    cut_context_lists(&cut_memory_index(text))
}

/// Whether `text` is the reminder of the user's email or of the commit attribution.
fn is_dropped_reminder(text: &str) -> bool {
    is_reminder_of(
        text,
        "As you answer the user's questions, you can use the following context:\n# userEmail\n",
    ) || is_reminder_of(text, "Attribution for git commits")
}

/// `text` without the auto-memory index, which runs up to the next file's contents or the reminder's end.
fn cut_memory_index(text: &str) -> String {
    let is_index = |l: &str| l.starts_with("Contents of ") && l.contains("(user's auto-memory");
    cut_sections(text, is_index, |l| {
        l.starts_with("Contents of ") || l.starts_with("</system-reminder>")
    })
}

/// `text` without SessionStart hook output and the lists of agent types and skills.
fn cut_context_lists(text: &str) -> String {
    let is_cut = |l: &str| {
        (l.starts_with("SessionStart:") && l.contains(" hook success:"))
            || l.starts_with("Available agent types for the Agent tool:")
            || l.starts_with("The following skills are available for use with the Skill tool:")
    };
    cut_sections(text, is_cut, |l| {
        SECTION_STARTS.iter().any(|s| l.starts_with(s))
    })
}

/// Whether `text` is one system reminder whose body starts with `opening`.
fn is_reminder_of(text: &str, opening: &str) -> bool {
    text.strip_prefix("<system-reminder>\n")
        .is_some_and(|body| body.starts_with(opening))
}

/// `text` without each section that starts at a line `is_start` matches and runs up to the next line `is_end` matches
/// (or the end). That line is kept, unless it starts a cut section itself.
fn cut_sections(
    text: &str,
    is_start: impl Fn(&str) -> bool,
    is_end: impl Fn(&str) -> bool,
) -> String {
    let mut cutting = false;
    let kept: Vec<&str> = text
        .split('\n')
        .filter(|line| {
            if cutting && is_end(line) {
                cutting = false;
            }
            if !cutting && is_start(line) {
                cutting = true;
            }
            !cutting
        })
        .collect();
    kept.join("\n")
}
