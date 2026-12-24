//! Token use and tool calls saved for each queue item.

use super::*;

/// Saves what session `session` of item `id`, in `role` (triager, worker or conversation), used so far, over what an
/// earlier save of it recorded.
pub fn save_usage(conn: &Connection, id: i64, role: &str, session: &str, u: &crate::sessions::Usage) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(err)?;
    let attempt: i64 = tx
        .query_row(
            "SELECT COALESCE((SELECT attempt FROM queue_usage WHERE item_id = ?1 AND role = ?2 AND session = ?3),
                (SELECT COUNT(*) + 1 FROM queue_usage WHERE item_id = ?1 AND role = ?2))",
            params![id, role, session],
            |r| r.get(0),
        )
        .map_err(err)?;
    let [input, output, cache_read, cache_write] = u.tokens.map(|t| t as i64);
    tx.execute(
        "INSERT OR REPLACE INTO queue_usage VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![id, role, attempt, session, u.model, input, output, cache_read, cache_write, u.agent_secs],
    )
    .map_err(err)?;
    tx.execute("DELETE FROM queue_tool_calls WHERE item_id = ?1 AND role = ?2 AND attempt = ?3", params![id, role, attempt]).map_err(err)?;
    for ((tool, program), calls) in &u.tools {
        tx.execute("INSERT INTO queue_tool_calls VALUES (?1, ?2, ?3, ?4, ?5, ?6)", params![id, role, attempt, tool, program, calls]).map_err(err)?;
    }
    tx.commit().map_err(err)
}

/// The sessions recorded for item `id`, each with its role (triager, worker or conversation), in the order the roles and
/// their sessions started. A session is recorded when it ends, so one still running may be missing.
pub fn recorded_sessions(conn: &Connection, id: i64) -> Result<Vec<(String, String)>, String> {
    let mut stmt = conn.prepare("SELECT role, session FROM queue_usage WHERE item_id = ?1 ORDER BY role <> 'triager', role, attempt").map_err(err)?;
    let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
    rows.collect::<Result<_, _>>().map_err(err)
}

/// An item's usage summed over its sessions; `models` lists each model it ran on once.
#[derive(Serialize, Default)]
pub struct ItemUsage {
    pub models: Vec<String>,
    pub input: i64,
    pub output: i64,
    pub cache_read: i64,
    pub cache_write: i64,
    pub agent_secs: f64,
    pub sessions: i64,
}

pub(super) fn item_usage(conn: &Connection, id: i64) -> Result<ItemUsage, String> {
    conn.query_row(
        "SELECT COALESCE(json_group_array(DISTINCT model) FILTER (WHERE model IS NOT NULL), '[]'), TOTAL(input), TOTAL(output),
            TOTAL(cache_read), TOTAL(cache_write), TOTAL(agent_secs), COUNT(*) FROM queue_usage WHERE item_id = ?1",
        [id],
        |r| {
            Ok(ItemUsage {
                models: serde_json::from_str(&r.get::<_, String>(0)?).unwrap_or_default(),
                input: r.get::<_, f64>(1)? as i64,
                output: r.get::<_, f64>(2)? as i64,
                cache_read: r.get::<_, f64>(3)? as i64,
                cache_write: r.get::<_, f64>(4)? as i64,
                agent_secs: r.get(5)?,
                sessions: r.get(6)?,
            })
        },
    )
    .map_err(err)
}

/// One row of the tool-frequency table: a tool (and, for Bash, the program), its calls, and on how many items.
#[derive(Serialize, Debug, PartialEq)]
pub struct ToolCount {
    pub tool: String,
    pub program: String,
    pub calls: i64,
    pub items: i64,
}

/// Tool calls by the project's archived items, most called first; `mode`, `model` (of the session that made them) and
/// the archive dates `from` and `to` (`YYYY-MM-DD`, inclusive) narrow it when given.
pub fn tool_counts(conn: &Connection, project: &str, mode: Option<&str>, model: Option<&str>, from: Option<&str>, to: Option<&str>) -> Result<Vec<ToolCount>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.tool, t.program, SUM(t.calls), COUNT(DISTINCT t.item_id)
             FROM queue_tool_calls t
             JOIN queue_items i ON i.id = t.item_id
             LEFT JOIN queue_usage u ON u.item_id = t.item_id AND u.role = t.role AND u.attempt = t.attempt
             WHERE i.project_id = ?1 AND i.archived_at IS NOT NULL AND i.deleted = 0
               AND (?2 IS NULL OR i.mode = ?2) AND (?3 IS NULL OR u.model = ?3)
               AND (?4 IS NULL OR date(i.archived_at) >= ?4) AND (?5 IS NULL OR date(i.archived_at) <= ?5)
             GROUP BY t.tool, t.program ORDER BY SUM(t.calls) DESC, t.tool, t.program",
        )
        .map_err(err)?;
    let rows = stmt
        .query_map(params![project, mode, model, from, to], |r| Ok(ToolCount { tool: r.get(0)?, program: r.get(1)?, calls: r.get(2)?, items: r.get(3)? }))
        .map_err(err)?
        .collect::<Result<_, _>>()
        .map_err(err);
    rows
}
