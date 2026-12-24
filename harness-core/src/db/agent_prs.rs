//! Which project's agent opened each pull request of a repository.

use super::*;

/// The pull requests a Harness agent opened: the number its item recorded (None until the worker reports it), every
/// branch the item has worked on, and the item's project. `follow_up`: Harness added the item for a pull request that was
/// already open (its failed checks, its conflicts), which may be another project's.
#[derive(Debug, Clone, PartialEq)]
pub struct AgentPr {
    pub number: Option<i64>,
    pub branches: Vec<String>,
    pub project: String,
    pub follow_up: bool,
}

/// The pull requests Harness agents opened in the repository cloned at each of `folders`, oldest item first, archived
/// ones too. An item that recorded one of `folders` as its pull request's gives its number and branches; one that
/// recorded no folder yet gives them when its project holds one of `folders` and it has a branch. An item that recorded
/// another repository's folder, in a project that holds one of `folders`, gives only its earlier branches: its current
/// one belongs to that other repository.
pub fn agent_prs(conn: &Connection, folders: &[String]) -> Result<Vec<AgentPr>, String> {
    let mut stmt = conn
        .prepare(
            "WITH folders AS (SELECT value AS path FROM json_each(?1)),
                items AS (SELECT id, project_id, kind, pr_number, branch, pr_folder IS NOT NULL AND pr_folder IN folders AS recorded_here,
                        pr_folder IS NOT NULL AND pr_folder NOT IN folders AS recorded_elsewhere
                    FROM queue_items)
             SELECT CASE WHEN recorded_elsewhere THEN NULL ELSE pr_number END,
                (SELECT json_group_array(b.branch ORDER BY b.rowid) FROM queue_item_branches b
                    WHERE b.item_id = items.id AND (NOT recorded_elsewhere OR b.branch IS NOT items.branch)) AS branches,
                project_id, kind IS NOT NULL AND kind <> 'conversation'
             FROM items
             WHERE (recorded_here AND (pr_number IS NOT NULL OR branches <> '[]'))
                OR (branches <> '[]' AND project_id IN (SELECT project_id FROM project_contexts WHERE path IN folders))
             ORDER BY id",
        )
        .map_err(err)?;
    let to_agent_pr = |r: &Row| {
        let branches = serde_json::from_str(&r.get::<_, String>(1)?).unwrap_or_default();
        Ok(AgentPr { number: r.get(0)?, branches, project: r.get(2)?, follow_up: r.get(3)? })
    };
    let rows = stmt.query_map([serde_json::json!(folders).to_string()], to_agent_pr).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}
