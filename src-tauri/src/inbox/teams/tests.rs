use std::cell::RefCell;
use std::time::Duration;

use rusqlite::Connection;
use serde_json::{json, Value};

use super::super::store;
use super::chat::{self, Chat, Member};
use super::download::{graph_path, picture_type};
use super::messages::{self, TeamsFile};
use super::progress::Progress;
use super::sync::{changed_messages, to_read};
use super::updates::{updates, ChatState};
use super::{body, mark_read, ID};
use crate::microsoft::graph::Graph;
use crate::microsoft::http::{CallError, Reply, Request};
use crate::microsoft::Account;

mod chats;

const ME: &str = "u-will";
const SAM: &str = "u-sam";

/// Runs `test` with calls that `answers` replies to, by address; returns the addresses asked for.
fn with_graph(answers: impl Fn(&str) -> Result<Value, CallError>, test: impl FnOnce(&Graph)) -> Vec<String> {
    let asked = RefCell::new(Vec::new());
    let send = |r: &Request| {
        asked.borrow_mut().push(r.url.clone());
        answers(&r.url).map(|answer| Reply { body: answer.to_string().into_bytes(), location: None })
    };
    test(&Graph { token: "t".into(), send: &send });
    asked.into_inner()
}

/// A message from `from` at `seconds` past 10:00.
fn message(id: &str, from: &str, seconds: u32, html: &str) -> Value {
    let at = format!("2027-03-01T10:00:{seconds:02}.000Z");
    json!({ "id": id, "messageType": "message", "createdDateTime": at, "lastModifiedDateTime": at, "lastEditedDateTime": null, "deletedDateTime": null,
        "from": { "user": { "id": from, "displayName": if from == ME { "Will Jones" } else { "Sam Lee" } } },
        "body": { "contentType": "html", "content": html }, "attachments": [] })
}

fn at(seconds: u32) -> i64 {
    messages::seconds(&format!("2027-03-01T10:00:{seconds:02}.000Z"))
}

fn database() -> Connection {
    let c = crate::db::open(":memory:").unwrap();
    store::create_tables(&c).unwrap();
    c
}

fn one_to_one(read_at: i64) -> Chat {
    Chat { id: "19:sam_will@unq.gbl.spaces".into(), group: false, topic: String::new(), read_at, last_message_at: 0 }
}

fn members() -> Vec<Member> {
    vec![Member { id: ME.into(), name: "Will Jones".into() }, Member { id: SAM.into(), name: "Sam Lee".into() }]
}

/// Saves `messages` of the one-to-one chat with Sam, read up to `read_at`, first looked at `since`.
fn save(c: &Connection, messages: &[Value], read_at: i64, since: i64) {
    let chat = one_to_one(read_at);
    let members = members();
    let state = ChatState { chat: &chat, name: chat::name(&chat, &members, ME), members: &members, since };
    let read = messages.iter().filter_map(|m| messages::read(m, ME)).collect();
    for update in updates(&state, read) {
        store::save(c, ID, &update).unwrap();
    }
}

#[test]
fn an_html_body_becomes_plain_text_with_its_emoji_and_without_scripts() {
    let html = "<p>Hi <at id=\"0\">Will</at>, see <b>this</b> <emoji id=\"smile\" alt=\"😄\" title=\"Smile\"></emoji></p><script>alert(1)</script><p>5 &lt; 6</p>";
    assert_eq!(body::text(html, "html"), "Hi Will, see this 😄\n\n5 < 6");
    assert_eq!(body::text("  <b>not html</b> ", "text"), "<b>not html</b>");
}

