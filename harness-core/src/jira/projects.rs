//! The Jira projects the user can see.

use serde_json::{json, Value};

use super::{request::get, Login};

/// Up to 50 projects whose name or key holds `search`, by name: `[{code, name}]`, where `code` is Jira's project key.
pub fn search_projects(login: &Login, search: &str) -> Result<Value, String> {
    let mut query = vec![("maxResults", "50"), ("orderBy", "name")];
    if !search.trim().is_empty() {
        query.push(("query", search.trim()));
    }
    let found = get(login, "/rest/api/3/project/search", &query)?;
    let projects = found["values"].as_array().into_iter().flatten();
    Ok(projects
        .map(|p| json!({ "code": p["key"], "name": p["name"] }))
        .collect())
}
