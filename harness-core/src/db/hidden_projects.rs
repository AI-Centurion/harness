//! Hidden projects: kept out of every list the user picks a project from, still found by id. The only one is the
//! Slack project, where every Slack thread's Claude starts (src-tauri/src/slack/agent.rs).

use super::*;

/// `list_projects` without the hidden ones: the projects the user sees and picks from.
pub fn visible_projects(conn: &Connection, include_archived: bool) -> Result<Vec<Project>, String> {
    Ok(list_projects(conn, include_archived)?
        .into_iter()
        .filter(|p| !p.hidden)
        .collect())
}

/// The name of the hidden project every Slack thread's Claude starts in.
pub const SLACK_PROJECT: &str = "Slack";

/// The hidden project named Slack, made the first time it is needed.
pub fn slack_project(conn: &Connection) -> Result<Project, String> {
    let found = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM projects WHERE hidden = 1 AND name = ?1"),
            [SLACK_PROJECT],
            to_project,
        )
        .optional()
        .map_err(err)?;
    let project = match found {
        Some(p) => p,
        None => conn
            .query_row(
                &format!("INSERT INTO projects (id, name, archived, created_at, updated_at, position, hidden)
                 VALUES (?1, ?2, 0, {NOW}, {NOW}, 0, 1) RETURNING {COLUMNS}"),
                params![uuid::Uuid::new_v4().to_string(), SLACK_PROJECT],
                to_project,
            )
            .map_err(err)?,
    };
    with_sessions(conn, project)
}
