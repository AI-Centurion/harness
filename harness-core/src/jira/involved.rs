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

/// The issues of projects `codes` updated in the last `minutes` that involve the user `me` (an account id), each with
/// every comment on it, apps' left out.
pub fn involved_issues(login: &Login, codes: &[String], minutes: i64, me: &str) -> Result<Vec<FoundItem>, String> {
    let codes: Vec<String> = codes.iter().filter(|c| is_project_code(c)).map(|c| format!("\"{c}\"")).collect();
    if codes.is_empty() {
        return Ok(vec![]);
    }
    let jql = format!("project in ({}) AND updated >= -{}m ORDER BY updated DESC", codes.join(", "), minutes.max(1));
    let (found, _) = search(login, &jql, &["summary", "reporter", "assignee", "description"], LIMIT)?;
    let mut items = vec![];
    for raw in found {
        let key = raw["key"].as_str().unwrap_or_default().to_string();
        let url = issue_url(&login.account.site, &key);
        let all = comments(login, &key, &url)?;
        if involves(&raw["fields"], &all, me) {
            items.push(found_item(&raw, key, url, &all, me));
        }
    }
    Ok(items)
}

/// Whether the issue with `fields` and comments `all` involves account `me`.
fn involves(fields: &Value, all: &[Value], me: &str) -> bool {
    fields["reporter"]["accountId"] == me
        || fields["assignee"]["accountId"] == me
        || mentions(&fields["description"]).iter().any(|id| id.as_str() == me)
        || all.iter().any(|c| c["authorId"] == me || c["mentions"].as_array().is_some_and(|m| m.iter().any(|id| id.as_str() == Some(me))))
}

fn found_item(raw: &Value, key: String, url: String, all: &[Value], me: &str) -> FoundItem {
    let comments = all
        .iter()
        .filter(|c| c["authorType"] != "app")
        .map(|c| ThreadComment {
            id: text(&c["id"]),
            author: text(&c["author"]),
            mine: c["authorId"] == me,
            body: text(&c["body"]),
            url: text(&c["url"]),
            created_at: comment_time(&text(&c["created"])),
        })
        .collect();
    FoundItem {
        source: JIRA.into(),
        place: key.split('-').next().unwrap_or_default().to_string(),
        item: key,
        kind: "issue".into(),
        title: text(&raw["fields"]["summary"]),
        url,
        comments,
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}
