//! The Jira projects listed in each Harness project's sidebar.

use super::*;

#[derive(Debug, PartialEq, Serialize)]
pub struct JiraProject {
    /// Jira's project key, such as `ABC`.
    pub code: String,
    pub name: String,
}

/// Lists Jira project `code` of `site` under `project`; one listed already takes the new name.
pub fn add_jira_project(
    conn: &Connection,
    project: &str,
    site: &str,
    code: &str,
    name: &str,
) -> Result<(), String> {
    let sql = format!(
        "INSERT INTO jira_projects (project_id, site, code, name, added_at) VALUES (?1, ?2, ?3, ?4, {NOW})
         ON CONFLICT (project_id, site, code) DO UPDATE SET name = excluded.name"
    );
    conn.execute(&sql, params![project, site, code, name])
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
    let mut stmt = conn.prepare("SELECT code, name FROM jira_projects WHERE project_id = ?1 AND site = ?2 ORDER BY added_at, code").map_err(err)?;
    let rows = stmt
        .query_map([project, site], |r| {
            Ok(JiraProject {
                code: r.get(0)?,
                name: r.get(1)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
