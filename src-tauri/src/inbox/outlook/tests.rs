use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;

use rusqlite::Connection;
use serde_json::{json, Value};

use super::super::email::thread::{updates, New};
use super::super::store::{self, Conversation};
use super::emails::{mark_read, read, reply};
use super::sync::{changes, thread, ChangedThread, Folders};
use super::progress::own_addresses;
use super::{message, set_tab_emails, tab_emails, TabEmails, ID};
use crate::microsoft::api::{CallError, Graph, Request};

mod looking;

const WILL: &str = "will@acme.test";

/// Runs `test` with calls that `answers` replies to, by method and address; returns each call's method, address and body.
fn with_graph(answers: impl Fn(&str) -> Result<Value, CallError>, test: impl FnOnce(&Graph)) -> Vec<(&'static str, String)> {
    let asked = RefCell::new(Vec::new());
    let send = |r: &Request| {
        asked.borrow_mut().push((r.method, r.url.clone()));
        answers(&r.url).map(|answer| if answer.is_null() { Vec::new() } else { answer.to_string().into_bytes() })
    };
    test(&Graph { token: "t".into(), send: &send });
    asked.into_inner()
}

fn folders() -> Folders {
    Folders { inbox: "in".into(), sent_items: "sent".into(), left_out: vec!["drafts".into(), "bin".into()] }
}

fn address(name: &str, address: &str) -> Value {
    json!({ "emailAddress": { "name": name, "address": address } })
}

/// An email from Maria to Will, with Sam copied in, received at `minute` past ten, in the folder `folder`.
fn email(id: &str, folder: &str, is_read: bool, minute: u32) -> Value {
    json!({
        "id": id, "conversationId": "thread", "subject": "Lease  renewal", "isRead": is_read, "isDraft": false,
        "receivedDateTime": format!("2027-05-03T10:{minute:02}:00Z"), "parentFolderId": folder, "inferenceClassification": "focused",
        "from": address("Maria Smith", "maria@oak.test"),
        "toRecipients": [address("Will", WILL)],
        "ccRecipients": [address("Lee, Sam", "sam@oak.test"), address("maria@oak.test", "maria@oak.test")],
        "replyTo": [],
        "internetMessageId": "<2@oak.test>",
        "body": { "contentType": "html", "content": "<p>The lease is attached.</p><p>From: Will &lt;will@acme.test&gt;<br>Sent: Monday<br>Subject: Lease<br><br>Is it ready?</p>" },
        "bodyPreview": "The lease is attached.",
        "attachments": [{ "id": "a1", "name": "lease.pdf", "size": 9, "isInline": false }, { "id": "a2", "name": "logo.png", "size": 3, "isInline": true }],
    })
}

fn read_email(message: &Value) -> super::super::email::thread::ThreadEmail {
    message::read(message, &[WILL.into()], &folders(), true)
}

fn names(people: &[super::super::email::Person]) -> Vec<&str> {
    people.iter().map(|p| if p.name.is_empty() { p.address.as_str() } else { p.name.as_str() }).collect()
}

fn database() -> Connection {
    let c = crate::db::open(":memory:").unwrap();
    store::create_tables(&c).unwrap();
    c
}

fn save(c: &Connection, emails: Vec<Value>, new: &New, tab_emails: TabEmails) -> Conversation {
    let read = emails.iter().map(|m| message::read(m, &[WILL.into()], &folders(), tab_emails.includes(m, &folders()))).collect();
    updates("thread", read, new).iter().for_each(|u| store::save(c, ID, u).unwrap());
    store::conversations(c).unwrap().remove(0)
}