#[test]
fn a_pasted_picture_and_shared_files_become_the_messages_file() {
    let mut m = message("7", SAM, 1, "<p>The meter</p><img src=\"https://graph.microsoft.com/v1.0/chats/19:x/messages/7/hostedContents/aWQ9eF8x/$value\" width=\"250\">");
    m["attachments"] = json!([
        { "id": "a", "contentType": "reference", "contentUrl": "https://contoso.sharepoint.com/Shared/lease.pdf", "name": "lease.pdf" },
        { "id": "b", "contentType": "reference", "contentUrl": "https://contoso.sharepoint.com/Shared/plan.png", "name": "plan.png" },
        { "id": "c", "contentType": "messageReference", "content": "{}" },
    ]);
    let read = messages::read(&m, ME).unwrap();
    assert_eq!((read.kind.as_str(), read.file_name.as_str()), ("image", "Picture"));
    assert_eq!(serde_json::from_str::<TeamsFile>(&read.service_data).unwrap(), TeamsFile::HostedContent { id: "aWQ9eF8x".into() });
    assert_eq!(read.text, "The meter\nAlso shared: lease.pdf, plan.png");
    m["body"]["content"] = json!("");
    let shared = messages::read(&m, ME).unwrap();
    assert_eq!((shared.kind.as_str(), shared.file_name.as_str(), shared.text.as_str()), ("document", "lease.pdf", "Also shared: plan.png"));
    let system = json!({ "id": "8", "messageType": "systemEventMessage", "body": { "content": "<systemEventMessage/>" } });
    assert_eq!(messages::read(&system, ME), None);
}

#[test]
fn a_file_is_read_only_through_graph_with_its_link_encoded_into_the_address() {
    let shared = TeamsFile::SharedFile { link: "https://contoso.sharepoint.com/a.pdf?x=1".into() };
    assert_eq!(graph_path("19:c", "7", &shared).unwrap(), "shares/u!aHR0cHM6Ly9jb250b3NvLnNoYXJlcG9pbnQuY29tL2EucGRmP3g9MQ/driveItem/content");
    let picture = TeamsFile::HostedContent { id: "aWQ9eF8x".into() };
    assert_eq!(graph_path("19:c@thread.v2", "7", &picture).unwrap(), "chats/19%3Ac%40thread.v2/messages/7/hostedContents/aWQ9eF8x/$value");
    assert!(graph_path("19:c", "7", &TeamsFile::HostedContent { id: "../../me".into() }).is_err());
    assert_eq!(picture_type(b"\x89PNG\r\n"), "image/png");
    assert_eq!(picture_type(b"%PDF"), "application/octet-stream");
}

#[test]
fn marking_read_names_the_user_and_their_organization() {
    let me = Account { name: "Will".into(), address: "will@contoso.test".into(), user_id: ME.into(), tenant_id: "t1".into(), expires_at: 0 };
    let (path, body) = mark_read::request("19:c", &me);
    assert_eq!(path, "chats/19%3Ac/markChatReadForUser");
    assert_eq!(body, json!({ "user": { "id": ME, "tenantId": "t1" } }));
}

#[test]
fn the_same_messages_saved_twice_are_kept_once_and_only_new_unread_ones_open_a_tab() {
    let c = database();
    let first = [message("1", SAM, 1, "Morning"), message("2", ME, 2, "Hi Sam")];
    save(&c, &first, 0, at(30));
    save(&c, &first, 0, at(30));
    let chats = store::conversations(&c).unwrap();
    assert_eq!((chats.len(), chats[0].name.as_str(), chats[0].tab_opened_at), (1, "Sam Lee", None));
    let later = [message("3", SAM, 40, "Lunch?")];
    save(&c, &later, 0, at(30));
    save(&c, &later, 0, at(30));
    let chat = &store::conversations(&c).unwrap()[0];
    assert!(chat.tab_opened_at.is_some());
    let kept = store::messages(&c, chat.id, 300).unwrap();
    assert_eq!(kept.iter().map(|m| (m.text.as_str(), m.sender.as_str(), m.from_me)).collect::<Vec<_>>(), [("Morning", "Sam Lee", false), ("Hi Sam", "Will Jones", true), ("Lunch?", "Sam Lee", false)]);
    assert_eq!(chat.unread, 2);
    // Read in Teams up to the newest.
    save(&c, &later, at(40), at(30));
    assert_eq!(store::conversations(&c).unwrap()[0].unread, 0);
}

