//! Reads a message in the JSON array form (PROTOCOL.md 2.4): field N at index N − 1, and possibly a trailing object
//! keyed by field number for fields beyond the array.

use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde_json::Value;

use super::binary::Fields;

#[derive(Clone, Copy, Debug)]
pub struct JsonFields<'a>(&'a Value);

static NULL: Value = Value::Null;

impl<'a> JsonFields<'a> {
    pub fn new(value: &'a Value) -> JsonFields<'a> {
        JsonFields(value)
    }

    pub fn field(&self, number: u32) -> &'a Value {
        let Some(array) = self.0.as_array() else {
            return &NULL;
        };
        let index = number as usize - 1;
        let beyond = array
            .last()
            .and_then(Value::as_object)
            .and_then(|extra| extra.get(&number.to_string()));
        match array.get(index) {
            Some(Value::Object(_)) if index == array.len() - 1 => beyond.unwrap_or(&NULL),
            Some(value) => value,
            None => beyond.unwrap_or(&NULL),
        }
    }

    pub fn has(&self, number: u32) -> bool {
        !self.field(number).is_null()
    }

    /// A number, also when sent as a string.
    pub fn int(&self, number: u32) -> i64 {
        number_of(self.field(number))
    }

    pub fn text(&self, number: u32) -> String {
        self.field(number).as_str().unwrap_or_default().to_string()
    }

    /// A `bytes` field: standard base64, though the URL-safe alphabet is accepted too.
    pub fn bytes(&self, number: u32) -> Vec<u8> {
        decode_base64(self.field(number).as_str().unwrap_or_default())
    }

    pub fn message(&self, number: u32) -> JsonFields<'a> {
        JsonFields(self.field(number))
    }

    pub fn messages(&self, number: u32) -> Vec<JsonFields<'a>> {
        self.field(number)
            .as_array()
            .map(|items| items.iter().map(JsonFields).collect())
            .unwrap_or_default()
    }

    /// A message marked "binary inside JSON".
    pub fn binary_message(&self, number: u32) -> Fields {
        Fields::parse(&self.bytes(number)).unwrap_or_default()
    }

    /// A string marked "binary inside JSON".
    pub fn binary_text(&self, number: u32) -> String {
        String::from_utf8_lossy(&self.bytes(number)).into_owned()
    }
}

fn number_of(value: &Value) -> i64 {
    match value {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_u64().map(|u| u as i64))
            .unwrap_or_default(),
        Value::String(s) => s
            .parse::<i64>()
            .or_else(|_| s.parse::<u64>().map(|u| u as i64))
            .unwrap_or_default(),
        Value::Bool(b) => i64::from(*b),
        _ => 0,
    }
}

pub fn decode_base64(text: &str) -> Vec<u8> {
    STANDARD
        .decode(text)
        .or_else(|_| URL_SAFE_NO_PAD.decode(text.trim_end_matches('=')))
        .unwrap_or_default()
}
