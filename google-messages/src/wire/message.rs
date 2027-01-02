//! A protobuf message to send, built by field number, written either as binary protobuf or in the JSON array form
//! (PROTOCOL.md 2.4). The relay's messages have no published schema, so each is built by hand from the tables.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

/// One field's value.
#[derive(Clone, Debug)]
pub enum FieldValue {
    Int(i64),
    Bool(bool),
    Text(String),
    Bytes(Vec<u8>),
    Message(Message),
    /// A message written as binary protobuf, and as the base64 of that in the JSON array form.
    BinaryInJson(Message),
    /// A string written as is, and as the base64 of its bytes in the JSON array form.
    TextBinaryInJson(String),
    /// A repeated field.
    List(Vec<FieldValue>),
}

/// A message with its fields in number order. `slots` is the highest field number its table defines: the length of
/// its JSON array.
#[derive(Clone, Debug, Default)]
pub struct Message {
    slots: u32,
    fields: Vec<(u32, FieldValue)>,
}

impl Message {
    pub fn new(slots: u32) -> Message {
        Message {
            slots,
            fields: Vec::new(),
        }
    }

    pub fn with(mut self, number: u32, value: FieldValue) -> Message {
        debug_assert!(
            number >= 1 && number <= self.slots,
            "field {number} is beyond the message's {} slots",
            self.slots
        );
        self.fields.push((number, value));
        self
    }

    pub fn int(self, number: u32, value: i64) -> Message {
        self.with(number, FieldValue::Int(value))
    }

    pub fn boolean(self, number: u32, value: bool) -> Message {
        self.with(number, FieldValue::Bool(value))
    }

    pub fn text(self, number: u32, value: impl Into<String>) -> Message {
        self.with(number, FieldValue::Text(value.into()))
    }

    pub fn bytes(self, number: u32, value: impl Into<Vec<u8>>) -> Message {
        self.with(number, FieldValue::Bytes(value.into()))
    }

    pub fn message(self, number: u32, value: Message) -> Message {
        self.with(number, FieldValue::Message(value))
    }

    /// Binary protobuf (wire types 0 and 2 only, which is all the relay's messages use).
    pub fn to_binary(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (number, value) in &self.fields {
            write_binary(&mut out, *number, value);
        }
        out
    }

    /// The JSON array form.
    pub fn to_json(&self) -> Value {
        let mut slots = vec![Value::Null; self.slots as usize];
        for (number, value) in &self.fields {
            slots[*number as usize - 1] = json_value(value);
        }
        Value::Array(slots)
    }
}

fn write_binary(out: &mut Vec<u8>, number: u32, value: &FieldValue) {
    let key = |wire_type: u64| u64::from(number) << 3 | wire_type;
    let delimited = |out: &mut Vec<u8>, bytes: &[u8]| {
        write_varint(out, key(2));
        write_varint(out, bytes.len() as u64);
        out.extend_from_slice(bytes);
    };
    match value {
        FieldValue::Int(0) | FieldValue::Bool(false) => {}
        FieldValue::Int(n) => {
            write_varint(out, key(0));
            write_varint(out, *n as u64);
        }
        FieldValue::Bool(true) => {
            write_varint(out, key(0));
            write_varint(out, 1);
        }
        FieldValue::Text(text) | FieldValue::TextBinaryInJson(text) => {
            delimited(out, text.as_bytes())
        }
        FieldValue::Bytes(bytes) => delimited(out, bytes),
        FieldValue::Message(message) | FieldValue::BinaryInJson(message) => {
            delimited(out, &message.to_binary())
        }
        FieldValue::List(values) => values.iter().for_each(|v| write_binary(out, number, v)),
    }
}

pub fn write_varint(out: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        out.push(n as u8 | 0x80);
        n >>= 7;
    }
    out.push(n as u8);
}

/// A zero value counts as unset, and so as `null`; a present message, even an empty one, is an array.
fn json_value(value: &FieldValue) -> Value {
    match value {
        FieldValue::Int(0) | FieldValue::Bool(false) => Value::Null,
        FieldValue::Int(n) => Value::from(*n),
        FieldValue::Bool(true) => Value::Bool(true),
        FieldValue::Text(text) if text.is_empty() => Value::Null,
        FieldValue::Text(text) => Value::from(text.as_str()),
        FieldValue::Bytes(bytes) if bytes.is_empty() => Value::Null,
        FieldValue::Bytes(bytes) => Value::from(STANDARD.encode(bytes)),
        FieldValue::Message(message) => message.to_json(),
        FieldValue::BinaryInJson(message) => Value::from(STANDARD.encode(message.to_binary())),
        FieldValue::TextBinaryInJson(text) => Value::from(STANDARD.encode(text)),
        FieldValue::List(values) if values.is_empty() => Value::Null,
        FieldValue::List(values) => Value::Array(values.iter().map(json_value).collect()),
    }
}
