//! Which of the messages sent to a session its transcript never took in.

use super::*;

/// The messages, by their texts in `sent`, that the session with its transcript at `path` never took in since `since`
/// (Unix seconds), as indexes into `sent`. Each prompt in the transcript accounts for one message of the same text, so
/// a second message with the text of one already read still counts as unread. An image alone has an empty text.
pub fn unread_messages(path: &Path, since: f64, sent: &[&str]) -> Vec<usize> {
    find_untaken(&read_prompt_records(path, since), sent)
}

/// The messages typed into the session's terminal since `since` (Unix seconds) that waited behind its turn and that
/// it never took in, in order, from its transcript at `path`. Claude Code's task notifications are not messages.
// shortcut: a waiting message's images are not in its record, so only its text is found; save them if Claude Code ever
// records them.
pub fn unread_typed_messages(path: &Path, since: f64) -> Vec<String> {
    let records = read_prompt_records(path, since);
    let queued = |operation: &'static str| {
        records
            .iter()
            .filter(move |v| v["type"] == "queue-operation" && v["operation"] == operation)
    };
    // One taken in mid-turn is removed too, but its own record says so (`taken_texts`).
    let mut withdrawn: Vec<&str> = queued("remove")
        .filter(|v| v["reason"] != "absorbed_mid_turn")
        .filter_map(|v| v["content"].as_str())
        .collect();
    let mut typed: Vec<&str> = queued("enqueue")
        .filter_map(|v| v["content"].as_str())
        .filter(|t| !t.starts_with("<task-notification>"))
        .collect();
    typed.retain(|t| !take(&mut withdrawn, t));
    find_untaken(&records, &typed)
        .into_iter()
        .map(|i| unwrap_pastes(typed[i]))
        .collect()
}

/// The records since `since` in the transcript at `path` that queue or hold a prompt, oldest first.
fn read_prompt_records(path: &Path, since: f64) -> Vec<Value> {
    let Ok(mut file) = std::fs::File::open(path) else {
        return Vec::new();
    };
    let kinds = ["\"user\"", "\"queued_command\"", "\"queue-operation\""];
    lines_from(&mut file, 0)
        // Transcripts run to tens of megabytes, so only lines that can hold a prompt are parsed.
        .filter_map(|line| {
            std::str::from_utf8(&line)
                .ok()
                .filter(|l| kinds.iter().any(|k| l.contains(k)))
                .and_then(|l| serde_json::from_str::<Value>(l).ok())
        })
        .filter(|v| {
            v["timestamp"]
                .as_str()
                .and_then(unix_secs)
                .is_some_and(|t| t >= since)
        })
        .collect()
}

/// The indexes in `sent` of the messages no prompt in `records` accounts for.
fn find_untaken(records: &[Value], sent: &[&str]) -> Vec<usize> {
    let taken: Vec<String> = records.iter().flat_map(taken_texts).collect();
    let mut taken: Vec<&str> = taken.iter().map(String::as_str).collect();
    (0..sent.len())
        .filter(|i| !take(&mut taken, unwrap_pastes(sent[*i]).trim()))
        .collect()
}

/// Removes the first of `texts` that equals `text`; false when there is none.
fn take(texts: &mut Vec<&str>, text: &str) -> bool {
    texts
        .iter()
        .position(|t| *t == text)
        .map(|i| texts.remove(i))
        .is_some()
}

/// The texts of the messages the prompt record `v` holds: a user record when they started a turn, a queued command when
/// one was taken in mid-turn. Messages waiting together start one turn, with a text block each; an image alone has an
/// empty text. A command typed after `!` is recorded in a tag. None for a tool's result and other records.
fn taken_texts(v: &Value) -> Vec<String> {
    let content = match v["type"].as_str() {
        Some("user") if v["isSidechain"] != true => &v["message"]["content"],
        Some("attachment") if v["attachment"]["type"] == "queued_command" => {
            &v["attachment"]["prompt"]
        }
        _ => return Vec::new(),
    };
    let texts: Vec<String> = read_texts(content)
        .map(|t| unwrap_pastes(unwrap_command(&t)).trim().to_string())
        .collect();
    let image = content
        .as_array()
        .is_some_and(|blocks| blocks.iter().any(|b| b["type"] == "image"));
    if texts.is_empty() && image {
        vec![String::new()]
    } else {
        texts
    }
}

fn unwrap_command(text: &str) -> &str {
    text.strip_prefix("<bash-input>")
        .and_then(|t| t.strip_suffix("</bash-input>"))
        .unwrap_or(text)
}
