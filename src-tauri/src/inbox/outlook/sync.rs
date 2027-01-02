//! What changed in the mailbox since the last look, by Graph's delta query on each followed folder, and the emails of
//! one thread.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::super::email::thread::{New, ThreadEmail};
use super::message;
use crate::microsoft::api::{segment, CallError, Graph};

/// The folders followed, by their well-known names: the inbox, and sent items, so that a reply written elsewhere shows
/// in its thread.
pub const FOLLOWED: [&str; 2] = [INBOX, SENT_ITEMS];
const INBOX: &str = "inbox";
const SENT_ITEMS: &str = "sentitems";
/// Emails in these folders are left out of a thread: not sent yet, or thrown away.
const LEFT_OUT: [&str; 3] = ["drafts", "deleteditems", "junkemail"];
/// How many of the inbox's newest threads are read at first.
const FIRST_THREADS: usize = 50;
/// What the delta query asks for of each changed email.
const CHANGED: &str = "conversationId,receivedDateTime,isDraft";

/// The ids of the folders that matter, which differ in each mailbox.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct Folders {
    pub inbox: String,
    pub sent_items: String,
    pub left_out: Vec<String>,
}

pub fn folders(graph: &Graph) -> Result<Folders, CallError> {
    let id = |name: &str| -> Result<String, CallError> { Ok(text(&graph.get(&format!("/me/mailFolders/{name}"), &[("$select", "id")])?["id"])) };
    Ok(Folders { inbox: id(INBOX)?, sent_items: id(SENT_ITEMS)?, left_out: LEFT_OUT.iter().map(|name| id(name)).collect::<Result<_, _>>()? })
}

/// A thread with changes.
#[derive(Debug, PartialEq)]
pub struct ChangedThread {
    /// Its `conversationId`.
    pub id: String,
    pub new: New,
    /// Whether it is read even when the inbox does not have it and nothing in it is new: it is among the newest of a
    /// fresh look at the inbox.
    pub read_anyway: bool,
}

#[derive(Debug)]
pub struct Changes {
    pub threads: Vec<ChangedThread>,
    /// Where the next look at each folder starts.
    pub delta_links: BTreeMap<String, String>,
}

/// One changed email, as the delta query gives it.
struct Changed {
    id: String,
    thread: String,
    received_at: i64,
}

/// The threads that changed since `delta_links`. A folder with no link yet is looked at afresh: the emails received
/// since `first_since` and the newest threads of the inbox, none of them new. So too when Graph no longer knows the
/// link, but then what is unread may be new. `known` says whether the inbox has an email already.
pub fn changes(graph: &Graph, delta_links: &BTreeMap<String, String>, first_since: &str, known: &dyn Fn(&str) -> Result<bool, String>) -> Result<Changes, CallError> {
    let mut threads: BTreeMap<String, ChangedThread> = BTreeMap::new();
    let mut links = BTreeMap::new();
    for folder in FOLLOWED {
        let (changed, link, fresh) = match delta_links.get(folder) {
            Some(link) => match delta(graph, Start::Link(link)) {
                Err(CallError::NotFound(_)) => delta(graph, Start::Folder(folder, first_since)).map(|(c, l)| (c, l, Some(New::All))),
                result => result.map(|(c, l)| (c, l, None)),
            },
            None => delta(graph, Start::Folder(folder, first_since)).map(|(c, l)| (c, l, Some(New::None))),
        }?;
        links.insert(folder.to_string(), link);
        match fresh {
            Some(new) if folder == INBOX => newest(changed).into_iter().for_each(|id| add(&mut threads, ChangedThread { id, new: new.clone(), read_anyway: true })),
            Some(_) => {}
            None => {
                for email in changed {
                    let new = if known(&email.id)? { New::None } else { New::These(HashSet::from([email.id])) };
                    add(&mut threads, ChangedThread { id: email.thread, new, read_anyway: false });
                }
            }
        }
    }
    Ok(Changes { threads: threads.into_values().collect(), delta_links: links })
}

