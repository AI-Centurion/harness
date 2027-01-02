//! Message records from the phone, from updates or loaded older ones: new ones become Harness's messages, known ones
//! its edits.

use super::changes::{Change, compare, updated};
use super::messages::{is_notice, read_message};
use super::state::AccountState;
use crate::exchange::{Edit, Message};
use crate::wire::Fields;

#[derive(Default)]
pub struct Translated {
    pub messages: Vec<Message>,
    pub edits: Vec<Edit>,
    /// Conversations the messages are in that the helper does not know yet.
    pub unknown_conversations: Vec<String>,
}

/// `read_up_to`: messages at or before this time (microseconds) count as read.
pub fn translate(account: &mut AccountState, records: &[Fields], read_up_to: i64) -> Translated {
    let mut out = Translated::default();
    let deletions_count = !account.syncing && !account.listing;
    for record in records {
        let new = read_message(record, record.int(5) <= read_up_to);
        if is_notice(new.status) || new.id.is_empty() {
            continue;
        }
        if !account.conversations.contains_key(&new.conversation_id)
            && !out.unknown_conversations.contains(&new.conversation_id)
        {
            out.unknown_conversations.push(new.conversation_id.clone());
        }
        if let Some(waiting) = account.awaiting_confirmation.remove(&new.temporary_id) {
            account.messages.insert(new.id.clone(), new.kept.clone());
            let _ = waiting.send((new.message, new.status));
            continue;
        }
        let late_id = account.late_confirmations.get(&new.temporary_id).cloned();
        let kept = account.messages.get(&new.id).cloned().or_else(|| {
            late_id.map(|harness_id| crate::account::state::KeptMessage {
                harness_id,
                ..new.kept.clone()
            })
        });
        match kept {
            Some(kept) => match compare(&kept, &new, record, deletions_count) {
                Change::New => {
                    account.messages.insert(new.id.clone(), new.kept.clone());
                    out.messages.push(new.message);
                }
                Change::Ignored => {}
                Change::Edits(edits) => {
                    account
                        .messages
                        .insert(new.id.clone(), updated(&kept, &new.kept));
                    out.edits.extend(edits);
                }
            },
            None if new.kept.deleted => {}
            None => {
                account.messages.insert(new.id.clone(), new.kept.clone());
                out.messages.push(new.message);
            }
        }
    }
    out
}
