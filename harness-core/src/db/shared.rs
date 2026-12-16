//! Sharing Harness over the tailnet: who is invited to read it, which of the owner's devices are paired or may read,
//! and the chats between them and Claude, each about some of the owner's projects (remote.rs, guest.rs,
//! commands/shared.rs).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{err, NOW};

mod devices;
mod invites;
mod chats;
mod messages;
mod votes;
pub use devices::*;
pub use invites::*;
pub use chats::*;
pub use messages::*;
pub use votes::*;

#[cfg(test)]
mod tests;