#[test]
fn an_email_is_read_with_its_text_quote_people_and_files_but_not_its_pictures() {
    let e = read_email(&email("m2", "in", false, 5));
    assert_eq!((e.text.as_str(), e.is_read, e.is_from_me, e.email.subject.as_str()), ("The lease is attached.", false, false, "Lease renewal"));
    assert!(e.email.quoted.starts_with("From: Will") && e.email.quoted.contains("Is it ready?"), "{}", e.email.quoted);
    assert_eq!(e.sent_at, 1809338700);
    assert_eq!(names(&e.email.recipients), ["Will", "Lee, Sam", "maria@oak.test"]);
    assert!(e.email.recipients[0].me);
    assert_eq!((names(&e.email.reply_to), names(&e.email.reply_all_cc)), (vec!["Maria Smith"], vec!["Lee, Sam"]));
    let files: Vec<(&str, &str)> = e.email.attachments.iter().map(|a| (a.part.as_str(), a.file_name.as_str())).collect();
    assert_eq!(files, [("a1", "lease.pdf")]);
}

#[test]
fn an_email_in_sent_items_is_the_users_and_a_reply_to_it_goes_to_the_people_it_went_to() {
    let mut sent = email("m1", "sent", true, 1);
    sent["from"] = address("Will", "Will@Acme.test");
    sent["toRecipients"] = json!([address("", "maria@oak.test")]);
    let e = read_email(&sent);
    assert!(e.is_from_me);
    assert_eq!((names(&e.email.reply_to), names(&e.email.reply_all_cc)), (vec!["maria@oak.test"], vec!["Lee, Sam"]));
}

#[test]
fn an_email_with_no_body_says_what_its_preview_does() {
    let mut plain = email("m", "in", true, 1);
    plain["body"] = json!({ "contentType": "text", "content": "Hi\r\nthere" });
    assert_eq!(read_email(&plain).text, "Hi\nthere");
    plain["body"] = json!({ "contentType": "html", "content": "" });
    plain["from"] = json!(null);
    let e = read_email(&plain);
    assert_eq!((e.text.as_str(), e.sender.name.as_str()), ("The lease is attached.", "Unknown sender"));
}

#[test]
fn the_focused_inbox_picks_which_emails_open_a_tab() {
    let (focused, mut other, sent) = (email("m", "in", false, 1), email("m", "in", false, 1), email("m", "sent", false, 1));
    other["inferenceClassification"] = json!("other");
    let includes = |choice: TabEmails, m: &Value| choice.includes(m, &folders());
    assert!(includes(TabEmails::Focused, &focused) && !includes(TabEmails::Focused, &other) && !includes(TabEmails::Focused, &sent));
    assert!(includes(TabEmails::Inbox, &other) && !includes(TabEmails::Inbox, &sent));
    assert!(!includes(TabEmails::None, &focused));
}

#[test]
fn only_a_new_unread_email_the_setting_includes_opens_a_tab() {
    let opens = |m: Value, new: New, choice| save(&database(), vec![m], &new, choice).tab_opened_at.is_some();
    let new = || New::These(HashSet::from(["m1".to_string()]));
    let mut other = email("m1", "in", false, 1);
    other["inferenceClassification"] = json!("other");
    assert!(opens(email("m1", "in", false, 1), new(), TabEmails::Focused));
    assert!(!opens(email("m1", "in", false, 1), New::None, TabEmails::Focused));
    assert!(!opens(email("m1", "in", true, 1), new(), TabEmails::Focused));
    assert!(!opens(other.clone(), new(), TabEmails::Focused));
    assert!(opens(other, new(), TabEmails::Inbox));
}

#[test]
fn a_thread_leaves_out_drafts_and_what_was_thrown_away_reads_every_page_and_puts_the_oldest_first() {
    let mut draft = email("m4", "in", true, 4);
    draft["isDraft"] = json!(true);
    let answers = |url: &str| {
        Ok(if url.contains("skiptoken") {
            json!({ "value": [email("m1", "sent", true, 1), draft.clone()] })
        } else {
            json!({ "value": [email("m3", "in", false, 3), email("m2", "bin", true, 2)], "@odata.nextLink": "https://graph.microsoft.com/v1.0/me/messages?skiptoken=x" })
        })
    };
    let asked = with_graph(answers, |g| {
        let ids: Vec<String> = thread(g, "it's", &[WILL.into()], &folders(), &|_| true).unwrap().into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["m1", "m3"]);
    });
    assert!(asked[0].1.contains("$filter=conversationId%20eq%20%27it%27%27s%27"), "{}", asked[0].1);
    assert!(asked[0].1.contains("$expand=attachments"), "{}", asked[0].1);
}

