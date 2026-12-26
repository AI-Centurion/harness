//! The servers on GitHub runners, as each runner lists its own (src-tauri/src/remote/runner/servers.rs). They share the
//! `servers` table, so the project's row lists them with the servers on this Mac.

use super::servers::servers_where;
use super::*;

/// A user-facing server as its runner lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct RunnerServer {
    pub name: String,
    /// `http://localhost:<port>` or `https://localhost:<port>`, on the runner.
    pub address: String,
    /// What its page is opened at: a path, with a query if it has one.
    pub path: String,
    pub running: bool,
}

/// The run whose runner lists its servers, and the port this Mac serves them at.
pub struct ListingRun<'a> {
    pub project: &'a str,
    pub item: i64,
    pub branch: Option<&'a str>,
    pub run_id: &'a str,
    pub proxy_port: u16,
}

/// Makes the servers of run `run` the ones in `listed`. A server the item had on an earlier run under the same name is
/// taken over; its others stay, stopped. A runner never replaces a server of this Mac or of another item: where one of
/// the project has the name, the runner's gets the item's number after it.
pub fn save_runner_servers(conn: &Connection, run: &ListingRun, listed: &[RunnerServer]) -> Result<(), String> {
    let mut kept = Vec::new();
    for server in listed {
        let row = row_for(conn, run, &server.name)?;
        kept.push(save(conn, run, server, row)?);
    }
    for gone in servers_where(conn, "run_id IS NOT NULL")?.iter().filter(|s| s.run_id.as_deref() == Some(run.run_id) && !kept.contains(&s.id)) {
        delete_server(conn, gone.id)?;
    }
    Ok(())
}

/// The server on a runner that opens at `<host_name>.localhost`.
pub fn server_with_host_name(conn: &Connection, host_name: &str) -> Result<Option<Server>, String> {
    Ok(servers_where(conn, "host_name IS NOT NULL")?.into_iter().find(|s| s.host_name.as_deref() == Some(host_name)))
}

/// The name a server called `name` by its runner is listed under, and the item's own row of that name if it has one.
fn row_for(conn: &Connection, run: &ListingRun, name: &str) -> Result<(String, Option<Server>), String> {
    let own = |s: &Server| s.run_id.is_some() && s.item_id == Some(run.item);
    let mut listed_name = name.to_string();
    for copy in 1.. {
        match server_named(conn, run.project, &listed_name)? {
            Some(taken) if !own(&taken) => listed_name = if copy == 1 { format!("{name}-{}", run.item) } else { format!("{name}-{}-{copy}", run.item) },
            row => return Ok((listed_name, row)),
        }
    }
    Err("No name is left for this server.".into())
}

fn save(conn: &Connection, run: &ListingRun, server: &RunnerServer, (name, row): (String, Option<Server>)) -> Result<i64, String> {
    let host_name = match row.as_ref().and_then(|r| r.host_name.clone()) {
        Some(host_name) => host_name,
        None => free_host_name(conn, &name, run.item)?,
    };
    let url = format!("http://{host_name}.localhost:{}{}", run.proxy_port, server.path);
    let Some(row) = row else {
        conn.execute(
            &format!("INSERT INTO servers (project_id, item_id, name, url, user_facing, pid, folder, branch, run_id, runner_address, host_name, runs_on_runner, started_at) VALUES (?1, ?2, ?3, ?4, 1, 0, '', ?5, ?6, ?7, ?8, ?9, {NOW})"),
            params![run.project, run.item, name, url, run.branch, run.run_id, server.address, host_name, server.running],
        )
        .map_err(err)?;
        return Ok(conn.last_insert_rowid());
    };
    let started_again = row.run_id.as_deref() != Some(run.run_id) || !row.running && server.running;
    let started_at = if started_again { NOW } else { "started_at" };
    conn.execute(
        &format!("UPDATE servers SET url = ?2, branch = ?3, run_id = ?4, runner_address = ?5, host_name = ?6, runs_on_runner = ?7, started_at = {started_at} WHERE id = ?1"),
        params![row.id, url, run.branch, run.run_id, server.address, host_name, server.running],
    )
    .map_err(err)?;
    Ok(row.id)
}

/// `name` as one part of a host name that no other server on a runner has, in any project. One part, as pages at
/// `a.b.localhost` could share cookies through `b.localhost`.
fn free_host_name(conn: &Connection, name: &str, item: i64) -> Result<String, String> {
    // A part holds 63 characters; the rest is for the item's number and the count.
    let part: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).take(40).collect();
    let part = part.trim_matches('-');
    let part = if part.is_empty() { "server" } else { part };
    let candidates = [part.to_string(), format!("{part}-{item}")].into_iter().chain((2..).map(|n| format!("{part}-{item}-{n}")));
    for candidate in candidates {
        if server_with_host_name(conn, &candidate)?.is_none() {
            return Ok(candidate);
        }
    }
    Err("No name is left for this server.".into())
}
