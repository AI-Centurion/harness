//! Writing user messages and control requests to an agent's inbox.

use super::*;

pub(super) fn line(input: &impl serde::Serialize) -> Result<String, String> {
    Ok(serde_json::to_string(input).map_err(|e| e.to_string())? + "\n")
}

/// Appends one message to the inbox in a single write, so `tail` never passes on half a line.
pub(super) fn write(handle: &str, input: &impl serde::Serialize) -> Result<(), String> {
    if !alive(handle) {
        return Err("This agent is no longer running.".into());
    }
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(dir(handle)?.join("inbox.jsonl"))
        .map_err(|e| e.to_string())?;
    f.write_all(line(input)?.as_bytes())
        .map_err(|e| e.to_string())
}

pub(super) fn user_message(text: &str, images: Vec<ImageBlock>) -> ClaudeInput {
    let mut blocks: Vec<ContentBlock> = images.into_iter().map(ContentBlock::Image).collect();
    if !text.is_empty() {
        blocks.push(ContentBlock::Text(TextBlock {
            text: text.into(),
            citations: vec![],
        }));
    }
    let mut input = ClaudeInput::user_message_blocks(blocks, uuid::Uuid::nil());
    // The CLI runs one session per process, so the message goes to whichever that is.
    if let ClaudeInput::User(m) = &mut input {
        m.session_id = None;
    }
    input
}

/// Sends `text` with `images` (saved image paths) as one user message, each image a base64 block.
pub fn send(handle: &str, images: &[String], text: &str) -> Result<(), String> {
    use ct_codecs::{Base64, Encoder};
    let blocks = images
        .iter()
        .map(|path| {
            let bytes = std::fs::read(path).map_err(|e| format!("Could not read {path}: {e}"))?;
            let ext = Path::new(path)
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or_default()
                .to_lowercase();
            let media = match ext.as_str() {
                "jpg" | "jpeg" => MediaType::Jpeg,
                "gif" => MediaType::Gif,
                "webp" => MediaType::Webp,
                _ => MediaType::Png,
            };
            let data = Base64::encode_to_string(bytes).map_err(|e| e.to_string())?;
            Ok(ImageBlock {
                source: ImageSource {
                    source_type: ImageSourceType::Base64,
                    media_type: media,
                    data,
                },
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    write(handle, &user_message(text, blocks))
}

/// Sends a control request with body `request` (`{"subtype": …}`); its answer comes back in the outbox.
pub fn control(handle: &str, request: Value) -> Result<(), String> {
    write(
        handle,
        &json!({ "type": "control_request", "request_id": format!("harness-{}", uuid::Uuid::new_v4()), "request": request }),
    )
}

/// Stops the turn Claude is in, as Escape does in a terminal.
pub fn interrupt(handle: &str) -> Result<(), String> {
    write(
        handle,
        &ClaudeInput::interrupt(format!("interrupt-{}", uuid::Uuid::new_v4())),
    )
}

pub fn set_model(handle: &str, model: &str) -> Result<(), String> {
    control(handle, json!({ "subtype": "set_model", "model": model }))
}

// Nothing in the app calls these two yet: they are the rest of the control requests Harness sends by hand.
#[allow(dead_code)]
pub fn set_permission_mode(handle: &str, mode: &str) -> Result<(), String> {
    control(
        handle,
        json!({ "subtype": "set_permission_mode", "mode": mode }),
    )
}

/// Stops background task `task_id` (a `task_notification`'s `task_id`).
#[allow(dead_code)]
pub fn stop_task(handle: &str, task_id: &str) -> Result<(), String> {
    control(
        handle,
        json!({ "subtype": "stop_task", "task_id": task_id }),
    )
}
