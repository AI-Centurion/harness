//! The two encodings of PROTOCOL.md 2.4: binary protobuf and the JSON array form.

pub mod binary;
pub mod json_array;
pub mod message;

pub use binary::Fields;
pub use json_array::{JsonFields, decode_base64};
pub use message::{FieldValue, Message};
