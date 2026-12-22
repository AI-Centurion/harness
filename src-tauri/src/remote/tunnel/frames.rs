//! Messages in the tunnel, cut into frames that each fit one Noise message.
//!
//! A message is a JSON header and a body of bytes: `[header length, u32][header][body]`. It goes on a stream, a
//! number the browser picks for each request or terminal; the answer goes back on the same stream. Each frame's
//! plaintext is `[stream, u32][flags, u8][part of the message]`: `LAST` on the message's last frame, and `END` too
//! when the stream ends with it.

use std::collections::HashMap;

pub(in crate::remote) const LAST: u8 = 1;
pub(in crate::remote) const END: u8 = 2;
/// The most of a message one frame holds: under a Noise message's 65535 bytes less its tag and the frame's head.
pub(in crate::remote) const PART: usize = 60_000;
/// The largest message a browser may send: an attachment, and its header.
pub(in crate::remote) const MAX_MESSAGE: usize = crate::attachments::MAX + 64 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub(in crate::remote) struct Msg {
    pub(in crate::remote) header: serde_json::Value,
    pub(in crate::remote) body: Vec<u8>,
}

impl Msg {
    pub(in crate::remote) fn new(header: serde_json::Value, body: impl Into<Vec<u8>>) -> Self {
        Msg {
            header,
            body: body.into(),
        }
    }

    fn encode(&self) -> Vec<u8> {
        let header = self.header.to_string();
        let mut out = Vec::with_capacity(4 + header.len() + self.body.len());
        out.extend_from_slice(&(header.len() as u32).to_be_bytes());
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(&self.body);
        out
    }

    fn decode(bytes: &[u8]) -> Option<Msg> {
        let len = u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
        let header = serde_json::from_slice(bytes.get(4..4 + len)?).ok()?;
        Some(Msg {
            header,
            body: bytes[4 + len..].to_vec(),
        })
    }
}

/// The frames' plaintexts for message `msg` on `stream`; `end` closes the stream.
pub(in crate::remote) fn frames(stream: u32, msg: &Msg, end: bool) -> Vec<Vec<u8>> {
    let bytes = msg.encode();
    let parts: Vec<&[u8]> = if bytes.is_empty() {
        vec![&[]]
    } else {
        bytes.chunks(PART).collect()
    };
    let count = parts.len();
    parts
        .into_iter()
        .enumerate()
        .map(|(i, part)| {
            let flags = if i + 1 == count {
                LAST | if end { END } else { 0 }
            } else {
                0
            };
            let mut frame = Vec::with_capacity(5 + part.len());
            frame.extend_from_slice(&stream.to_be_bytes());
            frame.push(flags);
            frame.extend_from_slice(part);
            frame
        })
        .collect()
}

/// What one frame completed.
#[derive(Debug, PartialEq)]
pub(in crate::remote) enum Arrived {
    /// Part of a message: more frames to come.
    Part,
    /// A whole message on `stream`; `end` when the stream ends with it.
    Message { stream: u32, msg: Msg, end: bool },
    /// The stream ended with no message.
    End(u32),
}

/// Puts frames back together into messages, per stream.
#[derive(Default)]
pub(in crate::remote) struct Assembler {
    partial: HashMap<u32, Vec<u8>>,
}

impl Assembler {
    /// Err for a frame that cannot be read, or a message over `MAX_MESSAGE`: the tunnel closes.
    pub(in crate::remote) fn take(&mut self, frame: &[u8]) -> Result<Arrived, &'static str> {
        let stream = u32::from_be_bytes(
            frame
                .get(..4)
                .ok_or("A frame was cut short.")?
                .try_into()
                .map_err(|_| "A frame was cut short.")?,
        );
        let flags = *frame.get(4).ok_or("A frame was cut short.")?;
        let part = self.partial.entry(stream).or_default();
        if part.len() + frame.len() - 5 > MAX_MESSAGE {
            return Err("A message was too large.");
        }
        part.extend_from_slice(&frame[5..]);
        if flags & LAST == 0 {
            return Ok(Arrived::Part);
        }
        let bytes = self.partial.remove(&stream).unwrap_or_default();
        let end = flags & END != 0;
        if bytes.is_empty() && end {
            return Ok(Arrived::End(stream));
        }
        let msg = Msg::decode(&bytes).ok_or("A message could not be read.")?;
        Ok(Arrived::Message { stream, msg, end })
    }
}
