//! The servers agents started with `harness server` (servers.rs), each running from its own copy of a working tree.

use super::*;

/// A server an agent started: for the user to look at, or for the agent's own tests and builds.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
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
    /// For the user to look at: listed on the project's row and kept until the user deletes it, its item is archived
    /// or the user ends its agent. Otherwise the agent's own, hidden and stopped when its agent ends.
    pub user_facing: bool,
    /// The queue item whose agent started it; None for a server started before Harness recorded it.
    pub item_id: Option<i64>,
    /// The Postgres database made for it, dropped when it is stopped (servers/preview_database.rs); None when it has none.
    pub database: Option<String>,
    /// The GitHub run it is on (`RemoteRun::id`); None for a server on this Mac. On a runner it has no process or
    /// folder here: `pid` is 0 and `folder` is empty.
    pub run_id: Option<String>,
    /// Its address on the runner, `http://localhost:<port>`.
    pub runner_address: Option<String>,
    /// The name before `.localhost` a server on a runner opens at on this Mac.
    pub host_name: Option<String>,
    /// It still runs; set when the projects are listed for the page (servers.rs `listed`).
    pub running: bool,
}

/// A server to record (`add_server`): who started it, what it is, and the process and folder it runs as.
pub struct NewServer<'a> {
    pub project: &'a str,
    pub item: i64,
    pub name: &'a str,
    pub url: &'a str,
    pub user_facing: bool,
    pub pid: u32,
    pub folder: &'a str,
    /// The branch it was started from (`Server::branch`).
    pub branch: Option<&'a str>,
    /// The database made for it (`Server::database`).
    pub database: Option<&'a str>,
}

const SERVER_COLUMNS: &str = "id, project_id, name, url, pid, folder, started_at, user_facing, item_id, branch, database, run_id, runner_address, host_name, runs_on_runner";

fn to_server(r: &Row) -> rusqlite::Result<Server> {
    Ok(Server {
        id: r.get(0)?,
        project_id: r.get(1)?,
        name: r.get(2)?,
        url: r.get(3)?,
        pid: r.get(4)?,
        folder: r.get(5)?,
        started_at: r.get(6)?,
        user_facing: r.get(7)?,
        item_id: r.get(8)?,
        branch: r.get(9)?,
        database: r.get(10)?,
        run_id: r.get(11)?,
        runner_address: r.get(12)?,
        host_name: r.get(13)?,
        running: r.get(14)?,
    })
}

/// Records server `s`, and gives its row.
pub fn add_server(conn: &Connection, s: &NewServer) -> Result<Server, String> {
    conn.execute(
        &format!("INSERT INTO servers (project_id, item_id, name, url, user_facing, pid, folder, branch, database, started_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, {NOW})"),
        params![s.project, s.item, s.name, s.url, s.user_facing, s.pid, s.folder, s.branch, s.database],
    )
    .map_err(err)?;
    server(conn, conn.last_insert_rowid())?.ok_or_else(|| "The server's row was not saved.".into())
}

/// Every server, each project's in the order they started.
pub fn all_servers(conn: &Connection) -> Result<Vec<Server>, String> {
    servers_where(conn, "1")
}

/// Every server for the user to look at, each project's in the order they started.
pub fn user_facing_servers(conn: &Connection) -> Result<Vec<Server>, String> {
    servers_where(conn, "user_facing = 1")
}

/// Every server an agent started for itself, which ends with the agent.
pub fn agent_servers(conn: &Connection) -> Result<Vec<Server>, String> {
    servers_where(conn, "user_facing = 0")
}

/// Every server for the user to look at whose queue item is archived, merged or not: done with, so stopped.
pub fn servers_of_archived_items(conn: &Connection) -> Result<Vec<Server>, String> {
    servers_where(conn, "user_facing = 1 AND item_id IN (SELECT id FROM queue_items WHERE archived_at IS NOT NULL)")
}

/// Makes every server of queue item `item` the agent's own, so the queue watcher stops them and deletes their folders
/// as soon as the agent is gone: the user ended the agent, user-facing servers included.
pub fn make_servers_agents_own(conn: &Connection, item: i64) -> Result<(), String> {
    conn.execute("UPDATE servers SET user_facing = 0 WHERE item_id = ?1", [item]).map(drop).map_err(err)
}

pub(super) fn servers_where(conn: &Connection, filter: &str) -> Result<Vec<Server>, String> {
    let mut stmt = conn.prepare(&format!("SELECT {SERVER_COLUMNS} FROM servers WHERE {filter} ORDER BY project_id, id")).map_err(err)?;
    let rows = stmt.query_map([], to_server).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// The names of project `project`'s servers, in the order they started.
pub fn server_names_of_project(conn: &Connection, project: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn.prepare("SELECT name FROM servers WHERE project_id = ?1 ORDER BY id").map_err(err)?;
    let rows = stmt.query_map([project], |r| r.get(0)).map_err(err)?;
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
