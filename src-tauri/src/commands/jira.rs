//! Connecting to Jira in Settings, and the Jira projects listed in each project's sidebar.

pub(crate) mod issues;

use harness_core::jira::{
    check_filters, epics, is_project_code, search_projects, Account, IssueFilters,
};
use serde_json::Value;
use tauri::State;

use crate::{db, jira, with_db, Db};

/// The connected account; null when Jira is not connected.
#[tauri::command(async)]
pub(crate) fn jira_account(db: State<Db>) -> Result<Option<Account>, String> {
    jira::account(&db)
}

/// Checks the sign-in with Jira, and saves it when Jira takes it.
#[tauri::command(async)]
pub(crate) fn connect_jira(
    db: State<Db>,
    site: String,
    email: String,
    token: String,
) -> Result<Account, String> {
    jira::connect(&db, &site, &email, &token)
}

#[tauri::command(async)]
pub(crate) fn disconnect_jira(db: State<Db>) -> Result<(), String> {
    jira::disconnect(&db)
}

/// The Jira projects whose name or key holds `search`, for the user to pick one to add: `[{code, name}]`.
#[tauri::command(async)]
pub(crate) fn search_jira_projects(db: State<Db>, search: String) -> Result<Value, String> {
    search_projects(&jira::login(&db)?, &search)
}

/// Every epic of Jira project `code`, for the user to pick one to filter by: `[{key, title}]`.
#[tauri::command(async)]
pub(crate) fn jira_epics(db: State<Db>, code: String) -> Result<Value, String> {
    epics(&jira::login(&db)?, &code)
}

/// The Jira projects of the connected site added to `project`; none when Jira is not connected.
#[tauri::command(async)]
pub(crate) fn jira_projects(
    db: State<Db>,
    project: String,
) -> Result<Vec<db::JiraProject>, String> {
    let Some(account) = jira::account(&db)? else {
        return Ok(vec![]);
    };
    with_db(&db, |c| db::jira_projects(c, &project, &account.site))
}

/// Lists Jira project `code` under `project`, once Jira takes `filters`.
#[tauri::command(async)]
pub(crate) fn add_jira_project(
    db: State<Db>,
    project: String,
    code: String,
    name: String,
    filters: IssueFilters,
) -> Result<(), String> {
    if !is_project_code(&code) {
        return Err(format!("{code} is not a Jira project key."));
    }
    let site = connected_site(&db)?;
    check_with_jira(&db, &filters)?;
    with_db(&db, |c| {
        db::add_jira_project(c, &project, &site, &code, &name, &filters)
    })
}

/// Replaces the filters of a Jira project added before, once Jira takes them.
#[tauri::command(async)]
pub(crate) fn set_jira_project_filters(
    db: State<Db>,
    project: String,
    code: String,
    filters: IssueFilters,
) -> Result<(), String> {
    let site = connected_site(&db)?;
    check_with_jira(&db, &filters)?;
    with_db(&db, |c| {
        db::set_jira_project_filters(c, &project, &site, &code, &filters)
    })
}

#[tauri::command(async)]
pub(crate) fn remove_jira_project(
    db: State<Db>,
    project: String,
    code: String,
) -> Result<(), String> {
    let site = connected_site(&db)?;
    with_db(&db, |c| db::remove_jira_project(c, &project, &site, &code))
}

/// Asks Jira about `filters`; no filters need no Jira, so they can be cleared without it.
fn check_with_jira(db: &Db, filters: &IssueFilters) -> Result<(), String> {
    if *filters == IssueFilters::default() {
        return Ok(());
    }
    check_filters(&jira::login(db)?, filters)
}

fn connected_site(db: &Db) -> Result<String, String> {
    Ok(jira::account(db)?.ok_or("Jira is not connected.")?.site)
}
