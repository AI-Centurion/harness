//! Made-up conversations and messages, as the phone sends them (PROTOCOL.md 10.2 and 11.1).

use crate::wire::{FieldValue, Message};

pub const OWN_PARTICIPANT: &str = "p-me";
/// Microseconds since 1970 of the made-up data: 2026-01-01 12:00 UTC.
pub const START_MICROS: i64 = 1_767_268_800_000_000;

pub struct Participant {
    pub id: &'static str,
    pub number: &'static str,
    pub full_name: &'static str,
}

fn participant(person: &Participant) -> Message {
    let address = Message::new(3).int(1, 1).text(2, person.number).text(3, person.id);
    let mut entry = Message::new(15).message(1, address).text(15, person.number);
    if !person.full_name.is_empty() {
        entry = entry.text(2, person.full_name.split(' ').next().unwrap_or_default()).text(3, person.full_name);
    }
    entry
}

fn own_participant() -> Message {
    let address = Message::new(3).int(1, 1).text(2, "+15550199").text(3, OWN_PARTICIPANT);
    Message::new(15).message(1, address).boolean(6, true).message(7, Message::new(2).int(1, 1).int(2, 1))
}

/// A conversation record with the user and `others`.
pub fn conversation(id: &str, name: &str, others: &[Participant], latest: (&str, i64), unread: bool) -> Message {
    let mut participants = vec![FieldValue::Message(own_participant())];
    participants.extend(others.iter().map(|p| FieldValue::Message(participant(p))));
    Message::new(35)
        .text(1, id)
        .text(2, name)
        .int(5, latest.1)
        .boolean(6, unread)
        .boolean(10, others.len() > 1)
        .text(11, OWN_PARTICIPANT)
        .int(12, 1)
        .text(17, latest.0)
        .with(20, FieldValue::List(participants))
}

/// A text message record. `status` below 100 is the user's own.
pub fn text_message(id: &str, conversation: &str, sender: &str, text: &str, time: i64, status: i64) -> Message {
    let part = Message::new(5).text(1, format!("{id}-part")).message(2, Message::new(1).text(1, text));
    Message::new(25)
        .text(1, id)
        .message(4, Message::new(6).int(2, status))
        .int(5, time)
        .text(7, conversation)
        .text(9, sender)
        .with(10, FieldValue::List(vec![FieldValue::Message(part)]))
        .int(11, 1)
}

/// A photo message whose file is at the relay under `file_id`.
pub fn photo_message(id: &str, conversation: &str, sender: &str, file: (&str, &[u8; 32]), time: i64) -> Message {
    let (file_id, key) = file;
    let photo = Message::new(14).int(1, 1).text(2, file_id).text(4, "../holiday photo.jpg").int(5, 3).bytes(11, key.to_vec()).text(14, "image/jpeg");
    let part = Message::new(5).text(1, format!("{id}-part")).message(3, photo);
    Message::new(25)
        .text(1, id)
        .message(4, Message::new(6).int(2, 100))
        .int(5, time)
        .text(7, conversation)
        .text(9, sender)
        .with(10, FieldValue::List(vec![FieldValue::Message(part)]))
        .int(11, 2)
}
