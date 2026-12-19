//! A project's contexts, important files and cloud sessions.

use super::*;

/// Adds a project context (a repository or folder) to a project; returns false if it was already there. Leaves `updated_at` alone.
pub fn add_project_context(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    conn.execute(
        "INSERT OR IGNORE INTO project_contexts (project_id, path) VALUES (?1, ?2)",
        params![id, path],
    )
    .map(|n| n == 1)
    .map_err(err)
}

/// Takes a project context and its map off a project, never touching it on disk; returns false if it was not there.
pub fn remove_project_context(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    tx.execute(
        "DELETE FROM context_entries WHERE project_id = ?1 AND context = ?2",
        params![id, path],
    )
    .map_err(err)?;
    let removed = tx
        .execute(
            "DELETE FROM project_contexts WHERE project_id = ?1 AND path = ?2",
            params![id, path],
        )
        .map_err(err)?;
    tx.commit().map_err(err)?;
    Ok(removed == 1)
}

/// One folder or file of a project context's map (`context_entries`).
#[derive(Debug, Clone, PartialEq)]
pub struct ContextEntry {
    pub path: String,
    pub lines: Option<i64>,
    pub description: Option<String>,
}

/// The project contexts with no map yet, as (project id, path), oldest first.
pub fn unmapped_contexts(conn: &Connection) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT project_id, path FROM project_contexts c WHERE NOT EXISTS
                (SELECT 1 FROM context_entries e WHERE e.project_id = c.project_id AND e.context = c.path) ORDER BY rowid",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The projects that have `path` as a project context.
pub fn projects_with_context(conn: &Connection, path: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT project_id FROM project_contexts WHERE path = ?1")
        .map_err(err)?;
    let rows = stmt.query_map([path], |r| r.get(0)).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// A project context's map, in path order.
pub fn context_entries(
    conn: &Connection,
    id: &str,
    context: &str,
) -> Result<Vec<ContextEntry>, String> {
    let mut stmt = conn
        .prepare("SELECT path, lines, description FROM context_entries WHERE project_id = ?1 AND context = ?2 ORDER BY path")
        .map_err(err)?;
    let rows = stmt
        .query_map(params![id, context], |r| {
            Ok(ContextEntry {
                path: r.get(0)?,
                lines: r.get(1)?,
                description: r.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Makes a project context's map hold exactly `entries` (path, line count): adds the new ones, drops the gone ones and
/// keeps the descriptions of the rest. Nothing is written if the context was removed meanwhile.
pub fn sync_context_entries(
    conn: &Connection,
    id: &str,
    context: &str,
    entries: &[(String, Option<i64>)],
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let exists: bool = tx
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM project_contexts WHERE project_id = ?1 AND path = ?2)",
            params![id, context],
            |r| r.get(0),
        )
        .map_err(err)?;
    if !exists {
        return Ok(());
    }
    tx.execute(
        "CREATE TEMP TABLE IF NOT EXISTS listed (path TEXT PRIMARY KEY)",
        [],
    )
    .map_err(err)?;
    tx.execute("DELETE FROM temp.listed", []).map_err(err)?;
    {
        let mut listed = tx
            .prepare("INSERT OR IGNORE INTO temp.listed VALUES (?1)")
            .map_err(err)?;
        let mut upsert = tx
            .prepare(
                "INSERT INTO context_entries (project_id, context, path, lines) VALUES (?1, ?2, ?3, ?4)
                    ON CONFLICT (project_id, context, path) DO UPDATE SET lines = excluded.lines",
            )
            .map_err(err)?;
        for (path, lines) in entries {
            listed.execute([path]).map_err(err)?;
            upsert
                .execute(params![id, context, path, lines])
                .map_err(err)?;
        }
    }
    tx.execute(
        "DELETE FROM context_entries WHERE project_id = ?1 AND context = ?2 AND path NOT IN (SELECT path FROM temp.listed)",
        params![id, context],
    )
    .map_err(err)?;
    tx.execute("DELETE FROM temp.listed", []).map_err(err)?;
    tx.commit().map_err(err)
}

/// Sets the descriptions of entries already in a project context's map; an empty one clears it. Unknown paths are skipped.
pub fn set_context_descriptions(
    conn: &Connection,
    id: &str,
    context: &str,
    descriptions: &[(String, String)],
) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    {
        let mut stmt = tx
            .prepare("UPDATE context_entries SET description = NULLIF(?4, '') WHERE project_id = ?1 AND context = ?2 AND path = ?3")
            .map_err(err)?;
        for (path, description) in descriptions {
            stmt.execute(params![id, context, path, description.trim()])
                .map_err(err)?;
        }
    }
    tx.commit().map_err(err)
}

/// Adds a file under the project's Important files; returns false if it was already there.
pub fn add_file(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    conn.execute(
        "INSERT OR IGNORE INTO project_files (project_id, path) VALUES (?1, ?2)",
        params![id, path],
    )
    .map(|n| n == 1)
    .map_err(err)
}

/// Takes a file off the project's Important files, never touching it on disk; returns false if it was not there.
pub fn remove_file(conn: &Connection, id: &str, path: &str) -> Result<bool, String> {
    conn.execute(
        "DELETE FROM project_files WHERE project_id = ?1 AND path = ?2",
        params![id, path],
    )
    .map(|n| n == 1)
    .map_err(err)
}

/// Every file added under any project's Important files: the ones `files::read` may read besides its own list.
pub fn added_files(conn: &Connection) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare("SELECT path FROM project_files")
        .map_err(err)?;
    let paths = stmt
        .query_map([], |r| r.get(0))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok(paths)
}

// shortcut: a row stays after its tmux session ends (the sidebar skips it); prune if the table grows.
pub fn add_cloud_session(
    conn: &Connection,
    id: &str,
    path: &str,
    tmux_session: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO project_cloud_sessions (project_id, path, tmux_session) VALUES (?1, ?2, ?3)",
        params![id, path, tmux_session],
    )
    .map(drop)
    .map_err(err)
}

pub fn remove_cloud_session(conn: &Connection, id: &str, tmux_session: &str) -> Result<(), String> {
    conn.execute(
        "DELETE FROM project_cloud_sessions WHERE project_id = ?1 AND tmux_session = ?2",
        params![id, tmux_session],
    )
    .map(drop)
    .map_err(err)
}
