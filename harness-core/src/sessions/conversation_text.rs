//! A session's conversation as plain text: what was said each way, without tool calls and their results, for an agent
//! that picks the conversation up elsewhere (src-tauri queue/conversation_move.rs).

use super::*;

/// The prompts and the agent's answers in the transcript `jsonl` (a session's `.jsonl` file), in order, each under a
/// heading naming who wrote it: the user, Harness (a prompt starting with `tmux::HORSE`) or the agent. Leaves out
/// tool calls, tool results, thinking, system reminders, other agents' lines and anything that is not JSON.
pub fn conversation_text(jsonl: &str) -> String {
    let turns: Vec<String> = jsonl
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|v| v["isSidechain"] != true && v["isCompactSummary"] != true)
        .filter_map(|v| turn(&v))
        .collect();
    turns.join("\n\n")
}

/// One transcript line as a heading and its text; None for a line with no text of its own.
fn turn(v: &Value) -> Option<String> {
    let content = &v["message"]["content"];
    let (who, text) = match v["type"].as_str()? {
        "user" => prompt(content)?,
        "assistant" => ("Agent", texts(content).join("\n\n")),
        _ => return None,
    };
    let text = text.trim();
    (!text.is_empty()).then(|| format!("## {who}\n\n{text}"))
}

/// Who wrote the prompt `content` and its text, as the log shows it (`message`).
fn prompt(content: &Value) -> Option<(&'static str, String)> {
    let raw = content
        .as_str()
        .map_or_else(|| texts(content).join("\n\n"), String::from);
    match message(&raw)? {
        Kind::Message { text, auto } => Some((if auto { "Harness" } else { "User" }, text)),
        _ => None,
    }
}

/// The text blocks of message content `content`.
fn texts(content: &Value) -> Vec<String> {
    let blocks = content.as_array().map_or(&[][..], Vec::as_slice);
    blocks
        .iter()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .map(String::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_prompts_and_answers_and_drops_tools_thinking_and_reminders() {
        let lines = [
            r#"{"type":"user","message":{"content":"Why is the build slow?"}}"#.to_string(),
            r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"hm"},{"type":"text","text":"Let me look."},{"type":"tool_use","name":"Bash","input":{}}]}}"#.into(),
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"out"}]}}"#.into(),
            r#"{"type":"user","message":{"content":"<system-reminder>x</system-reminder>"}}"#.into(),
            r#"{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"sub agent"}]}}"#.into(),
            r#"{"type":"user","isCompactSummary":true,"message":{"content":"summary"}}"#.into(),
            r#"{"type":"system","content":"x"}"#.into(),
            "not json".into(),
            format!(r#"{{"type":"user","message":{{"content":[{{"type":"text","text":"{}Check the logs"}}]}}}}"#, crate::tmux::HORSE),
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"The cache is cold."}]}}"#.into(),
        ];
        assert_eq!(
            conversation_text(&lines.join("\n")),
            "## User\n\nWhy is the build slow?\n\n## Agent\n\nLet me look.\n\n## Harness\n\nCheck the logs\n\n## Agent\n\nThe cache is cold."
        );
    }

    #[test]
    fn an_empty_transcript_has_no_text() {
        assert_eq!(conversation_text(""), "");
    }
}
