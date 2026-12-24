//! A session's conversation as plain text: what was said each way, without tool calls and their results, for an agent
//! that picks the conversation up elsewhere (src-tauri queue/conversation_move.rs) or reads it (cli/item_show.rs).

use super::*;

/// The prompts, the agent's answers and the questions it asked with their answers in the transcript `jsonl` (a
/// session's `.jsonl` file), in order, each under a heading naming who wrote it: the user, Harness (a prompt starting
/// with `tmux::HORSE`) or the agent. Reads the records as the log does (`log_lines`), so a message sent while the agent
/// worked is in it. Leaves out tool calls, tool results, thinking, system reminders, compaction summaries, other
/// agents' lines and anything that is not JSON.
pub fn conversation_text(jsonl: &str) -> String {
    let records: Vec<Value> = jsonl.lines().filter_map(|line| serde_json::from_str(line).ok()).filter(|v: &Value| v["isSidechain"] != true).collect();
    let results: HashMap<&str, &Value> = records.iter().filter_map(|v| Some((v["message"]["content"][0]["tool_use_id"].as_str()?, v))).collect();
    let turns: Vec<String> = records.iter().flat_map(|v| log_lines(v, &results)).filter_map(|entry| turn(&entry.kind)).collect();
    turns.join("\n\n")
}

/// One entry of the log as a heading and its text; None for one that is no message or has no text.
fn turn(kind: &Kind) -> Option<String> {
    let (who, text) = match kind {
        Kind::Task { text, auto } | Kind::Message { text, auto } => (if *auto { "Harness" } else { "User" }, text.clone()),
        Kind::Text { text } => ("Agent", text.clone()),
        Kind::Answered { questions } => ("Agent's questions", questions.iter().map(|q| format!("{}\nAnswer: {}", q.question, q.answer)).collect::<Vec<_>>().join("\n\n")),
        Kind::Tool { .. } | Kind::Interrupted | Kind::Compacted => return None,
    };
    let text = text.trim();
    (!text.is_empty()).then(|| format!("## {who}\n\n{text}"))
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
    fn keeps_a_message_sent_while_the_agent_worked_and_its_answered_questions() {
        let lines = [
            r#"{"type":"attachment","attachment":{"type":"queued_command","prompt":"Also check the cache"}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"q1","name":"AskUserQuestion","input":{"questions":[{"header":"Fix","question":"Fix it now?"}]}}]}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"q1","content":"ok"}]},"toolUseResult":{"answers":{"Fix it now?":"Yes"}}}"#,
            r#"{"type":"user","isMeta":true,"message":{"content":"Base directory for this skill"}}"#,
        ];
        assert_eq!(conversation_text(&lines.join("\n")), "## User\n\nAlso check the cache\n\n## Agent's questions\n\nFix it now?\nAnswer: Yes");
    }

    #[test]
    fn an_empty_transcript_has_no_text() {
        assert_eq!(conversation_text(""), "");
    }
}
