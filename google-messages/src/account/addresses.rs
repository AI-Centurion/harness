//! The addresses Harness keeps for conversations and people (HARNESS-EXCHANGE.md section 5). They are the phone's
//! own IDs with a prefix, so they stay the same across restarts for as long as the account stays linked.

/// The `sender` of the user's own messages.
pub const USER: &str = "user";
const CONVERSATION: &str = "conversation:";
const PARTICIPANT: &str = "participant:";

pub fn conversation_address(conversation_id: &str) -> String {
    format!("{CONVERSATION}{conversation_id}")
}

/// The phone's conversation ID in a conversation address.
pub fn conversation_id(address: &str) -> Result<&str, String> {
    address
        .strip_prefix(CONVERSATION)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| "This is not a Google Messages conversation.".to_string())
}

pub fn person_address(participant_id: &str) -> String {
    format!("{PARTICIPANT}{participant_id}")
}
