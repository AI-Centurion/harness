//! The Jira projects listed in each Harness project's sidebar.

use super::*;
use crate::jira::IssueFilters;

#[derive(Debug, PartialEq, Serialize)]
pub struct JiraProject {
    /// Jira's project key, such as `ABC`.
    pub code: String,
    pub name: String,
    pub filters: IssueFilters,
}

/// Lists Jira project `code` of `site` under `project`, narrowed by `filters`; one listed already takes the new name and
/// filters.
pub fn add_jira_project(
    conn: &Connection,
    project: &str,
    site: &str,
    code: &str,
    name: &str,
    filters: &IssueFilters,
) -> Result<(), String> {
    let sql = format!(
        "INSERT INTO jira_projects (project_id, site, code, name, added_at) VALUES (?1, ?2, ?3, ?4, {NOW})
         ON CONFLICT (project_id, site, code) DO UPDATE SET name = excluded.name"
    );
    conn.execute(&sql, params![project, site, code, name])
        .map_err(err)?;
    set_jira_project_filters(conn, project, site, code, filters)
}

/// Replaces the filters of Jira project `code` of `site` listed under `project`.
pub fn set_jira_project_filters(
    conn: &Connection,
    project: &str,
    site: &str,
    code: &str,
    filters: &IssueFilters,
) -> Result<(), String> {
    let IssueFilters {
        epic_key,
        epic_title,
        search_term,
        label,
        jql,
    } = filters;
    let sql = "UPDATE jira_projects SET epic_key = ?4, epic_title = ?5, search_term = ?6, label = ?7, jql = ?8
         WHERE project_id = ?1 AND site = ?2 AND code = ?3";
    conn.execute(
        sql,
        params![
            project,
            site,
            code,
            epic_key,
            epic_title,
            search_term,
            label,
            jql
        ],
    )
    .map(drop)
    .map_err(err)
}

pub fn remove_jira_project(
    conn: &Connection,
    project: &str,
    site: &str,
    code: &str,
) -> Result<(), String> {
    let sql = "DELETE FROM jira_projects WHERE project_id = ?1 AND site = ?2 AND code = ?3";
    conn.execute(sql, params![project, site, code])
        .map(drop)
        .map_err(err)
}

/// The Jira projects of `site` listed under `project`, in the order they were added.
pub fn jira_projects(
    conn: &Connection,
    project: &str,
    site: &str,
) -> Result<Vec<JiraProject>, String> {
    let mut stmt = conn.prepare("SELECT code, name, epic_key, epic_title, search_term, label, jql FROM jira_projects WHERE project_id = ?1 AND site = ?2 ORDER BY added_at, code").map_err(err)?;
    let rows = stmt
        .query_map([project, site], |r| {
            Ok(JiraProject {
                code: r.get(0)?,
                name: r.get(1)?,
                filters: IssueFilters {
                    epic_key: r.get(2)?,
                    epic_title: r.get(3)?,
                    search_term: r.get(4)?,
                    label: r.get(5)?,
                    jql: r.get(6)?,
                },
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
