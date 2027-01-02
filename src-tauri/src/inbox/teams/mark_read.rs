//! Marking a chat read in Teams, where its other members may see that the user read it.

use serde_json::{json, Value};

use super::super::store::Conversation;
use crate::microsoft::{self, Account};
use crate::oauth::encode;
use crate::Db;

pub fn mark_read(db: &Db, conversation: &Conversation) -> Result<(), String> {
    let me = microsoft::TEAMS.account(db)?.ok_or("Microsoft Teams is not connected.")?;
    let (path, body) = request(&conversation.address, &me);
    microsoft::TEAMS.graph(db)?.post(&path, body)?;
    Ok(())
}

/// Graph's request that marks the chat `chat` read for `me`.
pub fn request(chat: &str, me: &Account) -> (String, Value) {
    (format!("chats/{}/markChatReadForUser", encode(chat)), json!({ "user": { "id": me.user_id, "tenantId": me.tenant_id } }))
}
