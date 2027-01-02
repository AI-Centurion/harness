//! A known message's record arriving again: what changed, as Harness's edits (PROTOCOL.md 11.4 and 14.6).

use super::messages::{PhoneMessage, failure_reason, is_failure, media_of};
use super::state::KeptMessage;
use crate::exchange::Edit;
use crate::wire::Fields;

/// A record more than this much later than the kept one is a new message that reused the ID.
const REUSED_ID_AFTER_MICROS: i64 = 7 * 24 * 60 * 60 * 1_000_000;

pub enum Change {
    /// In fact a new message.
    New,
    /// A "deleted" status while the phone syncs: nothing changed, and nothing is kept.
    Ignored,
    /// Edits for Harness, possibly none.
    Edits(Vec<Edit>),
}

/// Compares `new` with `kept`. `deletions_count`: a "deleted" status means deleted, as the phone is not syncing.
pub fn compare(
    kept: &KeptMessage,
    new: &PhoneMessage,
    record: &Fields,
    deletions_count: bool,
) -> Change {
    if new.kept.conversation != kept.conversation
        || new.kept.time > kept.time + REUSED_ID_AFTER_MICROS
    {
        return Change::New;
    }
    let edit = |text: String| Edit {
        conversation: new.message.conversation.clone(),
        id: kept.harness_id.clone(),
        sender: kept.sender.clone(),
        from_me: kept.from_me,
        text,
        ..Edit::default()
    };
    let mut edits = Vec::new();
    if new.kept.deleted && !kept.deleted {
        if !deletions_count {
            return Change::Ignored;
        }
        return Change::Edits(vec![Edit {
            deleted: true,
            ..edit(kept.text.clone())
        }]);
    }
    if kept.from_me && is_failure(new.status) && !is_failure(kept.status) {
        edits.push(edit(format!("{}\n\n{}", kept.text, failure_reason(record))));
    }
    if new.kept.file_ready && !kept.file_ready {
        if let Some(part) = record.messages(10).into_iter().find(|p| p.has(3)) {
            let (media, _) = media_of(&new.id, &part);
            edits.push(Edit {
                media: Some(media),
                ..edit(new.kept.text.clone())
            });
        }
    } else if new.kept.text != kept.text && !new.kept.text.is_empty() {
        edits.push(edit(new.kept.text.clone()));
    }
    Change::Edits(edits)
}

/// What to keep after the change: the new record's state under the kept Harness ID. A status that moves an incoming
/// download backwards is not kept.
pub fn updated(kept: &KeptMessage, new: &KeptMessage) -> KeptMessage {
    let backwards = !kept.from_me
        && (101..=105).contains(&new.status)
        && kept.status > new.status
        && kept.status < 200;
    KeptMessage {
        harness_id: kept.harness_id.clone(),
        status: if backwards { kept.status } else { new.status },
        deleted: kept.deleted || new.deleted,
        ..new.clone()
    }
}
