//! The servers agents started with `harness server` (servers.rs), each running from its own copy of a working tree.

use super::*;

/// A server an agent left running for the user to look at.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Server {
    pub id: i64,
    pub project_id: String,
    /// Unique within its project: starting a server under a name in use replaces the one running under it.
    pub name: String,
    /// Where the user opens it.
    pub url: String,
    /// Its shell's process id, which leads the process group the server's processes run in.
    pub pid: u32,
    /// The folder holding its copy of the working tree and its log, deleted with it.
    pub folder: String,
    /// The branch of the working tree it was started from, or its short commit hash on a detached HEAD; None when it
    /// was started from a folder in no git working tree, or before branches were recorded.
    pub branch: Option<String>,
    pub started_at: String,
    /// Its process still runs; set when the projects are listed for the page (servers.rs `is_running`).
    pub running: bool,
}

const SERVER_COLUMNS: &str = "id, project_id, name, url, pid, folder, started_at, branch";

fn to_server(r: &Row) -> rusqlite::Result<Server> {
    Ok(Server { id: r.get(0)?, project_id: r.get(1)?, name: r.get(2)?, url: r.get(3)?, pid: r.get(4)?, folder: r.get(5)?, started_at: r.get(6)?, branch: r.get(7)?, running: false })
}

/// Records the server `name` of project `project` that runs as process `pid` from `folder`, started from `branch`, and
/// gives its row.
pub fn add_server(conn: &Connection, project: &str, name: &str, url: &str, pid: u32, folder: &str, branch: Option<&str>) -> Result<Server, String> {
    conn.execute(
        &format!("INSERT INTO servers (project_id, name, url, pid, folder, branch, started_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, {NOW})"),
        params![project, name, url, pid, folder, branch],
    )
    .map_err(err)?;
    server(conn, conn.last_insert_rowid())?.ok_or_else(|| "The server's row was not saved.".into())
}

/// Every server, each project's in the order they started.
pub fn all_servers(conn: &Connection) -> Result<Vec<Server>, String> {
    let mut stmt = conn.prepare(&format!("SELECT {SERVER_COLUMNS} FROM servers ORDER BY project_id, id")).map_err(err)?;
    let rows = stmt.query_map([], to_server).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// Server `id`; None when there is none.
pub fn server(conn: &Connection, id: i64) -> Result<Option<Server>, String> {
    conn.query_row(&format!("SELECT {SERVER_COLUMNS} FROM servers WHERE id = ?1"), [id], to_server).optional().map_err(err)
}

/// Project `project`'s server called `name`; None when there is none.
pub fn server_named(conn: &Connection, project: &str, name: &str) -> Result<Option<Server>, String> {
    conn.query_row(&format!("SELECT {SERVER_COLUMNS} FROM servers WHERE project_id = ?1 AND name = ?2"), [project, name], to_server)
        .optional()
        .map_err(err)
}

pub fn delete_server(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM servers WHERE id = ?1", [id]).map(drop).map_err(err)
}
