//! Reading an email as Gmail's API gives it (`format=full`).

use ct_codecs::{Base64UrlSafeNoPadding, Decoder};
use serde_json::Value;

use super::super::email::{Attachment, Email, Person};
use super::{html, people, quoted};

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

/// Who a reply goes to, and who else a reply to all is copied to: the sender, or for the user's own email the people
/// it went to.
fn answers_go_to(sender: &Person, is_from_me: bool, to: &[Person], cc: &[Person], reply_to: Vec<Person>) -> (Vec<Person>, Vec<Person>) {
    let (answered, others): (Vec<Person>, Vec<Person>) = if is_from_me {
        (to.to_vec(), cc.to_vec())
    } else {
        let sender = if reply_to.is_empty() { vec![sender.clone()] } else { reply_to };
        (sender, to.iter().chain(cc).cloned().collect())
    };
    let mut answered = without_repeats(answered, &[]);
    if answered.iter().any(|p| !p.me) {
        answered.retain(|p| !p.me);
    }
    let mut copied = without_repeats(others, &answered);
    copied.retain(|p| !p.me);
    (answered, copied)
}

/// The first of each address, leaving out those in `taken`.
fn without_repeats(people: Vec<Person>, taken: &[Person]) -> Vec<Person> {
    let mut kept: Vec<Person> = Vec::new();
    for p in people {
        if !p.address.is_empty() && !taken.iter().chain(&kept).any(|k| k.address.eq_ignore_ascii_case(&p.address)) {
            kept.push(p);
        }
    }
    kept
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
