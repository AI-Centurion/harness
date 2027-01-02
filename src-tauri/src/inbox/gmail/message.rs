//! Reading an email as Gmail's API gives it (`format=full`).

use ct_codecs::{Base64UrlSafeNoPadding, Decoder};
use serde_json::Value;

use super::super::email::recipients::answers_go_to;
use super::super::email::thread::ThreadEmail;
use super::super::email::{html, quoted, Attachment, Email, Person};
use super::people;

/// An email as the inbox keeps it.
pub struct Read {
    pub id: String,
    pub labels: Vec<String>,
    pub sender: Person,
    /// In seconds since 1970.
    pub sent_at: i64,
    pub text: String,
    pub email: Email,
}

impl Read {
    pub fn has_label(&self, label: &str) -> bool {
        self.labels.iter().any(|l| l == label)
    }

    pub fn is_from_me(&self) -> bool {
        self.has_label("SENT")
    }

    pub fn is_read(&self) -> bool {
        !self.has_label("UNREAD")
    }

    /// The email as any email service's thread has it. `chosen_for_tabs`: whether the user's choice of emails that
    /// open a tab includes it.
    pub fn into_thread_email(self, chosen_for_tabs: impl FnOnce(&Read) -> bool) -> ThreadEmail {
        let (is_read, is_from_me, chosen_for_tabs) = (self.is_read(), self.is_from_me(), chosen_for_tabs(&self));
        ThreadEmail { id: self.id, sender: self.sender, sent_at: self.sent_at, text: self.text, email: self.email, is_read, is_from_me, chosen_for_tabs }
    }
}

/// `own`: the addresses the user sends from.
pub fn read(message: &Value, own: &[String]) -> Read {
    let payload = &message["payload"];
    let people_in = |name: &str| people::in_header(&header(payload, name), own);
    let sender = people_in("From").into_iter().next().unwrap_or(Person { name: "Unknown sender".into(), address: String::new(), me: false });
    let labels: Vec<String> = message["labelIds"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
    let (to, cc, reply_to) = (people_in("To"), people_in("Cc"), people_in("Reply-To"));
    let is_from_me = labels.iter().any(|l| l == "SENT");
    let (answered, copied) = answers_go_to(&sender, is_from_me, &to, &cc, reply_to);
    let subject = header(payload, "Subject").split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = text_of(payload).filter(|t| !t.trim().is_empty()).unwrap_or_else(|| html::to_text(message["snippet"].as_str().unwrap_or_default()));
    let (text, quoted) = quoted::split(&subject, &whole);
    Read {
        id: message["id"].as_str().unwrap_or_default().into(),
        labels,
        sender,
        sent_at: message["internalDate"].as_str().and_then(|ms| ms.parse::<i64>().ok()).unwrap_or(0) / 1000,
        text,
        email: Email {
            subject,
            recipients: to.into_iter().chain(cc).collect(),
            quoted,
            attachments: attachments(payload),
            reply_to: answered,
            reply_all_cc: copied,
            message_id: header(payload, "Message-ID"),
            references: header(payload, "References"),
        },
    }
}

fn header(part: &Value, name: &str) -> String {
    let found = part["headers"].as_array().into_iter().flatten().find(|h| h["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name)));
    found.and_then(|h| h["value"].as_str()).unwrap_or_default().to_string()
}

fn is_file(part: &Value) -> bool {
    part["filename"].as_str().is_some_and(|name| !name.is_empty())
}

/// What `part` says, the plain text when it comes as both that and HTML.
fn text_of(part: &Value) -> Option<String> {
    if is_file(part) {
        return None;
    }
    let inside: Vec<&Value> = part["parts"].as_array().into_iter().flatten().collect();
    let said = |part: &&Value| text_of(part).filter(|t| !t.trim().is_empty());
    match part["mimeType"].as_str().unwrap_or_default() {
        "text/plain" => data(part).map(|d| String::from_utf8_lossy(&d).replace("\r\n", "\n")),
        "text/html" => data(part).map(|d| html::to_text(&String::from_utf8_lossy(&d))),
        "multipart/alternative" => inside.iter().find(|p| p["mimeType"] == "text/plain").and_then(said).or_else(|| inside.iter().rev().find_map(said)),
        kind if kind.starts_with("multipart/") => Some(inside.iter().filter_map(said).collect::<Vec<_>>().join("\n\n")),
        _ => None,
    }
}

/// The content that comes with `part` itself; a large file's comes on its own (attachments.rs).
pub fn data(part: &Value) -> Option<Vec<u8>> {
    decoded(part["body"]["data"].as_str()?)
}

/// Gmail's base64, with or without padding.
pub fn decoded(data: &str) -> Option<Vec<u8>> {
    Base64UrlSafeNoPadding::decode_to_vec(data.trim_end_matches('='), None).ok()
}

fn attachments(part: &Value) -> Vec<Attachment> {
    let own = is_file(part).then(|| Attachment {
        part: part["partId"].as_str().unwrap_or_default().into(),
        file_name: part["filename"].as_str().unwrap_or_default().into(),
        size: part["body"]["size"].as_i64().unwrap_or(0),
    });
    own.into_iter().chain(part["parts"].as_array().into_iter().flatten().flat_map(attachments)).collect()
}

/// The part named `id`, as `attachments` names it.
pub fn part<'a>(from: &'a Value, id: &str) -> Option<&'a Value> {
    if from["partId"] == id {
        return Some(from);
    }
    from["parts"].as_array()?.iter().find_map(|p| part(p, id))
}
