//! The projects table: a project's row, its name, order and archiving.

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub archived: bool,
    pub created_at: String,
    pub updated_at: String,
    /// Left out of `visible_projects`, so of every list the user picks a project from; only `slack_project` is.
    pub hidden: bool,
    /// Remote Control sessions this project is linked to.
    pub session_ids: Vec<String>,
    /// Its project contexts: the repositories and folders added to it, in the order they were added.
    pub project_contexts: Vec<Folder>,
    /// Files added under Important files, in the order they were added.
    pub files: Vec<String>,
    /// Cloud sessions the app started for this project, oldest first; they may have ended since.
    pub cloud_sessions: Vec<Folder>,
    /// The saved Claude account (see accounts.rs) its sessions start under; None for the main login.
    pub account: Option<String>,
    /// What `account` signs in to: Claude for the main login.
    pub account_kind: crate::accounts::Kind,
    /// On Automatic (see `accounts::pick`): its own switch in the project menu if flipped, else the app-wide one in Settings.
    pub automatic: bool,
    /// Its queue workers and conversations start with the Production rules (tmux::PRODUCTION_RULES).
    pub production: bool,
    /// Dependabot's open pull requests count among the ones that concern the user: listed and counted when ready.
    pub dependabot_prs: bool,
    /// Folder paths whose own choice overrides `dependabot_prs` for that repository's pull requests.
    pub dependabot_overrides: HashMap<String, bool>,
    /// Which of each repository's pull requests its list shows, by folder path; a folder not in it shows the relevant ones.
    pub pr_visibility: HashMap<String, PrVisibility>,
    /// Its estimated percent of its account's five-hour and weekly limits (see `usage::shares`); set by `list_projects` only.
    pub usage: Option<[f64; 2]>,
    /// Its queue items in every section (working and Next): the rows `queue_items` returns.
    pub queue: usize,
    /// Its queue is paused (`queue::paused`); set by the `list_projects` command only.
    pub paused: bool,
    /// It is below the agent work line (`queue::below_line`); set by the `list_projects` command only.
    pub below_line: bool,
    /// The servers its agents left running (servers.rs), oldest first; set by the `list_projects` command only.
    pub servers: Vec<Server>,
}

/// Which of a repository's pull requests a project's list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PrVisibility {
    /// The ones that concern the user, with a link to show the rest.
    Relevant,
    /// None of them; none count as ready to merge either.
    None,
    /// All of them; only the relevant ones count as ready to merge.
    All,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Folder {
    pub path: String,
    /// The tmux session the app last started in this folder; it may have ended since. Only an older
    /// version of the app, which started one lead session per folder, set it for a project's folders.
    pub tmux_session: Option<String>,
}

pub const MAX_NAME_CHARS: usize = 80;

pub(super) const COLUMNS: &str = "id, name, archived, created_at, updated_at, hidden";

/// Trims `name` and checks it is 1 to 80 characters (not bytes).
pub fn validate_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    match name.chars().count() {
        0 => Err("Project name cannot be empty.".into()),
        n if n > MAX_NAME_CHARS => Err(format!(
            "Project name must be {MAX_NAME_CHARS} characters or fewer (it is {n})."
        )),
        _ => Ok(name),
    }
}

impl Project {
    /// The paths of its project contexts, in the order they were added.
    pub fn context_paths(&self) -> Vec<&str> {
        self.project_contexts
            .iter()
            .map(|f| f.path.as_str())
            .collect()
    }
}

/// In the sidebar order the user set by dragging; a new project goes first.
pub fn list_projects(conn: &Connection, include_archived: bool) -> Result<Vec<Project>, String> {
    let sql = format!(
        "SELECT {COLUMNS} FROM projects WHERE archived = 0 OR ?1
         ORDER BY position, rowid DESC"
    );
    let mut stmt = conn.prepare(&sql).map_err(err)?;
    let rows = stmt
        .query_map([include_archived], to_project)
        .map_err(err)?;
    let projects: Vec<Project> = rows.collect::<Result<_, _>>().map_err(err)?;
    projects
        .into_iter()
        .map(|p| with_sessions(conn, p))
        .collect()
}

