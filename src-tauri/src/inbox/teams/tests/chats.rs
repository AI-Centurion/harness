use serde_json::json;

use super::super::chat::{self, Chat, Member};
use super::{ME, SAM};

#[test]
fn the_list_keeps_one_to_one_and_group_chats_the_newest_first() {
    let answer = json!({ "value": [
        { "id": "19:old", "chatType": "oneOnOne", "topic": null, "viewpoint": { "lastMessageReadDateTime": "2027-03-01T09:00:00Z" },
            "lastMessagePreview": { "createdDateTime": "2027-03-01T09:00:00Z" } },
        { "id": "19:meeting", "chatType": "meeting", "topic": "Standup", "lastMessagePreview": { "createdDateTime": "2027-03-01T11:00:00Z" } },
        { "id": "19:new", "chatType": "group", "topic": "Oak Street", "viewpoint": null, "lastMessagePreview": { "createdDateTime": "2027-03-01T10:00:00.250Z" } },
    ] });
    let chats = chat::list(&answer);
    assert_eq!(chats.iter().map(|c| (c.id.as_str(), c.group, c.topic.as_str())).collect::<Vec<_>>(), [("19:new", true, "Oak Street"), ("19:old", false, "")]);
    assert_eq!((chats[0].read_at, chats[0].last_message_at % 1000), (0, 250));
    assert!(chats[1].read_at > 0);
    let members = chat::members(&json!({ "value": [{ "userId": SAM, "displayName": "Sam Lee" }, { "displayName": "No id" }] }));
    assert_eq!(members, [Member { id: SAM.into(), name: "Sam Lee".into() }]);
}

#[test]
fn a_chat_is_named_by_its_topic_or_else_by_the_others_in_it() {
    let chat = |topic: &str| Chat { id: "c".into(), group: true, topic: topic.into(), read_at: 0, last_message_at: 0 };
    let people = |names: &[&str]| std::iter::once(Member { id: ME.into(), name: "Will".into() }).chain(names.iter().enumerate().map(|(i, n)| Member { id: format!("u{i}"), name: n.to_string() })).collect::<Vec<_>>();
    assert_eq!(chat::name(&chat("Oak Street"), &people(&["Sam"]), ME), "Oak Street");
    assert_eq!(chat::name(&chat(""), &people(&["Sam"]), ME), "Sam");
    assert_eq!(chat::name(&chat(""), &people(&["Sam", "Priya"]), ME), "Sam and Priya");
    assert_eq!(chat::name(&chat(""), &people(&["Sam", "Priya", "Lee"]), ME), "Sam, Priya and Lee");
    assert_eq!(chat::name(&chat(""), &people(&["Sam", "Priya", "Lee", "Ann"]), ME), "Sam, Priya and 2 others");
    assert_eq!(chat::name(&chat(""), &people(&[]), ME), "");
}