#[test]
fn an_edited_message_changes_and_a_deleted_one_says_so() {
    let c = database();
    save(&c, &[message("1", SAM, 1, "Lunch at 12?"), message("2", SAM, 2, "Oops")], 0, at(30));
    let mut edited = message("1", SAM, 1, "Lunch at 1?");
    edited["lastEditedDateTime"] = json!("2027-03-01T10:01:00Z");
    let mut deleted = message("2", SAM, 2, "");
    deleted["deletedDateTime"] = json!("2027-03-01T10:01:00Z");
    save(&c, &[edited, deleted], 0, at(30));
    let chat = store::conversations(&c).unwrap()[0].id;
    let kept = store::messages(&c, chat, 300).unwrap();
    assert_eq!(kept.iter().map(|m| (m.text.as_str(), m.edited, m.deleted)).collect::<Vec<_>>(), [("Lunch at 1?", true, false), ("", false, true)]);
    // Someone else cannot change Sam's message.
    let mut forged = message("1", "u-eve", 1, "Forged");
    forged["lastEditedDateTime"] = json!("2027-03-01T10:02:00Z");
    save(&c, &[forged], 0, at(30));
    assert_eq!(store::messages(&c, chat, 300).unwrap()[0].text, "Lunch at 1?");
}

#[test]
fn older_pages_are_followed_up_to_a_limit_and_the_next_link_stays_on_graph() {
    let page = |n: usize, next: Option<&str>| json!({ "value": [message(&n.to_string(), SAM, n as u32, "m")], "@odata.nextLink": next });
    let next = "https://graph.microsoft.com/v1.0/chats/19%3Ac/messages?$top=50&$skiptoken=p2";
    let asked = with_graph(
        |url| Ok(if url.contains("skiptoken=p2") { page(2, Some("https://graph.microsoft.com/v1.0/chats/19%3Ac/messages?$skiptoken=p3")) } else { page(1, Some(next)) }),
        |graph| assert_eq!(changed_messages(graph, "19%3Ac", None).unwrap().len(), 2),
    );
    assert_eq!(asked, ["https://graph.microsoft.com/v1.0/chats/19%3Ac/messages?$top=50", next]);
    let asked = with_graph(|_| Ok(page(1, None)), |graph| drop(changed_messages(graph, "19%3Ac", Some("2027-03-01T10:00:00.5Z")).unwrap()));
    assert_eq!(asked, ["https://graph.microsoft.com/v1.0/chats/19%3Ac/messages?$top=50&$orderby=lastModifiedDateTime%20desc&$filter=lastModifiedDateTime%20gt%202027-03-01T10%3A00%3A00.5Z"]);
    let elsewhere = with_graph(|_| Ok(page(1, Some("https://evil.test/steal"))), |graph| assert!(changed_messages(graph, "c", None).is_err()));
    assert_eq!(elsewhere.len(), 1);
}

#[test]
fn a_pause_graph_asks_for_and_an_expired_sign_in_stop_the_look() {
    with_graph(|_| Err(CallError::Throttled(Duration::from_secs(12))), |graph| {
        assert_eq!(changed_messages(graph, "c", None).unwrap_err(), CallError::Throttled(Duration::from_secs(12)));
    });
    with_graph(|_| Err(CallError::SignInEnded("Microsoft refused this: Access token has expired.".into())), |graph| {
        assert!(matches!(changed_messages(graph, "c", None), Err(CallError::SignInEnded(_))));
    });
}

#[test]
fn the_first_look_reads_the_newest_chats_and_later_ones_read_the_changed_and_the_newest_few() {
    let chat = |id: &str, last: i64| Chat { id: id.into(), group: false, topic: String::new(), read_at: 0, last_message_at: last };
    let chats: Vec<Chat> = (0..30).map(|i| chat(&format!("c{i}"), 1_000_000 - i)).chain([chat("empty", 0)]).collect();
    let ids = |list: Vec<Chat>| list.into_iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(to_read(&chats, &Progress::default()).len(), 20);
    // 999 000 ms, older than every chat's newest message; the others have seen up to the newest, 1 000 000 ms.
    let seen = "1970-01-01T00:16:39.000Z";
    let mut progress = Progress { user_id: ME.into(), since: 0, chats: (0..30).map(|i| (format!("c{i}"), "1970-01-01T00:16:40.000Z".into())).collect() };
    assert_eq!(ids(to_read(&chats, &progress)), ["c0", "c1", "c2", "c3", "c4"]);
    progress.chats.insert("c20".into(), seen.into());
    progress.chats.remove("c25");
    assert_eq!(ids(to_read(&chats, &progress)), ["c0", "c1", "c2", "c3", "c4", "c20", "c25"]);
}
