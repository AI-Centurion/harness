//! The JSON lines Harness and the helper exchange (HARNESS-EXCHANGE.md). Harness reads the events in
//! `src-tauri/src/inbox/helper.rs` and `store.rs`.

pub mod command;
pub mod event;
pub mod output;

pub use command::{Command, MessageToMarkRead};
pub use event::{Conversation, Edit, Event, Media, Message, Person, PhoneNumber, ReadUpTo};
pub use output::Output;