/// Adds `thread` to `threads`, with what is new in both.
fn add(threads: &mut BTreeMap<String, ChangedThread>, thread: ChangedThread) {
    let Some(there) = threads.get_mut(&thread.id) else {
        threads.insert(thread.id.clone(), thread);
        return;
    };
    there.read_anyway |= thread.read_anyway;
    there.new = match (std::mem::replace(&mut there.new, New::None), thread.new) {
        (New::All, _) | (_, New::All) => New::All,
        (New::These(mut a), New::These(b)) => {
            a.extend(b);
            New::These(a)
        }
        (New::These(ids), New::None) | (New::None, New::These(ids)) => New::These(ids),
        (New::None, New::None) => New::None,
    };
}

/// The ids of the threads of the newest `FIRST_THREADS` emails' threads, the newest first.
fn newest(mut changed: Vec<Changed>) -> Vec<String> {
    changed.sort_by_key(|e| std::cmp::Reverse(e.received_at));
    let mut ids: Vec<String> = Vec::new();
    for email in changed {
        if ids.len() == FIRST_THREADS {
            break;
        }
        if !ids.contains(&email.thread) {
            ids.push(email.thread);
        }
    }
    ids
}

enum Start<'a> {
    /// A folder's well-known name, and the time of the oldest email to read.
    Folder(&'a str, &'a str),
    Link(&'a str),
}

/// The emails that changed, and the delta link for the next look.
fn delta(graph: &Graph, start: Start) -> Result<(Vec<Changed>, String), CallError> {
    let mut page = match start {
        Start::Folder(folder, since) => {
            let since = format!("receivedDateTime ge {since}");
            graph.get(&format!("/me/mailFolders/{folder}/messages/delta"), &[("$select", CHANGED), ("$filter", &since)])?
        }
        Start::Link(link) => graph.follow(link)?,
    };
    let mut changed = Vec::new();
    loop {
        let emails = items(&page["value"]).filter(|m| m.get("@removed").is_none() && m["isDraft"] != true);
        changed.extend(emails.map(|m| Changed { id: text(&m["id"]), thread: text(&m["conversationId"]), received_at: message::time(&m["receivedDateTime"]) }));
        if let Some(link) = page["@odata.deltaLink"].as_str() {
            return Ok((changed, link.to_string()));
        }
        let next = page["@odata.nextLink"].as_str().ok_or_else(|| CallError::Other("Microsoft's list of changes ended without a link to the next.".into()))?;
        page = graph.follow(next)?;
    }
}

/// The emails of the thread `id`, the oldest first, leaving out drafts and those thrown away; none once all are deleted.
pub fn thread(graph: &Graph, id: &str, own: &[String], folders: &Folders, chosen_for_tabs: &dyn Fn(&Value) -> bool) -> Result<Vec<ThreadEmail>, CallError> {
    let filter = format!("conversationId eq '{}'", id.replace('\'', "''"));
    let query = [("$filter", filter.as_str()), ("$select", message::FIELDS), ("$expand", message::ATTACHMENTS)];
    let mut page = graph.get("/me/messages", &query)?;
    let mut emails = Vec::new();
    loop {
        let kept = items(&page["value"]).filter(|m| m["isDraft"] != true && !folders.left_out.iter().any(|f| m["parentFolderId"] == f.as_str()));
        emails.extend(kept.map(|m| message::read(m, own, folders, chosen_for_tabs(m))));
        let Some(next) = page["@odata.nextLink"].as_str() else { break };
        page = graph.follow(next)?;
    }
    // Graph cannot sort what it filters by conversation.
    emails.sort_by_key(|e| e.sent_at);
    Ok(emails)
}

/// The address of the email `id`.
pub fn email_path(id: &str) -> String {
    format!("/me/messages/{}", segment(id))
}

fn items(list: &Value) -> impl Iterator<Item = &Value> {
    list.as_array().into_iter().flatten()
}

pub fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().into()
}
