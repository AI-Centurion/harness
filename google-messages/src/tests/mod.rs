//! Tests of the helper against made-up data and a stand-in for Google.

mod connection_tests;
mod file_tests;
mod harness_side;
mod message_tests;
mod sign_in_tests;
mod stand_in;
mod start_tests;
mod worked_examples;

/// Bytes from lower-case hex.
pub fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("hex"))
        .collect()
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
