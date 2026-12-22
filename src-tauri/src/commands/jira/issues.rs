//! The Jira issues the sidebar lists, and the Jira issue pane: its details, comments and Triage button.

use harness_core::jira::{add_comment, issue, issue_key, search_issues, Assigned, IssueFilters};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager, State};

use crate::commands::issues::{save_view, saved_view};
use crate::commands::queue::{record_add, spawn_triager, write_then_triage};
use crate::{db, jira, with_db, Db};

/// The newest `limit` issues of Jira project `code` that are not done and match `filters`, less those with a live
/// ticket: `{issues: [{key, title, url}], more}`. They are the user's, or with `others` everyone else's and nobody's. Each is
/// saved, so its pane opens at once.
#[tauri::command(async)]
pub(crate) fn jira_issues(
    db: State<Db>,
    code: String,
    others: bool,
    filters: IssueFilters,
    limit: usize,
) -> Result<Value, String> {
    let assigned = if others {
        Assigned::NotToMe
    } else {
        Assigned::ToMe
    };
    let page = search_issues(&jira::login(&db)?, &code, assigned, &filters, limit)?;
    let listed = with_db(&db, |c| {
        let taken = db::taken_jira_urls(c)?;
        let mut listed = vec![];
        for issue in &page.issues {
            let url = issue["url"].as_str().unwrap_or_default();
            db::save_listed_issue(c, url, &issue.to_string())?;
            if !taken.iter().any(|t| t == url) {
                listed.push(json!({ "key": issue["key"], "title": issue["title"], "url": url }));
            }
        }
        Ok(listed)
    })?;
    Ok(json!({ "issues": listed, "more": page.more }))
}

/// The issue at `url` as last fetched, for the pane to show at once: without `comments` when only a list gave it, and
/// null when nothing did.
#[tauri::command(async)]
pub(crate) fn saved_jira_issue(db: State<Db>, url: String) -> Result<Option<Value>, String> {
    saved_view(&db, &url)
}

/// The issue at `url` with its comments, fetched from Jira and saved for `saved_jira_issue`.
#[tauri::command(async)]
pub(crate) fn jira_issue(db: State<Db>, url: String) -> Result<Value, String> {
    fetch(&db, &url)
}

fn fetch(db: &Db, url: &str) -> Result<Value, String> {
    let login = jira::login(db)?;
    let issue = issue(&login, issue_key(&login.account.site, url)?)?;
    save_view(db, &issue)?;
    Ok(issue)
}

#[tauri::command(async)]
pub(crate) fn comment_on_jira_issue(
    db: State<Db>,
    url: String,
    body: String,
) -> Result<(), String> {
    let login = jira::login(&db)?;
    add_comment(&login, issue_key(&login.account.site, &url)?, &body)
}

/// Adds the issue at `url` to `project`'s queue as a task linked to it, and starts its triager. Nothing is written to
/// Jira.
#[tauri::command]
pub(crate) async fn triage_jira_issue(
    app: AppHandle,
    project: String,
    url: String,
) -> Result<(), String> {
    write_then_triage(
        app,
        move |app| {
            let db = app.state::<Db>();
            let issue = fetch(&db, &url)?;
            let url = issue["url"].as_str().unwrap_or_default();
            if let Some(id) = with_db(&db, |c| db::live_jira_item(c, url))? {
                return Err(format!("T{id} already tracks this issue."));
            }
            let (id, session) = record_add(
                &db,
                &project,
                issue["text"].as_str().unwrap_or_default(),
                &[],
                false,
            )?;
            with_db(&db, |c| db::set_jira_url(c, id, url))?;
            Ok((id, session))
        },
        spawn_triager,
    )
    .await
}
