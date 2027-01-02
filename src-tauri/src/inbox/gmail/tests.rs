use std::cell::RefCell;
use std::collections::HashSet;

use ct_codecs::{Base64, Base64UrlSafeNoPadding, Decoder, Encoder};
use rusqlite::Connection;
use serde_json::{json, Value};

use super::super::email::{Email, Person};
use super::super::store::{self, Conversation, Update};
use super::super::email::thread::New;
use super::sync::{changes, thread, updates, TabEmails};
use super::{attachments, message, reply, ID};
use crate::google::api::{CallError, Google, Request};

mod files_and_replies;
mod settings;

const WILL: &str = "will@acme.test";

/// Runs `test` with calls that `answers` replies to, by address; returns the addresses asked for.
fn with_gmail(answers: impl Fn(&str) -> Result<Value, CallError>, test: impl FnOnce(&Google)) -> Vec<String> {
    let asked = RefCell::new(Vec::new());
    let send = |r: &Request| {
        asked.borrow_mut().push(r.url.clone());
        answers(&r.url).map(|answer| answer.to_string().into_bytes())
    };
    test(&Google { token: "t".into(), send: &send });
    asked.into_inner()
}

fn encoded(text: &str) -> String {
    Base64UrlSafeNoPadding::encode_to_string(text).unwrap()
}

fn plain(text: &str) -> Value {
    json!({ "mimeType": "text/plain", "filename": "", "body": { "data": encoded(text) } })
}

/// An email from Maria to Will, with Sam copied in, at `seconds`.
fn email(id: &str, labels: &[&str], seconds: i64) -> Value {
    json!({ "id": id, "threadId": "thread", "labelIds": labels, "internalDate": (seconds * 1000).to_string(), "payload": {
        "mimeType": "multipart/mixed", "filename": "",
        "headers": [
            { "name": "From", "value": "Maria Smith <maria@oak.test>" },
            { "name": "To", "value": "Will <will@acme.test>" },
            { "name": "CC", "value": "\"Lee, Sam\" <sam@oak.test>, maria@oak.test" },
            { "name": "Subject", "value": "Lease renewal" },
            { "name": "Message-Id", "value": "<2@oak.test>" },
            { "name": "References", "value": "<1@acme.test>" },
        ],
        "parts": [
            { "mimeType": "multipart/alternative", "filename": "", "parts": [plain("The lease is attached.\n\nOn 3 May Will wrote:\n> Is it ready?"), { "mimeType": "text/html", "filename": "", "body": { "data": encoded("<b>no</b>") } }] },
            { "partId": "1", "mimeType": "application/pdf", "filename": "lease.pdf", "body": { "size": 9, "attachmentId": "a1" } },
        ],
    } })
}

fn read(message: &Value) -> message::Read {
    message::read(message, &[WILL.into()])
}

fn names(people: &[Person]) -> Vec<&str> {
    people.iter().map(|p| if p.name.is_empty() { p.address.as_str() } else { p.name.as_str() }).collect()
}

fn database() -> Connection {
    let c = crate::db::open(":memory:").unwrap();
    store::create_tables(&c).unwrap();
    c
}

fn save(c: &Connection, emails: Vec<Value>, new: &New, tab_emails: TabEmails) -> Conversation {
    let all: [Update; 2] = updates("thread", emails.iter().map(read).collect(), new, tab_emails);
    all.iter().for_each(|u| store::save(c, ID, u).unwrap());
    store::conversations(c).unwrap().remove(0)
}

#[test]
fn an_email_is_read_with_its_text_people_and_files() {
    let e = read(&email("m2", &["INBOX", "UNREAD"], 5));
    assert_eq!((e.text.as_str(), e.sent_at, e.is_read()), ("The lease is attached.", 5, false));
    assert!(e.email.quoted.contains("> Is it ready?"));
    assert_eq!(names(&e.email.recipients), ["Will", "Lee, Sam", "maria@oak.test"]);
    assert!(e.email.recipients[0].me);
    assert_eq!((names(&e.email.reply_to), names(&e.email.reply_all_cc)), (vec!["Maria Smith"], vec!["Lee, Sam"]));
    assert_eq!((e.email.attachments[0].file_name.as_str(), e.email.attachments[0].part.as_str()), ("lease.pdf", "1"));
}

