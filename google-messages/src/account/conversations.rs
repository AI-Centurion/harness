//! A conversation record from the phone (PROTOCOL.md 10.2), as Harness's conversation, people, phone numbers and
//! read mark.

use super::addresses::{conversation_address, person_address};
use super::state::ConversationInfo;
use crate::exchange::{Conversation, Event, Person, PhoneNumber, ReadUpTo};
use crate::wire::Fields;

/// A participant's address kind for a phone number in international form.
const PHONE_NUMBER: i64 = 1;

/// The phone's conversation ID of `record`.
pub fn conversation_id(record: &Fields) -> String {
    Some(record.text(1))
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| record.message(31).text(1))
}

/// Adds what `record` says to `update`, and gives what the helper keeps of it.
pub fn add_conversation(record: &Fields, update: &mut Event) -> ConversationInfo {
    let id = conversation_id(record);
    let address = conversation_address(&id);
    let group = record.boolean(10);
    let mut own_sim = None;
    let mut others = Vec::new();
    for participant in record.messages(20) {
        if participant.boolean(6) {
            own_sim = sim_payload(&participant.message(7));
            continue;
        }
        let person = person(&participant);
        let contact = participant.message(1);
        if contact.int(1) == PHONE_NUMBER && !contact.text(2).is_empty() {
            update.phone_numbers.push(PhoneNumber {
                address: person.address.clone(),
                number: contact.text(2),
            });
        }
        others.push(person);
    }
    let name = match (group, others.as_slice()) {
        (false, [other]) => other.name.clone(),
        _ => record.text(2),
    };
    update.conversations.push(Conversation {
        address: address.clone(),
        name,
        group,
    });
    update.people.extend(others);
    let latest_time = record.int(5);
    let unread = record.boolean(6);
    let marked_unread = record.int(28) >= latest_time && record.has(28);
    if !unread && !marked_unread && latest_time > 0 {
        update.read_up_to.push(ReadUpTo {
            conversation: address,
            at: latest_time / 1_000_000,
        });
    }
    ConversationInfo {
        own_participant: record.text(11),
        unread,
        own_sim,
    }
}

/// A participant by full name; without one, by the number, which is then only a placeholder.
fn person(participant: &Fields) -> Person {
    let contact = participant.message(1);
    let full_name = participant.text(3);
    let number = Some(participant.text(15))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| contact.text(2));
    let placeholder = full_name.trim().is_empty();
    Person {
        address: person_address(&contact.text(3)),
        name: if placeholder { number } else { full_name },
        placeholder,
    }
}

/// A SIM payload {1 int32, 2 int32 SIM number}.
pub fn sim_payload(payload: &Fields) -> Option<(i64, i64)> {
    (payload.has(1) || payload.has(2)).then(|| (payload.int(1), payload.int(2)))
}
