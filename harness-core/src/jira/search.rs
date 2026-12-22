//! Searching Jira's issues with JQL, a page at a time.

use serde_json::{json, Value};

use super::request::{post, Failure};
use super::Login;

/// The most issues Jira gives in one answer with their fields.
const PAGE: usize = 100;

/// The first `limit` issues `jql` finds, each with `fields` as Jira gives them, and whether Jira holds more. Posted, as
/// a query that names many issues is too long for an address.
pub(super) fn search(
    login: &Login,
    jql: &str,
    fields: &[&str],
    limit: usize,
) -> Result<(Vec<Value>, bool), Failure> {
    let mut issues = vec![];
    let mut more = true;
    let mut next_page = Value::Null;
    while more && issues.len() < limit {
        let mut query =
            json!({ "jql": jql, "fields": fields, "maxResults": PAGE.min(limit - issues.len()) });
        if !next_page.is_null() {
            query["nextPageToken"] = next_page;
        }
        let mut found = post(login, "/rest/api/3/search/jql", &query)?;
        if let Some(page) = found["issues"].as_array_mut() {
            issues.append(page);
        }
        next_page = found["nextPageToken"].take();
        more = !next_page.is_null();
    }
    Ok((issues, more))
}