#[test]
fn a_reply_to_ones_own_email_goes_to_the_people_it_went_to() {
    let mut sent = email("m1", &["SENT"], 1);
    sent["payload"]["headers"][0]["value"] = json!("Will <will@acme.test>");
    sent["payload"]["headers"][1]["value"] = json!("maria@oak.test");
    let e = read(&sent).email;
    assert_eq!((names(&e.reply_to), names(&e.reply_all_cc)), (vec!["maria@oak.test"], vec!["Lee, Sam"]));
}

#[test]
fn an_email_in_html_only_or_with_no_text_at_all_still_says_something() {
    let mut html = email("m", &[], 1);
    html["payload"] = json!({ "mimeType": "text/html", "headers": [], "body": { "data": encoded("<p>Hi</p>") } });
    assert_eq!(read(&html).text, "Hi");
    html["payload"] = json!({ "mimeType": "text/calendar", "headers": [] });
    html["snippet"] = json!("You&#39;re invited");
    let e = read(&html);
    assert_eq!((e.text.as_str(), e.sender.name.as_str()), ("You're invited", "Unknown sender"));
}

#[test]
fn the_first_look_reads_the_inbox_and_later_ones_only_what_changed() {
    let inbox = |url: &str| Ok(if url.contains("/profile") { json!({ "historyId": "10" }) } else { json!({ "threads": [{ "id": "a" }] }) });
    with_gmail(inbox, |google| {
        let first = changes(google, None).unwrap();
        assert_eq!((first.threads, first.history_id.as_str()), (vec![("a".to_string(), New::None)], "10"));
    });
    let history = |url: &str| {
        Ok(if url.contains("pageToken") {
            json!({ "historyId": "12", "history": [{ "labelsRemoved": [{ "labelIds": ["UNREAD"], "message": { "id": "m0", "threadId": "b" } }, { "labelIds": ["STARRED"], "message": { "id": "m9", "threadId": "c" } }] }] })
        } else {
            json!({ "historyId": "11", "nextPageToken": "p", "history": [{ "messagesAdded": [{ "message": { "id": "m1", "threadId": "a", "labelIds": ["INBOX"] } }, { "message": { "id": "m2", "threadId": "d", "labelIds": ["DRAFT"] } }] }] })
        })
    };
    with_gmail(history, |google| {
        let later = changes(google, Some("10")).unwrap();
        assert_eq!(later.threads, [("a".to_string(), New::These(HashSet::from(["m1".into()]))), ("b".to_string(), New::None)]);
        assert_eq!(later.history_id, "12");
    });
}

#[test]
fn when_gmail_no_longer_knows_the_last_look_the_inbox_is_read_again_with_its_unread_emails_new() {
    let answers = |url: &str| match url {
        _ if url.contains("/history") => Err(CallError::NotFound("gone".into())),
        _ if url.contains("/profile") => Ok(json!({ "historyId": "90" })),
        _ => Ok(json!({ "threads": [{ "id": "a" }] })),
    };
    with_gmail(answers, |google| assert_eq!(changes(google, Some("10")).unwrap().threads, [("a".to_string(), New::All)]));
    with_gmail(|_| Err(CallError::SignInEnded("x".into())), |google| assert!(matches!(changes(google, Some("10")), Err(CallError::SignInEnded(_)))));
}

#[test]
fn a_thread_leaves_out_drafts_and_is_empty_once_deleted() {
    with_gmail(|_| Ok(json!({ "messages": [email("m1", &["INBOX"], 1), email("m2", &["DRAFT"], 2)] })), |google| assert_eq!(thread(google, "thread", &[]).unwrap().len(), 1));
    with_gmail(|_| Err(CallError::NotFound("gone".into())), |google| assert!(thread(google, "thread", &[]).unwrap().is_empty()));
}

#[test]
fn a_thread_gmail_fails_to_give_is_an_error_not_an_empty_thread() {
    with_gmail(|_| Err(CallError::Other("Gmail is busy".into())), |google| assert!(matches!(thread(google, "thread", &[]), Err(CallError::Other(why)) if why == "Gmail is busy")));
}

