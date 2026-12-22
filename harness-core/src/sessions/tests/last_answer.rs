use super::*;

#[test]
fn the_last_answer_is_the_newest_main_text_past_tool_calls_and_side_chains() {
    let dir = fresh_dir("last-answer");
    let path = dir.join("s.jsonl");
    assert_eq!(last_answer(&path), None);
    let answer = |content: Value, side: bool| serde_json::json!({"type": "assistant", "isSidechain": side, "message": {"content": content}});
    write_jsonl(
        &path,
        &[
            answer(
                serde_json::json!([{"type": "text", "text": "Looking."}, {"type": "tool_use", "name": "Bash"}]),
                false,
            ),
            answer(
                serde_json::json!([{"type": "text", "text": "NEEDS ATTENTION\n\n1. Disk full"}]),
                false,
            ),
            answer(
                serde_json::json!([{"type": "text", "text": "a subagent's note"}]),
                true,
            ),
            serde_json::json!({"type": "user", "message": {"content": "thanks"}}),
            answer(
                serde_json::json!([{"type": "tool_use", "name": "Read"}]),
                false,
            ),
        ],
    );
    let got = last_answer(&path);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(got.as_deref(), Some("NEEDS ATTENTION\n\n1. Disk full"));
}
