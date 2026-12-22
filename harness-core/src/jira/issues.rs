//! Listing issues, reading one with its comments, and adding a comment.

use serde_json::{json, Value};

use super::request::{get, post, Failure};
use super::transitions::is_done;
use super::{document::markdown, document_from_text::document, is_project_code, issue_url, Login};

const FIELDS: &str =
    "summary,description,status,issuetype,priority,assignee,reporter,labels,created";
/// The most issues, or comments, Jira gives in one answer with their fields.
const PAGE: usize = 100;

/// Whose issues a search lists.
#[derive(Clone, Copy, PartialEq)]
pub enum Assigned {
    ToMe,
    /// To someone else, or to nobody.
    NotToMe,
}

pub struct IssuePage {
    /// Each shaped as by `issue`, without its comments.
    pub issues: Vec<Value>,
    /// Whether Jira holds more than these.
    pub more: bool,
}

/// The newest `limit` issues of project `code` that are not done.
pub fn search_issues(
    login: &Login,
    code: &str,
    assigned: Assigned,
    limit: usize,
) -> Result<IssuePage, String> {
    if !is_project_code(code) {
        return Err(format!("{code} is not a Jira project key."));
    }
    let whose = match assigned {
        Assigned::ToMe => "assignee = currentUser()",
        Assigned::NotToMe => "(assignee != currentUser() OR assignee IS EMPTY)",
    };
    let jql = format!(
        "project = \"{code}\" AND statusCategory != Done AND {whose} ORDER BY created DESC"
    );
    let mut page = IssuePage {
        issues: vec![],
        more: true,
    };
    let mut next_page = String::new();
    while page.more && page.issues.len() < limit {
        let size = PAGE.min(limit - page.issues.len()).to_string();
        let mut query = vec![
            ("jql", jql.as_str()),
            ("fields", FIELDS),
            ("maxResults", size.as_str()),
        ];
        if !next_page.is_empty() {
            query.push(("nextPageToken", next_page.as_str()));
        }
        let found = get(login, "/rest/api/3/search/jql", &query)?;
        page.issues.extend(
            found["issues"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|raw| shape(&login.account.site, raw)),
        );
        next_page = text(&found["nextPageToken"]);
        page.more = !next_page.is_empty();
    }
    Ok(page)
}

/// Issue `key` as the pane reads it: `{key, title, url, body, status, done, type, priority, assignee, reporter, labels,
/// created, comments: [{author, body, url, created}], text}`, bodies in Markdown, where `text` is the whole issue as one
/// message (`issue_text`).
pub fn issue(login: &Login, key: &str) -> Result<Value, String> {
    let raw = get(
        login,
        &format!("/rest/api/3/issue/{key}"),
        &[("fields", FIELDS)],
    )?;
    let mut issue = shape(&login.account.site, &raw);
    issue["comments"] = comments(login, key, &text(&issue["url"]))?.into();
    issue["text"] = issue_text(&issue).into();
    Ok(issue)
}

/// Every comment on issue `key`, oldest first.
fn comments(login: &Login, key: &str, url: &str) -> Result<Vec<Value>, Failure> {
    let mut all = vec![];
    loop {
        let (start, size) = (all.len().to_string(), PAGE.to_string());
        let query = [
            ("startAt", start.as_str()),
            ("maxResults", size.as_str()),
            ("orderBy", "created"),
        ];
        let found = get(login, &format!("/rest/api/3/issue/{key}/comment"), &query)?;
        let page = found["comments"].as_array().cloned().unwrap_or_default();
        all.extend(page.iter().map(|c| {
            json!({
                "author": c["author"]["displayName"], "body": markdown(&c["body"]), "created": c["created"],
                "url": format!("{url}?focusedCommentId={}", text(&c["id"])),
            })
        }));
        if page.is_empty() || all.len() as u64 >= found["total"].as_u64().unwrap_or(0) {
            return Ok(all);
        }
    }
}

/// Adds a comment holding `body`, as typed, to issue `key`.
pub fn add_comment(login: &Login, key: &str, body: &str) -> Result<(), String> {
    if body.trim().is_empty() {
        return Err("The comment is empty.".into());
    }
    post(
        login,
        &format!("/rest/api/3/issue/{key}/comment"),
        &json!({ "body": document(body) }),
    )?;
    Ok(())
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn shape(site: &str, raw: &Value) -> Value {
    let fields = &raw["fields"];
    json!({
        "key": raw["key"], "title": fields["summary"], "url": issue_url(site, &text(&raw["key"])),
        "body": markdown(&fields["description"]),
        "status": fields["status"]["name"], "done": is_done(&fields["status"]),
        "type": fields["issuetype"]["name"], "priority": fields["priority"]["name"],
        "assignee": fields["assignee"]["displayName"], "reporter": fields["reporter"]["displayName"],
        "labels": fields["labels"], "created": fields["created"],
    })
}

/// The issue as one message for a ticket: its key, title, link, details, description, then each comment with its author.
fn issue_text(issue: &Value) -> String {
    let mut message = format!(
        "Jira issue {}: {}\n{}\n",
        text(&issue["key"]),
        text(&issue["title"]),
        text(&issue["url"])
    );
    for (label, field) in [
        ("Type", "type"),
        ("Status", "status"),
        ("Priority", "priority"),
        ("Reporter", "reporter"),
    ] {
        if let Some(value) = issue[field].as_str() {
            message += &format!("{label}: {value}\n");
        }
    }
    let labels: Vec<&str> = issue["labels"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !labels.is_empty() {
        message += &format!("Labels: {}\n", labels.join(", "));
    }
    message += &format!("\n{}\n", text(&issue["body"]));
    for comment in issue["comments"].as_array().into_iter().flatten() {
        message += &format!(
            "\nComment by {}:\n{}\n",
            text(&comment["author"]),
            text(&comment["body"])
        );
    }
    message
}
