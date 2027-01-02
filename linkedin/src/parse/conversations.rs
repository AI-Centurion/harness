//! The inbox's conversations, newest first, from the conversations query.

use serde_json::Value;

use super::participants::person;
use super::sponsored::is_sponsored_conversation;
use super::{elements, text_of};
use crate::exchange::{Conversation, Person};

#[derive(Debug, PartialEq)]
pub struct InboxConversation {
    pub conversation: Conversation,
    /// Everyone in it but the member.
    pub people: Vec<Person>,
    /// When its newest message was sent, in milliseconds since 1970.
    pub last_activity: i64,
    /// The member has read it all, on LinkedIn or here.
    pub read: bool,
}

/// The conversations in a conversations answer, leaving out sponsored ones. `me` is the member's profile URN.
pub fn conversations(answer: &Value, me: &str) -> Vec<InboxConversation> {
    elements(answer)
        .iter()
        .filter(|c| !is_sponsored_conversation(c))
        .filter_map(|c| conversation(c, me))
        .collect()
}

fn conversation(element: &Value, me: &str) -> Option<InboxConversation> {
    let address = element["entityUrn"].as_str()?.to_string();
    let participants = element["conversationParticipants"]
        .as_array()
        .map_or(&[][..], Vec::as_slice);
    let people: Vec<Person> = participants
        .iter()
        .filter_map(person)
        .filter(|p| p.address != me)
        .collect();
    let group = element["groupChat"].as_bool().unwrap_or(false) || people.len() > 1;
    let title = text_of(&element["title"]);
    let name = match (title.is_empty(), group, people.first()) {
        (false, _, _) => title,
        (true, false, Some(other)) => other.name.clone(),
        _ => String::new(),
    };
    let read = element["read"]
        .as_bool()
        .unwrap_or_else(|| element["unreadCount"].as_i64().unwrap_or(0) == 0);
    Some(InboxConversation {
        conversation: Conversation {
            address,
            name,
            group,
        },
        people,
        last_activity: element["lastActivityAt"].as_i64().unwrap_or(0),
        read,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn member(urn: &str, first: &str) -> Value {
        json!({ "hostIdentityUrn": urn, "participantType": { "member": { "firstName": { "text": first }, "lastName": { "text": "" } } } })
    }

    #[test]
    fn a_conversation_with_one_person_takes_their_name_and_a_sponsored_one_is_left_out() {
        let answer = json!({ "data": { "messengerConversationsBySyncToken": { "elements": [
            { "entityUrn": "c1", "lastActivityAt": 5000, "unreadCount": 1, "conversationParticipants": [member("me", "Will"), member("maria", "Maria")] },
            { "entityUrn": "c2", "lastActivityAt": 4000, "title": "Oak Street", "groupChat": true, "read": true, "conversationParticipants": [member("maria", "Maria"), member("sam", "Sam")] },
            { "entityUrn": "c3", "categories": ["SPONSORED_INBOX"], "conversationParticipants": [] },
            { "title": "no address" },
        ] } } });
        let found = conversations(&answer, "me");
        let shown: Vec<_> = found
            .iter()
            .map(|c| {
                (
                    c.conversation.name.as_str(),
                    c.conversation.group,
                    c.people.len(),
                    c.read,
                )
            })
            .collect();
        assert_eq!(
            shown,
            [("Maria", false, 1, false), ("Oak Street", true, 2, true)]
        );
    }
}
