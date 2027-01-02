//! An email thread as the inbox keeps it, whichever service it came from: one conversation named by its subject, whose
//! new unread emails may open its tab.

use std::collections::HashSet;

use super::super::store::{ConversationUpdate, MessageUpdate, PersonUpdate, ReadUpTo, Update};
use super::{Email, Person};

/// One email of a thread, as its service read it.
pub struct ThreadEmail {
    pub id: String,
    pub sender: Person,
    /// In seconds since 1970.
    pub sent_at: i64,
    pub text: String,
    pub email: Email,
    pub is_read: bool,
    pub is_from_me: bool,
    /// Whether the user's choice of emails that open a tab includes it, such as Gmail's Primary tab.
    pub chosen_for_tabs: bool,
}

/// Which of a changed thread's emails are new to the user, so may open a tab.
#[derive(Debug, PartialEq, Clone)]
pub enum New {
    None,
    These(HashSet<String>),
    All,
}

impl New {
    /// `These` the ids, or `None` when there are none.
    pub fn from_ids(ids: HashSet<String>) -> New {
        if ids.is_empty() { New::None } else { New::These(ids) }
    }

    fn includes(&self, id: &str) -> bool {
        match self {
            New::None => false,
            New::These(ids) => ids.contains(id),
            New::All => true,
        }
    }
}

/// What to save of the thread `id`, its emails the oldest first: first the emails that open no tab, then those that do.
pub fn updates(id: &str, emails: Vec<ThreadEmail>, new: &New) -> [Update; 2] {
    let Some(first) = emails.first() else { return Default::default() };
    let subject = if first.email.subject.is_empty() { "(no subject)".into() } else { first.email.subject.clone() };
    // All are read up to the one before the first unread.
    let read_up_to = emails.iter().filter(|e| !e.is_read).map(|e| e.sent_at - 1).min().or(emails.iter().map(|e| e.sent_at).max());
    let opens_tab = |e: &ThreadEmail| !e.is_read && !e.is_from_me && new.includes(&e.id) && e.chosen_for_tabs;
    let people = emails.iter().map(|e| person(&e.sender)).collect();
    let (opening, quiet): (Vec<ThreadEmail>, Vec<ThreadEmail>) = emails.into_iter().partition(opens_tab);
    let messages = |emails: Vec<ThreadEmail>| emails.into_iter().map(|e| message_update(id, e)).collect();
    [
        Update {
            people,
            conversations: vec![ConversationUpdate { address: id.into(), name: subject, group: true }],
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

fn message_update(thread: &str, e: ThreadEmail) -> MessageUpdate {
    MessageUpdate {
        conversation: thread.into(),
        from_me: e.is_from_me,
        read: e.is_read || e.is_from_me,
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
    }
}
