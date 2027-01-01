//! Jira Cloud's REST API, version 3: signing in with an email and an API token, listing projects and issues, reading
//! an issue with its comments, adding a comment and marking an issue done.

mod document;
mod document_from_text;
mod filters;
mod involved;
mod issues;
mod projects;
mod request;
mod search;
mod sign_in;
mod site;
mod transitions;

#[cfg(test)]
mod tests;

pub use filters::{check_filters, epics, IssueFilters};
pub use involved::{involved_issues, issue_comments, my_account_id};
pub use issues::{add_comment, issue, search_issues, Assigned, IssuePage};
pub use projects::search_projects;
pub use sign_in::sign_in;
pub use site::{is_project_code, issue_key, issue_url};
pub use transitions::mark_done;

use serde::{Deserialize, Serialize};

/// Who is signed in, and where. The API token is not part of it: it lives in the Keychain (`accounts::jira_token`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// The site's address, such as `https://acme.atlassian.net`.
    pub site: String,
    pub email: String,
    /// The user's name in Jira.
    pub name: String,
    /// Where requests go: the site itself, or Atlassian's gateway for a token limited to some scopes, which the site
    /// does not take.
    pub api: String,
}

/// An account with its token: what each request needs.
pub struct Login {
    pub account: Account,
    pub token: String,
}
