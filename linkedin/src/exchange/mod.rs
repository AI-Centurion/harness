//! The JSON lines Harness and the helper exchange, as `src-tauri/src/inbox/helper.rs` and `store.rs` read them, and as
//! google-messages/HARNESS-EXCHANGE.md describes them for the Google Messages helper.

pub mod command;
pub mod event;
pub mod output;

pub use command::Command;
pub use event::{Conversation, Event, Message, Person, ReadUpTo};
pub use output::Output;
