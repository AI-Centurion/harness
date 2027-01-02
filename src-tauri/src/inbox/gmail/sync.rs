//! What changed in the mailbox since the last look, and an email thread as the inbox keeps it.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::super::email::thread::{self, New};
use super::super::store::Update;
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
    Ok(Changes { threads: threads.into_iter().map(|(id, added)| (id, New::from_ids(added))).collect(), history_id })
}

/// The emails of the thread `id`, the oldest first; none when it was deleted.
pub fn thread(google: &Google, id: &str, own: &[String]) -> Result<Vec<Read>, CallError> {
    match google.get(&format!("{MAILBOX}/threads/{id}"), &[("format", "full")]) {
        Ok(thread) => Ok(items(&thread["messages"]).filter(|m| !is_left_out(m)).map(|m| message::read(m, own)).collect()),
        Err(CallError::NotFound(_)) => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// What to save of the thread `id` (email/thread.rs).
pub fn updates(id: &str, emails: Vec<Read>, new: &New, tab_emails: TabEmails) -> [Update; 2] {
    thread::updates(id, emails.into_iter().map(|e| e.into_thread_email(|e| tab_emails.includes(e))).collect(), new)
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