#[test]
fn only_a_new_unread_email_the_setting_includes_opens_a_tab() {
    let opens = |labels: &[&str], new: New, tab_emails| save(&database(), vec![email("m1", labels, 1)], &new, tab_emails).tab_opened_at.is_some();
    let new = || New::These(HashSet::from(["m1".to_string()]));
    assert!(opens(&["INBOX", "UNREAD"], new(), TabEmails::Primary));
    assert!(!opens(&["INBOX", "UNREAD"], New::None, TabEmails::Primary));
    assert!(!opens(&["INBOX"], new(), TabEmails::Primary));
    assert!(!opens(&["INBOX", "UNREAD", "CATEGORY_PROMOTIONS"], new(), TabEmails::Primary));
    assert!(opens(&["INBOX", "UNREAD", "CATEGORY_PROMOTIONS"], new(), TabEmails::Inbox));
    assert!(!opens(&["INBOX", "UNREAD"], new(), TabEmails::None));
}

#[test]
fn a_thread_is_a_conversation_named_by_its_subject_and_reading_it_elsewhere_reads_it_here() {
    let c = database();
    let conversation = save(&c, vec![email("m1", &["INBOX"], 1), email("m2", &["INBOX", "UNREAD"], 2)], &New::None, TabEmails::Primary);
    assert_eq!((conversation.name.as_str(), conversation.unread, conversation.number), ("Lease renewal", 1, None));
    let saved = store::messages(&c, conversation.id, 10).unwrap();
    assert_eq!((saved[0].sender.as_str(), saved[0].email.as_ref().unwrap().subject.as_str()), ("Maria Smith", "Lease renewal"));
    let again = save(&c, vec![email("m1", &["INBOX"], 1), email("m2", &["INBOX"], 2)], &New::None, TabEmails::Primary);
    assert_eq!((again.unread, store::messages(&c, again.id, 10).unwrap().len()), (0, 2));
}

/// The headers of a reply to `to`, and its text.
fn written(to: &Email, text: &str, sender_only: bool) -> (String, String) {
    let email = reply::write(to, text, sender_only).unwrap();
    let (headers, body) = email.split_once("\r\n\r\n").unwrap();
    let body = Base64::decode_to_vec(body.replace("\r\n", ""), None).unwrap();
    (headers.to_string(), String::from_utf8(body).unwrap())
}

#[test]
fn a_reply_goes_to_everyone_or_the_sender_only_and_names_the_email_it_answers() {
    let to = read(&email("m2", &["INBOX"], 1)).email;
    let (headers, text) = written(&to, "Yes – fine.\nWill", false);
    assert_eq!(text, "Yes – fine.\r\nWill");
    assert!(headers.contains("<maria@oak.test>") && headers.contains("Cc: ") && headers.contains("<sam@oak.test>"), "{headers}");
    assert!(headers.contains("Subject: Re: Lease renewal\r\nIn-Reply-To: <2@oak.test>\r\nReferences: <1@acme.test>\r\n <2@oak.test>"), "{headers}");
    assert!(!written(&to, "Hi", true).0.contains("Cc:"));
}

#[test]
fn nothing_an_email_says_can_add_a_header_to_the_reply() {
    let person = Person { name: "Sam\r\nBcc: x@y.test".into(), address: "sam@oak.test".into(), me: false };
    let to = Email { subject: "RE: Hi\r\nBcc: x@y.test é".repeat(5), reply_to: vec![person], reply_all_cc: vec![], message_id: "<1@a>\r\nBcc: x@y.test".into(), ..read(&email("m", &[], 1)).email };
    let (headers, _) = written(&to, &"long ".repeat(50), false);
    assert!(!headers.contains("Bcc") && headers.lines().all(|l| l.len() < 100), "{headers}");
    assert!(reply::write(&Email { reply_to: vec![], ..to }, "Hi", false).is_err());
}

#[test]
fn an_attached_file_is_fetched_by_the_part_it_is() {
    let answers = |url: &str| Ok(if url.contains("/attachments/a1") { json!({ "data": encoded("PDF") }) } else { email("m2", &[], 1) });
    with_gmail(answers, |google| {
        assert_eq!(attachments::read(google, "m2", "1").unwrap(), b"PDF");
        assert!(attachments::read(google, "m2", "7").is_err());
    });
}
