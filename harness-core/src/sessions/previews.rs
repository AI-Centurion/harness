//! The previews a session declared with `harness preview`.

use super::*;

/// The task id and address of each valid `harness preview <task-id> <url>` the Bash calls of assistant record `v` run.
pub(super) fn declared_previews(v: &Value) -> Vec<(String, String)> {
    if v["type"] != "assistant" {
        return Vec::new();
    }
    let blocks = v["message"]["content"].as_array().into_iter().flatten();
    let commands = blocks.filter(|b| b["type"] == "tool_use" && b["name"] == "Bash").filter_map(|b| b["input"]["command"].as_str());
    commands.flat_map(find_preview_calls).collect()
}

/// The task id and address of each valid `harness preview` call in shell `command`; the program may be `harness` or
/// `harness-command`, by name or by a quoted path.
pub(super) fn find_preview_calls(command: &str) -> Vec<(String, String)> {
    let words: Vec<&str> = command.split_whitespace().map(|w| w.trim_matches(['\'', '"'])).collect();
    let harness = |word: &str| matches!(word.rsplit('/').next(), Some("harness" | "harness-command"));
    let calls = words.windows(4).filter(|w| harness(w[0]) && w[1] == "preview");
    calls.filter(|w| check_preview(w[2], w[3]).is_ok()).map(|w| (w[2].to_string(), w[3].to_string())).collect()
}

/// Checks `harness preview`'s arguments: a task id, and an http(s) address with a host.
pub(super) fn check_preview(id: &str, url: &str) -> Result<(), String> {
    if id.is_empty() {
        return Err("The task id is empty.".into());
    }
    if !is_web_address(url) {
        return Err(format!("{url} is not an http or https address."));
    }
    Ok(())
}

/// Whether `url` is an http(s) address with a host and no whitespace.
pub(super) fn is_web_address(url: &str) -> bool {
    let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"));
    let host = rest.and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or_default();
    !host.is_empty() && !url.contains(char::is_whitespace)
}

/// `harness preview <task-id> <url>`: checks the arguments and confirms. Harness reads the call from the transcript.
pub fn preview_cli(args: &[String]) -> Result<String, String> {
    let [id, url] = args else {
        return Err(crate::usage("preview"));
    };
    check_preview(id, url)?;
    Ok(format!("Harness shows {url} on this agent's row until background task {id} ends."))
}
