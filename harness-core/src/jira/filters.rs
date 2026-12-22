//! Narrowing the issues listed of a Jira project: the filters saved with it, their JQL, and asking Jira whether it takes
//! what the user typed.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::request::post;
use super::search::search;
use super::{is_project_code, site::is_issue_key, Login};

/// Which issues of a Jira project to list. An empty field filters nothing; an issue must match all the others.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct IssueFilters {
    pub epic_key: String,
    /// The epic's title when it was picked, to show with its key.
    pub epic_title: String,
    pub search_term: String,
    pub label: String,
    /// A query of the user's own, without an ORDER BY.
    pub jql: String,
}

impl IssueFilters {
    /// The search term and the label as JQL.
    fn text_clauses(&self) -> Vec<String> {
        [("text ~", &self.search_term), ("labels =", &self.label)]
            .into_iter()
            .filter(|(_, value)| !value.is_empty())
            .map(|(test, value)| format!("{test} {}", quote(value)))
            .collect()
    }

    /// Every filter as JQL, to join with AND to a search of Jira project `code`.
    pub(super) fn clauses(&self, login: &Login, code: &str) -> Result<Vec<String>, String> {
        let mut clauses = self.text_clauses();
        if !self.epic_key.is_empty() {
            clauses.push(in_epic(login, code, &self.epic_key)?);
        }
        if !self.jql.is_empty() {
            clauses.push(format!("({})", self.jql));
        }
        Ok(clauses)
    }
}

/// An error unless Jira takes the search term, the label and the user's query, each on its own: so a query cannot close
/// the parentheses `clauses` puts around it, and Jira's error is about the text the user typed.
pub fn check_filters(login: &Login, filters: &IssueFilters) -> Result<(), String> {
    let mut queries = filters.text_clauses();
    if !filters.jql.is_empty() {
        queries.push(filters.jql.clone());
    }
    if queries.is_empty() {
        return Ok(());
    }
    let parsed = post(
        login,
        "/rest/api/3/jql/parse?validation=strict",
        &json!({ "queries": queries }),
    )?;
    let parsed = || parsed["queries"].as_array().into_iter().flatten();
    let errors: Vec<&str> = parsed()
        .flat_map(|query| query["errors"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    if !errors.is_empty() {
        return Err(format!("Jira answered: {}", errors.join(" ")));
    }
    if parsed().any(|query| query["structure"]["orderBy"].is_object()) {
        return Err(
            "Take ORDER BY out of the JQL query: the newest issues are always listed first.".into(),
        );
    }
    Ok(())
}

/// The issues of epic `key` and their sub-tasks, as JQL. Jira's `parentEpic` finds both in company-managed projects only,
/// while `parent` works in every project but one level deep, so the issues with sub-tasks are looked up first.
fn in_epic(login: &Login, code: &str, key: &str) -> Result<String, String> {
    if !is_issue_key(key) {
        return Err(format!("{key} is not a Jira issue key."));
    }
    let jql = format!("project = \"{code}\" AND parent = {key}");
    let (children, _) = search(login, &jql, &["subtasks"], usize::MAX)?;
    let with_subtasks = children.iter().filter(|child| {
        child["fields"]["subtasks"]
            .as_array()
            .is_some_and(|subtasks| !subtasks.is_empty())
    });
    let parents: Vec<&str> = std::iter::once(key)
        .chain(with_subtasks.filter_map(|child| child["key"].as_str()))
        .collect();
    Ok(format!("parent in ({})", parents.join(", ")))
}

/// Every epic of Jira project `code`, newest first: `[{key, title}]`. Found by their level, as Jira lets a site rename
/// the Epic type.
pub fn epics(login: &Login, code: &str) -> Result<Value, String> {
    if !is_project_code(code) {
        return Err(format!("{code} is not a Jira project key."));
    }
    let jql = format!("project = \"{code}\" AND hierarchyLevel = 1 ORDER BY created DESC");
    let (found, _) = search(login, &jql, &["summary"], usize::MAX)?;
    Ok(found
        .iter()
        .map(|raw| json!({ "key": raw["key"], "title": raw["fields"]["summary"] }))
        .collect())
}

/// `value` as a JQL string.
fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
