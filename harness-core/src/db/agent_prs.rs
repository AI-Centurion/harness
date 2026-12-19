//! Which project's agent opened each pull request of a repository.

use super::*;

/// A pull request a Harness agent opened: the number its item recorded (None until the worker reports it), the item's
/// branch, and the item's project.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentPr {
    pub number: Option<i64>,
    pub branch: Option<String>,
    pub project: String,
}

/// The pull requests Harness agents opened in the repository at `folder`, oldest item first, archived ones too: the
/// items that recorded `folder` as their pull request's, and, while an item has recorded no folder yet, its branch
/// when its project holds `folder`.
pub fn agent_prs(conn: &Connection, folder: &str) -> Result<Vec<AgentPr>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT pr_number, branch, project_id FROM queue_items
             WHERE (pr_folder = ?1 AND (pr_number IS NOT NULL OR branch IS NOT NULL))
                OR (pr_folder IS NULL AND branch IS NOT NULL AND project_id IN (SELECT project_id FROM project_contexts WHERE path = ?1))
             ORDER BY id",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([folder], |r| {
            Ok(AgentPr {
                number: r.get(0)?,
                branch: r.get(1)?,
                project: r.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
