//! A made-up LinkedIn inbox, answered as LinkedIn's messaging page gets it: Will Hart's conversations with Maria Smith
//! (older pages, a photo and a file), the Oak Street group (with a sponsored message), and Acme's sponsored InMail.

use serde_json::{Value, json};

use super::stand_in::Answer;
use crate::api::addresses::{PAGE_SIZE, encode};

pub const ME: &str = "urn:li:fsd_profile:ME";
pub const MARIA: &str = "urn:li:fsd_profile:MARIA";
const SAM: &str = "urn:li:fsd_profile:SAM";
const ACME: &str = "urn:li:fsd_company:ACME";
pub const WITH_MARIA: &str = "urn:li:msg_conversation:(urn:li:fsd_profile:ME,2-maria==)";
pub const OAK_STREET: &str = "urn:li:msg_conversation:(urn:li:fsd_profile:ME,2-oak==)";
pub const FROM_ACME: &str = "urn:li:msg_conversation:(urn:li:fsd_profile:ME,2-acme==)";
pub const PHOTO: &[u8] = b"made-up photo";
pub const LEASE: &[u8] = b"made-up lease";
/// When Maria's first message was sent, in milliseconds since 1970.
const START: i64 = 1_700_000_000_000;

pub struct MadeUpConversation {
    pub urn: &'static str,
    pub element: Value,
    pub messages: Vec<Value>,
}

pub struct MadeUpInbox {
    pub conversations: Vec<MadeUpConversation>,
}

pub fn participant(urn: &str) -> Value {
    let kind = match urn {
        ME => {
            json!({ "member": { "firstName": { "text": "Will" }, "lastName": { "text": "Hart" } } })
        }
        MARIA => {
            json!({ "member": { "firstName": { "text": "Maria" }, "lastName": { "text": "Smith" } } })
        }
        SAM => {
            json!({ "member": { "firstName": { "text": "Sam" }, "lastName": { "text": "Lee" } } })
        }
        _ => json!({ "organization": { "name": { "text": "Acme" } } }),
    };
    json!({ "hostIdentityUrn": urn, "participantType": kind })
}

pub fn message(id: &str, at: i64, sender: &str, text: &str) -> Value {
    json!({ "entityUrn": id, "deliveredAt": at, "sender": participant(sender), "body": { "text": text }, "renderContent": [], "messageBodyRenderFormat": "DEFAULT" })
}

impl MadeUpInbox {
    /// `address`: the stand-in's, where the photos and files are.
    pub fn new(address: &str) -> MadeUpInbox {
        let mut with_maria: Vec<Value> = (1..=25)
            .map(|n| {
                message(
                    &format!("maria-{n}"),
                    START + n * 60_000,
                    if n % 5 == 0 { ME } else { MARIA },
                    &format!("Message {n}"),
                )
            })
            .collect();
        with_maria[23]["body"]["text"] = json!("");
        with_maria[23]["renderContent"] = json!([{ "vectorImage": { "rootUrl": format!("{address}/files/"), "artifacts": [{ "width": 100, "fileIdentifyingUrlPathSegment": "photo-small" }, { "width": 800, "fileIdentifyingUrlPathSegment": "photo-large" }] } }]);
        with_maria[22]["renderContent"] = json!([{ "file": { "url": format!("{address}/files/lease"), "name": "Lease.pdf", "mediaType": "application/pdf", "byteSize": 13 } }]);
        let mut advert = message("oak-3", START + 3_000, ACME, "Try Acme Recruiter");
        advert["messageBodyRenderFormat"] = json!("SPONSORED");
        let conversation = |urn, more: Value| MadeUpConversation {
            urn,
            element: more,
            messages: vec![],
        };
        let mut maria = conversation(
            WITH_MARIA,
            json!({ "conversationParticipants": [participant(ME), participant(MARIA)], "unreadCount": 1, "categories": ["INBOX", "PRIMARY_INBOX"] }),
        );
        maria.messages = with_maria;
        let mut oak = conversation(
            OAK_STREET,
            json!({ "title": "Oak Street", "groupChat": true, "read": true, "conversationParticipants": [participant(ME), participant(MARIA), participant(SAM)] }),
        );
        oak.messages = vec![
            message("oak-1", START + 1_000, SAM, "Plans attached"),
            message("oak-2", START + 2_000, MARIA, "Thanks Sam"),
            advert,
        ];
        let mut acme = conversation(
            FROM_ACME,
            json!({ "categories": ["INBOX", "SPONSORED_INBOX"], "conversationParticipants": [participant(ME), participant(ACME)] }),
        );
        acme.messages = vec![message(
            "acme-1",
            START + 90_000_000,
            ACME,
            "Hire faster with Acme",
        )];
        MadeUpInbox {
            conversations: vec![maria, oak, acme],
        }
    }

