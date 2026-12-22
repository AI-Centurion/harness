//! Hidden projects: kept out of every list the user picks a project from, still found by id. The only one is the
//! System project, where every helper agent Harness starts is recorded: Slack thread conversations
//! (src-tauri/src/slack/agent.rs), issue reports, and the one-shot runs of the triager, judge, context mapper and
//! Slack triager (db/system_runs.rs). Settings' Show system project lists it with the others.

use super::*;

/// `list_projects` without the hidden ones: the projects the user sees and picks from.
pub fn visible_projects(conn: &Connection, include_archived: bool) -> Result<Vec<Project>, String> {
    Ok(list_projects(conn, include_archived)?
        .into_iter()
        .filter(|p| !p.hidden)
        .collect())
}

/// The name of the hidden project every helper agent runs in.
pub const SYSTEM_PROJECT: &str = "System";

/// The hidden project named System, made the first time it is needed.
pub fn system_project(conn: &Connection) -> Result<Project, String> {
    let found = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM projects WHERE hidden = 1 AND name = ?1"),
            [SYSTEM_PROJECT],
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
                params![uuid::Uuid::new_v4().to_string(), SYSTEM_PROJECT],
                to_project,
            )
            .map_err(err)?,
    };
    with_sessions(conn, project)
}

/// The `role` of a conversation a Slack thread started.
pub const ROLE_SLACK: &str = "slack";
/// The `role` of a conversation started from the version line's plus button.
pub const ROLE_ISSUE_REPORT: &str = "issue-report";

/// The newest queue item marked as the helper agent `role`, archived or not; None when there is none.
pub fn newest_with_role(conn: &Connection, role: &str) -> Result<Option<i64>, String> {
    conn.query_row(
        "SELECT id FROM queue_items WHERE role = ?1 ORDER BY id DESC LIMIT 1",
        [role],
        |r| r.get(0),
    )
    .optional()
    .map_err(err)
}

/// Marks queue item `id` as the helper agent `role`.
pub fn set_item_role(conn: &Connection, id: i64, role: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE queue_items SET role = ?2 WHERE id = ?1",
        params![id, role],
    )
    .map(|_| ())
    .map_err(err)
}
