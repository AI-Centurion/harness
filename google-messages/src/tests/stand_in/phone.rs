//! The made-up phone behind the stand-in relay: it pairs, and answers requests from made-up data.

use p256::SecretKey;
use p256::elliptic_curve::sec1::ToEncodedPoint;

use super::records::OWN_PARTICIPANT;
use crate::crypto::pairing_keys::{agree, request_keys};
use crate::crypto::{RequestKeys, payload};
use crate::wire::{FieldValue, Fields, Message};

/// The phone's pairing key of PROTOCOL.md example 1.
const PHONE_PRIVATE: [u8; 32] = [
    0x12, 0xc7, 0x7d, 0xc4, 0xa8, 0xdc, 0x1c, 0x78, 0xfd, 0x50, 0x19, 0xd8, 0xc5, 0x3e, 0x0e, 0xba,
    0xaf, 0xf5, 0xc5, 0xd0, 0xa0, 0xea, 0xb8, 0xf5, 0x03, 0x07, 0x2e, 0xee, 0xdf, 0x3b, 0x2f, 0xc3,
];

/// What the phone does with a text sent from Harness.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SendBehaviour {
    /// Accepts it and at once sends its record, status "sent".
    Confirm,
    /// Accepts it and sends no record; the test sends one later.
    ConfirmNothing,
}

/// One item for the live connection: the phone's answer to `request_id`, or an update when that is the take-over ID.
pub struct Reply {
    pub request_id: String,
    pub action: i64,
    pub unencrypted: Vec<u8>,
    pub encrypted: Option<Vec<u8>>,
}

pub struct Phone {
    /// Set once the pairing is confirmed.
    pub keys: Option<RequestKeys>,
    /// The take-over request's ID: updates answer it.
    pub running_id: String,
    pub online: bool,
    pub answers_opening: bool,
    /// Whether the user ever taps an emoji.
    pub answers_closing: bool,
    /// The error code the phone gives when the user refuses the emoji.
    pub refusal: Option<i64>,
    pub send_behaviour: SendBehaviour,
    pub conversations: Vec<Message>,
    /// Message records, newest first.
    pub messages: Vec<Message>,
    /// Every request's action, in order.
    pub actions: Vec<i64>,
    /// Bodies of send requests.
    pub sent: Vec<Fields>,
    /// (conversation ID, message ID) of each mark-read request.
    pub marked_read: Vec<(String, String)>,
    opening: Vec<u8>,
    phone_message: Vec<u8>,
    next_message: u32,
}

impl Phone {
    pub fn new() -> Phone {
        Phone {
            keys: None,
            running_id: String::new(),
            online: true,
            answers_opening: true,
            answers_closing: true,
            refusal: None,
            send_behaviour: SendBehaviour::Confirm,
            conversations: Vec::new(),
            messages: Vec::new(),
            actions: Vec::new(),
            sent: Vec::new(),
            marked_read: Vec::new(),
            opening: Vec::new(),
            phone_message: Vec::new(),
            next_message: 0,
        }
    }

    /// Answers one request from the relay's `SendMessage`.
    pub fn receive(&mut self, inner: &Fields) -> Vec<Reply> {
        let (request_id, action) = (inner.text(1), inner.int(2));
        self.actions.push(action);
        if !self.online {
            return Vec::new();
        }
        match action {
            44 => self.answer_opening(&request_id, &Fields::parse(&inner.bytes(3)).unwrap()),
            45 => self.answer_closing(&request_id, &Fields::parse(&inner.bytes(3)).unwrap()),
            46 | 47 => Vec::new(),
            _ => {
                let Some(keys) = self.keys.clone() else {
                    return Vec::new();
                };
                let body = if inner.has(5) {
                    Fields::parse(&payload::decrypt(&keys, &inner.bytes(5)).unwrap()).unwrap()
                } else {
                    Fields::default()
                };
                self.answer(&request_id, action, &body)
            }
        }
    }

    fn answer_opening(&mut self, request_id: &str, container: &Fields) -> Vec<Reply> {
        if !self.answers_opening {
            return Vec::new();
        }
        self.opening = container.bytes(4);
        let key = SecretKey::from_slice(&PHONE_PRIVATE).unwrap();
        let point = key.public_key().to_encoded_point(false);
        let coordinate = |c: &[u8]| [&[0u8][..], c].concat();
        let description = Message::new(2).int(1, 1).message(
            2,
            Message::new(2)
                .bytes(1, coordinate(point.x().unwrap()))
                .bytes(2, coordinate(point.y().unwrap())),
        );
        let body = Message::new(4)
            .int(1, 1)
            .bytes(2, vec![0x30; 32])
            .int(3, 100)
            .message(4, description);
        self.phone_message = Message::new(2)
            .int(1, 3)
            .bytes(2, body.to_binary())
            .to_binary();
        let answer = Message::new(7)
            .bytes(5, self.phone_message.clone())
            .int(6, 1)
            .int(7, 1);
        vec![Reply {
            request_id: request_id.into(),
            action: 44,
            unencrypted: answer.to_binary(),
            encrypted: None,
        }]
    }

