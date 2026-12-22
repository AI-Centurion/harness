//! Which requests send an agent's first prompt, the ones the proxy records the size of and saves a copy of.

use serde_json::Value;

use super::{api_path, http::Request};

/// Whether `request` sends an agent's first prompt to the model: a Messages POST, not a token count, whose body
/// `is_first_prompt_body`.
pub(super) fn is_first_prompt(request: &Request) -> bool {
    request.method == "POST" && api_path(request) == "/v1/messages" && is_first_prompt_body(&request.body)
}

/// Whether the Messages request body `body` is an agent's first prompt: it holds a user message and no answer yet, and
/// offers a tool Claude Code runs. Claude Code can add system messages of its own to the first prompt, so the number of
/// messages does not tell. Its web searches and page reads are requests of their own in the same session, with no tool
/// or only one the API runs.
pub fn is_first_prompt_body(body: &[u8]) -> bool {
    let Ok(body) = serde_json::from_slice::<Value>(body) else { return false };
    let has_message_from = |role: &str| items(&body["messages"]).any(|m| m["role"] == role);
    has_message_from("user") && !has_message_from("assistant") && items(&body["tools"]).any(is_run_by_claude_code)
}

/// Whether Claude Code runs `tool` itself: such a tool comes with the schema of its input, one the API runs does not.
fn is_run_by_claude_code(tool: &Value) -> bool {
    tool.get("input_schema").is_some()
}

/// The items of `list`; none when it is no array.
fn items(list: &Value) -> impl Iterator<Item = &Value> {
    list.as_array().into_iter().flatten()
}