pub fn create_project(conn: &Connection, name: &str) -> Result<Project, String> {
    let name = validate_name(name)?;
    let sql = format!(
        "INSERT INTO projects (id, name, archived, created_at, updated_at, position)
         VALUES (?1, ?2, 0, {NOW}, {NOW}, (SELECT COALESCE(MIN(position), 0) - 1 FROM projects)) RETURNING {COLUMNS}"
    );
    conn.query_row(
        &sql,
        params![uuid::Uuid::new_v4().to_string(), name],
        to_project,
    )
    .map_err(err)
}

pub fn rename_project(conn: &Connection, id: &str, name: &str) -> Result<Project, String> {
    let name = validate_name(name)?;
    update(conn, id, "name = ?2", params![id, name])
}

/// The setting that holds the ids of the projects below the agent work line in the left-hand list, as a JSON list:
/// none of their items start (`queue::below_line`). With none saved, the line sits at the bottom. Ids rather than a
/// place in the list, so a new project, which goes first, does not move the line.
pub const AGENT_LINE_BELOW: &str = "agent_line_below";

/// Saves the sidebar order and the agent work line together: the projects in `below` go below the line, and each id's
/// position is its index in `ids` once those below the line are moved after the rest, so the line is one boundary in
/// the order. Ids left out keep their positions.
pub fn reorder_projects(conn: &Connection, ids: &[String], below: &[String]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let (under, over): (Vec<&String>, Vec<&String>) = ids.iter().partition(|id| below.contains(id));
    for (i, id) in over.into_iter().chain(under).enumerate() {
        tx.execute(
            "UPDATE projects SET position = ?1 WHERE id = ?2",
            params![i as i64, id],
        )
        .map_err(err)?;
    }
    set_setting(
        &tx,
        AGENT_LINE_BELOW,
        &serde_json::to_string(below).map_err(|e| e.to_string())?,
    )?;
    tx.commit().map_err(err)
}

pub fn archive_project(conn: &Connection, id: &str) -> Result<Project, String> {
    update(conn, id, "archived = 1", params![id])
}

pub fn unarchive_project(conn: &Connection, id: &str) -> Result<Project, String> {
    update(conn, id, "archived = 0", params![id])
}

/// Removes the project's rows and its instructions in one transaction; nothing on disk changes.
pub fn delete_project(conn: &Connection, id: &str) -> Result<(), String> {
    // Unchecked because the shared connection is only ever borrowed immutably.
    let tx = conn.unchecked_transaction().map_err(err)?;
    for table in [
        "project_sessions",
        "project_contexts",
        "project_cloud_sessions",
        "project_files",
        "context_entries",
    ] {
        tx.execute(&format!("DELETE FROM {table} WHERE project_id = ?1"), [id])
            .map_err(err)?;
    }
    // Queue items stay, archived as discarded, so their numbers are never given out again and their records stay whole.
    tx.execute(&format!("UPDATE queue_items SET archived_at = {NOW}, deleted = 1, agent_number = NULL WHERE project_id = ?1 AND archived_at IS NULL"), [id]).map_err(err)?;
    for key in [
        instructions_key(id),
        state_key(id),
        account_key(id),
        automatic_key(id),
        production_key(id),
        dependabot_prs_key(id),
        dependabot_overrides_key(id),
        pr_visibility_key(id),
    ] {
        tx.execute("DELETE FROM settings WHERE key = ?1", [key])
            .map_err(err)?;
    }
    if tx
        .execute("DELETE FROM projects WHERE id = ?1", [id])
        .map_err(err)?
        == 0
    {
        return Err(format!("No project with id {id}."));
    }
    tx.commit().map_err(err)
}

/// Links or unlinks one session. Leaves `updated_at` alone so the sidebar order does not change.
pub fn set_project_session(
    conn: &Connection,
    id: &str,
    session_id: &str,
    connected: bool,
) -> Result<Project, String> {
    let project = conn
        .query_row(
            &format!("SELECT {COLUMNS} FROM projects WHERE id = ?1"),
            [id],
            to_project,
        )
        .optional()
        .map_err(err)?
        .ok_or_else(|| format!("No project with id {id}."))?;
    let sql = if connected {
        "INSERT OR IGNORE INTO project_sessions (project_id, session_id) VALUES (?1, ?2)"
    } else {
        "DELETE FROM project_sessions WHERE project_id = ?1 AND session_id = ?2"
    };
    conn.execute(sql, params![id, session_id]).map_err(err)?;
    with_sessions(conn, project)
}
