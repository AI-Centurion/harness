//! A conversation's messages, from the messages queries and from the answer to a sent message.

use serde_json::Value;

use super::content::attachment;
use super::participants::person;
use super::sponsored::is_sponsored_message;
use super::{elements, text_of};
use crate::exchange::{Message, Person};

/// The user's own messages' sender, whatever profile they came from.
pub const USER: &str = "user";
/// The text of a message whose content Harness does not show, such as a shared post.
pub const NOT_SHOWN: &str = "[A LinkedIn message Harness cannot show. Open LinkedIn to see it.]";

#[derive(Debug, PartialEq)]
pub struct ReceivedMessage {
    pub message: Message,
    /// When it was sent, in milliseconds since 1970.
    pub sent_at_ms: i64,
    /// Its sender, unless it is the member.
    pub sender: Option<Person>,
}

/// The messages in a messages answer, oldest first, leaving out sponsored and withdrawn ones.
pub fn messages(answer: &Value, conversation: &str, me: &str) -> Vec<ReceivedMessage> {
    let mut found: Vec<_> = elements(answer)
        .iter()
        .filter_map(|m| message(m, conversation, me))
        .collect();
    found.sort_by_key(|m| m.sent_at_ms);
    found
}

/// One message; None when it cannot be read, is sponsored, or was withdrawn by its sender.
pub fn message(element: &Value, conversation: &str, me: &str) -> Option<ReceivedMessage> {
    let recalled = element["messageBodyRenderFormat"].as_str() == Some("RECALLED");
    if is_sponsored_message(element) || recalled {
        return None;
    }
    let id = element["entityUrn"].as_str()?.to_string();
    let sent_at_ms = element["deliveredAt"].as_i64()?;
    let sender = person(&element["sender"]);
    let from_me = sender.as_ref().is_some_and(|s| s.address == me);
    let mut text = text_of(&element["body"]);
    let file = attachment(&element["renderContent"]).unwrap_or_default();
    if text.is_empty() && file.kind.is_empty() {
        text = NOT_SHOWN.into();
    }
    let message = Message {
        conversation: conversation.into(),
        id,
        sender: if from_me {
            USER.into()
        } else {
            sender
                .as_ref()
                .map(|s| s.address.clone())
                .unwrap_or_default()
        },
        from_me,
        read: from_me,
        kind: if file.kind.is_empty() {
            "text".into()
        } else {
            file.kind
        },
        text,
        file_name: file.file_name,
        mime: file.mime,
        sent_at: sent_at_ms / 1000,
        service_data: file.service_data,
    };
    Some(ReceivedMessage {
        message,
        sent_at_ms,
        sender: sender.filter(|_| !from_me),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sent_by(urn: &str) -> Value {
        json!({ "hostIdentityUrn": urn, "participantType": { "member": { "firstName": "Maria", "lastName": "Smith" } } })
    }

    #[test]
    fn messages_come_oldest_first_with_the_members_own_as_the_user() {
        let answer = json!({ "data": { "messengerMessagesBySyncToken": { "elements": [
            { "entityUrn": "m2", "deliveredAt": 2_000, "sender": sent_by("me"), "body": { "text": "Yes" } },
            { "entityUrn": "m1", "deliveredAt": 1_000, "sender": sent_by("maria"), "body": { "text": "Free on Friday?" } },
            { "entityUrn": "m3", "deliveredAt": 3_000, "sender": sent_by("maria"), "body": { "text": "Advert" }, "messageBodyRenderFormat": "SPONSORED" },
            { "entityUrn": "m4", "deliveredAt": 4_000, "sender": sent_by("maria"), "body": { "text": "" }, "messageBodyRenderFormat": "RECALLED" },
            { "entityUrn": "m5", "deliveredAt": 5_000, "sender": sent_by("maria"), "body": { "text": "" }, "renderContent": [{ "hostUrnData": {} }] },
        ] } } });
        let found = messages(&answer, "c1", "me");
        let shown: Vec<_> = found
            .iter()
            .map(|m| {
                (
                    m.message.id.as_str(),
                    m.message.sender.as_str(),
                    m.message.from_me,
                    m.message.text.as_str(),
                    m.message.sent_at,
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("m1", "maria", false, "Free on Friday?", 1),
                ("m2", USER, true, "Yes", 2),
                ("m5", "maria", false, NOT_SHOWN, 5)
            ]
        );
        assert_eq!(
            found[0].sender.as_ref().map(|p| p.name.as_str()),
            Some("Maria Smith")
        );
        assert_eq!(found[1].sender, None);
    }
}
