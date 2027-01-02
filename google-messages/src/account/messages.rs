//! A message record from the phone (PROTOCOL.md 11.1 and 11.2), as Harness's message. One phone message is one
//! Harness message: a photo's caption is its text.

use super::addresses::{USER, conversation_address, person_address};
use super::state::KeptMessage;
use crate::exchange::{Media, Message};
use crate::files::FileReference;
use crate::files::formats::{message_kind_for_mime, mime_for_format};
use crate::files::safe_names::safe_file_name;
use crate::wire::Fields;

/// Statuses of notices in the conversation, not messages.
const NOTICES: std::ops::RangeInclusive<i64> = 200..=279;
/// Statuses of a message deleted on the phone.
pub const DELETED: [i64; 3] = [300, 23, 117];
/// Statuses of an outgoing message that failed.
const FAILED: [i64; 13] = [8, 9, 12, 13, 17, 18, 19, 21, 22, 24, 25, 26, 27];

/// What a record says, read once.
pub struct PhoneMessage {
    pub id: String,
    pub conversation_id: String,
    /// The temporary ID a send gave; empty for others.
    pub temporary_id: String,
    pub status: i64,
    pub message: Message,
    pub kept: KeptMessage,
}

pub fn status_of(record: &Fields) -> i64 {
    record.message(4).int(2)
}

pub fn is_notice(status: i64) -> bool {
    NOTICES.contains(&status)
}

pub fn is_failure(status: i64) -> bool {
    FAILED.contains(&status)
}

/// Reads `record`. `read`: whether Harness should count it as read.
pub fn read_message(record: &Fields, read: bool) -> PhoneMessage {
    let id = Some(record.text(1))
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| record.message(24).text(1));
    let conversation_id = Some(record.text(7))
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| record.message(23).text(1));
    let status = status_of(record);
    let from_me = status < 100;
    let sender = if from_me {
        USER.to_string()
    } else {
        person_address(&record.text(9))
    };
    let parts = record.messages(10);
    let text = parts
        .iter()
        .filter(|p| p.has(2))
        .map(|p| p.message(2).text(1))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let mut message = Message {
        conversation: conversation_address(&conversation_id),
        id: id.clone(),
        sender: sender.clone(),
        from_me,
        read: read || from_me,
        kind: "text".into(),
        text: text.clone(),
        sent_at: record.int(5) / 1_000_000,
        ..Message::default()
    };
    let mut file_ready = true;
    if let Some(part) = parts.iter().find(|p| p.has(3)) {
        let (media, ready) = media_of(&id, part);
        file_ready = ready;
        if ready {
            message.kind = media.kind;
            message.file_name = media.file_name;
            message.mime = media.mime;
            message.service_data = media.service_data;
        } else {
            message.text = waiting_text(&media.file_name);
        }
    }
    let kept = KeptMessage {
        conversation: conversation_id.clone(),
        harness_id: id.clone(),
        sender,
        from_me,
        status,
        text,
        file_ready,
        parts: parts.len(),
        time: record.int(5),
        deleted: DELETED.contains(&status),
    };
    PhoneMessage {
        id,
        conversation_id,
        temporary_id: record.text(12),
        status,
        message,
        kept,
    }
}

/// The photo or file in `part`, and whether it can be downloaded yet.
pub fn media_of(message_id: &str, part: &Fields) -> (Media, bool) {
    let file = part.message(3);
    let mime = Some(file.text(14))
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| mime_for_format(file.int(1)).to_string());
    let reference = FileReference::from_part(message_id, part);
    let media = Media {
        kind: message_kind_for_mime(&mime).into(),
        file_name: safe_file_name(&file.text(4)),
        mime,
        service_data: reference.to_service_data(),
    };
    (media, reference.is_ready())
}

/// Shown until the phone has uploaded the file.
pub fn waiting_text(file_name: &str) -> String {
    format!("Waiting for attachment {file_name}")
}

/// Why an outgoing message failed, for the user.
pub fn failure_reason(record: &Fields) -> String {
    let status = record.message(4);
    let reason = match status.int(2) {
        13 => "the file is too large for this conversation".to_string(),
        17 | 21 => "the recipient can no longer get chat messages".to_string(),
        9 => "this number cannot be texted from here".to_string(),
        _ if !status.text(4).is_empty() => status.text(4),
        _ => "the phone could not send it".to_string(),
    };
    format!("Not sent: {reason}")
}