    fn answer_closing(&mut self, request_id: &str, container: &Fields) -> Vec<Reply> {
        if !self.answers_closing {
            return Vec::new();
        }
        let answer = match self.refusal {
            Some(code) => Message::new(7).int(1, 1).int(2, code),
            None => {
                let closing = Fields::parse(&container.bytes(4)).unwrap();
                let key = Fields::parse(&closing.bytes(2))
                    .unwrap()
                    .message(1)
                    .message(2);
                let point = [&[4u8][..], &key.bytes(1)[1..], &key.bytes(2)[1..]].concat();
                let browser_key = p256::PublicKey::from_sec1_bytes(&point).unwrap();
                let own = SecretKey::from_slice(&PHONE_PRIVATE).unwrap();
                let agreed = agree(&own, &browser_key, &self.opening, &self.phone_message);
                self.keys = Some(request_keys(&agreed.next_step, 1).unwrap());
                Message::new(7)
            }
        };
        vec![Reply {
            request_id: request_id.into(),
            action: 45,
            unencrypted: answer.to_binary(),
            encrypted: None,
        }]
    }

    fn answer(&mut self, request_id: &str, action: i64, body: &Fields) -> Vec<Reply> {
        let reply = |body: Message| Reply {
            request_id: request_id.into(),
            action,
            unencrypted: Vec::new(),
            encrypted: Some(body.to_binary()),
        };
        match action {
            16 => {
                self.running_id = request_id.into();
                Vec::new()
            }
            22 => vec![reply(Message::new(1))],
            1 => vec![reply(
                Message::new(5).with(
                    2,
                    FieldValue::List(
                        self.conversations
                            .iter()
                            .cloned()
                            .map(FieldValue::Message)
                            .collect(),
                    ),
                ),
            )],
            2 => {
                let conversation = body.text(2);
                let records = if body.has(5) {
                    Vec::new()
                } else {
                    self.messages
                        .iter()
                        .filter(|m| Fields::parse(&m.to_binary()).unwrap().text(7) == conversation)
                        .cloned()
                        .collect()
                };
                vec![reply(Message::new(5).with(
                    2,
                    FieldValue::List(records.into_iter().map(FieldValue::Message).collect()),
                ))]
            }
            3 => self.answer_send(request_id, body),
            10 => {
                self.marked_read.push((body.text(2), body.text(3)));
                Vec::new()
            }
            _ => vec![reply(Message::new(1))],
        }
    }

    fn answer_send(&mut self, request_id: &str, body: &Fields) -> Vec<Reply> {
        self.sent.push(body.clone());
        let accepted = Reply {
            request_id: request_id.into(),
            action: 3,
            unencrypted: Vec::new(),
            encrypted: Some(Message::new(3).int(3, 1).to_binary()),
        };
        if self.send_behaviour == SendBehaviour::ConfirmNothing {
            return vec![accepted];
        }
        let record = self.sent_record(body, 1);
        vec![
            accepted,
            self.update(Message::new(3).message(
                3,
                Message::new(2).with(2, FieldValue::List(vec![FieldValue::Message(record)])),
            )),
        ]
    }

    /// The record of a message sent with `body`, with `status`.
    pub fn sent_record(&mut self, body: &Fields, status: i64) -> Message {
        self.next_message += 1;
        let message = body.message(3);
        let parts = message
            .messages(10)
            .iter()
            .map(|p| FieldValue::Message(sent_part(p)))
            .collect();
        Message::new(25)
            .text(1, format!("sent-{}", self.next_message))
            .message(
                4,
                Message::new(6)
                    .int(2, status)
                    .text(4, if status == 8 { "No service" } else { "" }),
            )
            .int(5, super::records::START_MICROS + 60_000_000)
            .text(7, body.text(2))
            .text(9, OWN_PARTICIPANT)
            .with(10, FieldValue::List(parts))
            .text(12, body.text(5))
    }

    /// An update for the active web client.
    pub fn update(&self, update: Message) -> Reply {
        Reply {
            request_id: self.running_id.clone(),
            action: 16,
            unencrypted: Vec::new(),
            encrypted: Some(update.to_binary()),
        }
    }
}

/// A part of a sent message as the phone records it: its text, or its file.
fn sent_part(part: &Fields) -> Message {
    if !part.has(3) {
        return Message::new(5).message(2, Message::new(1).text(1, part.message(2).text(1)));
    }
    let file = part.message(3);
    let recorded = Message::new(14)
        .int(1, file.int(1))
        .text(2, file.text(2))
        .text(4, file.text(4))
        .int(5, file.int(5))
        .bytes(11, file.bytes(11))
        .text(14, file.text(14));
    Message::new(5)
        .text(1, "sent-file-part")
        .message(3, recorded)
}
