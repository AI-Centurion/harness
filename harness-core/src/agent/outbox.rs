//! Reading an agent's outbox into messages and permission requests.

use super::*;

/// A `can_use_tool` request Claude waits on: a permission, or an AskUserQuestion.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: String,
    pub tool: String,
    pub input: Value,
}

/// One line of the outbox: a message the crate knows, or the raw JSON of one it does not.
#[derive(Debug)]
pub enum Message {
    // Read by the tests only so far: the log reads the transcript Claude Code writes for these.
    #[cfg_attr(not(test), allow(dead_code))]
    Known(Box<ClaudeOutput>),
    Unknown(Value),
}

#[derive(Debug)]
pub struct Outbox {
    pub messages: Vec<Message>,
    /// Requests neither answered (`answered`), withdrawn nor non-blocking, oldest first.
    pub requests: Vec<Request>,
    /// Where the next read starts: at the oldest open request, so it is found again, or after the last whole line.
    pub offset: u64,
}

/// Reads `bytes`, the outbox from byte `base` on. A last line without its line break is still being written, and is
/// left for the next read.
pub fn read(bytes: &[u8], base: u64, answered: &HashSet<String>) -> Outbox {
    let mut out = Outbox {
        messages: vec![],
        requests: vec![],
        offset: base,
    };
    let mut open: Vec<(u64, Request)> = vec![];
    let mut at = 0;
    while let Some(n) = bytes[at..].iter().position(|b| *b == b'\n') {
        let start = base + at as u64;
        let text = String::from_utf8_lossy(&bytes[at..at + n]).into_owned();
        at += n + 1;
        out.offset = base + at as u64;
        if text.trim().is_empty() {
            continue;
        }
        match ClaudeOutput::parse_json(&text) {
            Ok(m) => {
                match &m {
                    ClaudeOutput::ControlRequest(ControlRequest {
                        request_id,
                        request: ControlRequestPayload::CanUseTool(r),
                    }) if r.non_blocking != Some(true) => {
                        open.push((
                            start,
                            Request {
                                id: request_id.clone(),
                                tool: r.tool_name.clone(),
                                input: r.input.clone(),
                            },
                        ));
                    }
                    ClaudeOutput::ControlCancelRequest(c) => {
                        open.retain(|(_, r)| r.id != c.request_id)
                    }
                    _ => {}
                }
                out.messages.push(Message::Known(Box::new(m)));
            }
            Err(e) => out
                .messages
                .push(Message::Unknown(e.raw_json.unwrap_or(Value::String(text)))),
        }
    }
    open.retain(|(_, r)| !answered.contains(&r.id));
    if let Some((start, _)) = open.first() {
        out.offset = *start;
    }
    out.requests = open.into_iter().map(|(_, r)| r).collect();
    out
}
