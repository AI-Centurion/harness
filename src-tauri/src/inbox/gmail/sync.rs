//! What changed in the mailbox since the last look, and an email thread as the inbox keeps it.

use std::collections::BTreeMap;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::super::email::Person;
use super::super::store::{ConversationUpdate, MessageUpdate, PersonUpdate, ReadUpTo, Update};
use super::message::{self, Read};
use super::MAILBOX;
use crate::google::api::{CallError, Google};

/// How many of the inbox's newest threads are read at first.
const FIRST_THREADS: &str = "50";
/// Emails with one of these labels are left out: not sent yet, or thrown away.
const LEFT_OUT: [&str; 4] = ["DRAFT", "SPAM", "TRASH", "CHAT"];
/// The labels of Gmail's other inbox tabs.
const OTHER_TABS: [&str; 4] = ["CATEGORY_PROMOTIONS", "CATEGORY_SOCIAL", "CATEGORY_UPDATES", "CATEGORY_FORUMS"];

/// Which new emails open a tab in Collaborate: those in the inbox's Primary tab, all in the inbox, or none.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TabEmails {
    #[default]
    Primary,
    Inbox,
    None,
}

impl TabEmails {
    fn includes(self, email: &Read) -> bool {
        match self {
            TabEmails::None => false,
            TabEmails::Inbox => email.has_label("INBOX"),
            TabEmails::Primary => email.has_label("INBOX") && !OTHER_TABS.iter().any(|tab| email.has_label(tab)),
        }
    }
}

/// Which of a changed thread's emails are new to the user, so may open a tab.
#[derive(Debug, PartialEq)]
pub enum New {
    None,
    These(HashSet<String>),
    All,
}

impl New {
    fn includes(&self, id: &str) -> bool {
        match self {
            New::None => false,
            New::These(ids) => ids.contains(id),
            New::All => true,
        }
    }
}

#[derive(Debug)]
pub struct Changes {
    /// The changed threads' ids.
    pub threads: Vec<(String, New)>,
    /// Where the next look starts.
    pub history_id: String,
}

/// The threads that changed since `history_id`. With none, the newest threads of the inbox, none of them new; so too
/// when Gmail no longer knows that far back, but then what is unread may be new.
pub fn changes(google: &Google, history_id: Option<&str>) -> Result<Changes, CallError> {
    let Some(start) = history_id else { return newest(google, || New::None) };
    match since(google, start) {
        Err(CallError::NotFound(_)) => newest(google, || New::All),
        changes => changes,
    }
}

fn newest(google: &Google, new: impl Fn() -> New) -> Result<Changes, CallError> {
    // Read before the threads, so that nothing that comes in meanwhile is missed.
    let history_id = text(&google.get(&format!("{MAILBOX}/profile"), &[])?["historyId"]);
    let listed = google.get(&format!("{MAILBOX}/threads"), &[("labelIds", "INBOX"), ("maxResults", FIRST_THREADS)])?;
    Ok(Changes { threads: items(&listed["threads"]).map(|t| (text(&t["id"]), new())).collect(), history_id })
}

fn since(google: &Google, start: &str) -> Result<Changes, CallError> {
    let (mut threads, mut history_id, mut page) = (BTreeMap::<String, HashSet<String>>::new(), start.to_string(), String::new());
    loop {
        let mut query = vec![("startHistoryId", start), ("historyTypes", "messageAdded"), ("historyTypes", "labelRemoved")];
        if !page.is_empty() {
            query.push(("pageToken", &page));
        }
        let answer = google.get(&format!("{MAILBOX}/history"), &query)?;
        for change in items(&answer["history"]) {
            for added in items(&change["messagesAdded"]).map(|a| &a["message"]).filter(|m| !is_left_out(m)) {
                threads.entry(text(&added["threadId"])).or_default().insert(text(&added["id"]));
            }
            for read in items(&change["labelsRemoved"]).filter(|l| items(&l["labelIds"]).any(|label| label == "UNREAD")) {
                threads.entry(text(&read["message"]["threadId"])).or_default();
            }
        }
        if let Some(id) = answer["historyId"].as_str() {
            history_id = id.into();
        }
        page = text(&answer["nextPageToken"]);
        if page.is_empty() {
            break;
        }
    }
    let new = |ids: HashSet<String>| if ids.is_empty() { New::None } else { New::These(ids) };
    Ok(Changes { threads: threads.into_iter().map(|(id, added)| (id, new(added))).collect(), history_id })
}

/// The emails of the thread `id`, the oldest first; none when it was deleted.
pub fn thread(google: &Google, id: &str, own: &[String]) -> Result<Vec<Read>, CallError> {
    match google.get(&format!("{MAILBOX}/threads/{id}"), &[("format", "full")]) {
        Ok(thread) => Ok(items(&thread["messages"]).filter(|m| !is_left_out(m)).map(|m| message::read(m, own)).collect()),
        Err(CallError::NotFound(_)) => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// What to save of the thread `id`: first the emails that open no tab, then those that do.
pub fn updates(id: &str, emails: Vec<Read>, new: &New, tab_emails: TabEmails) -> [Update; 2] {
    let Some(first) = emails.first() else { return Default::default() };
    let subject = if first.email.subject.is_empty() { "(no subject)".into() } else { first.email.subject.clone() };
    // All are read up to the one before the first unread.
    let read_up_to = emails.iter().filter(|e| !e.is_read()).map(|e| e.sent_at - 1).min().or(emails.iter().map(|e| e.sent_at).max());
    let opens_tab = |e: &Read| !e.is_read() && !e.is_from_me() && new.includes(&e.id) && tab_emails.includes(e);
    let people = emails.iter().map(|e| person(&e.sender)).collect();
    let (opening, quiet): (Vec<Read>, Vec<Read>) = emails.into_iter().partition(opens_tab);
    let messages = |emails: Vec<Read>| emails.into_iter().map(|e| message_update(id, e)).collect();
    [
        Update {
            people,
            conversations: vec![ConversationUpdate { address: id.into(), name: subject, group: true, muted: None }],
            messages: messages(quiet),
            history: true,
            read_up_to: read_up_to.map(|at| ReadUpTo { conversation: id.into(), at }).into_iter().collect(),
            ..Update::default()
        },
        Update { messages: messages(opening), ..Update::default() },
    ]
}

fn person(p: &Person) -> PersonUpdate {
    let named = !p.name.is_empty();
    PersonUpdate { address: p.address.clone(), name: if named { p.name.clone() } else { p.address.clone() }, placeholder: !named }
}

fn message_update(thread: &str, e: Read) -> MessageUpdate {
    MessageUpdate {
        conversation: thread.into(),
        from_me: e.is_from_me(),
        read: e.is_read() || e.is_from_me(),
        id: e.id,
        sender: e.sender.address,
        kind: "text".into(),
        text: e.text,
        // What the list of conversations shows of an email with no text.
        file_name: e.email.attachments.first().map(|a| a.file_name.clone()).unwrap_or_default(),
        mime: String::new(),
        sent_at: e.sent_at,
        service_data: String::new(),
        email: Some(e.email),
        opens_tab: true,
    }
}

fn is_left_out(message: &Value) -> bool {
    items(&message["labelIds"]).any(|label| LEFT_OUT.iter().any(|l| label == l))
}

fn items(list: &Value) -> impl Iterator<Item = &Value> {
    list.as_array().into_iter().flatten()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}