    pub fn conversation(&mut self, urn: &str) -> &mut MadeUpConversation {
        self.conversations
            .iter_mut()
            .find(|c| c.urn == urn)
            .unwrap()
    }

    pub fn answer(&mut self, method: &str, target: &str, body: &str) -> Answer {
        if target == "/voyager/api/me" {
            return Answer::json(
                json!({ "miniProfile": { "firstName": "Will", "lastName": "Hart", "dashEntityUrn": ME, "publicIdentifier": "will-hart" } }),
            );
        }
        if method == "POST" && target.contains("action=createMessage") {
            return self.create_message(body);
        }
        if target.contains("queryId=messengerConversations.") {
            let mut all: Vec<Value> = self
                .conversations
                .iter()
                .map(MadeUpConversation::listed)
                .collect();
            all.sort_by_key(|c| -c["lastActivityAt"].as_i64().unwrap_or(0));
            return Answer::json(
                json!({ "data": { "messengerConversationsBySyncToken": { "elements": all } } }),
            );
        }
        let Some(conversation) = self
            .conversations
            .iter()
            .find(|c| target.contains(&encode(c.urn)))
        else {
            return Answer {
                status: 404,
                headers: vec![],
                body: vec![],
            };
        };
        let before = target
            .split("deliveredAt:")
            .nth(1)
            .and_then(|rest| rest.split(',').next())
            .and_then(|n| n.parse::<i64>().ok())
            .unwrap_or(i64::MAX);
        let earlier: Vec<&Value> = conversation
            .messages
            .iter()
            .filter(|m| m["deliveredAt"].as_i64().unwrap() < before)
            .collect();
        let page: Vec<&Value> = earlier.iter().rev().take(PAGE_SIZE).copied().collect();
        Answer::json(json!({ "data": { "messengerMessagesBySyncToken": { "elements": page } } }))
    }

    fn create_message(&mut self, body: &str) -> Answer {
        let sent: Value = serde_json::from_str(body).unwrap();
        let conversation = self.conversation(sent["message"]["conversationUrn"].as_str().unwrap());
        let at = conversation
            .messages
            .iter()
            .filter_map(|m| m["deliveredAt"].as_i64())
            .max()
            .unwrap_or(START)
            + 1_000;
        let created = message(
            &format!("sent-{}", conversation.messages.len()),
            at,
            ME,
            sent["message"]["body"]["text"].as_str().unwrap(),
        );
        conversation.messages.push(created.clone());
        Answer::json(json!({ "value": created }))
    }

    pub fn file(&self, target: &str) -> Answer {
        let body = match target {
            "/files/photo-large" => PHOTO,
            "/files/lease" => LEASE,
            _ => {
                return Answer {
                    status: 404,
                    headers: vec![],
                    body: vec![],
                };
            }
        };
        Answer {
            status: 200,
            headers: vec![],
            body: body.to_vec(),
        }
    }
}

impl MadeUpConversation {
    fn listed(&self) -> Value {
        let mut element = self.element.clone();
        element["entityUrn"] = json!(self.urn);
        element["lastActivityAt"] = json!(
            self.messages
                .iter()
                .filter_map(|m| m["deliveredAt"].as_i64())
                .max()
        );
        element
    }
}
