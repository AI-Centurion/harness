//! Reading a project's row and the rows linked to it.

use super::*;

pub(super) fn update(
    conn: &Connection,
    id: &str,
    set: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<Project, String> {
    let sql =
        format!("UPDATE projects SET {set}, updated_at = {NOW} WHERE id = ?1 RETURNING {COLUMNS}");
    let project = conn
        .query_row(&sql, params, to_project)
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No project with id {id}."))?;
    with_sessions(conn, project)
}

/// Fills in what `to_project` leaves empty: the project's linked rows, its settings, and how many items its queue holds.
pub(super) fn with_sessions(conn: &Connection, mut project: Project) -> Result<Project, String> {
    let id = project.id.clone();
    project.session_ids = read_project_rows(
        conn,
        "SELECT session_id FROM project_sessions WHERE project_id = ?1 ORDER BY rowid",
        &id,
        |r| r.get(0),
    )?;
    project.project_contexts = read_project_rows(
        conn,
        "SELECT path, tmux_session FROM project_contexts WHERE project_id = ?1 ORDER BY rowid",
        &id,
        to_folder,
    )?;
    project.files = read_project_rows(
        conn,
        "SELECT path FROM project_files WHERE project_id = ?1 ORDER BY rowid",
        &id,
        |r| r.get(0),
    )?;
    project.cloud_sessions = read_project_rows(conn, "SELECT path, tmux_session FROM project_cloud_sessions WHERE project_id = ?1 ORDER BY rowid", &id, to_folder)?;
    read_project_settings(conn, &mut project)?;
    project.queue = count_queue(conn, &id)?;
    Ok(project)
}

/// The rows `sql` selects for project `id` (bound as `?1`), each read by `map`.
pub(super) fn read_project_rows<T>(
    conn: &Connection,
    sql: &str,
    id: &str,
    map: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>, String> {
    let rows = conn
        .prepare(sql)
        .map_err(err)?
        .query_map([id], map)
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err)?;
    Ok(rows)
}

pub(super) fn to_folder(r: &Row) -> rusqlite::Result<Folder> {
    Ok(Folder {
        path: r.get(0)?,
        tmux_session: r.get(1)?,
    })
}

/// The project's account, Automatic, production, Dependabot and pull request visibility settings.
pub(super) fn read_project_settings(
    conn: &Connection,
    project: &mut Project,
) -> Result<(), String> {
    let id = &project.id;
    project.account = get_setting(conn, &account_key(id))?.filter(|a| !a.is_empty());
    project.account_kind = project
        .account
        .as_deref()
        .map_or(Ok(crate::accounts::Kind::Claude), |a| {
            crate::accounts::kind(conn, a)
        })?;
    project.automatic = is_automatic(conn, id)?;
    project.production = get_setting(conn, &production_key(id))?.as_deref() == Some("1");
    project.dependabot_prs = get_setting(conn, &dependabot_prs_key(id))?.as_deref() != Some("0");
    project.dependabot_overrides = get_setting(conn, &dependabot_overrides_key(id))?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    project.pr_visibility = get_setting(conn, &pr_visibility_key(id))?
        .and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default();
    Ok(())
}

/// The project's own Automatic switch when it has one, else the app-wide one.
pub(super) fn is_automatic(conn: &Connection, id: &str) -> Result<bool, String> {
    Ok(match get_setting(conn, &automatic_key(id))?.as_deref() {
        Some(own) => own == "1",
        None => get_setting(conn, AUTOMATIC)?.as_deref() != Some("false"),
    })
}

/// How many items the project's queue holds, without its conversations.
pub(super) fn count_queue(conn: &Connection, id: &str) -> Result<usize, String> {
    let sql = "SELECT COUNT(*) FROM queue_items WHERE project_id = ?1 AND state <> 'talking' AND archived_at IS NULL";
    conn.query_row(sql, [id], |r| r.get::<_, i64>(0))
        .map(|n| n as usize)
        .map_err(err)
}

pub(super) fn to_project(row: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        archived: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        hidden: row.get(5)?,
        session_ids: Vec::new(),
        project_contexts: Vec::new(),
        files: Vec::new(),
        cloud_sessions: Vec::new(),
        account: None,
        account_kind: crate::accounts::Kind::Claude,
        automatic: false,
        production: false,
        dependabot_prs: true,
        dependabot_overrides: HashMap::new(),
        pr_visibility: HashMap::new(),
        usage: None,
        queue: 0,
        paused: false,
        below_line: false,
        servers: Vec::new(),
    })
}
