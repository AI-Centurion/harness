//! Which Messages request bodies are an agent's first prompt.

use super::*;

/// Whether a body with a message from each of `roles`, offering `tools`, is an agent's first prompt.
fn is_first(roles: &[&str], tools: serde_json::Value) -> bool {
    let messages: Vec<_> = roles.iter().map(|role| json!({"role": role, "content": "hi"})).collect();
    is_first_prompt_body(json!({"messages": messages, "tools": tools}).to_string().as_bytes())
}

fn bash() -> serde_json::Value {
    json!({"name": "Bash", "input_schema": {"type": "object"}})
}

fn web_search() -> serde_json::Value {
    json!({"name": "web_search", "type": "web_search_20250305"})
}

#[test]
fn a_prompt_with_no_answer_yet_is_the_first_however_many_messages_it_has() {
    assert!(is_first(&["user"], json!([bash()])));
    assert!(is_first(&["user", "system"], json!([bash()])), "Claude Code sends a SessionStart hook's output as a system message");
    assert!(is_first(&["user"], json!([web_search(), bash()])));
}

#[test]
fn a_later_turn_or_a_body_without_a_user_message_is_not_the_first() {
    assert!(!is_first(&["user", "assistant", "user"], json!([bash()])));
    assert!(!is_first(&["system"], json!([bash()])));
    assert!(!is_first(&[], json!([bash()])));
    assert!(!is_first_prompt_body(b"{}"));
    assert!(!is_first_prompt_body(b"not json"));
}

#[test]
fn a_web_search_or_page_read_is_not_an_agents_prompt() {
    assert!(!is_first(&["user"], json!([web_search()])));
    assert!(!is_first(&["user"], json!([])));
}
