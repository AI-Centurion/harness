//! The Jira issues that involve the user, with their comments, for the comment threads (db/comment_threads.rs). JQL
//! finds issues by reporter and assignee but not by who commented on them or who their text mentions, so the search
//! takes every issue of the projects updated lately and keeps those where the user's account id is the reporter's,
//! the assignee's, a comment's author's or mentioned in the description or a comment.

use serde_json::Value;

use super::issues::{comments, mentions};
use super::request::get;
use super::search::search;
use super::{is_project_code, issue_url, Login};
use crate::db::{comment_time, FoundItem, ThreadComment, JIRA};

/// The most issues one look reads.
const LIMIT: usize = 200;

/// The signed-in user's account id.
pub fn my_account_id(login: &Login) -> Result<String, String> {
    let me = get(login, "/rest/api/3/myself", &[])?;
    me["accountId"].as_str().map(String::from).ok_or_else(|| "Jira gave no account id for the signed-in user.".into())
}

/// How long before `since` a search still looks, for an update Jira's search index has not taken in yet.
const SEARCH_LAG_MINUTES: i64 = 10;

/// The issues of projects `codes` updated since `since` (UTC, as db.rs's `NOW`) that involve the user `me` (an account
/// id), each with every comment on it, apps' left out. The search asks for the minutes since then, as JQL reads a date
/// in the user's own time zone.
pub fn involved_issues(login: &Login, codes: &[String], since: &str, me: &str) -> Result<Vec<FoundItem>, String> {
    let codes: Vec<String> = codes.iter().filter(|c| is_project_code(c)).map(|c| format!("\"{c}\"")).collect();
    if codes.is_empty() {
        return Ok(vec![]);
    }
    let from = chrono::DateTime::parse_from_rfc3339(since).map_err(|e| format!("{since} is not a time: {e}"))?;
    let minutes = (chrono::Utc::now() - from.to_utc()).num_minutes() + SEARCH_LAG_MINUTES;
    let jql = format!("project in ({}) AND updated >= -{minutes}m ORDER BY updated DESC", codes.join(", "));
    let (found, _) = search(login, &jql, &["summary", "reporter", "assignee", "description"], LIMIT)?;
    let mut items = vec![];
    for raw in found {
        let key = raw["key"].as_str().unwrap_or_default().to_string();
        let url = issue_url(&login.account.site, &key);
        let jira_comments = comments(login, &key, &url)?;
        if involves(&raw["fields"], &jira_comments, me) {
            items.push(found_item(&raw, key, url, &jira_comments, me));
        }
    }
    Ok(items)
}

/// Whether the issue with `fields` and comments `jira_comments` involves account `me`.
fn involves(fields: &Value, jira_comments: &[Value], me: &str) -> bool {
    fields["reporter"]["accountId"] == me
        || fields["assignee"]["accountId"] == me
        || mentions(&fields["description"]).iter().any(|id| id.as_str() == me)
        || jira_comments.iter().any(|c| c["authorId"] == me || mentions_account(c, me))
}

/// Whether Jira comment `comment`, as `comments` gives it, mentions account `me`.
fn mentions_account(comment: &Value, me: &str) -> bool {
    comment["mentions"].as_array().is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(me)))
}

/// Every comment on issue `key`, apps' left out, read now; `me`: the user's account id.
pub fn issue_comments(login: &Login, key: &str, me: &str) -> Result<Vec<ThreadComment>, String> {
    Ok(thread_comments(&comments(login, key, &issue_url(&login.account.site, key))?, me))
}

fn found_item(raw: &Value, key: String, url: String, jira_comments: &[Value], me: &str) -> FoundItem {
    FoundItem {
        source: JIRA.into(),
        place: key.split('-').next().unwrap_or_default().to_string(),
        item: key,
        kind: "issue".into(),
        title: text(&raw["fields"]["summary"]),
        url,
        comments: thread_comments(jira_comments, me),
    }
}

/// Jira's comments `jira_comments`, as `comments` gives them, as thread comments, apps' left out.
fn thread_comments(jira_comments: &[Value], me: &str) -> Vec<ThreadComment> {
    jira_comments.iter()
        .filter(|c| c["authorType"] != "app")
        .map(|c| ThreadComment {
            id: text(&c["id"]),
            author: text(&c["author"]),
            mine: c["authorId"] == me,
            body: text(&c["body"]),
            url: text(&c["url"]),
            created_at: comment_time(&text(&c["created"])),
        })
        .collect()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