#[test]
fn a_thread_is_a_conversation_named_by_its_subject_and_reading_it_elsewhere_reads_it_here() {
    let c = database();
    let conversation = save(&c, vec![email("m1", "in", true, 1), email("m2", "in", false, 2)], &New::None, TabEmails::Focused);
    assert_eq!((conversation.name.as_str(), conversation.unread, conversation.service.as_str()), ("Lease renewal", 1, ID));
    assert!(store::has_message(&c, ID, "m2").unwrap() && !store::has_message(&c, "gmail", "m2").unwrap());
    let again = save(&c, vec![email("m1", "in", true, 1), email("m2", "in", true, 2)], &New::None, TabEmails::Focused);
    assert_eq!((again.unread, store::messages(&c, again.id, 10).unwrap().len()), (0, 2));
}

#[test]
fn a_reply_goes_to_everyone_or_the_sender_only_as_text() {
    let to = read_email(&email("m2", "in", false, 1)).email;
    let all = reply(&to, "Yes <fine>", false).unwrap();
    assert_eq!(all["message"]["toRecipients"], json!([address("Maria Smith", "maria@oak.test")]));
    assert_eq!(all["message"]["ccRecipients"], json!([address("Lee, Sam", "sam@oak.test")]));
    assert_eq!(all["message"]["body"], json!({ "contentType": "text", "content": "Yes <fine>" }));
    assert_eq!(reply(&to, "Hi", true).unwrap()["message"]["ccRecipients"], json!([]));
    assert!(reply(&super::super::email::Email { reply_to: vec![], ..to }, "Hi", false).is_err());
}

#[test]
fn an_attached_file_is_fetched_by_its_id_and_one_that_is_gone_says_so() {
    let asked = with_graph(|_| Ok(json!("PDF")), |g| assert_eq!(read(g, "m/2=", "a1").unwrap(), b"\"PDF\""));
    assert_eq!(asked, [("GET", "https://graph.microsoft.com/v1.0/me/messages/m%2F2%3D/attachments/a1/$value".to_string())]);
    with_graph(|_| Err(CallError::NotFound("x".into())), |g| assert_eq!(read(g, "m", "a1"), Err(CallError::Other("The email no longer has this file.".into()))));
}

#[test]
fn which_emails_open_a_tab_is_kept_and_starts_with_the_focused_inbox() {
    let db = Mutex::new(database());
    assert_eq!(tab_emails(&db), Ok(TabEmails::Focused));
    set_tab_emails(&db, TabEmails::Inbox).unwrap();
    assert_eq!(tab_emails(&db), Ok(TabEmails::Inbox));
}

#[test]
fn the_users_own_addresses_are_the_accounts_and_its_mailboxs() {
    let me = json!({ "mail": "will.smith@acme.test", "userPrincipalName": "WILL@acme.test" });
    with_graph(|_| Ok(me.clone()), |g| assert_eq!(own_addresses(g, WILL), Ok(vec![WILL.to_string(), "will.smith@acme.test".into()])));
}

#[test]
fn reading_an_email_while_signed_out_says_where_to_connect() {
    assert!(mark_read(&Mutex::new(database()), &[]).unwrap_err().starts_with("Outlook is not connected."));
}

/// `changes` with the links `links`, where `known` emails are in the inbox already.
fn looked(answers: impl Fn(&str) -> Result<Value, CallError>, links: &[(&str, &str)], known: &[&str]) -> (Vec<ChangedThread>, BTreeMap<String, String>, Vec<String>) {
    let links: BTreeMap<String, String> = links.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mut found = None;
    let asked = with_graph(answers, |g| {
        let known = |id: &str| Ok(known.contains(&id));
        let c = changes(g, &links, "2027-04-03T10:00:00Z", &known).unwrap();
        found = Some((c.threads, c.delta_links));
    });
    let (threads, links) = found.unwrap();
    (threads, links, asked.into_iter().map(|(_, url)| url).collect())
}
