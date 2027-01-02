//! Reading an email as Microsoft Graph gives it.

use serde_json::Value;

use super::super::email::recipients::answers_go_to;
use super::super::email::thread::ThreadEmail;
use super::super::email::{html, quoted, Attachment, Email, Person};
use super::sync::{text, Folders};

/// What a thread's emails are asked for with.
pub const FIELDS: &str = "id,conversationId,subject,from,toRecipients,ccRecipients,replyTo,receivedDateTime,isRead,isDraft,body,bodyPreview,parentFolderId,inferenceClassification,internetMessageId";
/// The email's attached files, with no content.
pub const ATTACHMENTS: &str = "attachments($select=id,name,size,isInline)";

/// `own`: the addresses the user sends from. `chosen_for_tabs`: whether the user's choice of emails that open a tab
/// includes it.
pub fn read(message: &Value, own: &[String], folders: &Folders, chosen_for_tabs: bool) -> ThreadEmail {
    let people_in = |field: &str| people(&message[field], own);
    let sender = person(&message["from"]["emailAddress"], own).unwrap_or(Person { name: "Unknown sender".into(), address: String::new(), me: false });
    let is_from_me = sender.me || message["parentFolderId"] == folders.sent_items.as_str();
    let (to, cc) = (people_in("toRecipients"), people_in("ccRecipients"));
    let (answered, copied) = answers_go_to(&sender, is_from_me, &to, &cc, people_in("replyTo"));
    let subject = text(&message["subject"]).split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = body(&message["body"]).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| text(&message["bodyPreview"]));
    let (own_text, quoted) = quoted::split(&subject, &whole);
    ThreadEmail {
        id: text(&message["id"]),
        sender,
        sent_at: time(&message["receivedDateTime"]),
        text: own_text,
        email: Email {
            subject,
            recipients: to.into_iter().chain(cc).collect(),
            quoted,
            attachments: attachments(&message["attachments"]),
            reply_to: answered,
            reply_all_cc: copied,
            message_id: text(&message["internetMessageId"]),
            // Graph names the emails a reply answers itself.
            references: String::new(),
        },
        is_read: message["isRead"] != false,
        is_from_me,
        chosen_for_tabs,
    }
}

/// A time Graph gives, such as `2027-05-03T10:05:00Z`, in seconds since 1970; 0 when there is none.
pub fn time(value: &Value) -> i64 {
    value.as_str().and_then(harness_core::timers::parse_time).map_or(0, |t| t.timestamp())
}

/// What the email says: Graph gives its body as HTML or as text.
fn body(body: &Value) -> Option<String> {
    let content = body["content"].as_str()?;
    Some(if body["contentType"] == "html" { html::to_text(content) } else { content.replace("\r\n", "\n") })
}

fn people(list: &Value, own: &[String]) -> Vec<Person> {
    list.as_array().into_iter().flatten().filter_map(|r| person(&r["emailAddress"], own)).collect()
}

/// `{ "name": …, "address": … }`, with no name when it is only the address. A space or line break in the address
/// leaves it out, as a header would have it.
fn person(address: &Value, own: &[String]) -> Option<Person> {
    let (name, address) = (text(&address["name"]), text(&address["address"]));
    if !address.contains('@') || address.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let me = own.iter().any(|a| a.eq_ignore_ascii_case(&address));
    Some(Person { name: if name.eq_ignore_ascii_case(&address) { String::new() } else { name.trim().to_string() }, address, me })
}

/// The files attached to the email; not the pictures its text shows.
fn attachments(list: &Value) -> Vec<Attachment> {
    let files = list.as_array().into_iter().flatten().filter(|a| a["isInline"] != true);
    files.map(|a| Attachment { part: text(&a["id"]), file_name: text(&a["name"]), size: a["size"].as_i64().unwrap_or(0) }).collect()
}
